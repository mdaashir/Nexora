# Development verification

## Pull request checks

The **CI** workflow runs on pull requests to `main`, on pushes to `main` and on manual dispatch.

| Job | Runner | Checks |
|---|---|---|
| `linux` | Ubuntu 24.04 x86_64 | The reusable package workflow below with its Xvfb smoke: format, Clippy, tests, unsigned `.deb`, install, rendering and navigation, removal |
| `windows` | Windows Server 2025 x64 | Clippy with and without `webview2-tests`, tests, the real-WebView2 IPC boundary test, unsigned NSIS installer, silent install and uninstall |
| `dependencies` | Ubuntu 24.04 x86_64 | `cargo audit` of the workspace `Cargo.lock` against the RustSec advisory database |

The Windows job does not check that the installed app renders, and a server runner does not show how desktop Windows behaves. `cargo audit` fails on known vulnerabilities; unmaintained and unsound notices are printed as warnings and do not fail the job. The standalone transport prototype's lockfile is not audited, and no license check runs.

No job receives secrets or a writable token. The jobs are skipped for pull requests from forks. **A skipped job is not a pass**, although GitHub can treat it as one for required checks: review the code and run it from a trusted branch before merging a fork's pull request.

The skip is not a security boundary. A `pull_request` run uses the workflow files from the pull request, so a fork can remove the condition or add its own workflow. What limits a fork is GitHub: its runs get no secrets and a read-only token, on a disposable hosted runner. This repository requires maintainer approval only for first-time contributors; "Require approval for all external contributors" under Settings > Actions > General would cover every fork.

`main` has no GitHub branch protection, so a failing check does not block a merge.

## Linux x86_64 Debian package

The **Linux deb verification** workflow runs on GitHub-hosted Ubuntu 24.04 x86_64, called by CI or dispatched by hand. It has no `pull_request` trigger of its own. It installs WebKitGTK build prerequisites, runs the pinned Rust workspace checks, builds an unsigned Debian package with the pinned Tauri CLI, and checks package metadata, checksum, installation, shared libraries, and removal. It does not use deployment credentials, upload a package, or test a graphical session. Ubuntu runner results do not establish Debian desktop compatibility.

Package build, install, linkage, and removal passed on Ubuntu in [run 46552096104](https://github.com/mdaashir/Nexora/actions/runs/46552096104). Tauri's Debian package name is `nexora-linux-proof`; its executable is `/usr/bin/nexora-runtime`.

Run it from a trusted ref:

```sh
gh workflow run linux-deb-verification.yml --ref main
gh run list --workflow linux-deb-verification.yml
gh run watch RUN_ID --exit-status
```

The run summary records package metadata and SHA-256. The runner is disposable; nothing is installed into a developer's local distro. Record the run URL and results in [PROGRESS.md](PROGRESS.md).

## Installed WebKitGTK app in Xvfb

After the **Linux WebKitGTK smoke** workflow is on `main`, dispatch it from a trusted ref:

```sh
gh workflow run linux-webkitgtk-smoke.yml --ref main
gh run list --workflow linux-webkitgtk-smoke.yml
gh run watch RUN_ID --exit-status
```

It reuses the package build and verification job, then starts the installed app as an unprivileged user under Ubuntu 24.04 x86_64, Xvfb (virtual X11), and a private D-Bus session. AT-SPI checks fixture headings and bridge indicators, activates the real links, and checks whether cross-origin transitions or popups replace the page or add a window. Fixture logs distinguish a redirect request from a committed page transition; blocked transitions are not expected to isolate network traffic. This tests a virtual X11 session, not native desktops, Wayland, or frame-to-native IPC authorization. The package workflow dispatched by hand still runs without GUI dependencies unless asked.
