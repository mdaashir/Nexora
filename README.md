# Nexora

Nexora is a planned web-to-app build platform that uses native system WebViews instead of bundling Chromium. The current code is a **Windows x64 development proof only**. It loads a controlled local website directly; it does not accept user URLs or build requests, and it is not intended for distribution.

## Run the Windows proof

Prerequisites: Windows x64, Visual Studio 2022 Build Tools with Desktop development with C++ and a Windows SDK, installed Microsoft Edge WebView2 Runtime, Python 3.10+, and Node.js with npm. The proof skips WebView2 installation. Install Rust via `mise install` or `rustup`; `rust-toolchain.toml` pins the compiler and check components. No database, Docker, or hosted frontend is needed yet.

From the repository root:

```powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
python tests/fixtures/runtime-site/server.py
```

With the fixture server still running, use a second terminal to check that it serves the expected page before launching the app:

```powershell
$fixture = Invoke-WebRequest 'http://127.0.0.1:8765/' -TimeoutSec 5 -ErrorAction Stop
if ($fixture.StatusCode -ne 200 -or $fixture.Content -notmatch 'Nexora fixture: home') {
    throw 'Runtime fixture is not ready'
}
cargo run -p nexora-runtime --locked
```

If the request ends early or returns the wrong content, inspect the listeners with `netstat -ano -p tcp | Select-String ':876[56].*LISTENING'`. Both ports should belong to the same fixture process. If a previous run left a duplicate, confirm its command line and stop only that leftover fixture before retrying. After the smoke test, stop the fixture with Ctrl+C in its terminal.

To build the unsigned per-user NSIS installer with the pinned Tauri CLI:

```powershell
Push-Location apps/runtime/src-tauri
npx --yes @tauri-apps/cli@2.13.0 build --ci --no-sign --bundles nsis --target x86_64-pc-windows-msvc -- --locked
Pop-Location
Get-FileHash 'target/x86_64-pc-windows-msvc/release/bundle/nsis/*-setup.exe' -Algorithm SHA256
```

On a disposable Windows account or test VM, run the installer and launch **Nexora Windows Proof** from Start. Leave the fixture running, but run no Nexora build service. Verify the home page and same-origin link, then use the link on the second page to return. Click the cross-origin link and redirect; the home page should remain visible, although WebView2 may issue GET requests to the blocked destinations. Click the popup link; expect no extra window and no request for `/next?popup=1`. The home page and its subframe should report no default invoke transport. That indicator alone does not prove IPC isolation. Remove the proof using Windows Installed Apps.

## Status

See [verification evidence](docs/PROGRESS.md), [architecture](docs/ARCHITECTURE.md), and [security scope](docs/SECURITY.md). Linux, Android, macOS, and iOS are not verified. The hosted frontend, API, queue, and packaging service are not implemented. The project name is provisional; the project license has not been selected by the author.
