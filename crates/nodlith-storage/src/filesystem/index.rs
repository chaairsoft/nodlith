//! Build the in-memory vault index from disk on a worker thread.

use std::path::Path;

use nodlith_core::index::{IndexedDocument, VaultIndex};
use nodlith_core::vault::VaultFile;

use super::read_document;

/// Read every Markdown file and derive tags, links, backlinks, search text, and
/// graph data. Individual unreadable files become warnings, not fatal errors.
pub fn build_index(root: &Path, files: &[VaultFile]) -> VaultIndex {
    let mut documents = Vec::with_capacity(files.len());
    let mut warnings = Vec::new();

    for file in files {
        match read_document(&file.path) {
            Ok(loaded) => {
                documents.push(IndexedDocument::new(
                    file.path.clone(),
                    file.title.clone(),
                    file.relative.clone(),
                    loaded.content,
                    loaded.tags,
                ));
            }
            Err(error) => {
                if warnings.len() < 64 {
                    warnings.push(error.user_message());
                }
            }
        }
    }

    VaultIndex::from_documents(root.to_path_buf(), documents, warnings)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT: AtomicU64 = AtomicU64::new(0);

    #[test]
    fn builds_links_tags_and_search_from_disk() {
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        let root =
            std::env::temp_dir().join(format!("nodlith-index-test-{}-{id}", std::process::id()));
        fs::create_dir_all(&root).expect("create dir");
        let a = root.join("a.md");
        let b = root.join("b.md");
        fs::write(&a, "---\ntags: [ideas]\n---\n# Alpha\n[[Beta]]\n").expect("write a");
        fs::write(&b, "# Beta\nback to [[Alpha]]\n").expect("write b");

        let files = vec![
            VaultFile {
                path: a.clone(),
                title: "Alpha".to_string(),
                relative: "a.md".to_string(),
                search_key: "a.md".to_string(),
                bytes: 0,
                tags: Vec::new(),
            },
            VaultFile {
                path: b.clone(),
                title: "Beta".to_string(),
                relative: "b.md".to_string(),
                search_key: "b.md".to_string(),
                bytes: 0,
                tags: Vec::new(),
            },
        ];

        let index = build_index(&root, &files);
        let _ = fs::remove_dir_all(&root);

        assert_eq!(index.documents.len(), 2);
        assert!(index.tags.contains_key("ideas"));
        assert_eq!(index.backlinks_for(&a), &[PathBuf::from(&b)]);
        assert_eq!(index.search("alpha").len(), 2);
        assert_eq!(index.graph.nodes.len(), 2);
        assert_eq!(index.graph.edges.len(), 2);
    }
}
