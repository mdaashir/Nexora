# Features

| Capability | Desktop P0 proof acceptance | Not in this increment |
|---|---|---|
| Application identity | Fixed Nexora proof identity per target, package version, and manifest schema version | User branding, icons, update continuity |
| Website | Controlled loopback fixture loaded directly in WebView2 or WebKitGTK; same-origin link works | Public URL submission, metadata, login and media compatibility |
| WebView | One remote WebView; no privileged controls or remote capabilities; reject cross-origin top-level navigation and popup requests | Native controls and platform adapters |
| Package | Unsigned Windows x64 NSIS installer or Linux x86_64 `.deb` with recorded SHA-256; verify install, launch, navigation and uninstall separately | Production signing, public distribution, AppImage, and other targets |
| Linux GUI check | Manual Ubuntu 24.04 x86_64 Xvfb smoke via AT-SPI; verify rendered fixture and navigation actions | Native desktop/Wayland compatibility, Debian distro matrix, real-user graphical session, and native IPC isolation |

See [AGENTS.md](../AGENTS.md) for full product acceptance criteria.
