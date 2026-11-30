# Security

## Windows P0 trust boundary

The template and bundled manifest are trusted build inputs. The website and its navigation requests are untrusted. Create only a remote WebView, register no app commands or plugins, ship no capability definitions, and omit the default keyed Tauri invoke transport. Tauri and WebView2 still provide internal plumbing, so a JavaScript presence check is only a regression indicator, not proof of backend authorization or a sandbox. Reject new windows and cross-origin top-level navigations at the native boundary. Do not use the top-level navigation policy as a subresource filter, authentication guarantee, or network sandbox. WebView2 may issue GET requests before [navigation cancellation](https://learn.microsoft.com/en-us/dotnet/api/microsoft.web.webview2.core.corewebview2navigationstartingeventargs.cancel) takes effect; this was observed for both a link and a redirect during the Windows smoke test. A future trusted controls WebView requires its own explicit origin and label scope, and fresh boundary tests.

The Windows IPC regression uses Tauri's mock runtime to verify command authorization with the shipped capability context and a separate local-only positive control. It does not test which source URL a real WebView2 frame supplies to Tauri. Test-only capability data lives outside the application's capability directory and is not added to release builds.

The fixed loopback HTTP origin is only for the development fixture. It must not enter a public URL validator or a distributed app. A future validator must deny non-public destinations, check every resolved endpoint and redirect, connect only to checked addresses while preserving TLS identity, enforce egress restrictions, and bound requests. This increment adds no server-side fetching.

The development package is unsigned and not intended for distribution. There are no signing keys, secret-bearing workers, storage credentials, or public endpoints in this increment. See [AGENTS.md](../AGENTS.md) for the remaining release gates.
