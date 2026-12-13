use alloc::collections::BTreeMap;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use aho_corasick::{AhoCorasick, AhoCorasickBuilder, MatchKind};

use crate::model::{EdgeKind, Pack};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SymbolSpan {
    pub start_byte: usize,
    pub end_byte: usize,
    pub matched_text: String,
    pub candidate_ids: Vec<String>,
}

pub struct SymbolTable {
    ac: Option<AhoCorasick>,
    pattern_targets: Vec<Vec<String>>,
}

impl SymbolTable {
    /// Build a live symbol table from a pack.
    /// Skips tokens shorter than 3 chars to avoid noise words ("be", "in", "is").
    pub fn build(pack: &Pack) -> Self {
        let mut by_term: BTreeMap<String, Vec<String>> = BTreeMap::new();

        for node in &pack.nodes {
            insert_term(&mut by_term, &node.title, &node.id);
            for alias in &node.aliases {
                insert_term(&mut by_term, alias, &node.id);
            }
        }

        if by_term.is_empty() {
            return Self {
                ac: None,
                pattern_targets: Vec::new(),
            };
        }

        let mut patterns = Vec::with_capacity(by_term.len());
        let mut pattern_targets = Vec::with_capacity(by_term.len());
        for (term, ids) in by_term {
            patterns.push(term);
            pattern_targets.push(ids);
        }

        let ac = AhoCorasickBuilder::new()
            .ascii_case_insensitive(true)
            .match_kind(MatchKind::LeftmostLongest)
            .build(&patterns)
            .ok();

        Self {
            ac,
            pattern_targets,
        }
    }

    pub fn find_spans(&self, text: &str) -> Vec<SymbolSpan> {
        let Some(ac) = &self.ac else {
            return Vec::new();
        };
        let mut spans = Vec::new();
        for mat in ac.find_iter(text) {
            let start = mat.start();
            let end = mat.end();
            if !is_whole_word(text, start, end) {
                continue;
            }
            spans.push(SymbolSpan {
                start_byte: start,
                end_byte: end,
                matched_text: text[start..end].to_string(),
                candidate_ids: self.pattern_targets[mat.pattern().as_usize()].clone(),
            });
        }
        spans
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Forward,
    Reverse,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PredicateRule {
    pub kind: EdgeKind,
    pub cues: Vec<String>,
    pub reverse_cues: Vec<String>,
}

pub struct PredicateTable {
    ac: Option<AhoCorasick>,
    targets: Vec<(EdgeKind, Direction)>,
}

impl PredicateTable {
    pub fn build(rules: &[PredicateRule]) -> Self {
        let mut patterns = Vec::new();
        let mut targets = Vec::new();

        for rule in rules {
            for cue in &rule.cues {
                let trimmed = cue.trim();
                if !trimmed.is_empty() {
                    patterns.push(trimmed.to_lowercase());
                    targets.push((rule.kind, Direction::Forward));
                }
            }
            for rev in &rule.reverse_cues {
                let trimmed = rev.trim();
                if !trimmed.is_empty() {
                    patterns.push(trimmed.to_lowercase());
                    targets.push((rule.kind, Direction::Reverse));
                }
            }
        }

        let ac = if patterns.is_empty() {
            None
        } else {
            AhoCorasickBuilder::new()
                .ascii_case_insensitive(true)
                .match_kind(MatchKind::LeftmostLongest)
                .build(&patterns)
                .ok()
        };

        Self { ac, targets }
    }

    pub fn default_english() -> Self {
        let s = |list: &[&str]| list.iter().map(|x| (*x).to_string()).collect();
        Self::build(&[
            // Stage
            PredicateRule {
                kind: EdgeKind::KindOf,
                cues: s(&["is a kind of", "is a type of", "is an", "is a"]),
                reverse_cues: s(&["such as", "for example"]),
            },
            PredicateRule {
                kind: EdgeKind::PartOf,
                cues: s(&["is part of", "part of", "belongs to"]),
                reverse_cues: s(&["has part", "comprises"]),
            },
            PredicateRule {
                kind: EdgeKind::Contains,
                cues: s(&["contains", "consists of", "includes"]),
                reverse_cues: s(&["contained in", "found in"]),
            },
            PredicateRule {
                kind: EdgeKind::Uses,
                cues: s(&["uses", "used", "using", "utilises", "utilizes", "employs"]),
                reverse_cues: s(&["used by", "utilised by", "utilized by", "employed by"]),
            },
            PredicateRule {
                kind: EdgeKind::HasProperty,
                cues: s(&["has property", "is characterized by", "is characterised by"]),
                reverse_cues: s(&["property of"]),
            },
            // Tension
            PredicateRule {
                kind: EdgeKind::CausedBy,
                cues: s(&["because of", "because", "caused by", "due to", "comes from", "from"]),
                reverse_cues: s(&["causes", "leads to", "results in", "triggers"]),
            },
            PredicateRule {
                kind: EdgeKind::HasRisk,
                cues: s(&["has risk of", "risks", "threatens", "endangers"]),
                reverse_cues: s(&["risk of", "threat to"]),
            },
            PredicateRule {
                kind: EdgeKind::Contradicts,
                cues: s(&["contradicts", "conflicts with", "opposes", "however", "despite"]),
                reverse_cues: s(&[]),
            },
            // Release
            PredicateRule {
                kind: EdgeKind::SupportedBy,
                cues: s(&["supported by", "backed by", "evidenced by"]),
                reverse_cues: s(&["supports", "backs", "proves"]),
            },
            PredicateRule {
                kind: EdgeKind::CounteredBy,
                cues: s(&["countered by", "offset by"]),
                reverse_cues: s(&["counters", "offsets"]),
            },
            PredicateRule {
                kind: EdgeKind::PreventedBy,
                cues: s(&["prevented by", "mitigated by"]),
                reverse_cues: s(&["prevents", "mitigates"]),
            },
            PredicateRule {
                kind: EdgeKind::SolvedBy,
                cues: s(&["solved by", "resolved by", "fixed by"]),
                reverse_cues: s(&["solves", "resolves", "fixes"]),
            },
        ])
    }

    /// Match the text bridge between two grounded nodes, skipping negated phrases.
    pub fn match_bridge(&self, bridge: &str) -> Option<(EdgeKind, Direction)> {
        if is_negated(bridge) {
            return None;
        }
        let ac = self.ac.as_ref()?;
        for mat in ac.find_iter(bridge) {
            if is_whole_word(bridge, mat.start(), mat.end()) {
                return Some(self.targets[mat.pattern().as_usize()]);
            }
        }
        None
    }

    /// for syntax highlighting
    pub fn find_spans(&self, text: &str) -> Vec<(usize, usize, EdgeKind, Direction)> {
        let Some(ac) = &self.ac else {
            return Vec::new();
        };
        let mut spans = Vec::new();
        for mat in ac.find_iter(text) {
            let (start, end) = (mat.start(), mat.end());
            if is_whole_word(text, start, end) {
                let (kind, dir) = self.targets[mat.pattern().as_usize()];
                spans.push((start, end, kind, dir));
            }
        }
        spans
    }
}

fn insert_term(map: &mut BTreeMap<String, Vec<String>>, raw: &str, node_id: &str) {
    let trimmed = raw.trim();
    if trimmed.chars().count() < 2 || crate::common_words::is_common_word(trimmed) {
        return;
    }
    let key = trimmed.to_lowercase();
    let entry = map.entry(key).or_default();
    if !entry.iter().any(|id| id == node_id) {
        entry.push(node_id.to_string());
    }
}

fn is_whole_word(text: &str, start: usize, end: usize) -> bool {
    let before_ok = text[..start]
        .chars()
        .next_back()
        .is_none_or(|ch| !ch.is_alphanumeric() && ch != '_');
    let after_ok = text[end..]
        .chars()
        .next()
        .is_none_or(|ch| !ch.is_alphanumeric() && ch != '_');
    before_ok && after_ok
}

fn is_negated(bridge: &str) -> bool {
    let lower = bridge.to_lowercase();
    for neg in ["not", "never", "cannot", "doesn't", "don't", "no longer"] {
        if let Some(pos) = lower.find(neg) {
            if is_whole_word(&lower, pos, pos + neg.len()) {
                return true;
            }
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use alloc::vec;
    use super::*;
    use crate::model::Node;

    #[test]
    fn matches_multi_target_alias_salt() {
        let pack = Pack {
            id: "test".to_string(),
            scope: None,
            nodes: vec![
                Node {
                    id: "chem:flibe".to_string(),
                    title: "FLiBe".to_string(),
                    aliases: vec!["salt".to_string()],
                    summary: String::new(),
                },
                Node {
                    id: "culinary:nacl".to_string(),
                    title: "Table Salt".to_string(),
                    aliases: vec!["salt".to_string()],
                    summary: String::new(),
                },
            ],
            edges: Vec::new(),
        };

        let table = SymbolTable::build(&pack);
        let spans = table.find_spans("Using salt in cooking or reactors.");
        assert_eq!(spans.len(), 1);
        assert_eq!(spans[0].matched_text, "salt");
        assert_eq!(spans[0].candidate_ids, vec!["chem:flibe", "culinary:nacl"]);
    }

    #[test]
    fn matches_forward_reverse_and_negated_bridges() {
        let preds = PredicateTable::default_english();
        assert_eq!(
            preds.match_bridge(" utilises "),
            Some((EdgeKind::Uses, Direction::Forward))
        );
        assert_eq!(
            preds.match_bridge(" is utilised by "),
            Some((EdgeKind::Uses, Direction::Reverse))
        );
        assert_eq!(preds.match_bridge(" does not use "), None);
    }
}
