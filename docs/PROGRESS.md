# Progress

## 2026-11-30 — Windows x64 P0 proof

The Windows proof was merged in [PR #1](https://github.com/mdaashir/Nexora/pull/1). Follow [AGENTS.md](../AGENTS.md) for subsequent work: normal PRs, open gates disclosed, and merges performed by the author.

Implemented: the initial P0 specifications, a typed and versioned Rust fixture manifest, an external Tauri v2 WebView2 window without app commands, plugins, or capabilities, and a local site for reproducible link, redirect, popup, and bridge checks.

| Check | Evidence |
|---|---|
| Rust formatting | `cargo fmt --all -- --check` passed |
| Rust lint | `cargo clippy --workspace --all-targets --locked -- -D warnings` passed |
| Rust tests | `cargo test --workspace --locked`: four domain tests passed; Windows runtime target compiled |
| Package | Pinned Tauri CLI 2.13.0 built the locked x64 per-user NSIS installer, `Nexora Windows Proof_0.1.0_x64-setup.exe` (~1.71 MiB). Authenticode reported `NotSigned` |
| Installer SHA-256 | `18FB231F4C58721B15A2DE51600A3935B56E289CB391EA45E50601B1B03DEC40` for this specific build, not a promise of reproducibility |
| Install, launch, rendering | Fresh per-user install; installed executable opened `Nexora Windows Proof`. Windows UI Automation observed the fixture home and subframe. Only the original fixture server was required |
| Same-origin navigation | UI Automation invoked the link; `/next` rendered, then the return link restored the home page |
| Cross-origin navigation | Home stayed visible after the cross-origin link and the cross-origin redirect. Both destinations received a GET; the stricter no-network-request assertion failed and is not a supported guarantee |
| Popup | One app window remained; the same-origin popup target received no request |
| Native bridge indicators | Main frame reported no global Tauri API or default invoke transport; same-origin subframe reported no default invoke transport. Native IPC authorization was not independently exercised |
| Uninstall | The proof window closed; the uninstaller exited successfully and removed the installed executable |

Environment: Windows x64 26H1 build `28020.3562`, WebView2 `159.0.4402.13`, Rust `1.100.1`. This is development evidence only. No other Windows versions or architectures, native IPC denial matrix, signing, or other platforms were verified. pnpm and PostgreSQL checks do not apply yet because there is no frontend or database workspace.

## 2026-11-30 — Windows IPC authorization regression

Branch: `test/windows-ipc-authorization`. Two Windows integration tests exercise the pinned Tauri native command authorization path via `MockRuntime`, using `core:app:allow-name` as a read-only positive control. The trusted local origin and label together allow the command. Remote origin, the fixture's frame URL, and a mismatched label are denied; the shipped context also denies the command. The frame case checks the supplied source URL, not actual frame-to-host dispatch in WebView2.

- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, and `cargo test --workspace --locked` passed (six tests).
- `cargo tree -p nexora-runtime --locked -e features,no-dev -i tauri` confirmed neither `test` nor `dynamic-acl` is enabled in the production dependency graph.
- Rebuilt the unsigned x64 NSIS installer; SHA-256 `3071C641261CA5FF211917E24A7CF30FF101A3B5D60BB8229951F8C1E3094A8B`. The initial smoke installed, launched, and uninstalled the package, but did not observe fixture rendering. Follow-up requests received empty HTTP responses from both the fixture and Python's standard HTTP server on the same loopback port. Root cause not established. PR #1 remains the evidence for real WebView2 navigation and bridge indicators.

The native ACL regression does not independently verify WebView2 source attribution or isolation.

## 2026-11-30 — Windows WebView2 smoke repeat

Branch: `test/windows-webview2-smoke`, based on `ec84179` (merged [PR #2](https://github.com/mdaashir/Nexora/pull/2)). No runtime or fixture code changed.

- Found two leftover fixture processes simultaneously listening on both loopback ports. After stopping only those processes, the unchanged fixture under Python 3.12.16 returned the expected home, next and frame pages, a `302` to the alternate origin, and a `200` from that origin. This resolved the failure on this host. The README now documents the HTTP readiness check and listener diagnosis. Both ports were released after the smoke.
- `cargo test --workspace --locked` passed all six tests. The pinned Tauri CLI 2.13.0 rebuilt the unsigned x64 NSIS installer. SHA-256: `345807E698CFA932244912A36EE72636ED17B4DD49CEF233AC40BAAD68865991`.
- Fresh per-user install and Windows UI Automation confirmed fixture rendering with no Nexora service, same-origin navigation and return, and no page replacement after the cross-origin link or redirect. Both cross-origin destinations still received GETs. The main page and subframe reported no default invoke transport.
- The first popup assertion counted a second top-level UI Automation element. A clean repeat found the same two handles before and after clicking: the Tauri app window and Tao's `Thread Event Target` helper. No new window or popup destination request appeared. Both temporary installations were removed successfully.

Actual WebView2 frame-to-native IPC source attribution remains open.

## Linux x86_64 runtime proof — implementation, verification pending

Branch: `feature/linux-runtime-proof`, based on `4273487` (merged PR #3). The shared desktop host now has a Linux target and a Linux-specific WebKitGTK `.deb` configuration. The Windows title and bundle identity remain unchanged. No new native commands or capabilities were added.

| Check | Result |
|---|---|
| Windows regression | `cargo fmt --all -- --check`, locked workspace Clippy with `-D warnings`, and locked workspace tests passed (six tests). No fresh Windows installer smoke in this increment. |
| Linux toolchain | Attempted in a disposable Debian 13.7 x86_64 copy. Official Debian package downloads did not finish; Rust 1.100.1 downloads encountered connection resets and timeouts. |
| Linux build and package | Not run: prerequisites did not complete. No `.deb` or SHA-256 was produced. |
| Linux install and desktop smoke | Not run: no package available. No claim about WebKitGTK rendering, navigation, or native IPC behavior. |
| Environment cleanup | Removed the disposable distro and its temporary storage. The original Debian and `kiri` distros remained registered and stopped. No prerequisites were installed in either. |

## Ubuntu Linux package workflow — first run and fix

After PR #5 merged, workflow run [46483633375](https://github.com/mdaashir/Nexora/actions/runs/46483633375) ran on GitHub-hosted Ubuntu 24.04 x86_64. Prerequisite installation, `cargo fmt`, locked Clippy, and all six locked tests passed. Tauri built an unsigned 2.72 MiB package, `Nexora Linux Proof_0.1.0_amd64.deb`, and downloaded and hash-validated its GStreamer asset.

The initial run's package-verification assumptions failed before installation. The follow-up in [PR #7](https://github.com/mdaashir/Nexora/pull/7) fixed the archive executable path, and [PR #8](https://github.com/mdaashir/Nexora/pull/8) added package metadata and SHA-256 to the workflow summary.

The successful checksum-reporting run was [46552096104](https://github.com/mdaashir/Nexora/actions/runs/46552096104), on GitHub-hosted Ubuntu 24.04 x86_64:

| Check | Result |
|---|---|
| Locked Rust formatting, Clippy, and tests | Passed (six tests) |
| Unsigned Debian build | Passed; `Nexora Linux Proof_0.1.0_amd64.deb`, 2.72 MiB |
| Package metadata | `nexora-linux-proof`, version `0.1.0`, architecture `amd64`, installed size `10,773` KiB |
| SHA-256 | `0b9d2f8662a5faa747494acbb664e386c95c61465a34ac4eefd79c5a88e753ed` |
| Install, WebKitGTK linkage, removal | Passed on the Ubuntu runner; `libwebkit2gtk-4.1.so.0` resolved |
| Graphical launch, rendering, and navigation | Not tested; the job has no GUI smoke |

This verifies building and installing the package on the named Ubuntu runner; it does not establish general Debian compatibility or browser rendering.

## Linux graphical WebKitGTK smoke — blocked

Branch: `test/linux-webkitgtk-smoke`, based on merged `be8ab20` (PR #9). The original Debian 13 WSL2 installation already exposes WSLg (`DISPLAY=:0`, `WAYLAND_DISPLAY=wayland-0`) but lacks WebKitGTK build prerequisites. To avoid changing the user's distro as requested, a disposable Debian export/import was attempted. Export completed, but WSL left the imported `NexoraLinuxGuiProof` distro stuck in `Installing`; it could not be invoked or unregistered normally. After `wsl --shutdown`, the disposable distro unregistered successfully and its temporary files were removed. The original `Debian` and `kiri` registrations remain present and stopped; no packages were installed into either.

## Linux graphical WebKitGTK smoke — environment unavailable

After PR #10 merged, rechecked GUI availability and retried the smoke on branch `test/linux-webkitgtk-smoke-2`, based on `eb33dab`. The original Debian distro exposes WSLg (`DISPLAY=:0`, `WAYLAND_DISPLAY=wayland-0`) but still has no WebKitGTK development packages or local Docker engine. To honor the request to restore Debian after any temporary provisioning, no packages were added to it.

A fresh WSL export completed, but WSL left the disposable `NexoraLinuxGuiProof` import in `Installing` and rejected shell execution. `wsl --shutdown` removed it from the distro list, so no app was installed or launched. Removed the attempt's temporary archive and directory; confirmed the original `Debian` and `kiri` distros remain registered and stopped.

No `.deb` was installed into a GUI session. Rendering, navigation, popup handling, and WebKitGTK bridge indicators are **not tested**. The package lifecycle is independently verified by Ubuntu run [46552096104](https://github.com/mdaashir/Nexora/actions/runs/46552096104).

## Ubuntu Xvfb WebKitGTK smoke — hosted result pending

On branch `test/linux-xvfb-webkitgtk-smoke`, added the manually dispatched **Linux WebKitGTK smoke** workflow. It reuses the locked package build/install/linkage job and conditionally installs Xvfb, D-Bus, AT-SPI, and `python3-pyatspi`. Its separate Python harness inspects rendered headings and bridge indicators, activates the fixture's real links through AT-SPI, checks page retention and app window count after canceled cross-origin navigation and popup, and records fixture requests. A passing Ubuntu Xvfb run would only verify that named virtual-X11 environment; it would not imply native-desktop/Wayland support or native IPC isolation.

The user merged PR #12; before running the smoke, a runner setup failure was fixed in commit `02218d7` (committed directly to `main` by mistake; author was notified). Hosted run [46720231226](https://github.com/mdaashir/Nexora/actions/runs/46720231226) used source `02218d7` on GitHub-hosted Ubuntu 24.04 x86_64 under Xvfb:

| Check | Result |
|---|---|
| Locked Rust format, Clippy, tests | Passed (six tests) |
| Unsigned package | Built and installed: `nexora-linux-proof` 0.1.0, amd64, 2.72 MiB |
| Package SHA-256 | `b5a1fa2896079d9d8c86f6e2325bbf21883ba57fadc94b94d78cdb9d6977a0f4` |
| Installed WebKitGTK linkage | `libwebkit2gtk-4.1.so.0` resolved |
| GUI render via AT-SPI | Main fixture heading, main-frame bridge indicator, and subframe bridge indicator rendered |
| Same-origin navigation | Next page rendered and return navigation restored home |
| Cross-origin link and redirect | Home remained rendered; redirect request appeared in fixture log. This does not mean network traffic is blocked |
| Popup | Home remained rendered, window count did not increase, popup target request absent |
| Cleanup | Temporary fixture/app processes stopped and package removal passed |

WebKit emitted a non-fatal Xvfb DRI3 acceleration warning. The test passed on an Ubuntu virtual X11 display only; native desktop/Wayland compatibility and native frame-to-IPC authorization remain unverified. The original Debian distro was not changed.

Locally, the smoke script compiled with `py_compile`, embedded workflow Bash passed `bash -n`, actionlint 1.7.12 passed both workflows, and workspace formatting, six tests, and Clippy passed.

## Android P0 feasibility — blocked before implementation

Branch: `feature/android-runtime-proof`, based on merged `772be1b` (PR #13). The probe found no Android Studio/JDK, Android SDK/NDK, `ANDROID_HOME`/`ANDROID_SDK_ROOT`, emulator AVD, or attached device (`adb devices -l` is empty). Tauri's [official v2 prerequisites](https://v2.tauri.app/start/prerequisites/) require Android Studio/JDK and Android SDK configuration. No Android target, build, package, installation or device smoke was attempted.

Security finding from the pinned Tauri 2.13.0 API: `WebviewWindowBuilder::on_new_window` is explicitly documented as unsupported on Android/iOS ([pinned source, lines 271–319](https://github.com/tauri-apps/tauri/blob/tauri-v2.13.0/crates/tauri/src/webview/webview_window.rs#L271-L319); local dependency source `tauri-2.13.0/src/webview/webview_window.rs`). The shared runtime currently relies on this callback to deny popups. Pinned Wry 0.58.2's Android [`RustWebChromeClient`](https://github.com/tauri-apps/wry/blob/wry-v0.58.2/src/android/kotlin/RustWebChromeClient.kt) has no `onCreateWindow` override, while [`RustWebView`](https://github.com/tauri-apps/wry/blob/wry-v0.58.2/src/android/kotlin/RustWebView.kt#L15-L31) sets `javaScriptCanOpenWindowsAutomatically = true`. The navigation handler exists on Android, but that does not establish popup denial, subframe source attribution, permission behavior, redirects, or runtime IPC isolation. No emulator/device was available to test these observations. Do not enable/label Android support until popup behavior and the native trust boundary are handled and verified on a device.

Next: provision an authorized Android SDK/JDK and an emulator or physical test device. Meet the [Android popup/isolation gate](SECURITY.md#android-feasibility-gate) against the pinned Tauri/Wry WebView implementation before adding the Android target. Then build, install, render the controlled fixture, test same-origin and cross-origin navigation, popups, bridge indicators, and cleanup; record the exact Android API level and device. Android feasibility and license approval remain pending.

## Public URL parser and destination preflight — fetching security gate remains open

`SubmittedHttpUrl` and the pure `FetchPolicy` are implemented in `crates/domain`. The policy enforces the approved HTTP:80/HTTPS:443 pairing, returns `RequiresDnsValidation` for DNS names, rejects selected IPv4/IPv6 non-global literals (including WHATWG-normalized shorthand/octal/hex/integer IPv4 and IPv4-mapped IPv6), and classifies a caller-supplied DNS answer set. Empty and mixed/non-global answer sets are denied; all-candidate sets return `ConnectionCandidatesRequired`, not connection authorization. Literal positives return `LiteralAddressCandidate` only. The literal-address candidate table was re-audited against the official IANA IPv4/IPv6 special-purpose CSVs on 2026-12-10. Merged [PR #56](https://github.com/mdaashir/Nexora/pull/56) denies `192.0.0.0/24` and `2001::/23` by default, restoring only entries explicitly marked `Globally Reachable=True`; `192.88.99.0/24` is denied because reachability is unspecified. Boundary and DNS-answer tests cover these parent blocks, exceptions, and neighboring denied values. `cargo test --workspace --locked` passes 18 domain and two Windows IPC tests. The table remains a dated manual snapshot without automated freshness; it is a candidate classifier only, not connection authorization or SSRF protection. It performs no DNS lookup or network I/O; public fetching remains disabled.

Tests exercise scheme/port pairing, special-range boundaries, numeric IPv4 spellings, mapped/NAT64/Teredo/6to4 exclusions, mixed/empty and mixed-family DNS answer sets, hostname-only DNS-answer evaluation, and candidate outcomes. Formatting, all 18 workspace tests, and Clippy with `-D warnings` passed in PR #23. The pure policy performs no DNS lookup, connection, redirect, proxy processing, or egress enforcement. It is not SSRF protection. `SubmittedHttpUrl`/`FetchPolicy` must not enable fetching; approved port/direct-route decisions and implementation phases are in [ADR 0002](adr/0002-ssrf-validation-implementation-blueprint.md).

## Pinned transport selection — proposed prototype, no network implementation

PR #24 contains the proposed local-fixture transport prototype plan. During publication, a branch-name mix-up also created the remote ref `docs/transport-proof-requirements` at the unchanged `main` commit `80ad28b`; `main` itself was not changed. Delete that redundant remote ref after reviewing PR #24.

After ADR #21 was merged, the exact Reqwest 0.12.28 source/API was inspected locally: it offers redirect policy, `no_proxy`, resolver overrides, a custom DNS resolver, and a connector layer; its rustls connection path derives SNI/server-name from the request URI while connecting via a separate connector. These API observations do **not** prove that the configured DNS override alone pins the actual socket, preserves all wire-level properties, or prevents proxy bypass. HTTPS docs/source verification was partly unavailable due TLS/registry network failures, so the transport is not selected.

ADR 0003 remains a disposable local-fixture prototype only; it adds no production URL endpoint or metadata fetcher. The Windows-host ESET interception remains documented above and was not bypassed. The latest nine-test Docker run below is loopback-only evidence, not worker egress verification, a public-network test, or authorization to fetch URLs. Reqwest's `remote_addr()` is observed after a response, so pre-send peer mismatch rejection remains an open architecture gate in ADR 0002 and proposed ADR 0004. Reqwest 0.12.28's public connector layer wraps sealed connector types, and the repository has no API/worker fetch boundary; do not add fetching to the Tauri runtime. Pinned-source review of Reqwest 0.12.28 and stable 0.13.5 confirms both connector layers wrap private request/connection types and expose no supported pre-send peer hook; `Response::remote_addr()` is post-response. The 0.13.5 MSRV (1.85) is compatible with workspace Rust 1.92, but a version bump alone does not resolve peer enforcement. A bounded search of recent official Reqwest issues/commits found no matching hook/discussion; the search was not exhaustive. With author authorization, the proposed API contract was submitted as [Reqwest issue #3158](https://github.com/seanmonstar/reqwest/issues/3158); it is awaiting upstream response. No private/unsafe workaround is acceptable. The contract is documented in [ADR 0005](adr/0005-reqwest-pre-send-peer-hook-proposal.md). No implementation, stack deviation, or public fetching is authorized pending upstream response and the complete ADR 0002 gates. The prototype dependencies remain isolated from the production workspace.

## Platform and connector resumption gate — 2026-12-04

PR #53 documented Apple prerequisites; no Apple build, signing, or distribution test was performed. Reqwest upstream issue [#3158](https://github.com/seanmonstar/reqwest/issues/3158) is still open with no maintainer response. Current stable Reqwest 0.13.5 source remains sealed at the public connector boundary, so the mandatory Reqwest path still lacks a verified pre-send peer hook. The developer has not authorized a stack deviation. Hyper 1.6.0 source is locally cached, but no Hyper prototype has been authorized or run, and no stack deviation has been approved. ADR 0004 remains a proposed test shape pending architecture review; source inspection alone does not prove end-to-end connector/write ordering. Reqwest issue #3158 remains the mandatory-stack path and is still open. Android remains blocked by the missing authorized SDK/device and popup/isolation issue. Public URL fetching remains disabled; resume only after the required environment/architecture decision and negative pre-send peer test are available.

## Apple platform prerequisites — documented; native verification pending

Added [PLATFORMS.md](PLATFORMS.md) guidance based on current Apple certificate, notarization, provisioning-profile, and TestFlight documentation. It distinguishes Developer ID/macOS notarization from iOS development and distribution provisioning and treats Home Screen installation only as a browser fallback. These are planning prerequisites, not Nexora build/signing evidence. This Windows host has no Xcode, `xcodebuild`, codesigning or notarization tools; no Apple project, certificate, provisioning profile, IPA, or device was tested. Do not claim macOS/iOS support or installability.

`cargo fmt --check`, workspace tests (16 domain + 2 Windows IPC), and workspace Clippy with warnings denied passed. Nine standalone transport tests passed in Docker `--network none`: pinned-resolver HTTP peer/Host/path; redirect suppression; valid local TLS hostname; explicit proxy clearing via `.no_proxy()`; wrong-host and untrusted-certificate rejection before HTTP; total-response timeout after fixture receipt; DNS-resolution/connect timeout before socket acceptance; and a test-only 256-byte streamed wire cap against a 4 KiB loopback body, which stopped the server before all bytes were sent. The cap is prototype test code only; decompressed-byte limits and production response limits are not implemented. Clippy was not run for the standalone crate because its offline image lacks the component. A hostile proxy-environment variable matrix, separate read timeout, TLS expiry/revocation, DNS rebinding, denied redirect destinations, and actual worker egress remain unverified. Public URL fetching stays disabled.

## Build job state machine — 2026-12-24

Branch: `feature/build-job-state-machine`, [PR #58](https://github.com/mdaashir/Nexora/pull/58), from `b49cf78` (merged PR #56). The author delegated the choice of this task and its design. `crates/domain/src/job.rs` implements the lifecycle in AGENTS.md rule 6 as pure rules: ordered stages, signing skipped only for unsigned jobs, attempt numbers that reject stale workers, repeated reports as no-ops, bounded retry of transient failures, and cancellation. See [BUILD_ENGINE.md](BUILD_ENGINE.md), including what a queue must still enforce.

On Windows x64 with Rust 1.100.1, `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, and `cargo test --workspace --locked` passed (27 domain and two Windows IPC tests). There is no queue, database, worker or API, so concurrency, leases and persistence are untested. This is P1 work; the open P0 items (Android, native macOS/iOS verification, public URL fetching, license) are unchanged.

Next task, after the author merges: not yet approved. A candidate is the typed, versioned build request manifest and its per-target jobs, which also needs no network access.

## Typed build manifest — 2026-12-26

Branch: `feature/build-manifest`, [PR #59](https://github.com/mdaashir/Nexora/pull/59), from `8052bc8` (merged PRs #57 and #58). `crates/domain/src/manifest.rs` adds the versioned build manifest listed under P0: validated start URL, application name and identifier, approved template version, eligible targets, and one queued job per target. Android, macOS and iOS are refused with a reason. Icon, permissions, DNS validation, session-bearing URL detection, ownership and idempotency are not implemented. See [BUILD_ENGINE.md](BUILD_ENGINE.md#build-manifest).

On Windows x64 with Rust 1.100.1, `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, and `cargo test --workspace --locked` passed (37 domain and two Windows IPC tests). No build, packaging or network behavior changed, so no install smoke was run.

Next task, after the author merges: not yet approved.

## Real WebView2 IPC boundary test — 2026-12-27

Branch: `test/windows-webview2-ipc-boundary`, [PR #60](https://github.com/mdaashir/Nexora/pull/60), from `54b7187` (merged PR #59). Closes the P0 question left open on 2026-11-30: what a real WebView2 frame can do against Tauri IPC. The website window settings moved to `src/website.rs`, shared by the app and the new opt-in test. Results and limits are in [SECURITY.md](SECURITY.md#real-webview2-ipc-boundary-test): no remote caller ran a native command, and the test failed when the permission was deliberately granted to the website.

On Windows 11 26H1 build 28020.3805, WebView2 160.0.4443.35, Rust 1.100.1: the boundary test passed three times; `cargo fmt --all -- --check`, locked workspace Clippy with `-D warnings` (with and without `webview2-tests`), and `cargo test --workspace --locked` (37 domain and two Windows IPC tests) passed; the release build launched and loaded the fixture home and frame. The NSIS installer was not rebuilt. `main.rs` also serves Linux, which was not compiled locally.

Next task, after the author merges: not yet approved.

## Pull request checks — 2026-12-27

Branch: `ci/pull-request-checks`, from `9cfbb26` (merged PR #60). `.github/workflows/ci.yml` runs Linux, Windows and dependency checks on pull requests and on `main`; see [DEVOPS.md](DEVOPS.md#pull-request-checks) for what each job covers and does not.

Before opening the pull request, on Windows 11 build 28020.3805: the unsigned NSIS installer was rebuilt with the pinned CLI (SHA-256 `E65920606E1B85EE9F567D0C5B94A4CFF25E36D3EBE58EF1F45EC7F0E4D13D73`), and the workflow's install script installed and uninstalled it, leaving only the uninstaller file and no registry entry. The workflow itself and `cargo audit` were not run locally; their results are the pull request's checks.

The first run ([52049424719](https://github.com/mdaashir/Nexora/actions/runs/52049424719), head `c616ec8`) passed `linux` and `windows` and failed `dependencies`: RUSTSEC-2026-0649, 0650 and 0659 against `serde_json` 1.0.154. The shipped runtime had the `raw_value` feature involved in the first two on; whether a remote page could reach them was not tested. `serde_json` is now 1.0.157, and the yanked `serde` 1.0.229 and `pin-project-lite` 0.2.18 are 1.0.230 and 0.2.19. Locally, format, both Clippy runs and the workspace tests (37 domain, 2 Windows IPC) passed; the real-WebView2 test was not rerun because another process held port 8765. `cargo audit` still warns that `chrono`, a transitive dependency, is unmaintained. The standalone transport prototype's lockfile keeps the old `serde_json` and `serde`.

Open for the author: branch protection on `main`, and whether fork pull requests should need approval from all external contributors.

Next task, after the author merges: not yet approved.
