//! Serializable data transfer objects for the desktop/Tauri boundary.
//!
//! The domain stays free of UI concerns. These DTOs are the stable JSON shape
//! consumed by the Vue frontend.

use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::Serialize;

use crate::index::{IndexedDocument, VaultIndex};
use crate::search::SearchHit;
use crate::vault::{LoadedDocument, SavedDocument, Vault, VaultFile, VaultNode, relative_display};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NoteSummaryDto {
    pub path: String,
    pub title: String,
    pub relative: String,
    pub bytes: u64,
    pub tags: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NoteDocumentDto {
    pub path: String,
    pub title: String,
    pub content: String,
    pub bytes: u64,
    pub lines: usize,
    pub truncated: bool,
    pub read_only: bool,
    pub modified_millis: Option<u64>,
    pub tags: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedNoteDto {
    pub path: String,
    pub bytes: u64,
    pub modified_millis: Option<u64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VaultSummaryDto {
    pub root: String,
    pub name: String,
    pub note_count: usize,
    pub warnings: Vec<String>,
    pub notes: Vec<NoteSummaryDto>,
    pub folders: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchHitDto {
    pub path: String,
    pub title: String,
    pub relative: String,
    pub snippet: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TagGroupDto {
    pub tag: String,
    pub count: usize,
    pub notes: Vec<NoteSummaryDto>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GraphNodeDto {
    pub id: String,
    pub label: String,
    pub x: f32,
    pub y: f32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GraphEdgeDto {
    pub source: String,
    pub target: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UnresolvedLinkDto {
    pub source: String,
    pub raw: String,
}

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct GraphDto {
    pub nodes: Vec<GraphNodeDto>,
    pub edges: Vec<GraphEdgeDto>,
}

impl From<&VaultFile> for NoteSummaryDto {
    fn from(file: &VaultFile) -> Self {
        Self {
            path: file.path.display().to_string(),
            title: file.title.clone(),
            relative: file.relative.clone(),
            bytes: file.bytes,
            tags: file.tags.clone(),
        }
    }
}

impl From<&LoadedDocument> for NoteDocumentDto {
    fn from(document: &LoadedDocument) -> Self {
        Self {
            path: document.path.display().to_string(),
            title: document.title.clone(),
            content: document.content.clone(),
            bytes: document.bytes,
            lines: document.lines,
            truncated: document.truncated,
            read_only: document.read_only,
            modified_millis: document.modified.and_then(system_time_millis),
            tags: document.tags.clone(),
        }
    }
}

impl From<&SavedDocument> for SavedNoteDto {
    fn from(document: &SavedDocument) -> Self {
        Self {
            path: document.path.display().to_string(),
            bytes: document.bytes,
            modified_millis: document.modified.and_then(system_time_millis),
        }
    }
}

impl From<&SearchHit> for SearchHitDto {
    fn from(hit: &SearchHit) -> Self {
        Self {
            path: hit.path.display().to_string(),
            title: hit.title.clone(),
            relative: hit.relative.clone(),
            snippet: hit.snippet.clone(),
        }
    }
}

pub fn vault_summary(vault: &Vault) -> VaultSummaryDto {
    let mut folders = Vec::new();
    collect_folders(&vault.nodes, &vault.root, &mut folders);
    VaultSummaryDto {
        root: vault.root.display().to_string(),
        name: vault.name.clone(),
        note_count: vault.note_count(),
        warnings: vault.warnings.clone(),
        notes: vault.files.iter().map(NoteSummaryDto::from).collect(),
        folders,
    }
}

fn collect_folders(nodes: &[VaultNode], root: &Path, folders: &mut Vec<String>) {
    for node in nodes {
        if let VaultNode::Directory(directory) = node {
            folders.push(relative_display(root, &directory.path));
            collect_folders(&directory.children, root, folders);
        }
    }
}

pub fn graph_dto(index: &VaultIndex) -> GraphDto {
    let nodes = index
        .graph
        .nodes
        .iter()
        .map(|node| GraphNodeDto {
            id: node.path.display().to_string(),
            label: node.title.clone(),
            x: node.position[0],
            y: node.position[1],
        })
        .collect();
    let edges = index
        .graph
        .edges
        .iter()
        .filter_map(|edge| {
            let from = index.graph.nodes.get(edge.from)?;
            let to = index.graph.nodes.get(edge.to)?;
            Some(GraphEdgeDto {
                source: from.path.display().to_string(),
                target: to.path.display().to_string(),
            })
        })
        .collect();
    GraphDto { nodes, edges }
}

pub fn tag_groups(index: &VaultIndex) -> Vec<TagGroupDto> {
    index
        .tags
        .iter()
        .map(|(tag, paths)| {
            let notes = paths
                .iter()
                .filter_map(|path| index.documents.get(path))
                .map(note_from_index)
                .collect::<Vec<_>>();
            TagGroupDto {
                tag: tag.clone(),
                count: notes.len(),
                notes,
            }
        })
        .collect()
}

fn note_from_index(document: &IndexedDocument) -> NoteSummaryDto {
    NoteSummaryDto {
        path: document.path.display().to_string(),
        title: document.title.clone(),
        relative: document.relative.clone(),
        bytes: document.content.len() as u64,
        tags: document.tags.clone(),
    }
}

fn system_time_millis(time: SystemTime) -> Option<u64> {
    time.duration_since(UNIX_EPOCH)
        .ok()
        .map(|duration| duration.as_millis() as u64)
}

/// Convert a millisecond timestamp to a system time for save-conflict checks.
pub fn system_time_from_millis(millis: u64) -> Option<SystemTime> {
    UNIX_EPOCH.checked_add(std::time::Duration::from_millis(millis))
}

/// Validate that `path` is the canonical vault root or below it.
pub fn path_in_vault(root: &Path, path: &Path) -> bool {
    let Ok(root) = crate::paths::canonicalize(root) else {
        return false;
    };
    let Ok(path) = crate::paths::canonicalize(path) else {
        return false;
    };
    path.starts_with(root)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dto_serializes_with_camel_case_keys() {
        let note = NoteSummaryDto {
            path: "/vault/note.md".to_string(),
            title: "note".to_string(),
            relative: "note.md".to_string(),
            bytes: 12,
            tags: vec!["demo".to_string()],
        };
        let value = serde_json::to_value(&note).expect("serialize note");
        assert_eq!(value["title"], "note");
        assert_eq!(value["relative"], "note.md");
        assert!(value.get("path").is_some());
    }

    #[test]
    fn millisecond_timestamps_round_trip() {
        let millis = 1_700_000_000_123;
        let time = system_time_from_millis(millis).expect("time");
        assert_eq!(system_time_millis(time), Some(millis));
    }

    #[test]
    fn path_scope_rejects_paths_outside_the_vault() {
        let root = std::env::temp_dir().join(format!(
            "nodlith-dto-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .expect("clock")
                .as_nanos()
        ));
        let child = root.join("inside.md");
        std::fs::create_dir_all(&root).expect("create root");
        std::fs::write(&child, "x").expect("write child");

        assert!(path_in_vault(&root, &child));
        assert!(!path_in_vault(&root, Path::new("/etc/hosts")));

        let _ = std::fs::remove_dir_all(root);
    }
}
