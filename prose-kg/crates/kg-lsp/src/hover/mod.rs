use kg_core::{matcher::Direction, model::EdgeKind};
use lsp_types::{Hover, HoverContents, HoverParams, MarkupContent, MarkupKind, Range};

use crate::{State, byte_offset_to_position, position_to_byte_offset};

pub fn handle_hover(state: &State, params: &HoverParams) -> Option<Hover> {
    let uri = params
        .text_document_position_params
        .text_document
        .uri
        .as_str();
    let pos = params.text_document_position_params.position;
    let text = state.buffers.get(uri)?;
    let offset = position_to_byte_offset(text, pos)?;

    let spans = state.symbols.find_spans(text);

    // 1. Cursor on a node symbol -> show node card
    if let Some(span) = spans
        .iter()
        .find(|s| offset >= s.start_byte && offset <= s.end_byte)
    {
        return hover_node(state, text, span.start_byte, span.end_byte, &span.candidate_ids);
    }

    // 2. Cursor on a connector bridge between two nodes -> show edge card
    // 2. Cursor on a connector bridge between two nodes -> show verb + connection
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

        // --- 1. Verb ---
        let mut traits = vec![edge_phase(kind)];
        if kind.is_asymmetric() {
            traits.push("asymmetric");
        }
        if kind.is_acyclic() {
            traits.push("acyclic");
        }
        let dir_label = match dir {
            Direction::Forward => "Forward",
            Direction::Reverse => "Reverse",
        };
        let mut md = format!(
            "### Verb: `{:?}` ({})\nMatched: `{}` · Direction: {}\n\n",
            kind,
            traits.join(" · "),
            bridge.trim(),
            dir_label,
        );

        // --- 2. Connection ---
        let mut found_confirmed = false;
        for a_id in &a.candidate_ids {
            for b_id in &b.candidate_ids {
                let (from, to) = match dir {
                    Direction::Forward => (a_id, b_id),
                    Direction::Reverse => (b_id, a_id),
                };
                if let Some(edge) = state
                    .pack
                    .edges
                    .iter()
                    .find(|e| e.from == *from && e.to == *to && e.kind == kind)
                {
                    found_confirmed = true;
                    let from_title = node_title(state, &edge.from);
                    let to_title = node_title(state, &edge.to);
                    md.push_str(&format!("### Connection: {from_title} → {to_title}\n"));
                    if let Some(note) = &edge.note {
                        md.push_str(&format!("{note}\n\n"));
                    }
                    if let Some(cite) = &edge.citation {
                        md.push_str(&format!("**Source:** `@{}`", cite.source_id));
                        if let Some(p) = cite.page {
                            md.push_str(&format!(" p.{p}"));
                        }
                        if let Some(l) = cite.line {
                            md.push_str(&format!(" L{l}"));
                        }
                        md.push('\n');
                        if let Some(q) = &cite.quote {
                            md.push_str(&format!("\n> {q}\n"));
                        }
                    }
                    if edge.note.is_none() && edge.citation.is_none() {
                        md.push_str("Confirmed in pack.\n");
                    }
                    md.push('\n');
                }
            }
        }

        if !found_confirmed {
            if let (Some(a_id), Some(b_id)) = (a.candidate_ids.first(), b.candidate_ids.first()) {
                let (from, to) = match dir {
                    Direction::Forward => (a_id, b_id),
                    Direction::Reverse => (b_id, a_id),
                };
                let from_title = node_title(state, from);
                let to_title = node_title(state, to);
                md.push_str(&format!(
                    "### Connection: {from_title} → {to_title} (Unconfirmed)\nUse `<leader>ca` to confirm and save to `packs/personal.toml`."
                ));
            }
        }

        return Some(Hover {
            contents: HoverContents::Markup(MarkupContent {
                kind: MarkupKind::Markdown,
                value: md.trim().to_string(),
            }),
            range: Some(Range {
                start: byte_offset_to_position(text, a.end_byte),
                end: byte_offset_to_position(text, b.start_byte),
            }),
        });
    }

    // 3. Fallback: cursor on any standalone verb/connector cue
    //
    // this helps syntax highlighting and hover for phrases where 
    // things edges are not quite complete
    if let Some((start, end, kind, dir)) = state
        .predicates
        .find_spans(text)
        .into_iter()
        .find(|&(s, e, _, _)| offset >= s && offset <= e)
    {
        let mut traits = vec![edge_phase(kind)];
        if kind.is_asymmetric() {
            traits.push("asymmetric");
        }
        if kind.is_acyclic() {
            traits.push("acyclic");
        }
        let dir_label = match dir {
            Direction::Forward => "Forward",
            Direction::Reverse => "Reverse",
        };
        let md = format!(
            "### Verb: `{:?}` ({})\nMatched: `{}` · Direction: {}\n\n*Standalone connector — needs known nodes on both sides to form a connection.*",
            kind,
            traits.join(" · "),
            text[start..end].trim(),
            dir_label,
        );
        return Some(Hover {
            contents: HoverContents::Markup(MarkupContent {
                kind: MarkupKind::Markdown,
                value: md,
            }),
            range: Some(Range {
                start: byte_offset_to_position(text, start),
                end: byte_offset_to_position(text, end),
            }),
        });
    }

    None
}

fn hover_node(
    state: &State,
    text: &str,
    start_byte: usize,
    end_byte: usize,
    candidate_ids: &[String],
) -> Option<Hover> {
    let mut md = String::new();
    for id in candidate_ids {
        let Some(node) = state.pack.nodes.iter().find(|n| &n.id == id) else {
            continue;
        };
        md.push_str(&format!("### {} (`{}`)\n", node.title, node.id));
        if !node.summary.is_empty() {
            md.push_str(&format!("{}\n\n", node.summary));
        }
        for edge in state.pack.edges.iter().filter(|e| &e.from == id) {
            let target_title = node_title(state, &edge.to);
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
            start: byte_offset_to_position(text, start_byte),
            end: byte_offset_to_position(text, end_byte),
        }),
    })
}

fn node_title<'a>(state: &'a State, id: &'a str) -> &'a str {
    state
        .pack
        .nodes
        .iter()
        .find(|n| n.id == id)
        .map(|n| n.title.as_str())
        .unwrap_or(id)
}
fn edge_phase(kind: EdgeKind) -> &'static str {
    match kind {
        EdgeKind::KindOf
        | EdgeKind::PartOf
        | EdgeKind::Contains
        | EdgeKind::Uses
        | EdgeKind::PlaysRole
        | EdgeKind::HasProperty
        | EdgeKind::AliasOf
        | EdgeKind::RelatesTo => "Stage",
        EdgeKind::CausedBy
        | EdgeKind::HasRisk
        | EdgeKind::Contradicts
        | EdgeKind::DisjointWith
        | EdgeKind::ForbidsProperty => "Tension",
        EdgeKind::SupportedBy
        | EdgeKind::CounteredBy
        | EdgeKind::PreventedBy
        | EdgeKind::SolvedBy => "Release",
    }
}
