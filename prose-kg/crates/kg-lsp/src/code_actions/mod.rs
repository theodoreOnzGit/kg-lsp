use std::fs::{self, OpenOptions};
use std::io::Write;

use kg_core::matcher::SymbolTable;
use lsp_server::Connection;
use lsp_types::{
    CodeAction, CodeActionKind, CodeActionOrCommand, CodeActionParams, Command,
    ExecuteCommandParams, Uri,
};

use crate::{State, load_packs, publish_hints};

pub const CONFIRM_EDGE_CMD: &str = "kg.confirmEdge";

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

pub fn handle_code_action(params: &CodeActionParams) -> Vec<CodeActionOrCommand> {
    let mut actions = Vec::new();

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

        let title = format!("Confirm edge: {from} --{kind}--> {to} (save to personal.toml)");
        actions.push(CodeActionOrCommand::CodeAction(CodeAction {
            title: title.clone(),
            kind: Some(CodeActionKind::QUICKFIX),
            diagnostics: Some(vec![diag.clone()]),
            is_preferred: Some(true),
            command: Some(Command {
                title,
                command: CONFIRM_EDGE_CMD.to_string(),
                arguments: Some(vec![data.clone()]),
            }),
            ..Default::default()
        }));
    }

    actions
}

pub fn handle_execute_command(
    connection: &Connection,
    state: &mut State,
    params: &ExecuteCommandParams,
) -> Result<(), Box<dyn std::error::Error>> {
    if params.command != CONFIRM_EDGE_CMD {
        return Ok(());
    }
    let Some(arg) = params.arguments.first() else {
        return Ok(());
    };
    let (Some(from), Some(to), Some(kind)) = (
        arg.get("from").and_then(|v| v.as_str()),
        arg.get("to").and_then(|v| v.as_str()),
        arg.get("kind").and_then(|v| v.as_str()),
    ) else {
        return Ok(());
    };

    let packs_dir = state.root.join("packs");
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
    writeln!(
        file,
        "\n[[edges]]\nfrom = {:?}\nto = {:?}\nkind = {:?}",
        from, to, kind
    )?;
    file.flush()?;

    state.pack = load_packs(&state.root);
    state.symbols = SymbolTable::build(&state.pack);
    state.pack_index = crate::definitions::index_pack_locations(&state.root);

    if let Some(doc_uri) = arg.get("doc_uri").and_then(|v| v.as_str()) {
        if let (Ok(uri), Some(text)) = (doc_uri.parse::<Uri>(), state.buffers.get(doc_uri).cloned())
        {
            publish_hints(connection, state, uri, &text)?;
        }
    }

    Ok(())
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
