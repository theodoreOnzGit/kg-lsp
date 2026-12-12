use alloc::string::String;
use alloc::vec::Vec;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Node {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub aliases: Vec<String>,
    #[serde(default)]
    pub summary: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EdgeKind {
    // Stage (static structure)
    KindOf,
    PartOf,
    Contains,
    Uses,
    PlaysRole,
    HasProperty,
    AliasOf,
    RelatesTo,

    // Tension (risks, causes, negative constraints)
    CausedBy,
    HasRisk,
    Contradicts,
    DisjointWith,
    ForbidsProperty,

    // Release (evidence & solution space)
    SupportedBy,
    CounteredBy,
    PreventedBy,
    SolvedBy,
}

impl EdgeKind {
    pub const fn is_asymmetric(self) -> bool {
        matches!(
            self,
            Self::KindOf | Self::PartOf | Self::Contains | Self::CausedBy | Self::PreventedBy
        )
    }

    pub const fn is_acyclic(self) -> bool {
        matches!(self, Self::KindOf | Self::PartOf)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Citation {
    pub source_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quote: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Edge {
    pub from: String,
    pub to: String,
    pub kind: EdgeKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub citation: Option<Citation>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pack {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scope: Option<String>,
    #[serde(default)]
    pub nodes: Vec<Node>,
    #[serde(default)]
    pub edges: Vec<Edge>,
}
