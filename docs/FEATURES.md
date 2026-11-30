# Features

| Capability | Windows P0 proof acceptance | Not in this increment |
|---|---|---|
| Application identity | One fixed Nexora test identity, installer version, and schema version | User branding, icons, update continuity |
| Website | Controlled loopback fixture loaded directly in WebView2; same-origin link works | Public URL submission, metadata, login and media compatibility |
| WebView | One remote WebView; no privileged controls or remote capabilities; reject cross-origin top-level navigation and popup requests | Native controls and platform adapters |
| Package | Unsigned Windows x64 NSIS installer with recorded SHA-256; verify install, launch, navigation and uninstall separately | Production signing, public distribution, and any other OS/architecture |

See [AGENTS.md](../AGENTS.md) for full product acceptance criteria.
