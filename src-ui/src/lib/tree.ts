import type { NoteMeta } from "../types";

export interface TreeNode {
  name: string;
  path: string;
  note?: NoteMeta;
  children: TreeNode[];
  isDir: boolean;
}

export function buildTree(notes: NoteMeta[], folders: string[] = []): TreeNode[] {
  const root: TreeNode = {
    name: "",
    path: "",
    children: [],
    isDir: true,
  };

  for (const note of notes) {
    const parts = note.relative.split("/");
    let current = root;
    for (let index = 0; index < parts.length; index += 1) {
      const part = parts[index];
      const last = index === parts.length - 1;
      const path = parts.slice(0, index + 1).join("/");
      let child = current.children.find((item) => item.path === path);
      if (!child) {
        child = {
          name: part.replace(/\.(md|markdown)$/i, ""),
          path,
          children: [],
          isDir: !last,
          note: last ? note : undefined,
        };
        current.children.push(child);
      }
      current = child;
    }
  }

  for (const relative of folders) {
    if (!relative) continue;
    const parts = relative.split("/");
    let current = root;
    for (let index = 0; index < parts.length; index += 1) {
      const path = parts.slice(0, index + 1).join("/");
      let child = current.children.find((item) => item.path === path);
      if (!child) {
        child = {
          name: parts[index],
          path,
          children: [],
          isDir: true,
        };
        current.children.push(child);
      }
      current = child;
    }
  }

  sortTree(root.children);
  return root.children;
}

function sortTree(nodes: TreeNode[]) {
  nodes.sort((a, b) => {
    if (a.isDir !== b.isDir) return a.isDir ? -1 : 1;
    return a.name.localeCompare(b.name, undefined, { sensitivity: "base" });
  });
  for (const node of nodes) sortTree(node.children);
}

export function rootDirectories(nodes: TreeNode[]): string[] {
  return nodes.filter((node) => node.isDir).map((node) => node.path);
}

/**
 * Folder paths that contain `path`, outermost first.
 *
 * `a/b/note.md` -> `["a", "a/b"]`. Used to reveal a note in the tree.
 */
export function ancestorsOf(path: string): string[] {
  const parts = path.split("/").filter(Boolean);
  const folders = parts.slice(0, -1);
  return folders.map((_, index) => folders.slice(0, index + 1).join("/"));
}
