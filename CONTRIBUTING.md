# Contributing to Nodlith

Thanks for taking the time to improve Nodlith. This project is a local-first
Markdown workspace; the most valuable contributions are correctness fixes,
RTL/Arabic improvements, Windows/Linux platform polish, and focused features.

## Before you start

- Open an issue (or comment on an existing one) **before** a large change so the
  approach can be agreed on.
- Small fixes (typos, tests, docs, clippy warnings) can go straight to a PR.
- Security problems must **not** be reported in public issues; follow
  [`SECURITY.md`](SECURITY.md).

## Development setup

Requirements: Rust 1.95+, Node.js 22+, and on Linux the WebKitGTK build
dependencies:

```bash
sudo apt install libwebkit2gtk-4.1-dev libgtk-3-dev \
  libayatana-appindicator3-dev librsvg2-dev patchelf

git clone <repository-url> nodlith
cd nodlith
npm ci --prefix src-ui
npm run dev
```

The dev server listens on port `1420`. Use **Open vault** to choose a notes
directory; the last vault is restored on startup.

## Commands

| Purpose | Command |
| --- | --- |
| Run the app | `npm run dev` |
| Rust tests | `cargo test --workspace` |
| Rust lint | `cargo clippy --workspace --all-targets -- -D warnings` |
| Rust format | `cargo fmt --check` |
| Shell check | `cargo check --manifest-path src-tauri/Cargo.toml` |
| Shell lint | `cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings` |
| UI type-check + build | `npm run ui:build` |
| UI unit tests | `npm run ui:test` |
| Debian package | `npm run bundle:deb` |
| Windows installer | `npm run bundle:windows` (on Windows) |

## Code rules

### Rust
- Domain logic belongs in `crates/nodlith-core`; filesystem I/O in
  `crates/nodlith-storage`; multi-step operations in `crates/nodlith-runtime`.
- Every command that accepts a path must resolve it through `SharedWorkspace`;
  never join user input onto the vault root manually.
- No `unwrap`/`expect` in production paths and no `unsafe`.
- Add unit tests next to the behavior you change. Command-level behavior is
  tested in `nodlith-runtime`.

### TypeScript and Vue
- UI state lives in `App.vue`; pure logic goes to `src-ui/src/lib/` with a
  `*.test.ts`. Do not add a store for a single screen.
- Wrap new commands in `src-ui/src/api.ts` and mirror the DTO in
  `src-ui/src/types.ts`.
- Add every user-facing string to **both** `src-ui/src/locales/en.json` and
  `ar.json`; `npm run ui:test` enforces parity.
- Use logical CSS properties (`margin-inline-start`, `border-inline-end`) and
  keep RTL correct. Technical text (paths, code) stays in LTR islands.

### Commits
- Use the imperative mood: `Fix …`, `Add …`, `Remove …`.
- Explain **why** in the body; one logical change per commit.
- Sign off every commit (Developer Certificate of Origin):

```bash
git commit -s -m "Fix relative link resolution in preview"
```

The sign-off line (`Signed-off-by: Name <email>`) certifies that you wrote the
change or have the right to submit it under the project license. There is no CLA.

## Pull requests

1. Branch from `main`.
2. Keep the PR focused; describe the user-visible effect.
3. Fill in the PR template, including the testing you ran.
4. Make sure CI is green. The required checks are named for what they verify:
   - `Release metadata`: versions, placeholders, and the changelog entry;
   - `Rust crates`: fmt, clippy, and tests for `crates/`;
   - `Desktop shell`: fmt, clippy, and tests for `src-tauri/`;
   - `Web UI`: type-check, build, and unit tests.
5. Keep public docs current: `README.md`, `README.ar.md`, and command help.
   Deeper design notes are kept with the maintainers, not in this repository.

Small PRs get reviewed faster. If a change touches the vault format, link
rewriting, save safety, or path scoping, add tests and call it out explicitly.

## Good first issues

Issues labelled `good first issue` describe a small, scoped task with file
pointers. Start there, or ask on an issue before taking on a larger change.

## License

By contributing you agree that your changes are licensed under the **MIT**
License, the same terms as the project.
