//! Markdown-specific domain rules and limits.
//!
//! No filesystem access lives here. The filesystem layer loads and stores text;
//! this module extracts tags, validates note names, and defines edit limits.

use std::fmt;
use std::path::Path;

/// Files larger than this open read-only in a preview tab.
///
/// The cutoff keeps unusually large notes from stalling the editor while leaving
/// everyday notes fully editable. Previews are bounded separately below.
pub const MAX_EDITABLE_BYTES: u64 = 48 * 1024;

/// Read-only previews load at most this much content.
pub const MAX_PREVIEW_BYTES: u64 = 2 * 1024 * 1024;

/// Above this size the editor disables custom syntax highlighting to protect
/// typing responsiveness. The text remains editable.
pub const HIGHLIGHT_LIMIT_BYTES: usize = 32 * 1024;

/// Maximum number of tags retained from one document.
const MAX_TAGS: usize = 64;

/// Maximum tag length in bytes.
const MAX_TAG_LEN: usize = 128;

/// Extract frontmatter tags from Markdown content.
///
/// Supported forms:
///
/// ```text
/// ---
/// tags: [one, two]
/// ---
///
/// ---
/// tags:
///   - one
///   - two
/// ---
/// ```
///
/// Tags are trimmed, may start with `#`, are deduplicated
/// case-insensitively, and keep their original spelling.
pub fn extract_tags(content: &str) -> Vec<String> {
    let Some(frontmatter) = frontmatter(content) else {
        return Vec::new();
    };

    let mut tags = Vec::new();
    let lines: Vec<&str> = frontmatter.lines().collect();
    let mut index = 0;

    while index < lines.len() {
        let line = lines[index];
        let Some((key, value)) = line.split_once(':') else {
            index += 1;
            continue;
        };

        if !key.trim().eq_ignore_ascii_case("tags") && !key.trim().eq_ignore_ascii_case("tag") {
            index += 1;
            continue;
        }

        let inline = value.trim();
        if !inline.is_empty() {
            let inline = inline.trim_start_matches('[').trim_end_matches(']');
            for tag in inline.split(',') {
                push_tag(&mut tags, tag);
            }
            index += 1;
            continue;
        }

        index += 1;
        while index < lines.len() {
            let item = lines[index].trim();
            if item.is_empty() {
                index += 1;
                continue;
            }
            if let Some(tag) = item.strip_prefix("- ") {
                push_tag(&mut tags, tag);
                index += 1;
            } else {
                break;
            }
        }
    }

    tags
}

fn frontmatter(content: &str) -> Option<&str> {
    let content = content.strip_prefix('\u{feff}').unwrap_or(content);
    if !(content.starts_with("---\n") || content.starts_with("---\r\n")) {
        return None;
    }

    let start = content.find('\n')? + 1;
    let rest = &content[start..];
    let mut offset = 0;
    for line in rest.split_inclusive('\n') {
        let trimmed = line.trim_end_matches(['\r', '\n']);
        if trimmed == "---" || trimmed == "..." {
            return Some(&rest[..offset]);
        }
        offset += line.len();
    }
    None
}

fn push_tag(tags: &mut Vec<String>, raw: &str) {
    if tags.len() >= MAX_TAGS {
        return;
    }

    let tag = raw
        .trim()
        .trim_matches(['"', '\''])
        .trim_start_matches('#')
        .trim();

    if tag.is_empty() || tag.len() > MAX_TAG_LEN {
        return;
    }

    if !tags
        .iter()
        .any(|existing| existing.eq_ignore_ascii_case(tag))
    {
        tags.push(tag.to_string());
    }
}

/// A validated new-note name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoteName(String);

impl NoteName {
    /// Validate a user-supplied note title and add the `.md` extension.
    ///
    /// Rejects separators, Windows-reserved characters, leading dots, and empty
    /// names. A trailing `.md` is accepted but not duplicated.
    pub fn parse(input: &str) -> Result<Self, NoteNameError> {
        let trimmed = input.trim();
        if trimmed.is_empty() {
            return Err(NoteNameError::Empty);
        }
        if trimmed.starts_with('.') {
            return Err(NoteNameError::Hidden);
        }
        if trimmed.len() > 160 {
            return Err(NoteNameError::TooLong);
        }
        if trimmed
            .chars()
            .any(|character| character.is_control() || "/\\:*?\"<>|".contains(character))
        {
            return Err(NoteNameError::InvalidCharacter);
        }

        let stem = trimmed
            .strip_suffix(".md")
            .or_else(|| trimmed.strip_suffix(".markdown"))
            .unwrap_or(trimmed)
            .trim();

        if stem.is_empty() {
            return Err(NoteNameError::Empty);
        }

        Ok(Self(format!("{stem}.md")))
    }

    /// File name including `.md`.
    pub fn file_name(&self) -> &str {
        &self.0
    }

    /// Join the validated name under a vault root.
    pub fn under(&self, root: &Path) -> std::path::PathBuf {
        root.join(&self.0)
    }
}

/// Reasons a note name is rejected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoteNameError {
    Empty,
    Hidden,
    TooLong,
    InvalidCharacter,
}

impl fmt::Display for NoteNameError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Empty => "Enter a note name.",
            Self::Hidden => "Note names cannot start with a dot.",
            Self::TooLong => "Note names must be 160 characters or fewer.",
            Self::InvalidCharacter => {
                "Note names cannot contain / \\ : * ? \" < > | or control characters."
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_inline_and_list_tags() {
        let content = "---\ntitle: Note\ntags: [one, #Two, one]\n---\nBody\n";
        assert_eq!(extract_tags(content), vec!["one", "Two"]);

        let content = "---\ntags:\n  - alpha\n  - beta\nother: value\n---\n";
        assert_eq!(extract_tags(content), vec!["alpha", "beta"]);
    }

    #[test]
    fn ignores_tags_outside_frontmatter() {
        assert!(extract_tags("tags: [nope]\n").is_empty());
        assert!(extract_tags("---\ntitle: x\n---\ntags: [nope]\n").is_empty());
    }

    #[test]
    fn supports_arabic_tags_and_bom() {
        let content = "\u{feff}---\ntags: [بحث, ملاحظات]\n---\n";
        assert_eq!(extract_tags(content), vec!["بحث", "ملاحظات"]);
    }

    #[test]
    fn validates_note_names() {
        let name = NoteName::parse("  Daily Note.md ").expect("valid");
        assert_eq!(name.file_name(), "Daily Note.md");
        assert!(NoteName::parse("a/b").is_err());
        assert!(NoteName::parse(".hidden").is_err());
        assert!(NoteName::parse("").is_err());
        assert!(NoteName::parse("..md").is_err());
    }

    #[test]
    fn note_names_are_joined_under_the_vault() {
        let name = NoteName::parse("Ideas").expect("valid");
        assert_eq!(
            name.under(Path::new("/vault")),
            std::path::PathBuf::from("/vault/Ideas.md")
        );
    }
}
