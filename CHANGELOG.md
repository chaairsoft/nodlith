# Changelog

Notable changes to Nodlith. The release workflow copies the section matching the
pushed tag into the GitHub release and into `latest.json`, which is what the
in-app update dialog displays.

## [Unreleased]

## [0.5.0] - 2026-12-04

### Added

- Undo and redo for deleting, renaming, and moving notes and folders.
  Ctrl/Cmd+Z and Ctrl/Cmd+Shift+Z outside the editor, or the toolbar buttons,
  step through the history and reverse or reapply link rewrites. An existing
  path is never overwritten, a new operation clears redo, and a clear message
  reports a conflict or a vanished entry.
- Settings → Data → Copy diagnostics copies the version, OS, WebView version,
  vault path, and the tail of a size-capped rotating log for bug reports. The
  report contains no note content and sends no telemetry.

## [0.4.0] - 2026-12-03

### Added

- A persistent banner when an update is ready, with Restart now and Later.
- Download progress shows the downloaded and total megabytes next to the
  percentage, and the available dialog shows the package size before it starts.
- A verified download survives a restart, so Later followed by quitting does not
  throw it away.
- About shows the version, developer, repository, releases, issue tracker,
  licence, and a privacy note.
- A What's new dialog after an update, with notes rendered as readable text.

### Fixed

- Installing an update now saves open notes, the session, recovery data, and
  settings before relaunching. A failed save cancels the restart instead of
  losing work.

## [0.3.1] - 2026-12-03

### Changed

- Release builds compile faster. Nothing changes in the application, the update
  signatures, or the files offered for download.

## [0.3.0] - 2026-12-02

### Added

- macOS builds for Apple Silicon and Intel, shipped as a `.dmg` and updated
  through the same signed manifest as Linux and Windows.
- A native macOS menu with About, Settings (`Cmd+,`), the standard Edit roles,
  Window controls, and Quit that saves or asks about unsaved notes first.
- The macOS window uses the system traffic lights over the title bar; the custom
  window buttons are hidden there.

### Changed

- Settings opens with `Cmd+,`, and `Cmd+W` closes the active tab.

## [0.2.0] - 2026-12-02

### Added

- Export a vault to a ZIP and import it into a new or empty folder. The archive
  carries notes, attachments, and empty folders plus a manifest that marks it as
  a Nodlith export. Import extracts into a staging directory and refuses entries
  that could escape the destination, symlinks, missing manifests, and archives
  above 20k files or 2 GiB.
- Autosave on an optional interval (Settings → Data), and a per-vault recovery
  file that offers unsaved edits after a crash. Restoring keeps them as drafts;
  discarding removes the file.

### Changed

- A save conflict now surfaces even when autosave triggers it: the note is
  marked as changed on disk, and autosave pauses for it until resolved.
- The scanner, the watcher, and export share one ignore rule. `target` is
  ignored only beside a `Cargo.toml`, so a notes folder called `target` stays
  visible.

## [0.1.3] - 2026-11-29

### Added

- External change detection. The open vault is watched, so notes created, edited,
  or deleted by another editor, a sync client, or `git` update the tree without a
  manual refresh. A clean tab reloads silently; a tab with unsaved edits shows a
  banner offering "Reload from disk" or "Keep my version"; a note deleted on disk
  is marked as missing instead of vanishing, so its buffer can still be saved
  back.

### Changed

- Watcher events are debounced by 400 ms and skip version-control and build
  directories, so a checkout or a sync burst produces one update.

## [0.1.2] - 2026-11-28

### Added

- Update downloads can be cancelled, and they can continue in the background.
  Closing the dialog no longer stops the download: progress moves to the status
  bar, the verified package waits until you install it, and cancelling returns
  to "update available" without leaving a partial file.

### Changed

- Downloading and installing are now separate steps. A finished download is kept
  in the cache directory (signature already verified) and installed only when you
  choose to restart.

## [0.1.1] - 2026-11-28

### Added

- Session restore: open tabs, the active note, each tab's edit or preview mode,
  and expanded folders come back after a restart. A session is stored per vault
  in the app config directory, never inside the notes, and notes that were
  renamed or deleted are skipped.

### Changed

- The release pipeline uses `actions/download-artifact@v8`. The publish job is
  skipped during a manual dry run, so this release is its first real exercise.

## [0.1.0] - 2026-11-28

First release. A local-first Markdown workspace where the notes on disk are the
only source of truth: no database, no accounts, no telemetry, and no background
network access.

### Vaults and files

- Open any folder as a vault; the last vault is restored on launch.
- Plain `.md` and `.markdown` files with folders and attachments beside notes.
- Create, rename, move, and delete notes and folders, including drag and drop
  onto a folder or the vault root.
- Relative Markdown links are rewritten from a note's new location after a move
  or rename; `[[wiki links]]` stay title-based. Conflicts are checked first.
- Atomic saves, modification-time conflict detection, and an explicit overwrite
  choice.
- Recoverable per-entry trash: restore, delete forever, or empty it.
- Reveal in the file manager and copy path from the explorer.

### Writing

- CodeMirror 6 editor with per-line direction, so Arabic and Latin lines in the
  same note are laid out correctly.
- Tabs with dirty indicators, drag-to-reorder, close-all, and an independent
  edit/preview mode per tab.
- `Ctrl/Cmd+S` to save; closing warns about unsaved edits.
- Formatting shortcuts inside the editor: `Ctrl/Cmd+B` bold, `Ctrl/Cmd+I`
  italic, `Ctrl/Cmd+K` link.

### Preview

- Tables, lists, task lists, quotes, and frontmatter stripping.
- Automatic direction for paragraphs, headings, lists, quotes, and table cells.
- Clickable `[[Title]]`, `[[Title|alias]]`, and `[[Title#Heading]]` links, plus
  relative Markdown links, heading anchors, and external URLs in the system
  browser.
- Unresolved-link warnings and duplicate-title handling.
- Vault-relative images through a scoped reader with a 32 MB cap.

### Finding things

- Explorer with context actions: new note or folder here, rename, delete, reveal
  in the file manager, copy path.
- New-entry dialogs with a folder tree, filtering, and the active note's folder
  pre-selected.
- One search surface: `Ctrl/Cmd+K` filters titles and paths instantly, and
  `Ctrl/Cmd+Shift+F` or `Tab` searches inside note bodies with snippets.
- Frontmatter tag groups.
- Backlinks and unresolved links for the active note.
- Folder map with expandable clusters, and an all-links force graph with pan,
  zoom, selection, and re-layout.

### Interface

- Custom titlebar and window controls, resizable sidebar and inspector, and a
  status bar with save state, counts, theme, and version.
- Dark, light, and system themes; the system option follows the operating system
  live.
- English and Arabic interface with a fully mirrored RTL layout.
- Collapse all and reveal-active commands in the explorer header.
- Quick-open palette, toast notifications, settings, and an About dialog.

### Updates

- Signed installers: AppImage and `.deb` on Linux, NSIS on Windows.
- Opt-in update checks against the latest published release, with the changelog
  entry shown inside the update dialog.
- An AppImage replaces itself in place; a `.deb` asks for the administrator
  password and installs the matching package.
- Update failures are reported as states a user can act on — unreachable,
  invalid, or not yet published — instead of the raw updater message.

### Safety

- Every path command is scoped to the open vault, and symlinks are rejected on
  mutation.
- Preview HTML cannot execute script, and unknown URL schemes are blocked before
  the opener.
- Settings live in the platform config directory and are never executable.

### Platforms

- Linux: AppImage and `.deb` (x86_64).
- Windows: NSIS installer (x86_64), also cross-built from Linux.
- macOS is not supported yet.
