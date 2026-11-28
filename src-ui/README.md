# Nodlith UI

Vue 3 + TypeScript + Vite frontend for the Tauri shell.

## Frontend only (browser preview)

```bash
npm install
npm run dev   # Vite only, http://127.0.0.1:1420
npm run build
```

Layout and styling can be reviewed in a normal browser. Vault-backed features
need the Tauri shell because they call Rust commands.

## Desktop shell

From the repository root:

```bash
npm run dev     # starts Vite and the Tauri window
npm run build   # bundles the desktop app
```

## Notes

- Fonts live in `public/fonts` under the SIL Open Font License; the settings
  view switches the Latin and Arabic UI fonts independently.
- The startup splash is defined in `index.html` and dismissed by `src/main.ts`.
- Line numbers in the Markdown editor are toggled from Settings.

## Frontend structure

```text
src/
  App.vue                    application state and orchestration
  main.ts                    app bootstrap
  api.ts                     typed Tauri command wrappers
  types.ts                   shared DTOs and view types
  components/
    common/                  EmptyState and other shared primitives
    editor/                  CodeMirror Markdown editor
    explorer/                recursive explorer tree
    graph/                   Cytoscape graph
    layout/                  titlebar, sidebar, inspector, status bar
    overlays/                quick-open palette
    views/                   search, tags, trash, settings pages
  lib/
    i18n.ts                  translation lookup and interpolation
    markdown.ts              Markdown rendering and link rules
    tree.ts                  explorer tree construction
  locales/
    en.json                  English messages (source of message keys)
    ar.json                  Arabic messages
  styles/
    base.css                 tokens, fonts, resets, scrollbars
    shell.css                titlebar, toolbar, sidebar, tabs
    note.css                 note pane and Markdown preview
    views.css                graph, search, tags, trash, settings
    controls.css             inspector, tags, buttons
    statusbar.css            status bar, notices, spinner
    overlays.css             palette, context menu, modals, responsive rules
```

Add new UI strings to both locale files; `lib/i18n.test.ts` fails if the key sets
differ or a value is empty. Keep component-specific styles local and shared app
styles in `styles/`.
