Nodlith
Copyright 2026 The Nodlith contributors

Nodlith is licensed under the MIT License; see `LICENSE`. This file lists the
third-party components whose licenses require attribution.

Bundled fonts
-------------
The fonts in `src-ui/public/fonts` are distributed under the SIL Open Font
License, Version 1.1. Each font is accompanied by its `OFL-*.txt` license file
in the same directory. They are not covered by the MIT grant above.

Bundled WebKitGTK libraries
---------------------------
The Linux AppImage bundles the WebKitGTK stack that Tauri links against,
including `libwebkit2gtk`, `libjavascriptcoregtk`, and their dependencies. Those
libraries are distributed under the GNU Lesser General Public License, version
2.1 or later, with some parts under permissive licenses.

Redistributing the AppImage therefore also means:

- including the LGPL text and the upstream copyright notices;
- making the corresponding library source available, or providing a written
  offer to supply it;
- allowing the libraries to be replaced, which the AppImage format permits.

The `.deb` does not bundle these libraries; it uses the system packages instead.

Third-party dependencies
------------------------
Rust crates and npm packages retain their own licenses. See
`src-tauri/Cargo.lock` and `src-ui/package-lock.json` for the exact resolved
versions.

Nodlith is not affiliated with or endorsed by any of the upstream projects it
depends on. The Nodlith name and icon are project marks; see `SECURITY.md` for
the vulnerability policy and `CONTRIBUTING.md` for contribution terms.
