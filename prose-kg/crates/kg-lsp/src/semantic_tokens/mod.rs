use kg_core::model::EdgeKind;
use lsp_types::{
    SemanticToken, SemanticTokenType, SemanticTokens, SemanticTokensLegend,
    SemanticTokensParams, SemanticTokensResult,
};

use crate::{State, byte_offset_to_position};

const TOKEN_NOUN: u32 = 0;
const TOKEN_PROPERTY: u32 = 1;
const TOKEN_VERB: u32 = 2;
const TOKEN_COMMON: u32 = 3;

pub fn legend() -> SemanticTokensLegend {
    SemanticTokensLegend {
        token_types: vec![
            SemanticTokenType::new("kgNoun"),
            SemanticTokenType::new("kgProperty"),
            SemanticTokenType::new("kgVerb"),
            SemanticTokenType::new("kgCommon")
        ],
        token_modifiers: vec![],
    }
}

pub fn handle_semantic_tokens_full(
    state: &State,
    params: &SemanticTokensParams,
) -> Option<SemanticTokensResult> {
    let uri = params.text_document.uri.as_str();
    let text = state.buffers.get(uri)?;

    // Collect (start_byte, end_byte, token_type)
    let mut raw: Vec<(usize, usize, u32)> = Vec::new();

    for span in state.symbols.find_spans(text) {
        let kind = if is_property_span(state, &span.candidate_ids) {
            TOKEN_PROPERTY
        } else {
            TOKEN_NOUN
        };
        raw.push((span.start_byte, span.end_byte, kind));
    }

    for (start, end, _, _) in state.predicates.find_spans(text) {
        raw.push((start, end, TOKEN_VERB));
    }
    // for syntax highlighting common words
    let mut word_start: Option<usize> = None;
    for (i, ch) in text.char_indices() {
        let is_word = ch.is_alphabetic() || ch == '\'';
        match (word_start, is_word) {
            (None, true) => word_start = Some(i),
            (Some(s), false) => {
                if kg_core::common_words::is_common_word(&text[s..i]) {
                    raw.push((s, i, TOKEN_COMMON));
                }
                word_start = None;
            }
            _ => {}
        }
    }
    if let Some(s) = word_start {
        if kg_core::common_words::is_common_word(&text[s..]) {
            raw.push((s, text.len(), TOKEN_COMMON));
        }
    }

    // Longer spans and higher-priority tokens (Noun/Property/Verb) win over Common
    raw.sort_by_key(|&(start, end, kind)| (start, std::cmp::Reverse(end), kind));

    // LSP requires sorted, non-overlapping, single-line tokens
    raw.sort_by_key(|&(start, end, _)| (start, std::cmp::Reverse(end)));

    let mut tokens = Vec::with_capacity(raw.len());
    let mut last_end = 0usize;
    let mut prev_line = 0u32;
    let mut prev_col = 0u32;

    for (start, end, token_type) in raw {
        if start < last_end || end <= start {
            continue;
        }
        let slice = &text[start..end];
        if slice.contains('\n') {
            continue;
        }
        let pos = byte_offset_to_position(text, start);
        let length = slice.encode_utf16().count() as u32;
        if length == 0 {
            continue;
        }

        let delta_line = pos.line - prev_line;
        let delta_start = if delta_line == 0 {
            pos.character - prev_col
        } else {
            pos.character
        };

        tokens.push(SemanticToken {
            delta_line,
            delta_start,
            length,
            token_type,
            token_modifiers_bitset: 0,
        });

        last_end = end;
        prev_line = pos.line;
        prev_col = pos.character;
    }

    Some(SemanticTokensResult::Tokens(SemanticTokens {
        result_id: None,
        data: tokens,
    }))
}

fn is_property_span(state: &State, candidate_ids: &[String]) -> bool {
    candidate_ids.iter().any(|id| {
        id.starts_with("prop:")
            || state.pack.edges.iter().any(|e| {
                matches!(
                    e.kind,
                    EdgeKind::HasProperty | EdgeKind::DisjointWith | EdgeKind::ForbidsProperty
                ) && (e.to == *id || (e.kind == EdgeKind::DisjointWith && e.from == *id))
            })
    })
}
