use alloc::string::String;
use alloc::vec::Vec;
use serde::{Deserialize, Serialize};

/// Platform-agnostic address of a picture asset (pure data inside `kg-core`).
/// Resolvers that convert a `PictureAddress` into raw bytes live outside the hexagon
/// (e.g., `kg-client`, Tauri, Web JS/IndexedDB, or Android Kotlin).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PictureAddress {
    /// Local filesystem path (Desktop / Tauri).
    LocalFile { path: String },
    /// Browser IndexedDB key (Web private tier).
    IndexedDb { key: String },
    /// Public URL (GitHub Pages / static wedding site).
    RemoteUrl { url: String },
    /// Android ContentResolver URI (Kotlin wrapper).
    ContentUri { uri: String },
}

impl PictureAddress {
    pub fn as_str(&self) -> &str {
        match self {
            Self::LocalFile { path } => path.as_str(),
            Self::IndexedDb { key } => key.as_str(),
            Self::RemoteUrl { url } => url.as_str(),
            Self::ContentUri { uri } => uri.as_str(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct PictureMetadata {
    /// Where the picture asset lives.
    pub(crate) address: PictureAddress,
    /// Optional caption or description.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) caption: Option<String>,
    /// Optional capture timestamp metadata (e.g. EXIF date/time).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) taken_at: Option<String>,
    /// Optional location metadata (e.g. place name or coordinates).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) location: Option<String>,
}

/// Full in-memory picture (metadata + raw bytes), kept separate from `Node`
/// so image blobs do not bloat the graph's memory budget.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Picture {
    pub(crate) metadata: PictureMetadata,
    pub(crate) blob: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Node {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub aliases: Vec<String>,
    #[serde(default)]
    pub summary: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    picture: Option<PictureMetadata>,
}

impl Node {
    pub fn new(id: String, title: String, aliases: Vec<String>, summary: String) -> Self {
        Self {
            id,
            title,
            aliases,
            summary,
            picture: None,
        }
    }

    pub fn has_picture(&self) -> bool {
        self.picture.is_some()
    }

    pub fn set_picture(&mut self, path: String) {
        self.set_picture_address(PictureAddress::LocalFile { path });
    }

    pub fn set_picture_address(&mut self, address: PictureAddress) {
        self.picture = Some(PictureMetadata {
            address,
            caption: None,
            taken_at: None,
            location: None,
        });
    }

    pub fn clear_picture(&mut self) {
        self.picture = None;
    }

    pub fn picture_address(&self) -> Option<&PictureAddress> {
        self.picture.as_ref().map(|p| &p.address)
    }

    pub fn picture_path(&self) -> Option<&str> {
        self.picture.as_ref().map(|p| p.address.as_str())
    }

    pub fn picture_caption(&self) -> Option<&str> {
        self.picture.as_ref().and_then(|p| p.caption.as_deref())
    }

    pub fn set_picture_caption(&mut self, caption: Option<String>) {
        if let Some(pic) = self.picture.as_mut() {
            pic.caption = caption;
        }
    }

    pub fn picture_taken_at(&self) -> Option<&str> {
        self.picture.as_ref().and_then(|p| p.taken_at.as_deref())
    }

    pub fn set_picture_taken_at(&mut self, taken_at: Option<String>) {
        if let Some(pic) = self.picture.as_mut() {
            pic.taken_at = taken_at;
        }
    }

    pub fn picture_location(&self) -> Option<&str> {
        self.picture.as_ref().and_then(|p| p.location.as_deref())
    }

    pub fn set_picture_location(&mut self, location: Option<String>) {
        if let Some(pic) = self.picture.as_mut() {
            pic.location = location;
        }
    }
}

impl Default for Node {
    fn default() -> Self {
        Self {
            id: String::new(),
            title: String::new(),
            aliases: Vec::new(),
            summary: String::new(),
            picture: None,
        }
    }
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

#[cfg(test)]
mod tests {
    use alloc::string::ToString;
    use super::*;

    #[test]
    fn node_defaults_to_no_picture_and_supports_metadata_accessors() {
        let mut node = Node::default();
        assert!(!node.has_picture());
        assert_eq!(node.picture_path(), None);

        node.set_picture("photos/kovan.jpg".to_string());
        node.set_picture_caption(Some("First dinner".to_string()));
        node.set_picture_taken_at(Some("2024-11-12".to_string()));
        node.set_picture_location(Some("Kovan".to_string()));

        assert!(node.has_picture());
        assert_eq!(node.picture_path(), Some("photos/kovan.jpg"));
        assert_eq!(node.picture_caption(), Some("First dinner"));
        assert_eq!(node.picture_taken_at(), Some("2024-11-12"));
        assert_eq!(node.picture_location(), Some("Kovan"));

        node.clear_picture();
        assert!(!node.has_picture());
    }
}
