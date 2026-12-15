use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::Path;

use kg_core::matcher::SymbolTable;
use lsp_server::{Connection, Message, Request, RequestId};
use lsp_types::request::{Request as _, SemanticTokensRefresh};
use lsp_types::{
    CodeAction, CodeActionKind, CodeActionOrCommand, CodeActionParams, Command,
    ExecuteCommandParams, Uri,
};

use crate::{State, load_packs, position_to_byte_offset, publish_hints};

// Server-executed commands
pub const CONFIRM_EDGE_CMD: &str = "kg.confirmEdge";
pub const ADD_NODE_CMD: &str = "kg.addNode";
pub const REMOVE_ALIAS_CMD: &str = "kg.removeAlias";
pub const REMOVE_NODE_CMD: &str = "kg.removeNode";

fn toml_escape(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', "\\n")
}

fn edge_kind_options() -> Vec<serde_json::Value> {
    const KINDS: &[(&str, &str)] = &[
        // Stage
        ("kind_of",          "[Stage] is a kind of"),
        ("part_of",          "[Stage] is part of"),
        ("contains",         "[Stage] contains"),
        ("uses",             "[Stage] uses"),
        ("plays_role",       "[Stage] plays role of"),
        ("has_property",     "[Stage] has property"),
        ("alias_of",         "[Stage] is an alias of"),
        ("relates_to",       "[Stage] relates to"),
        // Tension
        ("caused_by",        "[Tension] is caused by"),
        ("has_risk",         "[Tension] has risk of"),
        ("contradicts",      "[Tension] contradicts"),
        ("disjoint_with",    "[Tension] is disjoint with"),
        ("forbids_property", "[Tension] forbids property"),
        // Release
        ("supported_by",     "[Release] is supported by"),
        ("countered_by",     "[Release] is countered by"),
        ("prevented_by",     "[Release] is prevented by"),
        ("solved_by",        "[Release] is solved by"),
    ];

    KINDS
        .iter()
        .map(|(value, desc)| {
            serde_json::json!({
                "value": value,
                "label": format!("{value:<18} {desc}"),
            })
        })
        .collect()
}
pub const ADD_ALIAS_CMD: &str = "kg.addAlias";

// Client-side Neovim picker commands (trigger vim.ui.select, then call server command)
const ADD_ALIAS_PROMPT_CMD: &str = "kg.addAliasPrompt";
const ADD_CONNECTION_PROMPT_CMD: &str = "kg.addConnectionPrompt";
const ADD_NODE_PROMPT_CMD: &str = "kg.addNodePrompt";


pub fn make_diagnostic_data(
    from: &str,
    to: &str,
    kind_debug: &str,
    doc_uri: &str,
) -> serde_json::Value {
    serde_json::json!({
        "from": from,
        "to": to,
        "kind": pascal_to_snake(kind_debug),
        "doc_uri": doc_uri,
    })
}

pub fn handle_code_action(state: &State, params: &CodeActionParams) -> Vec<CodeActionOrCommand> {
    let mut actions = Vec::new();
    let doc_uri = params.text_document.uri.as_str();

    // Include title, aliases, and summary so the fuzzy finder searches all three (ADR-12)
    let node_choices: Vec<serde_json::Value> = state
        .pack
        .nodes
        .iter()
        .map(|n| {
            serde_json::json!({
                "id": n.id,
                "title": n.title,
                "aliases": n.aliases,
                "summary": n.summary,
            })
        })
        .collect();

    // Always surface any unconfirmed-edge diagnostic under the cursor
    for diag in &params.context.diagnostics {
        if diag.source.as_deref() != Some("kg-lsp") {
            continue;
        }
        let Some(data) = &diag.data else {
            continue;
        };
        let (Some(from), Some(to), Some(kind)) = (
            data.get("from").and_then(|v| v.as_str()),
            data.get("to").and_then(|v| v.as_str()),
            data.get("kind").and_then(|v| v.as_str()),
        ) else {
            continue;
        };

        let title = format!("Confirm connection: {from} --{kind}--> {to}");
        actions.push(make_action(
            title,
            CONFIRM_EDGE_CMD,
            data.clone(),
            Some(vec![diag.clone()]),
        ));
    }

    let is_visual = params.range.start != params.range.end;

    // Case 1: Normal mode on an already-known node -> connections only (ADR-09/13)
    if !is_visual {
        if let Some((node_id, node_title, matched)) = known_node_at_cursor(state, params) {
            if !node_choices.is_empty() {
                let title = format!("Add connection from \"{node_title}\"...");
                let payload = serde_json::json!({
                    "from_id": node_id,
                    "from_title": node_title,
                    "nodes": node_choices,
                    "kinds": edge_kind_options(),
                    "doc_uri": doc_uri,
                });
                actions.push(make_action(title, ADD_CONNECTION_PROMPT_CMD, payload, None));
            }

            if !matched.eq_ignore_ascii_case(&node_title) {
                actions.push(make_action(
                    format!("Remove alias \"{matched}\" from \"{node_title}\""),
                    REMOVE_ALIAS_CMD,
                    serde_json::json!({ "node_id": node_id, "alias": matched, "doc_uri": doc_uri }),
                    None,
                ));
            }

            actions.push(make_action(
                format!("Deregister node \"{node_title}\" (and its edges)"),
                REMOVE_NODE_CMD,
                serde_json::json!({ "node_id": node_id, "doc_uri": doc_uri }),
                None,
            ));
            return actions;
        }
    }

    // Case 2: Unknown word (Normal) or highlighted phrase (Visual, including mixed known+unknown)
    if let Some(phrase) = target_phrase(state, params) {
        if is_visual || !kg_core::common_words::is_common_word(&phrase) {
            if !node_choices.is_empty() {
                let alias_payload = serde_json::json!({
                    "alias": phrase,
                    "nodes": node_choices,
                    "doc_uri": doc_uri,
                });
                actions.push(make_action(
                    format!("1. Map \"{phrase}\" to existing word (add alias)..."),
                    ADD_ALIAS_PROMPT_CMD,
                    alias_payload,
                    None,
                ));
            }

            let node_payload = serde_json::json!({
                "word": phrase,
                "doc_uri": doc_uri,
            });
            actions.push(make_action(
                format!("2. Map \"{phrase}\" to new word (add node)"),
                ADD_NODE_PROMPT_CMD,
                node_payload,
                None,
            ));
        }
    }

    // Case 3: Mixed visual selection containing known words -> also offer adding a connection (ADR-13)
    if is_visual && !node_choices.is_empty() {
        if let Some((node_id, node_title)) = first_known_node_in_selection(state, params) {
            let title = format!("Add connection from \"{node_title}\"...");
            let payload = serde_json::json!({
                "from_id": node_id,
                "from_title": node_title,
                "nodes": node_choices,
                "kinds": edge_kind_options(),
                "doc_uri": doc_uri,
            });
            actions.push(make_action(title, ADD_CONNECTION_PROMPT_CMD, payload, None));
        }
    }

    actions
}

pub fn handle_execute_command(
    connection: &Connection,
    state: &mut State,
    params: &ExecuteCommandParams,
) -> Result<(), Box<dyn std::error::Error>> {
    let Some(arg) = params.arguments.first() else {
        return Ok(());
    };

    match params.command.as_str() {
        CONFIRM_EDGE_CMD => {
            let (Some(from), Some(to), Some(kind)) = (
                arg.get("from").and_then(|v| v.as_str()),
                arg.get("to").and_then(|v| v.as_str()),
                arg.get("kind").and_then(|v| v.as_str()),
            ) else {
                return Ok(());
            };
            let mut file = open_personal_toml(&state.root)?;
            writeln!(
                file,
                "\n[[edges]]\nfrom = {:?}\nto = {:?}\nkind = {:?}",
                from, to, kind
            )?;
            file.flush()?;
        }
        ADD_NODE_CMD => {
            let Some(word) = arg.get("word").and_then(|v| v.as_str()) else {
                return Ok(());
            };
            let summary = arg.get("summary").and_then(|v| v.as_str()).unwrap_or("").trim();
            let id = format!("personal:{}", slugify(word));
            let mut file = open_personal_toml(&state.root)?;
            writeln!(
                file,
                "\n[[nodes]]\nid = {:?}\ntitle = {:?}\naliases = [{:?}]\nsummary = {:?}",
                id, word, word, summary
            )?;
            file.flush()?;
        }
        ADD_ALIAS_CMD => {
            let (Some(node_id), Some(alias)) = (
                arg.get("node_id").and_then(|v| v.as_str()),
                arg.get("alias").and_then(|v| v.as_str()),
            ) else {
                return Ok(());
            };
            add_alias_in_packs(&state.root, node_id, alias)?;
        }
        REMOVE_ALIAS_CMD => {
            let (Some(node_id), Some(alias)) = (
                arg.get("node_id").and_then(|v| v.as_str()),
                arg.get("alias").and_then(|v| v.as_str()),
            ) else {
                return Ok(());
            };
            remove_alias_in_packs(&state.root, node_id, alias)?;
        }
        REMOVE_NODE_CMD => {
            let Some(node_id) = arg.get("node_id").and_then(|v| v.as_str()) else {
                return Ok(());
            };
            remove_node_in_packs(&state.root, node_id)?;
        }
        _ => return Ok(()),
    }

    // Hot-reload packs, symbol table, and definition index
    state.pack = load_packs(&state.root);
    state.symbols = SymbolTable::build(&state.pack);
    state.pack_index = crate::definitions::index_pack_locations(&state.root);

    // Refresh hints for active buffer
    if let Some(doc_uri) = arg.get("doc_uri").and_then(|v| v.as_str()) {
        if let (Ok(uri), Some(text)) = (doc_uri.parse::<Uri>(), state.buffers.get(doc_uri).cloned())
        {
            publish_hints(connection, state, uri, &text)?;
        }
    }

    // Ask Neovim to refresh syntax highlights immediately
    let refresh_req = Request::new(
        RequestId::from("kg-semantic-refresh".to_string()),
        SemanticTokensRefresh::METHOD.to_string(),
        serde_json::Value::Null,
    );
    connection.sender.send(Message::Request(refresh_req))?;

    Ok(())
}

// for known nodes 
// like u can delete it also
fn known_node_at_cursor(state: &State, params: &CodeActionParams) -> Option<(String, String, String)> {
    let text = state.buffers.get(params.text_document.uri.as_str())?;
    let offset = position_to_byte_offset(text, params.range.start)?;
    let span = state
        .symbols
        .find_spans(text)
        .into_iter()
        .find(|s| offset >= s.start_byte && offset <= s.end_byte)?;
    let id = span.candidate_ids.first()?.clone();
    let title = node_title(state, &id);
    let matched = text[span.start_byte..span.end_byte].to_string();
    Some((id, title, matched))
}

fn first_known_node_in_selection(
    state: &State,
    params: &CodeActionParams,
) -> Option<(String, String)> {
    let text = state.buffers.get(params.text_document.uri.as_str())?;
    let start = position_to_byte_offset(text, params.range.start)?;
    let end = position_to_byte_offset(text, params.range.end)?;
    let span = state
        .symbols
        .find_spans(text)
        .into_iter()
        .find(|s| s.start_byte >= start && s.end_byte <= end)?;
    let id = span.candidate_ids.first()?.clone();
    let title = node_title(state, &id);
    Some((id, title))
}

fn node_title(state: &State, id: &str) -> String {
    state
        .pack
        .nodes
        .iter()
        .find(|n| n.id == id)
        .map(|n| n.title.clone())
        .unwrap_or_else(|| id.to_string())
}

fn add_alias_in_packs(
    root: &Path,
    node_id: &str,
    alias: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    let packs_dir = root.join("packs");
    let Ok(entries) = fs::read_dir(&packs_dir) else {
        return Ok(());
    };
    let id_needle = format!("id = {:?}", node_id);
    let alias_quoted = format!("{:?}", alias);

    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("toml") {
            continue;
        }
        let Ok(raw) = fs::read_to_string(&path) else {
            continue;
        };
        let mut lines: Vec<String> = raw.lines().map(String::from).collect();
        let mut in_node = false;
        let mut matched_id_idx: Option<usize> = None;

        for (i, line) in lines.iter().enumerate() {
            let trimmed = line.trim();
            if trimmed == "[[nodes]]" {
                if matched_id_idx.is_some() {
                    break;
                }
                in_node = true;
                continue;
            }
            if trimmed.starts_with('[') {
                if matched_id_idx.is_some() {
                    break;
                }
                in_node = false;
                continue;
            }
            if in_node && trimmed == id_needle {
                matched_id_idx = Some(i);
                continue;
            }
            if matched_id_idx.is_some() && trimmed.starts_with("aliases") {
                if !line.contains(&alias_quoted) {
                    if let Some(bracket) = line.rfind(']') {
                        let prefix = line[..bracket].trim_end();
                        let sep = if prefix.ends_with('[') { "" } else { ", " };
                        lines[i] = format!("{prefix}{sep}{alias_quoted}]");
                    }
                }
                fs::write(&path, lines.join("\n") + "\n")?;
                return Ok(());
            }
        }

        if let Some(id_idx) = matched_id_idx {
            lines.insert(id_idx + 1, format!("aliases = [{alias_quoted}]"));
            fs::write(&path, lines.join("\n") + "\n")?;
            return Ok(());
        }
    }

    Ok(())
}

fn make_action(
    title: String,
    command: &str,
    arg: serde_json::Value,
    diagnostics: Option<Vec<lsp_types::Diagnostic>>,
) -> CodeActionOrCommand {
    CodeActionOrCommand::CodeAction(CodeAction {
        title: title.clone(),
        kind: Some(CodeActionKind::QUICKFIX),
        diagnostics,
        command: Some(Command {
            title,
            command: command.to_string(),
            arguments: Some(vec![arg]),
        }),
        ..Default::default()
    })
}

fn target_phrase(state: &State, params: &CodeActionParams) -> Option<String> {
    let text = state.buffers.get(params.text_document.uri.as_str())?;
    let start = position_to_byte_offset(text, params.range.start)?;
    if params.range.start != params.range.end {
        let end = position_to_byte_offset(text, params.range.end)?;
        if end > start && end <= text.len() {
            let slice = text[start..end].trim();
            if !slice.is_empty() && !slice.contains('\n') {
                return Some(slice.to_string());
            }
        }
    }
    word_at_offset(text, start)
}

fn word_at_offset(text: &str, offset: usize) -> Option<String> {
    let offset = offset.min(text.len());
    let is_word = |ch: char| ch.is_alphanumeric() || ch == '_' || ch == '-';
    let start = text[..offset]
        .char_indices()
        .rev()
        .take_while(|&(_, ch)| is_word(ch))
        .last()
        .map(|(i, _)| i)
        .unwrap_or(offset);
    let end = text[offset..]
        .char_indices()
        .take_while(|&(_, ch)| is_word(ch))
        .last()
        .map(|(i, ch)| offset + i + ch.len_utf8())
        .unwrap_or(offset);
    (end > start).then(|| text[start..end].to_string())
}

fn open_personal_toml(root: &Path) -> Result<fs::File, Box<dyn std::error::Error>> {
    let packs_dir = root.join("packs");
    fs::create_dir_all(&packs_dir)?;
    let personal_path = packs_dir.join("personal.toml");

    let needs_header = !personal_path.exists()
        || fs::metadata(&personal_path)
            .map(|m| m.len() == 0)
            .unwrap_or(true);

    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(&personal_path)?;

    if needs_header {
        writeln!(file, "id = \"personal\"")?;
    }
    Ok(file)
}

fn slugify(s: &str) -> String {
    let mut out = String::new();
    let mut prev_underscore = false;
    for ch in s.trim().chars() {
        if ch.is_alphanumeric() {
            for lc in ch.to_lowercase() {
                out.push(lc);
            }
            prev_underscore = false;
        } else if !prev_underscore && !out.is_empty() {
            out.push('_');
            prev_underscore = true;
        }
    }
    out.trim_end_matches('_').to_string()
}

fn pascal_to_snake(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 4);
    for (i, ch) in s.chars().enumerate() {
        if ch.is_uppercase() {
            if i > 0 {
                out.push('_');
            }
            for lc in ch.to_lowercase() {
                out.push(lc);
            }
        } else {
            out.push(ch);
        }
    }
    out
}

fn remove_alias_in_packs(
    root: &Path,
    node_id: &str,
    alias: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    let Ok(entries) = fs::read_dir(root.join("packs")) else { return Ok(()) };
    let id_needle = format!("id = {:?}", node_id);

    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("toml") { continue; }
        let Ok(raw) = fs::read_to_string(&path) else { continue };

        let mut lines: Vec<String> = raw.lines().map(String::from).collect();
        let (mut in_node, mut matched_id) = (false, false);

        for line in &mut lines {
            let t = line.trim();
            if t == "[[nodes]]" {
                if matched_id { break; }
                in_node = true;
            } else if t.starts_with('[') {
                if matched_id { break; }
                in_node = false;
            } else if in_node && t == id_needle {
                matched_id = true;
            } else if matched_id && t.starts_with("aliases") {
                if let (Some(l), Some(r)) = (line.find('['), line.rfind(']')) {
                    let kept: Vec<String> = line[l + 1..r]
                        .split(',')
                        .map(|s| s.trim().trim_matches('"'))
                        .filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case(alias))
                        .map(|s| format!("{:?}", s))
                        .collect();
                    *line = format!("aliases = [{}]", kept.join(", "));
                    fs::write(&path, lines.join("\n") + "\n")?;
                    return Ok(());
                }
            }
        }
    }
    Ok(())
}

fn remove_node_in_packs(root: &Path, node_id: &str) -> Result<(), Box<dyn std::error::Error>> {
    let Ok(entries) = fs::read_dir(root.join("packs")) else { return Ok(()) };
    let id_needle = format!("id = {:?}", node_id);
    let from_needle = format!("from = {:?}", node_id);
    let to_needle = format!("to = {:?}", node_id);

    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("toml") { continue; }
        let Ok(raw) = fs::read_to_string(&path) else { continue };

        // Split into header + [[nodes]] / [[edges]] blocks
        let mut blocks: Vec<Vec<&str>> = vec![Vec::new()];
        for line in raw.lines() {
            if line.trim().starts_with("[[") {
                blocks.push(vec![line]);
            } else {
                blocks.last_mut().unwrap().push(line);
            }
        }

        let before = blocks.len();
        blocks.retain(|blk| {
            let head = blk.first().map(|l| l.trim()).unwrap_or("");
            if head == "[[nodes]]" {
                !blk.iter().any(|l| l.trim() == id_needle)
            } else if head == "[[edges]]" {
                !blk.iter().any(|l| {
                    let t = l.trim();
                    t == from_needle || t == to_needle
                })
            } else {
                true
            }
        });

        if blocks.len() != before {
            let out: Vec<&str> = blocks.into_iter().flatten().collect();
            fs::write(&path, out.join("\n").trim_end().to_string() + "\n")?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::path::PathBuf;

    use kg_core::matcher::{PredicateTable, SymbolTable};
    use kg_core::model::{Node, Pack};
    use lsp_types::{
        CodeActionContext, CodeActionOrCommand, CodeActionParams, Position, Range,
        TextDocumentIdentifier,
    };

    use super::*;

    fn test_state(doc_uri: &str, text: &str) -> State {
        let pack = Pack {
            id: "test".to_string(),
            scope: None,
            nodes: vec![Node {
                id: "personal:msre".to_string(),
                title: "MSRE".to_string(),
                aliases: vec!["MSRE".to_string()],
                summary: "Experimental reactor".to_string(),
            }],
            edges: Vec::new(),
        };
        let symbols = SymbolTable::build(&pack);
        let mut buffers = HashMap::new();
        buffers.insert(doc_uri.to_string(), text.to_string());
        State {
            root: PathBuf::from("."),
            pack,
            symbols,
            predicates: PredicateTable::default_english(),
            buffers,
            pack_index: crate::definitions::PackIndex {
                nodes: HashMap::new(),
                edges: HashMap::new(),
            },
        }
    }

    fn code_action_params(doc_uri: &str, range: Range) -> CodeActionParams {
        CodeActionParams {
            text_document: TextDocumentIdentifier {
                uri: doc_uri.parse().unwrap(),
            },
            range,
            context: CodeActionContext::default(),
            work_done_progress_params: Default::default(),
            partial_result_params: Default::default(),
        }
    }

    #[test]
    fn normal_mode_unknown_word_offers_alias_and_node_actions() {
        let uri = "file:///tmp/love_note.md";
        let state = test_state(uri, "MSRE uses thorium.");
        let params = code_action_params(uri, Range::new(Position::new(0, 10), Position::new(0, 10)));

        let actions = handle_code_action(&state, &params);
        let cmds: Vec<&str> = actions
            .iter()
            .filter_map(|a| match a {
                CodeActionOrCommand::CodeAction(ca) => ca.command.as_ref().map(|c| c.command.as_str()),
                _ => None,
            })
            .collect();

        assert_eq!(cmds, vec![ADD_ALIAS_PROMPT_CMD, ADD_NODE_PROMPT_CMD]);
    }

    #[test]
    fn normal_mode_common_word_skips_mapping_actions() {
        let uri = "file:///tmp/love_note.md";
        let state = test_state(uri, "because of rain");
        let params = code_action_params(uri, Range::new(Position::new(0, 2), Position::new(0, 2)));

        let actions = handle_code_action(&state, &params);
        assert!(actions.is_empty());
    }

    #[test]
    fn visual_selection_with_known_node_includes_edge_kinds() {
        let uri = "file:///tmp/love_note.md";
        let state = test_state(uri, "MSRE uses thorium.");
        let params = code_action_params(uri, Range::new(Position::new(0, 0), Position::new(0, 17)));

        let actions = handle_code_action(&state, &params);
        let conn_action = actions
            .iter()
            .find_map(|a| match a {
                CodeActionOrCommand::CodeAction(ca) => ca
                    .command
                    .as_ref()
                    .filter(|c| c.command == ADD_CONNECTION_PROMPT_CMD),
                _ => None,
            })
            .expect("expected Add connection action on mixed visual selection");

        let payload = conn_action
            .arguments
            .as_ref()
            .and_then(|args| args.first())
            .expect("expected command payload");
        let kinds = payload
            .get("kinds")
            .and_then(|v| v.as_array())
            .expect("expected non-empty kinds array in Case 3 payload");
        assert!(!kinds.is_empty());
    }
}
