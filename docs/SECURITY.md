# Security

## Android feasibility gate

Do not enable Android packaging while popup handling and native WebView isolation are unresolved. The pinned Tauri 2.13.0 `WebviewWindowBuilder::on_new_window` callback is unsupported on Android/iOS, while Wry 0.58.2 sets `javaScriptCanOpenWindowsAutomatically = true` and its shipped Android `RustWebChromeClient` does not override `onCreateWindow`. Keep remote WebView content unable to open a second privileged/native surface; do not infer popup denial from top-level navigation callbacks.

Before calling Android feasible, inspect and test the exact pinned Wry/Tauri Android bridge on a named API-level emulator or device. A safe candidate must explicitly control `WebChromeClient.onCreateWindow` (deny by default unless a separately authorized, still-unprivileged external surface is deliberately designed), keep native bridge/capabilities absent from remote pages and subframes, and preserve per-navigation origin checks. Verify real user-gesture and scripted popup cases, `target=_blank`, redirects, same-origin navigation, the main frame and subframe attempting native IPC, and that failed popups cannot expose a privileged local page. Unit/mock ACL checks alone are insufficient: collect device log/UI evidence and test the actual WebView source-attribution boundary. Do not modify or replace upstream transitive Wry/Tao sources without a separately reviewed and maintained patch.

Current blocker and host prerequisites are tracked in [PROGRESS.md](PROGRESS.md). No Android implementation or runtime test is claimed until the supported SDK and device prerequisites are available and every boundary above passes.

## Windows P0 trust boundary

The template and bundled manifest are trusted build inputs. The website and its navigation requests are untrusted. Create only a remote WebView, register no app commands or plugins, ship no capability definitions, and omit the default keyed Tauri invoke transport. Tauri and WebView2 still provide internal plumbing, so a JavaScript presence check is only a regression indicator, not proof of backend authorization or a sandbox. Reject new windows and cross-origin top-level navigations at the native boundary. Do not use the top-level navigation policy as a subresource filter, authentication guarantee, or network sandbox. WebView2 may issue GET requests before [navigation cancellation](https://learn.microsoft.com/en-us/dotnet/api/microsoft.web.webview2.core.corewebview2navigationstartingeventargs.cancel) takes effect; this was observed for both a link and a redirect during the Windows smoke test. A future trusted controls WebView requires its own explicit origin and label scope, and fresh boundary tests.

The Windows IPC regression uses Tauri's mock runtime to verify command authorization with the shipped capability context and a separate local-only positive control. It does not test which source URL a real WebView2 frame supplies to Tauri. Test-only capability data lives outside the application's capability directory and is not added to release builds.

The fixed loopback HTTP origin is only for the development fixture. It must not enter a public URL validator or a distributed app. A future validator must deny non-public destinations, check every resolved endpoint and redirect, connect only to checked addresses while preserving TLS identity, enforce egress restrictions, and bound requests. This increment adds no server-side fetching.

The development package is unsigned and not intended for distribution. There are no signing keys, secret-bearing workers, storage credentials, or public endpoints in this increment. See [AGENTS.md](../AGENTS.md) for the remaining release gates.
