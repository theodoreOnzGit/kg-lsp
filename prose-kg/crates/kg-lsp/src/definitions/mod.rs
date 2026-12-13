use std::collections::HashMap;
use std::fs;
use std::path::Path;

use lsp_types::{GotoDefinitionParams, GotoDefinitionResponse, Location, Position, Range, Uri};

use crate::{State, position_to_byte_offset};

pub fn index_pack_locations(root: &Path) -> HashMap<String, Location> {
    let mut locations = HashMap::new();
    let packs_dir = root.join("packs");
    let Ok(entries) = fs::read_dir(&packs_dir) else {
        return locations;
    };

    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("toml") {
            continue;
        }
        let Ok(raw) = fs::read_to_string(&path) else {
            continue;
        };
        let abs_path = fs::canonicalize(&path).unwrap_or(path);
        let Ok(url) = url::Url::from_file_path(&abs_path) else {
            continue;
        };
        let Ok(uri) = url.as_str().parse::<Uri>() else {
            continue;
        };

        let mut in_node = false;
        for (line_idx, line) in raw.lines().enumerate() {
            let trimmed = line.trim();
            if trimmed == "[[nodes]]" {
                in_node = true;
                continue;
            }
            if trimmed.starts_with('[') {
                in_node = false;
                continue;
            }
            if in_node && trimmed.starts_with("id") {
                if let Some(id) = extract_quoted_value(trimmed) {
                    let range = Range::new(
                        Position::new(line_idx as u32, 0),
                        Position::new(line_idx as u32, line.len() as u32),
                    );
                    locations.insert(id, Location::new(uri.clone(), range));
                    in_node = false;
                }
            }
        }
    }

    locations
}

pub fn handle_definition(
    state: &State,
    params: &GotoDefinitionParams,
) -> Option<GotoDefinitionResponse> {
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

    let mut locs: Vec<Location> = span
        .candidate_ids
        .iter()
        .filter_map(|id| state.node_locations.get(id).cloned())
        .collect();

    match locs.len() {
        0 => None,
        1 => Some(GotoDefinitionResponse::Scalar(locs.remove(0))),
        _ => Some(GotoDefinitionResponse::Array(locs)),
    }
}

fn extract_quoted_value(line: &str) -> Option<String> {
    let (_, rhs) = line.split_once('=')?;
    let rhs = rhs.trim();
    let inner = rhs.strip_prefix('"')?.split('"').next()?;
    Some(inner.to_string())
}
