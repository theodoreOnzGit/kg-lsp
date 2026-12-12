use alloc::collections::{BTreeSet, VecDeque};
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use crate::model::{EdgeKind, Pack};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ValidationError {
    UnknownNode {
        edge_index: usize,
        node_id: String,
    },
    AsymmetryViolation {
        from: String,
        to: String,
        kind: EdgeKind,
    },
    CycleDetected {
        from: String,
        to: String,
        kind: EdgeKind,
    },
    ForbiddenProperty {
        from: String,
        to: String,
        property: String,
    },
}

pub fn validate_pack(pack: &Pack) -> Vec<ValidationError> {
    let mut errors = Vec::new();
    let node_ids: BTreeSet<&str> = pack.nodes.iter().map(|n| n.id.as_str()).collect();

    for (idx, edge) in pack.edges.iter().enumerate() {
        // 1. Referential integrity
        if !node_ids.contains(edge.from.as_str()) {
            errors.push(ValidationError::UnknownNode {
                edge_index: idx,
                node_id: edge.from.clone(),
            });
            continue;
        }
        if !node_ids.contains(edge.to.as_str()) {
            errors.push(ValidationError::UnknownNode {
                edge_index: idx,
                node_id: edge.to.clone(),
            });
            continue;
        }

        // 2. Asymmetry check (blocks MSR -> KindOf -> MSRE if reverse exists)
        if edge.kind.is_asymmetric() {
            let has_reverse = pack
                .edges
                .iter()
                .any(|other| other.kind == edge.kind && other.from == edge.to && other.to == edge.from);
            if has_reverse {
                errors.push(ValidationError::AsymmetryViolation {
                    from: edge.from.clone(),
                    to: edge.to.clone(),
                    kind: edge.kind,
                });
            }
        }

        // 3. Acyclicity check (DAG rule for KindOf / PartOf)
        if edge.kind.is_acyclic() && reaches(pack, &edge.to, &edge.from, edge.kind) {
            errors.push(ValidationError::CycleDetected {
                from: edge.from.clone(),
                to: edge.to.clone(),
                kind: edge.kind,
            });
        }

        // 4. Inherited ForbidsProperty check (blocks FLiBe -> Food via Beryllium -> Toxic)
        if !matches!(
            edge.kind,
            EdgeKind::ForbidsProperty
                | EdgeKind::DisjointWith
                | EdgeKind::Contradicts
                | EdgeKind::PreventedBy
        ) {
            let forbidden: BTreeSet<&str> = pack
                .edges
                .iter()
                .filter(|e| e.from == edge.to && e.kind == EdgeKind::ForbidsProperty)
                .map(|e| e.to.as_str())
                .collect();

            if !forbidden.is_empty() {
                let props = inherited_properties(pack, &edge.from);
                for prop in props.intersection(&forbidden) {
                    errors.push(ValidationError::ForbiddenProperty {
                        from: edge.from.clone(),
                        to: edge.to.clone(),
                        property: (*prop).to_string(),
                    });
                }
            }
        }
    }

    errors
}

fn reaches(pack: &Pack, start: &str, target: &str, kind: EdgeKind) -> bool {
    let mut visited = BTreeSet::new();
    let mut queue = VecDeque::new();
    queue.push_back(start);

    while let Some(curr) = queue.pop_front() {
        if curr == target {
            return true;
        }
        if !visited.insert(curr) {
            continue;
        }
        for edge in &pack.edges {
            if edge.kind == kind && edge.from == curr {
                queue.push_back(edge.to.as_str());
            }
        }
    }
    false
}

fn inherited_properties<'a>(pack: &'a Pack, start: &'a str) -> BTreeSet<&'a str> {
    let mut visited = BTreeSet::new();
    let mut props = BTreeSet::new();
    let mut queue = VecDeque::new();
    queue.push_back(start);

    while let Some(curr) = queue.pop_front() {
        if !visited.insert(curr) {
            continue;
        }
        for edge in &pack.edges {
            if edge.from != curr {
                continue;
            }
            match edge.kind {
                EdgeKind::HasProperty => {
                    props.insert(edge.to.as_str());
                }
                EdgeKind::Contains | EdgeKind::PartOf | EdgeKind::KindOf => {
                    queue.push_back(edge.to.as_str());
                }
                _ => {}
            }
        }
    }
    props
}

#[cfg(test)]
mod tests {
    use alloc::vec;
    use super::*;
    use crate::model::{Edge, Node};

    fn node(id: &str) -> Node {
        Node {
            id: id.to_string(),
            title: id.to_string(),
            aliases: Vec::new(),
            summary: String::new(),
        }
    }

    fn edge(from: &str, to: &str, kind: EdgeKind) -> Edge {
        Edge {
            from: from.to_string(),
            to: to.to_string(),
            kind,
            note: None,
            citation: None,
        }
    }

    #[test]
    fn catches_flibe_in_food_via_beryllium_toxicity() {
        let pack = Pack {
            id: "test".to_string(),
            scope: None,
            nodes: vec![
                node("flibe"),
                node("beryllium"),
                node("toxic"),
                node("food"),
            ],
            edges: vec![
                edge("flibe", "beryllium", EdgeKind::Contains),
                edge("beryllium", "toxic", EdgeKind::HasProperty),
                edge("food", "toxic", EdgeKind::ForbidsProperty),
                edge("flibe", "food", EdgeKind::RelatesTo),
            ],
        };

        let errs = validate_pack(&pack);
        assert!(errs.contains(&ValidationError::ForbiddenProperty {
            from: "flibe".to_string(),
            to: "food".to_string(),
            property: "toxic".to_string(),
        }));
    }

    /// this shows that the MSRE is a kind of MSR (molten salt reactor)
    /// but the MSR is not a kind of MSRE (molten salt reactor experiment)
    #[test]
    fn catches_reversed_kind_of_msr_to_msre() {
        let pack = Pack {
            id: "test".to_string(),
            scope: None,
            nodes: vec![node("msre"), node("msr")],
            edges: vec![
                edge("msre", "msr", EdgeKind::KindOf),
                edge("msr", "msre", EdgeKind::KindOf),
            ],
        };

        let errs = validate_pack(&pack);
        assert!(errs
            .iter()
            .any(|e| matches!(e, ValidationError::AsymmetryViolation { .. })));
    }
}
