//! Full-text search over the in-memory vault index.

use std::path::PathBuf;

use crate::index::IndexedDocument;

/// Maximum search results retained.
pub const MAX_RESULTS: usize = 50;

/// One ranked search result.
#[derive(Debug, Clone)]
pub struct SearchHit {
    pub path: PathBuf,
    pub title: String,
    pub relative: String,
    pub snippet: String,
}

/// Search titles, tags, paths, and bodies.
///
/// Terms are combined with AND semantics. This is intentionally simple,
/// deterministic substring ranking rather than a token index.
pub fn search<'a>(
    documents: impl Iterator<Item = &'a IndexedDocument>,
    query: &str,
) -> Vec<SearchHit> {
    let query = query.trim().to_lowercase();
    if query.is_empty() {
        return Vec::new();
    }
    let terms: Vec<&str> = query.split_whitespace().collect();
    if terms.is_empty() {
        return Vec::new();
    }

    let mut scored = Vec::new();

    for document in documents {
        if !terms.iter().all(|term| document.search_text.contains(term)) {
            continue;
        }

        let mut score = 0u32;
        for term in &terms {
            if document.title_lower.contains(term) {
                score += 12;
            }
            if document.tags_lower.iter().any(|tag| tag.contains(term)) {
                score += 8;
            }
            if document.relative_lower.contains(term) {
                score += 4;
            }
            score += document.search_text.matches(term).take(10).count() as u32;
        }

        scored.push((document, score));
    }

    scored.sort_by(|(left, left_score), (right, right_score)| {
        right_score
            .cmp(left_score)
            .then_with(|| left.title_lower.cmp(&right.title_lower))
            .then_with(|| left.path.cmp(&right.path))
    });
    scored.truncate(MAX_RESULTS);

    scored
        .into_iter()
        .map(|(document, _score)| SearchHit {
            path: document.path.clone(),
            title: document.title.clone(),
            relative: document.relative.clone(),
            snippet: case_insensitive_snippet(&document.content, terms[0], 90),
        })
        .collect()
}

fn case_insensitive_snippet(text: &str, term: &str, radius: usize) -> String {
    if term.is_empty() {
        return String::new();
    }

    let term_chars = term.chars().count();
    const MAX_SNIPPET_SCAN: usize = 256 * 1024;
    let scan_end = text.len().min(MAX_SNIPPET_SCAN);
    let mut found = None;
    for (byte_index, _) in text.char_indices() {
        if byte_index >= scan_end {
            break;
        }
        let candidate: String = text[byte_index..].chars().take(term_chars).collect();
        if candidate.to_lowercase() == term {
            found = Some(byte_index);
            break;
        }
    }

    let Some(byte_index) = found else {
        return String::new();
    };
    snippet_at(text, byte_index, term.chars().count(), radius)
}

fn snippet_at(text: &str, byte_index: usize, term_bytes: usize, radius: usize) -> String {
    let start = byte_index.saturating_sub(radius);
    let end = (byte_index + term_bytes + radius).min(text.len());
    let start = previous_char_boundary(text, start);
    let end = next_char_boundary(text, end);

    let mut snippet = String::new();
    if start > 0 {
        snippet.push('…');
    }
    snippet.push_str(&text[start..end].replace('\n', " "));
    if end < text.len() {
        snippet.push('…');
    }
    snippet
}

fn previous_char_boundary(text: &str, mut index: usize) -> usize {
    while index > 0 && !text.is_char_boundary(index) {
        index -= 1;
    }
    index
}

fn next_char_boundary(text: &str, mut index: usize) -> usize {
    while index < text.len() && !text.is_char_boundary(index) {
        index += 1;
    }
    index
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ranks_title_matches_above_body_matches() {
        let docs = [
            IndexedDocument::test("a.md", "Alpha", "a.md", "alpha body"),
            IndexedDocument::test("b.md", "Beta", "b.md", "alpha in beta"),
        ];
        let hits = search(docs.iter(), "alpha");
        assert_eq!(hits.len(), 2);
        assert_eq!(hits[0].title, "Alpha");
    }

    #[test]
    fn requires_all_terms_and_handles_empty_queries() {
        let docs = [IndexedDocument::test("a.md", "Alpha", "a.md", "alpha beta")];
        assert!(search(docs.iter(), "").is_empty());
        assert_eq!(search(docs.iter(), "alpha beta").len(), 1);
        assert!(search(docs.iter(), "alpha gamma").is_empty());
    }

    #[test]
    fn produces_unicode_safe_snippets() {
        let docs = [IndexedDocument::test(
            "a.md",
            "Arabic",
            "a.md",
            &format!("{}مرحبا{}", "ا".repeat(80), "ب".repeat(80)),
        )];
        let hits = search(docs.iter(), "مرحبا");
        assert_eq!(hits.len(), 1);
        assert!(hits[0].snippet.contains("مرحبا"));
    }
}
