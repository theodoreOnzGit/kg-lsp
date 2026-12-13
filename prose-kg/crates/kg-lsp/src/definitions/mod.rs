use std::collections::HashMap;
use std::fs;
use std::path::Path;

use kg_core::matcher::Direction;
use lsp_types::{GotoDefinitionParams, GotoDefinitionResponse, Location, Position, Range, Uri};

use crate::{State, position_to_byte_offset};

pub struct PackIndex {
    pub nodes: HashMap<String, Location>,
    pub edges: HashMap<(String, String, String), Location>,
}

enum Section {
    None,
    Node,
    Edge {
        start_line: usize,
        from: Option<String>,
        to: Option<String>,
        kind: Option<String>,
    },
}

pub fn index_pack_locations(root: &Path) -> PackIndex {
    let mut index = PackIndex {
        nodes: HashMap::new(),
        edges: HashMap::new(),
    };
    let packs_dir = root.join("packs");
    let Ok(entries) = fs::read_dir(&packs_dir) else {
        return index;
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

        let mut section = Section::None;
        for (line_idx, line) in raw.lines().enumerate() {
            let trimmed = line.trim();
            if trimmed == "[[nodes]]" {
                flush_edge(&mut section, &uri, &mut index.edges);
                section = Section::Node;
                continue;
            }
            if trimmed == "[[edges]]" {
                flush_edge(&mut section, &uri, &mut index.edges);
                section = Section::Edge {
                    start_line: line_idx,
                    from: None,
                    to: None,
                    kind: None,
                };
                continue;
            }
            if trimmed.starts_with('[') {
                flush_edge(&mut section, &uri, &mut index.edges);
                section = Section::None;
                continue;
            }

            let Some((key, val)) = extract_key_value(trimmed) else {
                continue;
            };

            match &mut section {
                Section::Node if key == "id" => {
                    let range = Range::new(
                        Position::new(line_idx as u32, 0),
                        Position::new(line_idx as u32, line.len() as u32),
                    );
                    index.nodes.insert(val, Location::new(uri.clone(), range));
                    section = Section::None;
                }
                Section::Edge { from, to, kind, .. } => match key {
                    "from" => *from = Some(val),
                    "to" => *to = Some(val),
                    "kind" => *kind = Some(val),
                    _ => {}
                },
                _ => {}
            }
        }
        flush_edge(&mut section, &uri, &mut index.edges);
    }

    index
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

    let spans = state.symbols.find_spans(text);

    // 1. Cursor on a node symbol -> jump to [[nodes]]
    if let Some(span) = spans
        .iter()
        .find(|s| offset >= s.start_byte && offset <= s.end_byte)
    {
        let locs: Vec<Location> = span
            .candidate_ids
            .iter()
            .filter_map(|id| state.pack_index.nodes.get(id).cloned())
            .collect();
        return locations_response(locs);
    }

    // 2. Cursor on a connector bridge between two nodes -> jump to [[edges]]
    for pair in spans.windows(2) {
        let (a, b) = (&pair[0], &pair[1]);
        if offset < a.end_byte || offset > b.start_byte {
            continue;
        }
        if b.start_byte - a.end_byte > 64 {
            continue;
        }
        let bridge = &text[a.end_byte..b.start_byte];
        if bridge.contains('\n') || bridge.contains('.') {
            continue;
        }
        let Some((kind, dir)) = state.predicates.match_bridge(bridge) else {
            continue;
        };
        let kind_snake = pascal_to_snake(&format!("{kind:?}"));

        let mut locs = Vec::new();
        for a_id in &a.candidate_ids {
            for b_id in &b.candidate_ids {
                let (from, to) = match dir {
                    Direction::Forward => (a_id, b_id),
                    Direction::Reverse => (b_id, a_id),
                };
                let key = (from.clone(), to.clone(), kind_snake.clone());
                if let Some(loc) = state.pack_index.edges.get(&key) {
                    locs.push(loc.clone());
                }
            }
        }
        return locations_response(locs);
    }

    None
}

fn flush_edge(
    section: &mut Section,
    uri: &Uri,
    edges: &mut HashMap<(String, String, String), Location>,
) {
    if let Section::Edge {
        start_line,
        from: Some(from),
        to: Some(to),
        kind: Some(kind),
    } = std::mem::replace(section, Section::None)
    {
        let range = Range::new(
            Position::new(start_line as u32, 0),
            Position::new(start_line as u32, 9),
        );
        edges.insert((from, to, kind), Location::new(uri.clone(), range));
    }
}

fn locations_response(mut locs: Vec<Location>) -> Option<GotoDefinitionResponse> {
    match locs.len() {
        0 => None,
        1 => Some(GotoDefinitionResponse::Scalar(locs.remove(0))),
        _ => Some(GotoDefinitionResponse::Array(locs)),
    }
}

fn extract_key_value(line: &str) -> Option<(&str, String)> {
    let (lhs, rhs) = line.split_once('=')?;
    let key = lhs.trim();
    let rhs = rhs.trim();
    let val = rhs.strip_prefix('"')?.split('"').next()?;
    Some((key, val.to_string()))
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
