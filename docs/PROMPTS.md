# Prompt and decision history

## 2026-11-30 — Windows P0 proof

- The author requested an architecture pass on `AGENTS.md`, followed by planning and implementation.
- The author approved starting with a Windows x64 standalone runtime for a controlled site. The hosted service and other platforms are outside this increment.
- A target is considered verified only for the measured OS, architecture and package format after native build, install, launch, navigation and isolation checks. A package build alone is not verification.
- After PR #1 merged, the author approved a test-only Windows IPC authorization check and required normal PRs rather than drafts.
- After PR #2 merged, the author approved isolating the fixture-readiness failure and repeating the installed Windows smoke before expanding to another platform.
- After PR #3 merged, the author approved the Linux proof with temporary Debian provisioning and requested that build, packaging, and desktop verification be reported separately. A disposable distro copy kept the original Debian installation unchanged.

## 2026-12-24 — Build job state machine

- With the SSRF fetch path blocked on a Reqwest API, the author approved work that does not depend on it and delegated the choice and design.
- Decisions: running stages are a separate type from job states; every worker report carries its attempt number; only signing can be skipped; finished jobs are never reopened, so a user retry is a new job.
- The author reviews, merges and deletes branches; the agent stops at an open PR.

## 2026-12-26 — Typed build manifest

- After PRs #57 and #58 merged, the author asked to proceed with the next task under AGENTS.md.
- Chosen: the typed build manifest, a P0 item that needs no network access.
- Decisions: blocked platforms are refused with a reason; the existing fetch policy applies to the start URL; invalid values are rejected rather than repaired; icon and permissions wait until something can validate them; signing is chosen by the caller, not the manifest.

## 2026-12-27 — Real WebView2 IPC boundary

- After PR #59 merged, the author asked to proceed with the next task under AGENTS.md.
- Chosen: the open P0 check of native IPC authorization in a real WebView2, ahead of further P1 domain work.
- Decisions: give remote pages the real invoke key; require a trusted positive control; share the window settings with the app; keep the GUI test opt-in; confirm the test fails when the permission is granted.

## 2026-12-27 — Pull request checks

- After PR #60 merged, the author asked to proceed with the next task under AGENTS.md.
- Chosen: automatic checks on pull requests, because nothing ran on a PR and the remaining P0 platform items need missing hardware or SDKs.
- Decisions: reuse the Linux package workflow; run the real-WebView2 test and installer check on Windows; add an advisory audit; keep secrets and write access out; describe the fork condition as a convenience, not a boundary.
