use kg_core::matcher::SymbolTable;
use kg_core::model::Pack;
use serde::{Deserialize, Serialize};

pub const MAX_LINK_SUGGESTIONS: usize = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Visibility {
    Private,
    Public,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MemoryPost {
    pub id: String,
    pub text: String,
    #[serde(default)]
    pub media: Vec<String>,
    #[serde(default)]
    pub date_label: Option<String>,
    #[serde(default)]
    pub place_label: Option<String>,
    pub visibility: Visibility,
    #[serde(default)]
    pub linked_nodes: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LinkSuggestion {
    pub node_id: String,
    pub title: String,
    pub summary: String,
    pub reason: String,
}

/// Returns at most 3 deterministic link suggestions (ADR-15):
/// - Blank query: autofills from `SymbolTable` matches in `post_text`.
/// - Non-blank query: searches node titles, aliases, and summaries.
pub fn suggest_links(
    pack: &Pack,
    symbols: &SymbolTable,
    post_text: &str,
    query: &str,
) -> Vec<LinkSuggestion> {
    let mut out = Vec::with_capacity(MAX_LINK_SUGGESTIONS);
    let q = query.trim().to_ascii_lowercase();

    if q.is_empty() {
        for span in symbols.find_spans(post_text) {
            for id in span.candidate_ids {
                if out.iter().any(|s: &LinkSuggestion| s.node_id == id) {
                    continue;
                }
                if let Some(node) = pack.nodes.iter().find(|n| n.id == id) {
                    out.push(LinkSuggestion {
                        node_id: node.id.clone(),
                        title: node.title.clone(),
                        summary: node.summary.clone(),
                        reason: format!("Matched \"{}\"", span.matched_text),
                    });
                    if out.len() >= MAX_LINK_SUGGESTIONS {
                        return out;
                    }
                }
            }
        }
        return out;
    }

    for node in &pack.nodes {
        let title_hit = node.title.to_ascii_lowercase().contains(&q);
        let alias_hit = node
            .aliases
            .iter()
            .any(|a| a.to_ascii_lowercase().contains(&q));
        let summary_hit = node.summary.to_ascii_lowercase().contains(&q);

        if title_hit || alias_hit || summary_hit {
            let reason = if title_hit {
                "Title match"
            } else if alias_hit {
                "Alias match"
            } else {
                "Summary match"
            };
            out.push(LinkSuggestion {
                node_id: node.id.clone(),
                title: node.title.clone(),
                summary: node.summary.clone(),
                reason: reason.to_string(),
            });
            if out.len() >= MAX_LINK_SUGGESTIONS {
                break;
            }
        }
    }

    out
}

#[cfg(test)]
mod tests {
    use kg_core::model::Node;

    use super::*;

    fn sample_pack() -> Pack {
        Pack {
            id: "test".to_string(),
            scope: None,
            nodes: vec![
                Node::new(
                    "love:kovan".to_string(),
                    "Kovan".to_string(),
                    vec!["Kovan MRT".to_string()],
                    "First dinner spot".to_string(),
                ),
                Node::new(
                    "love:touch".to_string(),
                    "TOUCH Marriage Prep".to_string(),
                    vec!["TOUCH".to_string()],
                    "Marriage preparation course".to_string(),
                ),
                Node::new(
                    "love:nov2024".to_string(),
                    "Nov 2024".to_string(),
                    vec![],
                    "When we first met".to_string(),
                ),
                Node::new(
                    "love:coffee".to_string(),
                    "Kopi".to_string(),
                    vec!["coffee".to_string()],
                    "Weekend kopi dates".to_string(),
                ),
            ],
            edges: Vec::new(),
        }
    }

    #[test]
    fn blank_query_autofills_up_to_three_from_post_text() {
        let pack = sample_pack();
        let symbols = SymbolTable::build(&pack);
        let hits = suggest_links(
            &pack,
            &symbols,
            "Met in Nov 2024, went to Kovan for coffee after TOUCH.",
            "",
        );
        assert_eq!(hits.len(), 3);
    }

    #[test]
    fn typed_query_searches_titles_aliases_and_summaries() {
        let pack = sample_pack();
        let symbols = SymbolTable::build(&pack);
        let hits = suggest_links(&pack, &symbols, "", "course");
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].node_id, "love:touch");
    }
}
