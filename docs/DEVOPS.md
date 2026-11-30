# Development verification

## Linux x86_64 Debian package

The **Linux deb verification** workflow is manual and runs on GitHub-hosted Ubuntu 24.04 x86_64. No `pull_request` trigger is configured; untrusted fork PRs cannot run privileged verification code. It installs WebKitGTK build prerequisites, runs the pinned Rust workspace checks, builds an unsigned Debian package with the pinned Tauri CLI, and checks package metadata, checksum, installation, shared libraries, and removal. It does not use deployment credentials, upload a package, or test a graphical session. Ubuntu runner results do not establish Debian desktop compatibility.

After the workflow was first merged, run `46483633375` successfully completed Rust format, Clippy and test checks, and built a 2.72 MiB x86_64 `.deb`. Package verification caught a faulty crate-name assumption; Tauri names the package from the product name and packages the executable at `/usr/bin/nexora-runtime`. The normal fix PR updates the check to inspect the package's actual executable path instead. Package installation remains unverified until the fixed workflow completes.

Once the fix is merged and the workflow exists on `main`, run it from a trusted ref:

```sh
gh workflow run linux-deb-verification.yml --ref main
gh run list --workflow linux-deb-verification.yml
gh run watch RUN_ID --exit-status
```

The run summary records package metadata and SHA-256. The runner is disposable; nothing is installed into a developer's local distro. Record the run URL and results in [PROGRESS.md](PROGRESS.md). A separate graphical WebKitGTK smoke test is required before claiming Linux desktop verification.
