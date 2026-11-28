import MarkdownIt from "markdown-it";
import type { MarkdownIt as MarkdownItInstance, RendererRule } from "markdown-it";

/**
 * Blocks whose direction is resolved by the browser from their first strong
 * character. This keeps Arabic and English paragraphs, headings, list items,
 * quotes, table cells, and tables aligned correctly in either shell language.
 */
const autoDirectionBlocks = new Set([
  "paragraph_open",
  "heading_open",
  "blockquote_open",
  "bullet_list_open",
  "ordered_list_open",
  "td_open",
  "th_open",
  "dt_open",
  "dd_open",
]);

/**
 * Remove a leading YAML frontmatter block from note source.
 *
 * Leading blank lines and a UTF-8 BOM are tolerated: adding an empty line
 * above the opening `---` must not turn the block into Markdown output, where
 * the closing delimiter would render as a horizontal rule.
 */
export function stripFrontmatter(source: string): string {
  const text = source.startsWith("\uFEFF") ? source.slice(1) : source;
  const match =
    /^(?:[ \t]*\r?\n)*---[ \t]*\r?\n(?:([\s\S]*?)\r?\n)?---[ \t]*(?:\r?\n|$)/.exec(
      text,
    );
  if (!match) return text;

  const firstLine =
    (match[1] ?? "")
      .split(/\r?\n/)
      .find((line) => line.trim().length > 0 && !line.trim().startsWith("#")) ?? "";
  const looksLikeYaml =
    firstLine === "" ||
    /^[A-Za-z0-9_.-]+\s*:/.test(firstLine) ||
    /^-\s/.test(firstLine);

  return looksLikeYaml ? text.slice(match[0].length) : text;
}

function addAutoDirection(md: MarkdownItInstance) {
  md.core.ruler.push("nodlith_auto_direction", (state) => {
    const mark = (tokens: typeof state.tokens) => {
      for (const token of tokens) {
        if (autoDirectionBlocks.has(token.type)) {
          token.attrSet("dir", "auto");
        }
        if (token.children) mark(token.children);
      }
    };
    mark(state.tokens);
  });
}

function addTaskLists(md: MarkdownItInstance) {
  md.core.ruler.after("inline", "nodlith_task_lists", (state) => {
    const tokens = state.tokens;
    for (let index = 0; index < tokens.length; index += 1) {
      const token = tokens[index];
      if (token.type !== "inline") continue;
      if (tokens[index - 1]?.type !== "paragraph_open") continue;
      const item = tokens[index - 2];
      if (!item || item.type !== "list_item_open") continue;

      const first = token.children?.[0];
      if (!first || first.type !== "text") continue;

      const match = /^\[([ xX])\][ \t]+/.exec(first.content);
      if (!match) continue;

      first.content = first.content.slice(match[0].length);
      const checkbox = new state.Token("html_inline", "", 0);
      checkbox.content = `<input type="checkbox" disabled${
        match[1].toLowerCase() === "x" ? " checked" : ""
      }> `;
      token.children?.unshift(checkbox);
      item.attrJoin("class", "task-item");

      for (let outer = index - 3; outer >= 0; outer -= 1) {
        const candidate = tokens[outer];
        if (
          candidate.type === "bullet_list_open" ||
          candidate.type === "ordered_list_open"
        ) {
          candidate.attrJoin("class", "task-list");
          break;
        }
        if (candidate.type === "list_item_open") break;
      }
    }
  });
}

function addTableWrapper(md: MarkdownItInstance) {
  const renderTableOpen: RendererRule = (
    tokens,
    index,
    options,
    _environment,
    self,
  ) => `<div class="table-scroll">${self.renderToken(tokens, index, options)}`;

  md.renderer.rules.table_open = renderTableOpen;
  md.renderer.rules.table_close = () => "</table></div>";
}

/**
 * Turn `[[Note]]`, `[[Note|alias]]`, and `[[Note#Heading]]` into anchors.
 *
 * The anchor carries the raw target in `data-wikilink`; the preview click
 * handler resolves it against the vault index, because the renderer has no
 * knowledge of which note the user is looking at.
 */
function addWikiLinks(md: MarkdownItInstance) {
  md.inline.ruler.before("link", "nodlith_wikilink", (state, silent) => {
    const start = state.pos;
    const source = state.src;
    if (
      source.charCodeAt(start) !== 0x5b ||
      source.charCodeAt(start + 1) !== 0x5b
    ) {
      return false;
    }
    const end = source.indexOf("]]", start + 2);
    if (end === -1) return false;

    const inner = source.slice(start + 2, end);
    if (!inner.trim() || inner.includes("[") || inner.includes("]")) {
      return false;
    }
    if (inner.includes("\n") || inner.includes("\r")) return false;

    const pipe = inner.indexOf("|");
    const target = (pipe === -1 ? inner : inner.slice(0, pipe)).trim();
    const alias = (pipe === -1 ? "" : inner.slice(pipe + 1)).trim();
    if (!target) return false;

    if (!silent) {
      const open = state.push("link_open", "a", 1);
      open.attrs = [
        ["href", "#"],
        ["class", "wikilink"],
        ["data-wikilink", target],
      ];
      const text = state.push("text", "", 0);
      text.content = alias || target;
      state.push("link_close", "a", -1);
    }

    state.pos = end + 2;
    return true;
  });
}

const md = new MarkdownIt({ html: false, linkify: true });
addAutoDirection(md);
addTaskLists(md);
addTableWrapper(md);
addWikiLinks(md);

/** Render note Markdown for the preview pane. */
export function renderMarkdown(source: string): string {
  return md.render(stripFrontmatter(source));
}
