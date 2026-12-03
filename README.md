<div align="center">
  <img src="assets/nodlith-icon.svg" width="92" alt="Nodlith" />
  <h1>Nodlith</h1>
  <p><strong>A local-first Markdown knowledge workspace</strong><br />
  Tauri 2 · Vue 3 · Rust · offline by design</p>
  <p><a href="README.ar.md">العربية</a> · English</p>
</div>

---

## Screenshots

| Editor (Arabic, dark) | Preview and links |
| --- | --- |
| ![Editor](assets/screenshots/notes-ar.png) | ![Preview](assets/screenshots/preview-ar.png) |

| Folder map | English UI, light theme |
| --- | --- |
| ![Folder map](assets/screenshots/folder-map-ar.png) | ![English light](assets/screenshots/notes-en-light.png) |

| New note with a folder tree | Empty state |
| --- | --- |
| ![New note](assets/screenshots/new-note-ar.png) | ![No vault](assets/screenshots/no-vault.png) |

## Features

### Vaults and files

- Open any folder as a vault; the last vault is restored on launch.
- Open tabs, the active note, and expanded folders return after a restart.
- Export the vault to a ZIP or import an archive into a new folder.
- Optional autosave, and unsaved edits are offered for recovery after a crash.
- Notes changed outside the app (another editor, a sync client, git) update the
  tree without a manual refresh; a tab with unsaved edits asks before reloading.
- Plain Markdown only: `.md` / `.markdown`, folders, and attachments beside notes.
- Vault scan with warnings for unreadable entries; symlinks are skipped.
- Create, rename, move, and delete notes and folders.
- Drag notes or folders onto another folder, or onto the vault root.
- Conflict checks on move/rename; relative Markdown links are rewritten from
  each note's new location, while `[[wiki links]]` stay title-based.
- Atomic saves, modification-time conflict detection, and explicit overwrite.
- Recoverable per-entry trash: restore, delete forever, empty trash.
- Reveal in the file manager and copy path from the tree context menu.

### Writing

- CodeMirror 6 Markdown editor with per-line direction for mixed Arabic/Latin.
- Tabs with dirty indicators, drag-to-reorder, close-all, and an independent
  edit/preview mode per tab.
- Save with `Ctrl+S`; closing guards unsaved edits.
- Quick open with keyboard navigation.
- Edit/preview toggle per note.

### Preview

- Markdown tables, lists, task lists, quotes, and frontmatter stripping.
- Automatic direction for paragraphs, headings, lists, quotes, and table cells.
- Clickable `[[Title]]`, `[[Title|alias]]`, `[[Title#Heading]]`, relative
  Markdown links, heading anchors, and external URLs in the system browser.
- Unresolved-link warnings and duplicate-title handling.
- Vault-relative images rendered through a scoped reader (32 MB cap).

### Finding things

- Explorer tree with context actions: new note/folder here, rename, delete,
  reveal in file manager, copy path.
- New-entry dialogs with a folder tree: choose any parent or the vault root,
  filter folders, and default to the active note's folder.
- One palette for both: instant title/path filtering and full-text search
  with snippets.
- Frontmatter tag groups.
- Backlinks and unresolved links for the active note in the inspector.
- Folder map with expandable clusters and weighted folder links.
- All-links force graph with pan, zoom, selection, and re-layout.

### Interface

- Custom titlebar and window controls; resizable sidebar and inspector; status
  bar with save state, counts, theme, and version.
- Quick-open palette, toast notifications, and an About dialog.
- Dark and light themes; English and Arabic UI; Inter and Cairo defaults.
- Fully mirrored RTL layout and per-line bidi in the editor.
- Settings for language, theme, fonts, and panels; reset settings and clear
  cached data from one place.
- Opt-in update checks against the latest published release. Downloads can be
  cancelled or continued in the background; progress shows in the status bar.

### Safety and privacy

- Every path command is scoped to the open vault; symlinks are rejected on
  mutation.
- Preview HTML cannot execute script; unknown URL schemes are blocked.
- No telemetry, accounts, or background network calls.

### Platforms

- Linux `.deb` and AppImage; Windows NSIS installer; macOS `.dmg` for Apple
  Silicon and Intel.
- Auto-updates: an AppImage replaces itself in place; a `.deb` install asks for
  the administrator password; macOS replaces the app bundle.
- Uses the system WebView (WebKitGTK, WebView2, or WebKit), keeping installers
  small.

## Keyboard shortcuts

| Shortcut | Action |
| --- | --- |
| `Ctrl/Cmd+K` or `Ctrl/Cmd+P` | Quick open |
| `Ctrl/Cmd+O` | Open a vault |
| `Ctrl/Cmd+N` | New note |
| `Ctrl/Cmd+S` | Save |
| `Ctrl/Cmd+E` | Toggle edit/preview |
| `Ctrl/Cmd+B` | Toggle sidebar |
| `Ctrl/Cmd+Shift+I` | Toggle inspector |
| `Ctrl/Cmd+W` | Close the active tab |
| `Cmd+,` | Open settings (macOS) |
| `Esc` | Close the menu, palette, or dialog |

## Install

Build locally, or use the Releases page once artifacts are published:

```bash
# Linux (Debian/Ubuntu)
sudo apt install ./Nodlith_0.3.0_amd64.deb

# Windows
Nodlith_0.3.0_x64-setup.exe

# macOS (Apple Silicon or Intel)
Nodlith_0.3.0_aarch64.dmg
Nodlith_0.3.0_x64.dmg
```

> Installers are not code-signed. Windows may show a SmartScreen warning, and
> macOS may say it cannot check the app for malicious software. To open it,
> right-click the app and choose Open, or allow it in System Settings → Privacy
> & Security.

The AppImage needs `glibc` 2.35 or newer (Ubuntu 22.04+, Debian 12+, Fedora 36+)
and `libfuse2`. Without FUSE, run it with `--appimage-extract-and-run`. The
`.deb` uses the system libraries instead, so it works on the same distributions
without FUSE.

## Build from source

Requirements: Rust 1.95+, Node.js 22+, and on Linux the WebKitGTK stack:

```bash
sudo apt install libwebkit2gtk-4.1-dev libgtk-3-dev \
  libayatana-appindicator3-dev librsvg2-dev patchelf

npm ci --prefix src-ui
npm run dev          # runs the app (Vite dev server on port 1420)
```

Packages:

```bash
npm run bundle:deb          # Debian/Ubuntu
npm run bundle:appimage     # AppImage
npm run bundle:windows      # Windows (on Windows)
npm run bundle:macos        # macOS .app and .dmg (on macOS)
```

## Project layout

| Path | Purpose |
| --- | --- |
| `crates/nodlith-core` | Models, Markdown rules, index, graph, search |
| `crates/nodlith-storage` | Scan, read, atomic save, index building |
| `crates/nodlith-runtime` | Operations, trash, move/rename, link rewriting |
| `crates/nodlith-settings` | `settings.ron` |
| `src-tauri/` | Tauri commands, windows, packaging |
| `src-ui/` | Vue UI, components, locales, styles |


## Contributing and license

See [CONTRIBUTING.md](CONTRIBUTING.md). Report vulnerabilities through
[SECURITY.md](SECURITY.md). Licensed under the MIT License — see
[LICENSE](LICENSE) and [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).

---

Screenshots use demo content rendered by the real UI.
