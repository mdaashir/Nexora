# Development verification

## Linux x86_64 Debian package

The **Linux deb verification** workflow is manual and runs on GitHub-hosted Ubuntu 24.04 x86_64. No `pull_request` trigger is configured; untrusted fork PRs cannot run privileged verification code. It installs WebKitGTK build prerequisites, runs the pinned Rust workspace checks, builds an unsigned Debian package with the pinned Tauri CLI, and checks package metadata, checksum, installation, shared libraries, and removal. It does not use deployment credentials, upload a package, or test a graphical session. Ubuntu runner results do not establish Debian desktop compatibility.

Once the workflow exists on `main`, run it from a trusted ref:

```sh
gh workflow run linux-deb-verification.yml --ref main
gh run list --workflow linux-deb-verification.yml
gh run watch RUN_ID --exit-status
```

The run summary records package metadata and SHA-256. The runner is disposable; nothing is installed into a developer's local distro. Record the run URL and results in [PROGRESS.md](PROGRESS.md). A separate graphical WebKitGTK smoke test is required before claiming Linux desktop verification.
