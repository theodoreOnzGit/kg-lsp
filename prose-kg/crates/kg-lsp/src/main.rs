/// for code actions, confirming graph edges (connections)
mod code_actions;
/// for gotodefintion
mod definitions;

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use kg_core::matcher::{Direction, PredicateTable, SymbolTable};
use kg_core::model::Pack;
use kg_core::pack::parse_pack_toml;
use lsp_server::{Connection, Message, Notification, Response};
use lsp_types::notification::{
    DidChangeTextDocument, DidOpenTextDocument, DidSaveTextDocument,
    Notification as LspNotification, PublishDiagnostics,
};
use lsp_types::request::{
    CodeActionRequest, ExecuteCommand, HoverRequest, Request as LspRequest,
    GotoDefinition
};
use lsp_types::{
    CodeActionParams, CodeActionProviderCapability, Diagnostic, DiagnosticSeverity,
    DidChangeTextDocumentParams, DidOpenTextDocumentParams, DidSaveTextDocumentParams,
    ExecuteCommandOptions, ExecuteCommandParams, Hover, HoverContents, HoverParams,
    HoverProviderCapability, InitializeParams, MarkupContent, MarkupKind, Position,
    PublishDiagnosticsParams, Range, ServerCapabilities, TextDocumentSyncCapability,
    TextDocumentSyncKind, Uri, GotoDefinitionParams, Location, OneOf,
};

pub(crate) struct State {
    pub(crate) root: PathBuf,
    pub(crate) pack: Pack,
    pub(crate) symbols: SymbolTable,
    pub(crate) predicates: PredicateTable,
    pub(crate) buffers: HashMap<String, String>,
    pub(crate) node_locations: HashMap<String, Location>,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let (connection, io_threads) = Connection::stdio();

    let caps = serde_json::to_value(ServerCapabilities {
        text_document_sync: Some(TextDocumentSyncCapability::Kind(
            TextDocumentSyncKind::FULL,
        )),
        hover_provider: Some(HoverProviderCapability::Simple(true)),
        code_action_provider: Some(CodeActionProviderCapability::Simple(true)),
        execute_command_provider: Some(ExecuteCommandOptions {
            commands: vec![code_actions::CONFIRM_EDGE_CMD.to_string()],
            ..Default::default()
        }),
        ..Default::default()
    })?;

    let init_val = connection.initialize(caps)?;
    let init_params: InitializeParams = serde_json::from_value(init_val)?;

    // here is where the code loads the packs
    let root = workspace_root(&init_params).unwrap_or_else(|| PathBuf::from("."));
    let pack = load_packs(&root);
    eprintln!(
        "[kg-lsp] loaded {} nodes, {} edges from {}",
        pack.nodes.len(),
        pack.edges.len(),
        root.display()
    );

    let symbols = SymbolTable::build(&pack);
    let node_locations = definition::index_pack_locations(&root),
    let mut state = State {
        root,
        pack,
        symbols,
        predicates: PredicateTable::default_english(),
        buffers: HashMap::new(),
        node_locations,
    };

    for msg in &connection.receiver {
        match msg {
            Message::Notification(notif) => match notif.method.as_str() {
                DidOpenTextDocument::METHOD => {
                    if let Ok(params) =
                        notif.extract::<DidOpenTextDocumentParams>(DidOpenTextDocument::METHOD)
                    {
                        let uri = params.text_document.uri;
                        let text = params.text_document.text;
                        state.buffers.insert(uri.as_str().to_string(), text.clone());
                        publish_hints(&connection, &state, uri, &text)?;
                    }
                }
                DidChangeTextDocument::METHOD => {
                    if let Ok(params) =
                        notif.extract::<DidChangeTextDocumentParams>(DidChangeTextDocument::METHOD)
                    {
                        if let Some(change) = params.content_changes.into_iter().last() {
                            let uri = params.text_document.uri;
                            state
                                .buffers
                                .insert(uri.as_str().to_string(), change.text.clone());
                            publish_hints(&connection, &state, uri, &change.text)?;
                        }
                    }
                }
                DidSaveTextDocument::METHOD => {
                    if let Ok(params) =
                        notif.extract::<DidSaveTextDocumentParams>(DidSaveTextDocument::METHOD)
                    {
                        let uri = params.text_document.uri;
                        if let Some(text) = state.buffers.get(uri.as_str()).cloned() {
                            publish_hints(&connection, &state, uri, &text)?;
                        }
                    }
                }
                _ => {}
            },
            Message::Request(req) => match req.method.as_str() {
                HoverRequest::METHOD => {
                    if let Ok((id, params)) = req.extract::<HoverParams>(HoverRequest::METHOD) {
                        let hover = handle_hover(&state, &params);
                        let resp = Response::new_ok(id, hover);
                        connection.sender.send(Message::Response(resp))?;
                    }
                }
                CodeActionRequest::METHOD => {
                    if let Ok((id, params)) =
                        req.extract::<CodeActionParams>(CodeActionRequest::METHOD)
                    {
                        let actions = code_actions::handle_code_action(&params);
                        let resp = Response::new_ok(id, actions);
                        connection.sender.send(Message::Response(resp))?;
                    }
                }
                ExecuteCommand::METHOD => {
                    if let Ok((id, params)) =
                        req.extract::<ExecuteCommandParams>(ExecuteCommand::METHOD)
                    {
                        if let Err(err) =
                            code_actions::handle_execute_command(&connection, &mut state, &params)
                        {
                            eprintln!("[kg-lsp] executeCommand failed: {err}");
                        }
                        let resp = Response::new_ok(id, serde_json::Value::Null);
                        connection.sender.send(Message::Response(resp))?;
                    }
                }
                _ => {
                    let resp = Response::new_ok(req.id, serde_json::Value::Null);
                    connection.sender.send(Message::Response(resp))?;
                }
            },
            GotoDefinition::METHOD => {
                if let Ok((id, params)) =
                    req.extract::<GotoDefinitionParams>(GotoDefinition::METHOD)
                {
                    let def = definition::handle_definition(&state, &params);
                    let resp = Response::new_ok(id, def);
                    connection.sender.send(Message::Response(resp))?;
                }
            }
            Message::Response(_) => {}
        }
    }

    io_threads.join()?;
    Ok(())
}

fn workspace_root(params: &InitializeParams) -> Option<PathBuf> {
    let uri = params
        .workspace_folders
        .as_ref()?
        .first()?
        .uri
        .as_str();
    url::Url::parse(uri).ok()?.to_file_path().ok()
}

pub(crate) fn load_packs(root: &Path) -> Pack {
    let mut merged = Pack {
        id: "workspace".to_string(),
        scope: None,
        nodes: Vec::new(),
        edges: Vec::new(),
    };
    let packs_dir = root.join("packs");
    let Ok(entries) = fs::read_dir(&packs_dir) else {
        return merged;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("toml") {
            continue;
        }
        if let Ok(raw) = fs::read_to_string(&path) {
            match parse_pack_toml(&raw) {
                Ok(pack) => {
                    merged.nodes.extend(pack.nodes);
                    merged.edges.extend(pack.edges);
                }
                Err(err) => eprintln!("[kg-lsp] failed to parse {}: {err}", path.display()),
            }
        }
    }
    merged
}

fn handle_hover(state: &State, params: &HoverParams) -> Option<Hover> {
    let uri = params
        .text_document_position_params
        .text_document
        .uri
        .as_str();
    let pos = params.text_document_position_params.position;
    let text = state.buffers.get(uri)?;
    let offset = position_to_byte_offset(text, pos)?;

    let span = state
        .symbols
        .find_spans(text)
        .into_iter()
        .find(|s| offset >= s.start_byte && offset <= s.end_byte)?;

    let mut md = String::new();
    for id in &span.candidate_ids {
        let Some(node) = state.pack.nodes.iter().find(|n| &n.id == id) else {
            continue;
        };
        md.push_str(&format!("### {} (`{}`)\n", node.title, node.id));
        if !node.summary.is_empty() {
            md.push_str(&format!("{}\n\n", node.summary));
        }
        for edge in state.pack.edges.iter().filter(|e| &e.from == id) {
            let target_title = state
                .pack
                .nodes
                .iter()
                .find(|n| n.id == edge.to)
                .map(|n| n.title.as_str())
                .unwrap_or(edge.to.as_str());
            md.push_str(&format!("- **{:?}**: {}", edge.kind, target_title));
            if let Some(note) = &edge.note {
                md.push_str(&format!(" — {note}"));
            }
            if let Some(cite) = &edge.citation {
                md.push_str(&format!(" (`@{}`", cite.source_id));
                if let Some(p) = cite.page {
                    md.push_str(&format!(" p.{p}"));
                }
                md.push(')');
            }
            md.push('\n');
        }
        md.push('\n');
    }

    Some(Hover {
        contents: HoverContents::Markup(MarkupContent {
            kind: MarkupKind::Markdown,
            value: md.trim().to_string(),
        }),
        range: Some(Range {
            start: byte_offset_to_position(text, span.start_byte),
            end: byte_offset_to_position(text, span.end_byte),
        }),
    })
}

pub(crate) fn publish_hints(
    connection: &Connection,
    state: &State,
    uri: Uri,
    text: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    let spans = state.symbols.find_spans(text);
    let doc_uri = uri.as_str().to_string();
    let mut diagnostics = Vec::new();

    for pair in spans.windows(2) {
        let (a, b) = (&pair[0], &pair[1]);
        if b.start_byte < a.end_byte || b.start_byte - a.end_byte > 64 {
            continue;
        }
        let bridge = &text[a.end_byte..b.start_byte];
        if bridge.contains('\n') || bridge.contains('.') {
            continue;
        }
        let Some((kind, dir)) = state.predicates.match_bridge(bridge) else {
            continue;
        };
        let (Some(a_id), Some(b_id)) = (a.candidate_ids.first(), b.candidate_ids.first()) else {
            continue;
        };
        let (from, to) = match dir {
            Direction::Forward => (a_id, b_id),
            Direction::Reverse => (b_id, a_id),
        };
        let exists = state
            .pack
            .edges
            .iter()
            .any(|e| e.from == *from && e.to == *to && e.kind == kind);

        if !exists {
            diagnostics.push(Diagnostic {
                range: Range {
                    start: byte_offset_to_position(text, a.start_byte),
                    end: byte_offset_to_position(text, b.end_byte),
                },
                severity: Some(DiagnosticSeverity::HINT),
                source: Some("kg-lsp".to_string()),
                message: format!("Unconfirmed edge: {from} --{kind:?}--> {to}"),
                data: Some(code_actions::make_diagnostic_data(
                    from,
                    to,
                    &format!("{kind:?}"),
                    &doc_uri,
                )),
                ..Default::default()
            });
        }
    }

    let params = PublishDiagnosticsParams::new(uri, diagnostics, None);
    let notif = Notification::new(PublishDiagnostics::METHOD.to_string(), params);
    connection.sender.send(Message::Notification(notif))?;
    Ok(())
}

fn position_to_byte_offset(text: &str, pos: Position) -> Option<usize> {
    let mut line_start = 0usize;
    for (idx, line) in text.split_inclusive('\n').enumerate() {
        if idx == pos.line as usize {
            let mut utf16 = 0u32;
            for (byte_i, ch) in line.char_indices() {
                if utf16 >= pos.character {
                    return Some(line_start + byte_i);
                }
                utf16 += ch.len_utf16() as u32;
            }
            return Some(line_start + line.len());
        }
        line_start += line.len();
    }
    None
}

fn byte_offset_to_position(text: &str, target: usize) -> Position {
    let mut line = 0u32;
    let mut col_utf16 = 0u32;
    for (byte_i, ch) in text.char_indices() {
        if byte_i >= target {
            break;
        }
        if ch == '\n' {
            line += 1;
            col_utf16 = 0;
        } else {
            col_utf16 += ch.len_utf16() as u32;
        }
    }
    Position::new(line, col_utf16)
}
