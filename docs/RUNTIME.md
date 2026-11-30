# Runtime

## Windows P0 proof

`apps/runtime/src-tauri` packages a single unsigned x64 Windows executable with Tauri v2 and system WebView2. The fixture manifest is a trusted template input supplied at compile time, not an argument, user upload, or hosted build request. The runtime is independent of Nexora once installed. The fixture server represents the original website, so it must remain available for navigation.

The proof permits paths on `http://127.0.0.1:8765` and denies other top-level origins and all popup requests. There is no native toolbar, privileged local page, plugin, or registered app command. There is no claim of arbitrary site compatibility or containment of subresource requests within the original origin.

## Verification matrix

See [PROGRESS.md](PROGRESS.md) for the Windows checks and their evidence. Linux and Android proofs are pending. macOS and iOS build, signing, provisioning, and distribution prerequisites still need verification. No public installers are supported.
