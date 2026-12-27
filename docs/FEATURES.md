# Features

| Capability | Verified desktop/virtual-display P0 evidence | Not in this increment |
|---|---|---|
| Windows runtime | Unsigned x64 NSIS package; WebView2 fixture render, same-origin navigation, popup check, install and uninstall observed on Windows 26H1 | Other Windows versions and signing |
| Linux package | Unsigned x86_64 `.deb`; build, install, WebKitGTK linkage, removal and SHA-256 verified on Ubuntu 24.04 | Debian distro matrix, AppImage and public distribution |
| Linux GUI runtime | Ubuntu 24.04 x86_64 under Xvfb; AT-SPI observed fixture and subframe indicators, same-origin navigation, home-page retention after cross-origin/popup attempts | Native desktop and Wayland; this is virtual X11, not native Linux desktop verification |
| Android | Not enabled or verified; no SDK/device available. Pinned Tauri lacks the popup handler the runtime relies on; pinned Wry sets `javaScriptCanOpenWindowsAutomatically = true` | All Android builds, installation, WebView rendering, and native popup/source-origin behavior; resolve and device-test popup policy first |
| Website trust boundary | One remote WebView and no capabilities or native commands; real-WebView2 refusal of native `set_title` from the main frame and subframes (debug build) | Remote subresource isolation, the same check on WebKitGTK or an installed package, arbitrary URL compatibility |
| Product scope | Controlled loopback fixture only | Public URL submission, metadata, login and media compatibility |

See [AGENTS.md](../AGENTS.md) for full product acceptance criteria.
