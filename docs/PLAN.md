# Plan

## P0 first increment: Windows x64 runtime proof

Build one local-only, unsigned Tauri v2 installer from Nexora-owned inputs. The runtime embeds a versioned manifest for one deterministic loopback fixture, and renders it directly using WebView2. No public request, remote build service, hosted UI, credentials, or signing is involved.

1. Specify the runtime, manifest, and trust boundary before creating the workspace.
2. Build a Rust domain crate for the typed fixture manifest and a Windows Tauri host with one unprivileged remote WebView. Do not add a trusted controls WebView until controls are needed.
3. Test manifest validation and navigation policy with deterministic local cases. Build with a locked dependency graph, package the x64 NSIS installer, and record its SHA-256.
4. Install and launch the app with only the original fixture server running. Verify rendering and same-origin navigation; verify denied cross-origin transitions, new windows, and remote native permissions. Record what was actually observed and what could not be tested.

This increment is not all of P0. Next, complete any outstanding Windows verification, then prove Linux and Android separately and document macOS/iOS prerequisites. A separate approved increment adds the public URL validator and its mandatory network safety controls; a local proof exception must never transfer to it. P1–P4 retain the sequencing and acceptance criteria in [AGENTS.md](../AGENTS.md).

See [features](FEATURES.md), [architecture](ARCHITECTURE.md), [runtime](RUNTIME.md), and [security](SECURITY.md).
Use a pinned Tauri CLI and the `x86_64-pc-windows-msvc` target. No separate frontend build is needed for this proof.
