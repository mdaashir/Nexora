# Features

| Capability | Verified desktop/virtual-display P0 evidence | Not in this increment |
|---|---|---|
| Windows runtime | Unsigned x64 NSIS package; WebView2 fixture render, same-origin navigation, popup check, install and uninstall observed on Windows 26H1 | Other Windows versions and signing |
| Linux package | Unsigned x86_64 `.deb`; build, install, WebKitGTK linkage, removal and SHA-256 verified on Ubuntu 24.04 | Debian distro matrix, AppImage and public distribution |
| Linux GUI runtime | Ubuntu 24.04 x86_64 under Xvfb; AT-SPI observed fixture and subframe indicators, same-origin navigation, home-page retention after cross-origin/popup attempts | Native desktop and Wayland; this is virtual X11, not native Linux desktop verification |
| Android | Not enabled or verified; Android Studio/JDK/SDK/device unavailable, and the pinned Tauri `on_new_window` hook is unsupported on Android | All Android builds, installation, WebView rendering and popup denial; resolve native popup policy first |
| Website trust boundary | One remote WebView and no capabilities or native commands | Remote subresource isolation, actual frame-to-native IPC authorization, arbitrary URL compatibility |
| Product scope | Controlled loopback fixture only | Public URL submission, metadata, login and media compatibility |

See [AGENTS.md](../AGENTS.md) for full product acceptance criteria.
