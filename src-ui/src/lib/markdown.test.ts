import { describe, expect, it } from "vitest";
import { renderMarkdown, stripFrontmatter } from "./markdown";

describe("stripFrontmatter", () => {
  it("removes a leading YAML block", () => {
    expect(stripFrontmatter("---\ntitle: X\ntags: [a, b]\n---\n# Hi")).toBe("# Hi");
  });

  it("keeps notes without frontmatter", () => {
    expect(stripFrontmatter("# Hi\n\nbody")).toBe("# Hi\n\nbody");
  });

  it("keeps an unterminated rule", () => {
    const source = "---\nnot: closed";
    expect(stripFrontmatter(source)).toBe(source);
  });

  it("removes frontmatter after leading blank lines", () => {
    expect(stripFrontmatter("\n\n---\ntitle: X\n---\n# Hi")).toBe("# Hi");
  });

  it("removes frontmatter after a UTF-8 BOM", () => {
    expect(stripFrontmatter("\uFEFF---\ntags: [a]\n---\n# Hi")).toBe("# Hi");
  });

  it("keeps a leading thematic break that is not frontmatter", () => {
    const source = "---\n\nSome text\n\n---\n";
    expect(stripFrontmatter(source)).toBe(source);
  });

  it("removes empty frontmatter and YAML comments", () => {
    expect(stripFrontmatter("---\n---\n# Hi")).toBe("# Hi");
    expect(stripFrontmatter("---\n# note\ntags: [a]\n---\n# Hi")).toBe("# Hi");
  });
});

describe("renderMarkdown", () => {
  it("renders tables with a scroll wrapper and automatic direction", () => {
    const html = renderMarkdown("| a | b |\n| --- | --- |\n| 1 | 2 |");
    expect(html).toContain('<div class="table-scroll"><table');
    expect(html).toContain('<th dir="auto">a</th>');
    expect(html).toContain('<td dir="auto">2</td>');
    expect(html).toContain("</table></div>");
  });

  it("renders ordered and unordered lists with automatic list direction", () => {
    const html = renderMarkdown("- one\n- two\n\n1. first\n2. second");
    expect(html).toContain('<ul dir="auto">');
    expect(html).toContain('<ol dir="auto">');
    expect(html).toContain("<li>one</li>");
  });

  it("resolves list direction from the first item", () => {
    const html = renderMarkdown("1. واحد\n2. اثنان");
    expect(html).toContain('<ol dir="auto">');
    expect(html).toContain("<li>واحد</li>");
  });

  it("renders task list checkboxes", () => {
    const html = renderMarkdown("- [x] done\n- [ ] todo");
    expect(html).toContain('class="task-list"');
    expect(html).toContain('class="task-item"');
    expect(html).toContain('type="checkbox" disabled checked');
    expect(html).toContain('type="checkbox" disabled>');
    expect(html).not.toContain("[x] done");
  });

  it("marks paragraphs and headings with automatic direction", () => {
    const html = renderMarkdown("# عنوان\n\nEnglish *paragraph*.");
    expect(html).toContain('<h1 dir="auto">عنوان</h1>');
    expect(html).toContain('<p dir="auto">English <em>paragraph</em>.</p>');
  });

  it("does not render frontmatter into the preview", () => {
    const html = renderMarkdown("---\ntitle: Secret\ntags: [a]\n---\n\n# Body");
    expect(html).not.toContain("Secret");
    expect(html).not.toContain("title:");
    expect(html).toContain('<h1 dir="auto">Body</h1>');
  });
});

describe("renderMarkdown wiki links", () => {
  it("renders a plain wiki link as a resolvable anchor", () => {
    const html = renderMarkdown("See [[Alpha Note]].");
    expect(html).toContain('class="wikilink"');
    expect(html).toContain('data-wikilink="Alpha Note"');
    expect(html).toContain(">Alpha Note</a>");
  });

  it("uses the alias as the visible text", () => {
    const html = renderMarkdown("[[Alpha|the first note]]");
    expect(html).toContain('data-wikilink="Alpha"');
    expect(html).toContain(">the first note</a>");
  });

  it("keeps the heading in the target", () => {
    const html = renderMarkdown("[[Alpha#Intro]]");
    expect(html).toContain('data-wikilink="Alpha#Intro"');
  });

  it("escapes the visible text", () => {
    const html = renderMarkdown("[[Alpha|<b>bold</b>]]");
    expect(html).toContain("&lt;b&gt;bold&lt;/b&gt;");
    expect(html).not.toContain("<b>bold</b>");
  });

  it("leaves code spans and fences untouched", () => {
    const inline = renderMarkdown("`[[Alpha]]`");
    expect(inline).not.toContain("wikilink");
    expect(inline).toContain("[[Alpha]]");

    const fenced = renderMarkdown("```\n[[Alpha]]\n```");
    expect(fenced).not.toContain("wikilink");
    expect(fenced).toContain("[[Alpha]]");
  });

  it("leaves unclosed brackets as text", () => {
    const html = renderMarkdown("[[Alpha");
    expect(html).not.toContain("wikilink");
    expect(html).toContain("[[Alpha");
  });
});
