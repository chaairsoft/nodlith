# Security Policy

## Supported versions

Nodlith is pre-1.0. Security fixes land on the latest release.

| Version | Supported |
| --- | --- |
| 0.1.x | Yes |
| Older | No |

## Reporting a vulnerability

**Do not open a public issue for a security problem.**

Use GitHub's private vulnerability reporting:

1. Open the repository's **Security** tab.
2. Choose **Report a vulnerability**.
3. Describe the issue with version, OS, and reproduction steps.

If that is unavailable, contact the maintainers privately through the
repository owner's GitHub profile.

Please include:

- Nodlith version and how it was installed (`.deb`, NSIS, portable);
- operating system and WebView version (WebKitGTK or WebView2);
- the smallest note or vault layout that reproduces the issue;
- the impact you believe it has;
- logs with note content and personal paths removed.

We aim to acknowledge reports within seven days and to agree on a disclosure
timeline with you. There is no bug bounty.

## Threat model

Nodlith treats note content as **untrusted input** and keeps everything inside
the opened vault. The areas that matter most:

| Area | Guarantee |
| --- | --- |
| Path commands | Canonicalized and verified inside the vault; symlinks rejected on mutation |
| Markdown preview | HTML disabled; unknown URL schemes blocked before the opener |
| External links | Limited to `http`, `https`, `mailto`, and `tel` by the opener capability |
| Vault media | `read_media` refuses paths outside the vault and files above 32 MB |
| Settings | Stored in the platform config directory; not executable |
| Network | The app makes no background requests and has no telemetry |

Out of scope:

- an attacker with local access to the user's account or filesystem;
- vulnerabilities in the OS WebView itself (report those upstream);
- a malicious vault that the user deliberately opens alongside untrusted
  binaries they also run;
- denial of service from a vault the size limits already reject (20,000 notes,
  2 MB previews).

## Release signing

Auto-updates are signed with a minisign key pair.

- The **public** key lives in `src-tauri/tauri.conf.json`. It is not a secret:
  it only verifies signatures, and publishing it is what makes verification
  possible.
- The **private** key never enters the repository. It is stored offline at
  `~/.tauri/nodlith.key` and, for CI, as the `TAURI_SIGNING_PRIVATE_KEY` and
  `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` GitHub Actions secrets.

An update is installed only when its signature verifies against that public key,
so compromising the release hosting is not enough to push a malicious build.

Key rotation is deliberately rare. An installed copy trusts only the key it was
built with, so replacing the key requires shipping a transitional release signed
with the old one. Please do not report the public key as a leak; report a
**private** key exposure immediately and privately.

## Safe harbor

Good-faith security research is welcome. Do not access other people's data, do
not run destructive tests on shared machines, and give us reasonable time to fix
the issue before publishing details. We will not pursue legal action for
research that follows this policy.
