# Development verification

## Linux x86_64 Debian package

The **Linux deb verification** workflow is manual and runs on GitHub-hosted Ubuntu 24.04 x86_64. No `pull_request` trigger is configured; untrusted fork PRs cannot run privileged verification code. It installs WebKitGTK build prerequisites, runs the pinned Rust workspace checks, builds an unsigned Debian package with the pinned Tauri CLI, and checks package metadata, checksum, installation, shared libraries, and removal. It does not use deployment credentials, upload a package, or test a graphical session. Ubuntu runner results do not establish Debian desktop compatibility.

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

It reuses the package build and verification job, then starts the installed app as an unprivileged user under Ubuntu 24.04 x86_64, Xvfb (virtual X11), and a private D-Bus session. AT-SPI checks fixture headings and bridge indicators, activates the real links, and checks whether cross-origin transitions or popups replace the page or add a window. Fixture logs distinguish a redirect request from a committed page transition; blocked transitions are not expected to isolate network traffic. This tests a virtual X11 session, not native desktops, Wayland, or frame-to-native IPC authorization. The manual package workflow still runs without GUI dependencies.
