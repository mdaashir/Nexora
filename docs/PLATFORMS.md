# Platform verification and prerequisites

This matrix records evidence, not product support promises. A platform is not marked supported until its target/architecture is explicitly built, installed on that platform, and smoke-tested against the controlled fixture. Package creation alone is not install/runtime evidence. All checks remain subject to the security gates in [AGENTS.md](../AGENTS.md) and [SECURITY.md](SECURITY.md).

## Verification status

| Target and environment | Evidence currently recorded | Status / limits |
|---|---|---|
| Windows x64, Windows 11 26H1 build 28020.3562, WebView2 159.0.4402.13 | Unsigned per-user NSIS installer built and installed; UI Automation observed fixture rendering, same-origin navigation/return, popup behavior, and bridge indicators. Recorded run/install details: [PROGRESS.md](PROGRESS.md#2026-11-30-windows-x64-p0-proof). | Development proof only. Unsigned; no Authenticode signing or release validation. Cross-origin navigation can issue GETs. A [real-WebView2 test](SECURITY.md#real-webview2-ipc-boundary-test) of a debug build saw native `set_title` refused to the website's main frame and subframes on WebView2 160.0.4443.35; the installed package was not tested this way. No other Windows versions or architectures verified. |
| Linux x86_64, GitHub-hosted Ubuntu 24.04 under Xvfb virtual X11 | Unsigned `.deb` built, installed and removed; WebKitGTK linkage and AT-SPI rendering/navigation/popup smoke passed. Evidence: [PROGRESS.md](PROGRESS.md#ubuntu-xvfb-webkitgtk-smoke-hosted-result-pending). | Evidence applies only to the named hosted virtual-X11 environment. Not native desktop, Wayland, Debian, another distro, AppImage, RPM, or a general compatibility claim. Package is unsigned. |
| Android, intended Linux worker/device | No Android Studio/JDK/SDK/NDK, emulator, or attached device was available during the probe; no Android target was built or installed. See [Android feasibility status](PROGRESS.md#android-p0-feasibility-blocked-before-implementation) and [popup/isolation gate](SECURITY.md#android-feasibility-gate). | Disabled and unverified. Resolve the pinned Tauri/Wry popup-denial and remote WebView isolation gap first; then provision a supported SDK and physical device/emulator and run installation and fixture smoke tests. |
| macOS, intended macOS worker | No macOS host, Xcode, `xcodebuild`, codesigning, or notarization test has been run in this project. | Build and sign only on an authorized macOS host. Verify the exact target architecture, minimum OS, `.app`/`.dmg`, Developer ID signing, hardened runtime, notarization and install/launch smoke. No macOS support claim. |
| iOS, intended macOS/Xcode worker | No Xcode/iOS SDK, provisioning, signing, device, IPA, or TestFlight/App Store workflow has been tested. | Unverified and distribution-constrained. A native `.ipa` requires a valid signing/provisioning profile and an authorized distribution route. App Store, TestFlight, ad hoc, enterprise and regional alternatives have different eligibility and review. There is no general arbitrary-IPA install path. Any browser/Home Screen fallback is a separate, clearly labeled feature and is not a Nexora native app. |

## Apple build, signing, and distribution prerequisites

These are planning prerequisites from Apple documentation, not verified Nexora build steps. No Xcode project, Apple signing identity, provisioning profile, macOS notarization, iOS package, or Apple-device smoke test has been run.

### macOS

- Build on an authorized macOS host with a compatible Xcode/Command Line Tools installation; record the Xcode version, macOS deployment target, architecture and produced `.app`/`.dmg`.
- Local development signing, Developer ID distribution signing, and Mac App Store signing are distinct. Ordinary direct distribution requires an appropriately authorized Developer ID identity, hardened-runtime configuration, notarization submission, and staple/assessment checks where applicable. A local unsigned development artifact is not a trusted public installer.
- Keep signing identities and notarization credentials in an approved protected signing environment; do not upload them to the hosted form, source tree, or untrusted build workers.
- Sources: [Apple Developer ID certificates](https://developer.apple.com/help/account/manage-certificates/create-a-developer-id-certificate/), [Apple notarization guidance](https://developer.apple.com/documentation/security/notarizing_macos_software_before_distribution).

### iOS

- Build on an authorized macOS/Xcode host with the matching iOS SDK. Device testing requires a compatible physical device and development provisioning; distribution profiles and entitlements depend on the selected Apple distribution method.
- App Store Connect/TestFlight, ad hoc, enterprise, and regional alternative distribution have distinct enrollment, signing, eligibility, review, and installation rules. A signed `.ipa` is not universally installable; do not claim arbitrary sideloading. Do not collect raw Apple credentials through a public form.
- A Safari Home Screen web app is a browser fallback, not a branded Nexora native app or an `.ipa`; document it separately and only claim tested site/device behavior.
- Sources: [Apple development provisioning profiles](https://developer.apple.com/help/account/manage-profiles/create-a-development-provisioning-profile/), [App Store provisioning profiles](https://developer.apple.com/help/account/manage-profiles/create-an-app-store-provisioning-profile/), [TestFlight overview](https://developer.apple.com/help/app-store-connect/test-a-beta-version/testflight-overview/).

## Required build and release prerequisites

- Record OS version, target triple, architecture, SDK/toolchain versions, package format, signing state and artifact SHA-256 for every run.
- Use native platform workers: Windows for Windows; Linux for Linux/Android; macOS with Xcode for macOS/iOS. Do not infer cross-platform readiness from a successful cross-compile or CI package.
- Windows trusted distribution requires authorized Authenticode signing and a fresh install/launch test. The existing Windows artifact is explicitly unsigned.
- Linux package verification and Xvfb smoke do not establish native display-server, Wayland, distro/GLIBC, or WebKitGTK compatibility. Verify each claimed distro/architecture separately; document WebKitGTK and minimum OS requirements. Sign packages only through an authorized release process.
- macOS public distribution requires Developer ID signing and notarization for ordinary distribution, in addition to native install/launch verification. Keep signing identities and credentials out of public forms, source and untrusted workers.
- iOS requires a macOS/Xcode build and a valid provisioning/signing/distribution path. Do not label unsigned output installable, collect raw Apple credentials through a public form, or describe Home Screen web apps as native IPA builds.
- Keep bundle identifiers and signing continuity stable if updates are later implemented. Do not sign as the original website owner or impersonate a third-party service.
- Do not claim broad WebView behavior from the loopback fixture: authentication, media/DRM, downloads, permissions, popup/source attribution, native IPC isolation and original-site compatibility require separate authorized tests.

## Local environment note

At the time this matrix was written, the development host was Windows and did not have Xcode, `xcodebuild`, Android Studio, Java, or Android SDK tools. `adb` alone does not establish that an Android SDK or device is available. These local absences are prerequisites for future tests, not evidence that those platforms cannot be supported elsewhere.

See [plan](PLAN.md), [architecture](ARCHITECTURE.md), [runtime](RUNTIME.md), and [progress/evidence](PROGRESS.md) for current scope and recorded test results.
