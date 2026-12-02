# Architecture

The verified host targets are Windows x64 and Linux x86_64. Linux package lifecycle and a virtual-X11 WebKitGTK smoke passed on GitHub-hosted Ubuntu 24.04; this is not native desktop, Wayland, or distro-matrix verification. Android is not enabled or verified. Its next feasibility step must resolve the unsupported Android popup hook described in [SECURITY.md](SECURITY.md) before packaging. The hosted frontend, API, durable queue, workers and artifact store specified in [AGENTS.md](../AGENTS.md) are not implemented.

```mermaid
flowchart LR
    M[Versioned fixture manifest] --> H[Local Tauri host]
    H -->|Creates and constrains| W[Unprivileged WebView2]
    W -->|Direct HTTP to fixture| S[Original controlled website]
```

The manifest is compiled into the runtime and checked before the WebView is created. The Tauri config does not instantiate a default WebView. The host defines no app commands or plugins; it does not install the default keyed invoke transport and ships no capabilities. Tauri bookkeeping internals are not themselves an authorization boundary. There is no trusted UI, so the proof does not establish isolation for future multi-WebView controls. See [runtime](RUNTIME.md) and [security](SECURITY.md).
