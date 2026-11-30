# Prompt and decision history

## 2026-11-30 — Windows P0 proof

- The author requested an architecture pass on `AGENTS.md`, followed by planning and implementation.
- The author approved starting with a Windows x64 standalone runtime for a controlled site. The hosted service and other platforms are outside this increment.
- A target is considered verified only for the measured OS, architecture and package format after native build, install, launch, navigation and isolation checks. A package build alone is not verification.
- After PR #1 merged, the author approved a test-only Windows IPC authorization check and required normal PRs rather than drafts.
- After PR #2 merged, the author approved isolating the fixture-readiness failure and repeating the installed Windows smoke before expanding to another platform.
- After PR #3 merged, the author approved the Linux proof with temporary Debian provisioning and requested that build, packaging, and desktop verification be reported separately. A disposable distro copy kept the original Debian installation unchanged.
