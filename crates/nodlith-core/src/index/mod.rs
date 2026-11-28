//! In-memory vault index: documents, tags, resolved links, backlinks, graph,
//! and full-text search.
//!
//! The index is rebuilt on a worker after a vault scan and updated in memory
//! after saves. No database is used in this prototype.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};

use petgraph::Direction;
use petgraph::graph::DiGraph;

use crate::graph::{GraphData, ResolvedLink, extract_raw_links, layout_graph};
use crate::search::{SearchHit, search};

/// A document inside the index.
#[derive(Debug, Clone)]
pub struct IndexedDocument {
    pub path: PathBuf,
    pub title: String,
    pub title_lower: String,
    pub relative: String,
    pub relative_lower: String,
    pub content: String,
    pub search_text: String,
    pub tags: Vec<String>,
    pub tags_lower: Vec<String>,
    pub raw_links: Vec<String>,
    pub links: Vec<ResolvedLink>,
}

impl IndexedDocument {
    pub fn new(
        path: PathBuf,
        title: String,
        relative: String,
        content: String,
        tags: Vec<String>,
    ) -> Self {
        let raw_links = extract_raw_links(&content);
        let title_lower = title.to_lowercase();
        let relative_lower = relative.to_lowercase();
        let tags_lower = tags.iter().map(|tag| tag.to_lowercase()).collect();
        let mut search_text =
            String::with_capacity(title.len() + relative.len() + content.len() + tags.len() * 8);
        search_text.push_str(&title);
        search_text.push('\n');
        search_text.push_str(&relative);
        search_text.push('\n');
        for tag in &tags {
            search_text.push_str(tag);
            search_text.push(' ');
        }
        search_text.push('\n');
        search_text.push_str(&content);
        let search_text = search_text.to_lowercase();

        Self {
            path,
            title,
            title_lower,
            relative,
            relative_lower,
            content,
            search_text,
            tags,
            tags_lower,
            raw_links,
            links: Vec::new(),
        }
    }

    #[cfg(test)]
    pub fn test(path: &str, title: &str, relative: &str, content: &str) -> Self {
        Self::new(
            PathBuf::from(path),
            title.to_string(),
            relative.to_string(),
            content.to_string(),
            crate::markdown::extract_tags(content),
        )
    }
}

/// A link that could not be resolved to an indexed note.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnresolvedLink {
    pub source: PathBuf,
    pub raw: String,
}

/// The complete in-memory vault index.
#[derive(Debug, Clone, Default)]
pub struct VaultIndex {
    pub root: PathBuf,
    pub documents: BTreeMap<PathBuf, IndexedDocument>,
    pub tags: BTreeMap<String, Vec<PathBuf>>,
    pub backlinks: BTreeMap<PathBuf, Vec<PathBuf>>,
    pub unresolved: Vec<UnresolvedLink>,
    pub graph: GraphData,
    pub warnings: Vec<String>,
}

impl VaultIndex {
    /// Build and derive all indexes from documents.
    pub fn from_documents(
        root: PathBuf,
        documents: Vec<IndexedDocument>,
        warnings: Vec<String>,
    ) -> Self {
        let mut index = Self {
            root,
            documents: documents
                .into_iter()
                .map(|document| (document.path.clone(), document))
                .collect(),
            warnings,
            ..Self::default()
        };
        index.rebuild();
        index
    }

    /// Insert or replace a document and rebuild derived indexes in memory.
    pub fn upsert_document(
        &mut self,
        path: PathBuf,
        title: String,
        relative: String,
        content: String,
        tags: Vec<String>,
    ) {
        let document = IndexedDocument::new(path.clone(), title, relative, content, tags);
        self.documents.insert(path, document);
        self.rebuild();
    }

    /// Run a full-text search over the current documents.
    pub fn search(&self, query: &str) -> Vec<SearchHit> {
        search(self.documents.values(), query)
    }

    /// Backlink paths for a note, in deterministic order.
    pub fn backlinks_for(&self, path: &Path) -> &[PathBuf] {
        self.backlinks.get(path).map_or(&[][..], Vec::as_slice)
    }

    fn rebuild(&mut self) {
        let title_map = self
            .documents
            .values()
            .map(|document| (document.title.to_lowercase(), document.path.clone()))
            .collect::<HashMap<_, _>>();
        let relative_map = self
            .documents
            .values()
            .map(|document| (document.relative.to_lowercase(), document.path.clone()))
            .collect::<HashMap<_, _>>();

        let mut backlinks: BTreeMap<PathBuf, Vec<PathBuf>> = BTreeMap::new();
        let mut unresolved = Vec::new();
        let mut edge_set = HashSet::new();
        let mut resolved_edges = Vec::new();

        for document in self.documents.values_mut() {
            let mut links = Vec::with_capacity(document.raw_links.len());
            for raw in &document.raw_links {
                let target = resolve_link(&self.root, document, raw, &title_map, &relative_map);
                if let Some(target_path) = &target {
                    if target_path != &document.path {
                        backlinks
                            .entry(target_path.clone())
                            .or_default()
                            .push(document.path.clone());
                    }
                } else {
                    unresolved.push(UnresolvedLink {
                        source: document.path.clone(),
                        raw: raw.clone(),
                    });
                }
                links.push(ResolvedLink {
                    raw: raw.clone(),
                    target,
                });
            }
            document.links = links;
        }

        for backlink_list in backlinks.values_mut() {
            backlink_list.sort();
            backlink_list.dedup();
        }

        let mut tags: BTreeMap<String, Vec<PathBuf>> = BTreeMap::new();
        for document in self.documents.values() {
            for tag in &document.tags {
                tags.entry(tag.to_lowercase())
                    .or_default()
                    .push(document.path.clone());
            }
        }
        for paths in tags.values_mut() {
            paths.sort();
            paths.dedup();
        }

        let paths: Vec<PathBuf> = self.documents.keys().cloned().collect();
        let node_index: HashMap<PathBuf, usize> = paths
            .iter()
            .cloned()
            .enumerate()
            .map(|(index, path)| (path, index))
            .collect();

        let mut graph = DiGraph::<usize, ()>::new();
        let graph_nodes: Vec<_> = (0..paths.len())
            .map(|index| graph.add_node(index))
            .collect();

        for document in self.documents.values() {
            let Some(&from) = node_index.get(&document.path) else {
                continue;
            };
            for link in &document.links {
                let Some(target) = &link.target else {
                    continue;
                };
                let Some(&to) = node_index.get(target) else {
                    continue;
                };
                if from != to && edge_set.insert((from, to)) {
                    graph.add_edge(graph_nodes[from], graph_nodes[to], ());
                }
            }
        }

        for edge in graph.edge_indices() {
            if let Some((from, to)) = graph.edge_endpoints(edge) {
                resolved_edges.push((from.index(), to.index()));
            }
        }

        // Derive backlinks from the same graph used for rendering to keep the
        // two views consistent.
        for index in graph.node_indices() {
            let path = &paths[index.index()];
            let mut incoming = graph
                .neighbors_directed(index, Direction::Incoming)
                .map(|neighbor| paths[neighbor.index()].clone())
                .collect::<Vec<_>>();
            incoming.sort();
            incoming.dedup();
            if !incoming.is_empty() {
                backlinks.insert(path.clone(), incoming);
            }
        }

        unresolved.sort_by(|left, right| {
            left.source
                .cmp(&right.source)
                .then_with(|| left.raw.cmp(&right.raw))
        });

        let nodes = paths
            .into_iter()
            .map(|path| {
                let title = self.documents.get(&path).map_or_else(
                    || path.display().to_string(),
                    |document| document.title.clone(),
                );
                (path, title)
            })
            .collect();

        self.tags = tags;
        self.backlinks = backlinks;
        self.unresolved = unresolved;
        self.graph = layout_graph(nodes, &resolved_edges);
    }
}

fn resolve_link(
    root: &Path,
    document: &IndexedDocument,
    raw: &str,
    title_map: &HashMap<String, PathBuf>,
    relative_map: &HashMap<String, PathBuf>,
) -> Option<PathBuf> {
    let raw = raw.trim().trim_matches(['<', '>']);
    let raw = raw.split(['#', '?']).next().unwrap_or(raw).trim();
    if raw.is_empty() {
        return None;
    }

    if let Some(path) = title_map.get(&raw.to_lowercase()) {
        return Some(path.clone());
    }

    let mut candidates = Vec::new();

    let root_relative = raw.trim_start_matches('/');
    candidates.push(root_relative.to_string());

    let base = document
        .relative
        .rsplit_once('/')
        .map_or("", |(parent, _)| parent);
    candidates.push(normalize_relative(base, raw));

    if !raw.contains('.') {
        let with_md = format!("{raw}.md");
        candidates.push(with_md.clone());
        candidates.push(format!("{raw}.markdown"));
        candidates.push(normalize_relative(base, &with_md));
        candidates.push(normalize_relative(base, &format!("{raw}.markdown")));
    }

    for candidate in candidates {
        let key = candidate.replace('\\', "/").to_lowercase();
        if let Some(path) = relative_map.get(&key)
            && path.starts_with(root)
        {
            return Some(path.clone());
        }
    }

    None
}

fn normalize_relative(base: &str, target: &str) -> String {
    let mut parts: Vec<&str> = if target.starts_with('/') {
        Vec::new()
    } else {
        base.split('/').filter(|part| !part.is_empty()).collect()
    };

    for part in target.split(['/', '\\']) {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            part => parts.push(part),
        }
    }

    parts.join("/")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn document(path: &str, title: &str, content: &str) -> IndexedDocument {
        IndexedDocument::test(path, title, path.trim_start_matches('/'), content)
    }

    #[test]
    fn resolves_wiki_titles_and_relative_markdown_links() {
        let root = PathBuf::from("/vault");
        let index = VaultIndex::from_documents(
            root,
            vec![
                document("/vault/a.md", "Alpha", "[[Beta]] [b](notes/b.md)"),
                document("/vault/b.md", "Beta", "[[Alpha]]"),
                document("/vault/notes/b.md", "Nested B", ""),
            ],
            Vec::new(),
        );

        let alpha = &index.documents[Path::new("/vault/a.md")];
        assert_eq!(
            alpha.links[0].target.as_deref(),
            Some(Path::new("/vault/notes/b.md"))
        );
        assert_eq!(
            alpha.links[1].target.as_deref(),
            Some(Path::new("/vault/b.md"))
        );
        assert_eq!(
            index.backlinks_for(Path::new("/vault/b.md")),
            &[PathBuf::from("/vault/a.md")]
        );
    }

    #[test]
    fn records_unresolved_links_and_tags() {
        let root = PathBuf::from("/vault");
        let index = VaultIndex::from_documents(
            root,
            vec![document(
                "/vault/a.md",
                "Alpha",
                "---\ntags: [ideas, Research]\n---\n[[Missing]]",
            )],
            Vec::new(),
        );

        assert_eq!(index.unresolved.len(), 1);
        assert!(index.tags.contains_key("ideas"));
        assert!(index.tags.contains_key("research"));
        assert_eq!(index.graph.nodes.len(), 1);
    }

    /// Functional scale check, not a benchmark.
    #[test]
    #[ignore = "scale check; run explicitly"]
    fn builds_a_thousand_node_graph() {
        let root = PathBuf::from("/vault");
        let documents = (0..1000)
            .map(|index| {
                let next = (index + 1) % 1000;
                document(
                    &format!("/vault/note-{index:04}.md"),
                    &format!("Note {index:04}"),
                    &format!("[[Note {next:04}]]"),
                )
            })
            .collect::<Vec<_>>();
        let started = std::time::Instant::now();
        let index = VaultIndex::from_documents(root, documents, Vec::new());
        println!(
            "built {} nodes / {} edges in {:?}",
            index.graph.nodes.len(),
            index.graph.edges.len(),
            started.elapsed()
        );
        assert_eq!(index.graph.nodes.len(), 1000);
        assert_eq!(index.graph.edges.len(), 1000);
    }

    #[test]
    #[ignore = "performance probe; run explicitly"]
    fn bench_index_search() {
        for count in [100usize, 500, 1000] {
            let documents = (0..count)
                .map(|index| {
                    let next = (index + 1) % count;
                    document(
                        &format!("/vault/note-{index:04}.md"),
                        &format!("Note {index:04}"),
                        &format!(
                            "---\ntags: [tag{}]\n---\n[[Note {next:04}]]\nbody alpha beta gamma",
                            index % 20
                        ),
                    )
                })
                .collect::<Vec<_>>();
            let started = std::time::Instant::now();
            let index = VaultIndex::from_documents(PathBuf::from("/vault"), documents, Vec::new());
            let build = started.elapsed();

            let mut samples = Vec::new();
            for _ in 0..20 {
                let started = std::time::Instant::now();
                let hits = index.search("alpha gamma");
                std::hint::black_box(hits);
                samples.push(started.elapsed());
            }
            samples.sort();
            println!(
                "index {count}: build={build:?} search_median={:?} search_p95={:?}",
                samples[samples.len() / 2],
                samples[(samples.len() as f32 * 0.95) as usize]
            );
        }
    }

    #[test]
    fn updates_a_document_without_rescanning() {
        let root = PathBuf::from("/vault");
        let mut index = VaultIndex::from_documents(
            root,
            vec![document("/vault/a.md", "Alpha", "[[B]]")],
            Vec::new(),
        );
        assert_eq!(index.unresolved.len(), 1);

        index.upsert_document(
            PathBuf::from("/vault/b.md"),
            "B".to_string(),
            "b.md".to_string(),
            String::new(),
            Vec::new(),
        );

        assert!(index.unresolved.is_empty());
        assert_eq!(index.graph.nodes.len(), 2);
        assert_eq!(index.graph.edges.len(), 1);
    }
}
