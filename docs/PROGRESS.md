# Progress

## 2026-11-30 — Windows x64 P0 proof

Branch: `feature/windows-runtime-proof`, based on the author-approved `AGENTS.md` baseline (`9523312`) on `main`. The Windows proof is for draft review while the IPC authorization gate remains open.

Workflow confirmed by the author: on future feature tasks, start from an updated `main` on a focused branch, commit task-owned changes in small logical steps, then push and open a PR after relevant checks. Use a draft when a required gate remains open, and leave merging to the author. The initial `main` push was a one-time bootstrap, not an exception for future feature work.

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

Next: finish the Windows IPC authorization gate before extending the proof to Linux and Android. Confirm whether the first PR should include the repository's initial baseline and obtain an author-approved license before distribution.
