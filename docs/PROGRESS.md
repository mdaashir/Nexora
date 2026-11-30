# Progress

## 2026-11-30 — Windows x64 P0 proof

The Windows proof was merged in [PR #1](https://github.com/mdaashir/Nexora/pull/1). Follow [AGENTS.md](../AGENTS.md) for subsequent work: normal PRs, open gates disclosed, and merges performed by the author.

Implemented: the initial P0 specifications, a typed and versioned Rust fixture manifest, an external Tauri v2 WebView2 window without app commands, plugins, or capabilities, and a local site for reproducible link, redirect, popup, and bridge checks.

| Check | Evidence |
|---|---|
| Rust formatting | `cargo fmt --all -- --check` passed |
| Rust lint | `cargo clippy --workspace --all-targets --locked -- -D warnings` passed |
| Rust tests | `cargo test --workspace --locked`: four domain tests passed; Windows runtime target compiled |
| Package | Pinned Tauri CLI 2.13.0 built the locked x64 per-user NSIS installer, `Nexora Windows Proof_0.1.0_x64-setup.exe` (~1.71 MiB). Authenticode reported `NotSigned` |
| Installer SHA-256 | `18FB231F4C58721B15A2DE51600A3935B56E289CB391EA45E50601B1B03DEC40` for this specific build, not a promise of reproducibility |
| Install, launch, rendering | Fresh per-user install; installed executable opened `Nexora Windows Proof`. Windows UI Automation observed the fixture home and subframe. Only the original fixture server was required |
| Same-origin navigation | UI Automation invoked the link; `/next` rendered, then the return link restored the home page |
| Cross-origin navigation | Home stayed visible after the cross-origin link and the cross-origin redirect. Both destinations received a GET; the stricter no-network-request assertion failed and is not a supported guarantee |
| Popup | One app window remained; the same-origin popup target received no request |
| Native bridge indicators | Main frame reported no global Tauri API or default invoke transport; same-origin subframe reported no default invoke transport. Native IPC authorization was not independently exercised |
| Uninstall | The proof window closed; the uninstaller exited successfully and removed the installed executable |

Environment: Windows x64 26H1 build `28020.3562`, WebView2 `159.0.4402.13`, Rust `1.100.1`. This is development evidence only. No other Windows versions or architectures, native IPC denial matrix, signing, or other platforms were verified. pnpm and PostgreSQL checks do not apply yet because there is no frontend or database workspace.

## 2026-11-30 — Windows IPC authorization regression

Branch: `test/windows-ipc-authorization`. Two Windows integration tests exercise the pinned Tauri native command authorization path via `MockRuntime`, using `core:app:allow-name` as a read-only positive control. The trusted local origin and label together allow the command. Remote origin, the fixture's frame URL, and a mismatched label are denied; the shipped context also denies the command. The frame case checks the supplied source URL, not actual frame-to-host dispatch in WebView2.

- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, and `cargo test --workspace --locked` passed (six tests).
- `cargo tree -p nexora-runtime --locked -e features,no-dev -i tauri` confirmed neither `test` nor `dynamic-acl` is enabled in the production dependency graph.
- Rebuilt the unsigned x64 NSIS installer; SHA-256 `3071C641261CA5FF211917E24A7CF30FF101A3B5D60BB8229951F8C1E3094A8B`. The initial smoke installed, launched, and uninstalled the package, but did not observe fixture rendering. Follow-up requests received empty HTTP responses from both the fixture and Python's standard HTTP server on the same loopback port. Root cause not established. PR #1 remains the evidence for real WebView2 navigation and bridge indicators.

The native ACL regression does not independently verify WebView2 source attribution or isolation.

## 2026-11-30 — Windows WebView2 smoke repeat

Branch: `test/windows-webview2-smoke`, based on `ec84179` (merged [PR #2](https://github.com/mdaashir/Nexora/pull/2)). No runtime or fixture code changed.

- Found two leftover fixture processes simultaneously listening on both loopback ports. After stopping only those processes, the unchanged fixture under Python 3.12.16 returned the expected home, next and frame pages, a `302` to the alternate origin, and a `200` from that origin. This resolved the failure on this host. The README now documents the HTTP readiness check and listener diagnosis. Both ports were released after the smoke.
- `cargo test --workspace --locked` passed all six tests. The pinned Tauri CLI 2.13.0 rebuilt the unsigned x64 NSIS installer. SHA-256: `345807E698CFA932244912A36EE72636ED17B4DD49CEF233AC40BAAD68865991`.
- Fresh per-user install and Windows UI Automation confirmed fixture rendering with no Nexora service, same-origin navigation and return, and no page replacement after the cross-origin link or redirect. Both cross-origin destinations still received GETs. The main page and subframe reported no default invoke transport.
- The first popup assertion counted a second top-level UI Automation element. A clean repeat found the same two handles before and after clicking: the Tauri app window and Tao's `Thread Event Target` helper. No new window or popup destination request appeared. Both temporary installations were removed successfully.

Next: propose the Linux native runtime feasibility proof after review and merge. Actual WebView2 frame-to-native IPC source attribution, Android feasibility, and license approval remain open; do not claim full P0 or public distribution readiness.
