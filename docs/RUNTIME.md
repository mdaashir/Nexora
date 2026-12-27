# Runtime

## Desktop P0 proofs

`apps/runtime/src-tauri` uses Tauri v2 and the system browser engine: WebView2 for the Windows x64 NSIS installer and WebKitGTK 4.1 for the Linux x86_64 Debian package. The fixture manifest is a trusted template input supplied at compile time, not an argument, user upload, or hosted build request. The runtime is independent of Nexora once installed. The fixture server represents the original website, so it must remain available for navigation.

The proof permits paths on `http://127.0.0.1:8765` and denies other top-level origins and all popup requests. There is no native toolbar, privileged local page, plugin, or registered app command. There is no claim of arbitrary site compatibility or containment of subresource requests within the original origin.

## Verification matrix

Whether the website can run native commands is checked in a real WebView2 by an opt-in test: see [SECURITY.md](SECURITY.md#real-webview2-ipc-boundary-test). No equivalent has been run on WebKitGTK.

See [PROGRESS.md](PROGRESS.md) for the Windows and Linux checks and their evidence. The Android proof is pending. macOS and iOS build, signing, provisioning, and distribution prerequisites still need verification. No public installers are supported.
