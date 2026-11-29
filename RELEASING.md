# Releasing Nodlith

Every release follows the same path:

```text
change → branch → PR → CI → merge → version bump → PR → merge
                                                    ↓
                                      dry run (build + sign, no publish)
                                                    ↓
                                          tag → publish → verify
```

The two gates are deliberate: a manual run can never publish by accident, and a
tag is only created after the exact commit has built and signed successfully.

---

## 1. Ship a change

```bash
cd ~/projects2/nodlith/nodlith
git switch main
git pull --ff-only

git switch -c fix/short-topic
# edit, then:
git add -A
git commit -m "Fix the thing" -m "Why it changed and what it affects."
git push -u origin fix/short-topic

gh pr create --fill --base main
gh pr checks --watch          # Rust crates · Desktop shell · Web UI · Release metadata
gh pr merge --squash --delete-branch

git switch main
git pull --ff-only
```

Never push to `main` directly: branch protection requires a pull request and the
four green checks.

---

## 2. Cut a release

### 2.1 Branch and bump the version

```bash
git switch main
git pull --ff-only
git switch -c chore/release-0.1.4
```

Then set the version everywhere (replace `0.1.4` in `V`):

```bash
python3 - <<'PY'
import json, re
from pathlib import Path

V = "0.1.4"

def bump_json(path, *keys):
    p = Path(path)
    data = json.loads(p.read_text(encoding="utf-8"))
    node = data
    for key in keys[:-1]:
        node = node[key]
    node[keys[-1]] = V
    p.write_text(json.dumps(data, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")

for args in [
    ("src-tauri/tauri.conf.json", "version"),
    ("package.json", "version"),
    ("src-ui/package.json", "version"),
    ("src-ui/package-lock.json", "version"),
    ("src-ui/package-lock.json", "packages", "", "version"),
]:
    bump_json(*args)

for path in ["src-tauri/Cargo.toml", *sorted(str(p) for p in Path("crates").glob("*/Cargo.toml"))]:
    p = Path(path)
    text = p.read_text(encoding="utf-8")
    new, count = re.subn(r'^version = "[^"]+"', f'version = "{V}"', text, count=1, flags=re.M)
    assert count == 1, path
    p.write_text(new, encoding="utf-8")

p = Path("src-ui/src/App.vue")
s = p.read_text(encoding="utf-8")
p.write_text(re.sub(r'const appVersion = ref\("[^"]+"\);', f'const appVersion = ref("{V}");', s, count=1), encoding="utf-8")
print("bumped to", V)
PY

cargo metadata --format-version 1 > /dev/null
cargo metadata --manifest-path src-tauri/Cargo.toml --format-version 1 > /dev/null
```

### 2.2 Write the changelog entry

`CHANGELOG.md` must contain a section for the exact version, or the `Release
metadata` check fails and the release notes would fall back to a generic line:

```markdown
## [0.1.4] - 2026-11-30

### Added

- What a user gets.

### Fixed

- What stopped being broken.
```

Keep the `## [Unreleased]` heading at the top; it stays empty until the next
change.

### 2.3 Check locally

```bash
cargo fmt --check
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo check --manifest-path src-tauri/Cargo.toml
npm run ui:build
npm run ui:test
```

### 2.4 Release PR

```bash
git add -A
git commit -m "Release 0.1.4"
git push -u origin chore/release-0.1.4

gh pr create --fill --base main
gh pr checks --watch
gh pr merge --squash --delete-branch

git switch main
git pull --ff-only
```

### 2.5 Dry run — the gate before the tag

```bash
gh workflow run Release --ref main
sleep 5
gh run watch "$(gh run list --workflow release.yml --limit 1 --json databaseId --jq '.[0].databaseId')"
```

Wait for `Build linux` and `Build windows` to succeed. `Publish release` is
skipped by design. **Do not tag if either build fails.**

### 2.6 Tag and publish

```bash
git tag -a v0.1.4 -m "Nodlith 0.1.4"
git push origin v0.1.4
```

The tag push publishes: it builds, signs, writes `latest.json`, and creates the
GitHub release.

### 2.7 Verify

```bash
gh release view v0.1.4 --json isPrerelease,assets
```

Expected: not a prerelease, seven assets:

```text
latest.json
Nodlith_0.1.4_amd64.AppImage      + .sig
Nodlith_0.1.4_amd64.deb           + .sig
Nodlith_0.1.4_x64-setup.exe       + .sig
```

```bash
curl -sL https://github.com/chaairsoft/nodlith/releases/latest/download/latest.json \
  | python3 -c "
import json, sys
m = json.load(sys.stdin)
print('version:', m['version'])
for key, value in m['platforms'].items():
    print(' ', key, '->', value['url'].rsplit('/', 1)[-1])
"
```

Expected: version `0.1.4`, and the three keys `linux-x86_64`,
`linux-x86_64-deb`, `windows-x86_64`.

---

## 3. One command instead of 2.5 and 2.6

`scripts/release.sh` performs the last mile with the same gates:

```bash
./scripts/release.sh
```

It refuses a dirty tree, a non-`main` branch, or an existing tag; runs the dry
run; tags only if it passed; then watches the publish run and prints the assets.
The version comes from `src-tauri/tauri.conf.json`, so steps 2.1–2.4 remain
manual.

---

## 4. When something fails

| Symptom | Cause | What to do |
| --- | --- | --- |
| Dry run fails on a build | code, dependency, or packaging | fix through a normal PR; do not tag |
| Tag run fails before a release exists | publish step, action, or signing | fix, delete the tag (`git push origin --delete vX.Y.Z`), re-tag the fixed commit |
| Tag run fails after the release exists | asset upload or notes | never move the tag; publish the next patch instead |
| Extra or wrong assets | collection glob or build output | `gh release delete-asset vX.Y.Z <name>` and fix the workflow |
| `latest.json` answers 404 | no stable release, or the newest release is a prerelease | publish a stable version |
| Update not offered | installed version is newer or equal, or the app is a `.deb` | compare versions; `.deb` updates need the `linux-x86_64-deb` key |
| `tag does not match tauri.conf.json` | version not bumped or tag on the wrong commit | delete the tag only if no release exists, fix, re-tag |

Rules that keep this safe:

- A version number is never reused, even after a failed release.
- A tag is never moved, and a published release is never edited into a different
  version.
- A prerelease tag (containing `-`) publishes a prerelease, which
  `releases/latest` ignores.

---

## 5. Signing

- Public key: `src-tauri/tauri.conf.json` (safe to publish; it verifies only).
- Private key: `~/.tauri/nodlith.key`, password in
  `~/.tauri/nodlith.key.password`.
- CI secrets: `TAURI_SIGNING_PRIVATE_KEY`,
  `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`.

Losing the private key means installed copies can no longer be updated. Keep an
offline copy.
