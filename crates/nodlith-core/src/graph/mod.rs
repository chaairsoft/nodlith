//! Link extraction and graph layout types.

use std::collections::HashMap;
use std::path::PathBuf;

use pulldown_cmark::{Event, Parser, Tag};

/// Maximum links retained per document.
const MAX_LINKS_PER_DOCUMENT: usize = 256;

/// A link after resolution against the vault index.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedLink {
    pub raw: String,
    pub target: Option<PathBuf>,
}

/// A node in the rendered graph. Positions are normalized to roughly [-1, 1].
#[derive(Debug, Clone)]
pub struct GraphNode {
    pub path: PathBuf,
    pub title: String,
    pub position: [f32; 2],
}

/// A directed graph edge by node index.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GraphEdge {
    pub from: usize,
    pub to: usize,
}

/// Renderable graph data.
#[derive(Debug, Clone, Default)]
pub struct GraphData {
    pub nodes: Vec<GraphNode>,
    pub edges: Vec<GraphEdge>,
}

/// Extract raw link targets from Markdown and wiki-link syntax.
///
/// External URLs, anchors, and images are skipped. Duplicates are removed.
pub fn extract_raw_links(content: &str) -> Vec<String> {
    let mut links = Vec::new();
    let mut seen = std::collections::HashSet::new();

    for target in markdown_links(content)
        .into_iter()
        .chain(wiki_links(content))
    {
        let target = target.trim();
        if target.is_empty()
            || target.starts_with('#')
            || target.starts_with("//")
            || has_scheme(target)
        {
            continue;
        }

        let normalized = target.to_string();
        if seen.insert(normalized.to_lowercase()) {
            links.push(normalized);
            if links.len() >= MAX_LINKS_PER_DOCUMENT {
                break;
            }
        }
    }

    links
}

fn has_scheme(target: &str) -> bool {
    let Some(colon) = target.find(':') else {
        return false;
    };
    let scheme = &target[..colon];
    !scheme.is_empty()
        && scheme.chars().all(|character| {
            character.is_ascii_alphanumeric() || matches!(character, '+' | '-' | '.')
        })
}

fn markdown_links(content: &str) -> Vec<String> {
    let mut links = Vec::new();
    let mut image_depth = 0usize;

    for event in Parser::new(content) {
        match event {
            Event::Start(Tag::Image { .. }) => image_depth += 1,
            Event::End(pulldown_cmark::TagEnd::Image) => {
                image_depth = image_depth.saturating_sub(1);
            }
            Event::Start(Tag::Link { dest_url, .. }) if image_depth == 0 => {
                links.push(dest_url.to_string());
            }
            _ => {}
        }
    }

    links
}

fn wiki_links(content: &str) -> Vec<String> {
    let mut links = Vec::new();
    let mut in_fence = false;

    for line in content.lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            in_fence = !in_fence;
            continue;
        }
        if in_fence {
            continue;
        }

        let mut rest = line;
        while let Some(start) = rest.find("[[") {
            let after = &rest[start + 2..];
            let Some(end) = after.find("]]") else {
                break;
            };
            let inner = &after[..end];
            let target = inner.split('|').next().unwrap_or(inner);
            let target = target.split('#').next().unwrap_or(target).trim();
            if !target.is_empty() {
                links.push(target.to_string());
            }
            rest = &after[end + 2..];
        }
    }

    links
}

/// Rewrite link targets in Markdown text.
///
/// The map keys are lowercased targets as returned by [`extract_raw_links`].
/// Wiki-link aliases and headings, Markdown titles, and angle-bracket paths are
/// preserved. Paths that gain spaces are wrapped in `< >` so they stay valid.
pub fn rewrite_link_targets(content: &str, replacements: &HashMap<String, String>) -> String {
    if replacements.is_empty() {
        return content.to_string();
    }

    let mut output = String::with_capacity(content.len());
    let mut in_fence = false;
    for line in content.split_inclusive('\n') {
        let trimmed = line.trim_start();
        if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            in_fence = !in_fence;
            output.push_str(line);
            continue;
        }
        if in_fence {
            output.push_str(line);
            continue;
        }
        output.push_str(&rewrite_line_targets(line, replacements));
    }
    output
}

fn rewrite_line_targets(content: &str, replacements: &HashMap<String, String>) -> String {
    let mut output = String::with_capacity(content.len());
    let mut index = 0;

    while index < content.len() {
        let rest = &content[index..];

        if let Some(after_open) = rest.strip_prefix("[[")
            && let Some(end) = after_open.find("]]")
        {
            let inner = &after_open[..end];
            let target_end = inner.find(['|', '#']).unwrap_or(inner.len());
            let target = inner[..target_end].trim();
            if let Some(replacement) = replacements.get(&target.to_lowercase()) {
                output.push_str("[[");
                output.push_str(replacement);
                output.push_str(&inner[target_end..]);
                output.push_str("]]");
                index += 4 + end;
                continue;
            }
            output.push_str(&rest[..4 + end]);
            index += 4 + end;
            continue;
        }

        if let Some(after_open) = rest.strip_prefix("](")
            && let Some(close) = markdown_destination_end(after_open)
        {
            let raw = &after_open[..close];
            let (leading, angle, core, trailing) = parse_destination(raw);
            if let Some(replacement) = replacements.get(&core.to_lowercase()) {
                let needs_angle = !angle
                    && (replacement.contains(' ')
                        || replacement.contains('(')
                        || replacement.contains(')'));
                output.push_str("](");
                output.push_str(leading);
                if angle || needs_angle {
                    output.push('<');
                }
                output.push_str(replacement);
                if angle || needs_angle {
                    output.push('>');
                }
                output.push_str(trailing);
                output.push(')');
                index += 2 + close + 1;
                continue;
            }
            output.push_str(&rest[..2 + close + 1]);
            index += 2 + close + 1;
            continue;
        }

        let character = rest.chars().next().expect("non-empty remainder");
        output.push(character);
        index += character.len_utf8();
    }

    output
}

fn markdown_destination_end(body: &str) -> Option<usize> {
    let mut in_angle = false;
    for (offset, character) in body.char_indices() {
        match character {
            '<' if offset == 0 => in_angle = true,
            '>' if in_angle => in_angle = false,
            ')' if !in_angle => return Some(offset),
            _ => {}
        }
    }
    None
}

fn parse_destination(raw: &str) -> (&str, bool, &str, &str) {
    let leading_length = raw.len() - raw.trim_start().len();
    let leading = &raw[..leading_length];
    let body = &raw[leading_length..];

    if let Some(rest) = body.strip_prefix('<')
        && let Some(end) = rest.find('>')
    {
        return (leading, true, rest[..end].trim(), &rest[end + 1..]);
    }

    let end = body.find(char::is_whitespace).unwrap_or(body.len());
    (leading, false, body[..end].trim(), &body[end..])
}

/// Build a circular layout and deduplicated edge list.
pub fn layout_graph(nodes: Vec<(PathBuf, String)>, edges: &[(usize, usize)]) -> GraphData {
    let count = nodes.len();
    let graph_nodes = nodes
        .into_iter()
        .enumerate()
        .map(|(index, (path, title))| {
            let position = if count <= 1 {
                [0.0, 0.0]
            } else {
                let angle = index as f32 / count as f32 * std::f32::consts::TAU;
                [angle.cos(), angle.sin()]
            };
            GraphNode {
                path,
                title,
                position,
            }
        })
        .collect();

    let mut unique = std::collections::HashSet::new();
    let mut graph_edges = Vec::new();
    for &(from, to) in edges {
        if from != to && from < count && to < count && unique.insert((from, to)) {
            graph_edges.push(GraphEdge { from, to });
        }
    }

    GraphData {
        nodes: graph_nodes,
        edges: graph_edges,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rewrites_wiki_and_markdown_link_targets() {
        let mut replacements = HashMap::new();
        replacements.insert("old title".to_string(), "New Title".to_string());
        replacements.insert("en/old.md".to_string(), "en/New.md".to_string());

        let content = "[[Old Title|alias]] [[Old Title#head]] [x](en/Old.md \"title\") [y](<en/Old.md>) [z](other.md)";
        let output = rewrite_link_targets(content, &replacements);

        assert_eq!(
            output,
            "[[New Title|alias]] [[New Title#head]] [x](en/New.md \"title\") [y](<en/New.md>) [z](other.md)"
        );
    }

    #[test]
    fn leaves_fenced_code_untouched() {
        let mut replacements = HashMap::new();
        replacements.insert("old.md".to_string(), "New.md".to_string());

        let content = "```\n[x](old.md)\n```\n[x](old.md)\n";
        let output = rewrite_link_targets(content, &replacements);
        assert_eq!(output, "```\n[x](old.md)\n```\n[x](New.md)\n");
    }

    #[test]
    fn wraps_rewritten_paths_that_contain_spaces() {
        let mut replacements = HashMap::new();
        replacements.insert("old.md".to_string(), "New Note.md".to_string());

        assert_eq!(
            rewrite_link_targets("[x](old.md)", &replacements),
            "[x](<New Note.md>)"
        );
    }

    #[test]
    fn extracts_markdown_and_wiki_links() {
        let content = "[a](notes/a.md) ![img](img.png) [[B]] [[C#Heading|Alias]]\n\
                       [web](https://example.com) [anchor](#x)\n\
                       ```\n[[ignored]]\n```\n";
        let links = extract_raw_links(content);
        assert!(links.contains(&"notes/a.md".to_string()));
        assert!(links.contains(&"B".to_string()));
        assert!(links.contains(&"C".to_string()));
        assert!(!links.contains(&"img.png".to_string()));
        assert!(!links.iter().any(|link| link.contains("example")));
        assert!(!links.contains(&"ignored".to_string()));
    }

    #[test]
    fn deduplicates_links() {
        let links = extract_raw_links("[[A]] [a](A.md) [[a]]");
        assert_eq!(links, vec!["A.md", "A"]);
    }
}
