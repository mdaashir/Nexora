# Plan

## P0 first increment: Windows x64 runtime proof

Build one local-only, unsigned Tauri v2 installer from Nexora-owned inputs. The runtime embeds a versioned manifest for one deterministic loopback fixture, and renders it directly using WebView2. No public request, remote build service, hosted UI, credentials, or signing is involved.

1. Specify the runtime, manifest, and trust boundary before creating the workspace.
2. Build a Rust domain crate for the typed fixture manifest and a Windows Tauri host with one unprivileged remote WebView. Do not add a trusted controls WebView until controls are needed.
3. Test manifest validation and navigation policy with deterministic local cases. Build with a locked dependency graph, package the x64 NSIS installer, and record its SHA-256.
4. Install and launch the app with only the original fixture server running. Verify rendering and same-origin navigation; verify denied cross-origin transitions, new windows, and remote native permissions. Record what was actually observed and what could not be tested.

This increment is not all of P0. The Linux x86_64 package and Xvfb run are verified on the named Ubuntu runner, not on a native desktop or Debian. Android remains unverified: establish Android SDK/JDK/device prerequisites and meet the [Android popup/isolation gate](SECURITY.md#android-feasibility-gate) before enabling the target. Document macOS/iOS build, signing and distribution prerequisites in [PLATFORMS.md](PLATFORMS.md); native build/signing feasibility remains unverified until tested on an authorized macOS/Xcode host. The first URL-policy slice adds a syntax-only `SubmittedHttpUrl` domain type; it does not authorize fetching. The full [public URL validation security gate](SECURITY.md#future-public-url-validation-gate-p0), including DNS pinning and egress enforcement, remains required before any server-side request; a local proof exception must never transfer to it. P1–P4 retain the sequencing and acceptance criteria in [AGENTS.md](../AGENTS.md).

See [features](FEATURES.md), [architecture](ARCHITECTURE.md), [runtime](RUNTIME.md), and [security](SECURITY.md).
Use a pinned Tauri CLI and the `x86_64-pc-windows-msvc` target. No separate frontend build is needed for this proof.

## P0 second desktop increment: Linux x86_64 runtime proof

Reuse the typed fixture and external WebView host on Linux with system WebKitGTK. Keep Windows package identity and behavior unchanged. Use Linux-specific bundle settings for an unsigned `.deb`; AppImage, broad distro compatibility, and distribution remain out of scope.

Build with the pinned CLI and locked Cargo graph, record package metadata and SHA-256, then exercise install, rendering, navigation, popup and bridge indicators wherever the test environment supports them. Record each result and the desktop environment separately. Leave the original Debian environment unchanged.
