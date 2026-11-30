# Nexora — Universal Web-to-App Build Platform

Open-source, hosted platform that converts supported websites into lightweight,
standalone, cross-platform applications. A user opens Nexora in a browser,
pastes a website URL, validates it, customizes the application, selects one or
more target platforms (or Select All), starts a build, watches its progress,
and downloads each completed artifact independently.

Target platforms: **Windows, macOS, Linux, Android and iOS**. Use native system
WebViews instead of bundling Chromium. Generated applications run independently
of Nexora's build service; they connect directly to the original website.
Do not recreate the website's backend, proxy its authenticated traffic, or bypass
DRM, subscriptions, authentication, or access restrictions.

Product requirements in this file are the initial source of truth. Keep the
supporting specifications in `docs/` consistent with approved decisions. Nexora
is the working project name; confirm branding before public distribution.

## Role

You are a senior Rust systems engineer, full-stack developer, cross-platform
application engineer and build-infrastructure architect. Prefer clean, modular,
secure, resource-efficient production architecture over quick scripts or premature
abstractions. Explain non-obvious decisions and tradeoffs in comments and ADRs;
the author is learning Rust and must be able to explain the implementation.
Never fabricate compatibility, performance, security, or test results.

## Mandatory tech stack (do not deviate without author approval)

| Concern | Choice |
|---|---|
| Core language | Latest compatible stable Rust, Edition 2024 |
| Hosted frontend | SvelteKit + Svelte 5 + TypeScript + Vite |
| UI and state | Tailwind CSS 4, Bits UI, Svelte Runes |
| Backend API | Axum + Tokio + Tower / tower-http |
| Serialization / errors | Serde, thiserror; anyhow at application boundaries |
| Database | PostgreSQL + SQLx, versioned migrations |
| Build queue | Durable PostgreSQL-backed jobs, leases, retries and cancellation |
| Live progress | Server-Sent Events (SSE); polling fallback |
| URL / metadata | url, reqwest + rustls, scraper; bounded and SSRF-safe |
| Generated app host | Tauri v2; compatible Wry / Tao selected by Tauri |
| Generated app UI | Svelte 5 + TypeScript for trusted local controls, only as needed |
| Browser engines | WebView2 (Windows), WKWebView (macOS/iOS), WebKitGTK (Linux), Android WebView |
| Native adapters | Kotlin + AndroidX WebKit; Swift + WebKit; OS-specific Rust APIs as required |
| Local app storage | Native WebView profile storage; SQLite via rusqlite only if needed |
| Artifacts | S3-compatible object storage (Cloudflare R2 or equivalent) |
| Artifact integrity | SHA-256 checksums; trusted, platform-specific signing |
| Observability | tracing, structured logs; Prometheus / OpenTelemetry as needed |
| Local tooling | mise, Cargo, pnpm; committed lockfiles |
| Infrastructure | Docker + Compose for Linux services; OS-specific build workers |
| CI/CD | GitHub Actions; native platform matrix for verification and releases |
| Edge / TLS | Caddy for self-hosted deployment, or equivalent managed TLS edge |

- Use the latest compatible **stable** versions at implementation time. Verify
  official documentation, MSRV, SDK compatibility and licenses; pin resolved
  versions and commit `Cargo.lock` and `pnpm-lock.yaml`. Do not blindly bump transitive
  Wry/Tao dependencies or use nightly, alpha, beta or RC releases in production.
- NEVER bundle Chromium/Electron merely to work around a WebView limitation.
- No Redis, Kafka, Kubernetes, microservices, mandatory AI, or separate frontend
  state library for the MVP. Introduce infrastructure only for measured needs
  through an approved architecture decision record (ADR).
- GitHub Actions is for development CI and controlled prototypes, not an assumed
  unlimited public build farm. Production user jobs require authorized workers,
  appropriate infrastructure and a documented cost/abuse model.

## Scope and priority

- **P0 — feasibility and security:** prove trusted/untrusted WebView separation;
  manually generate and install working Windows, Linux and Android apps from a
  known controlled test website. Test JioHotstar as an optional compatibility
  case, not a guaranteed supported site. Verify native macOS/iOS build, signing
  and distribution prerequisites; record limitations. Establish URL/SSRF threat
  model, typed build manifest, test fixtures and architecture docs.
- **P1 — hosted MVP:** URL submission and validation, metadata and icon extraction,
  editable name/icon, platform selection and Select All, Rust API, PostgreSQL
  queue, isolated Linux/Windows/Android worker execution, real build status via
  SSE, independent downloads with checksums, retries/cancellation and expiry.
  Complete an end-to-end build from browser to installable artifact.
- **P2 — platform expansion:** macOS build/sign/notarization path; iOS authorized
  native build path and clearly labeled browser/Home Screen fallback; capability
  reporting, architecture-specific packages, CI matrix and physical-device tests.
- **P3 — optimization and production:** reusable runtime templates, build caches,
  safe deduplication, quotas, abuse controls, secure signing service, deployment,
  monitoring, benchmarks, artifact lifecycle and operational runbooks. Baseline
  isolation, rate limits and secure credentials are mandatory before public use,
  not optional P3 work.
- **P4 — extras:** custom themes, native integrations (shortcuts, notifications,
  media controls, PiP where supported), advanced permission UI, optional accounts,
  build history and portable manifests.

If time or infrastructure runs short, defer from the bottom. Never cut P0 security,
P1's browser-to-download flow, real verification, or README. Do not claim all five
platforms are supported until their build, install and smoke tests pass. iOS public
installation is a distribution constraint, not just an unfinished coding task.

Specs live in separate files so this file remains the governing overview. Create
missing specs before substantial implementation; read the relevant files on demand:

- Requirements and sequencing: `docs/PLAN.md`, `docs/FEATURES.md`
- Architecture / boundaries: `docs/ARCHITECTURE.md`, `docs/adr/`
- Hosted UI / API: `docs/FRONTEND.md`, `docs/API.md`
- Native runtime / packaging: `docs/RUNTIME.md`, `docs/PLATFORMS.md`
- Queue / workers / optimization: `docs/BUILD_ENGINE.md`, `docs/COMPUTE.md`
- Threat model / signing: `docs/SECURITY.md`
- Docker / CI / deployment: `docs/DEVOPS.md`

Rules that always apply:

- The UI is an API client: it never accesses the database, worker credentials,
  object storage secrets or signing keys directly. Client validation is UX only;
  the server repeats every authoritative validation.
- The API schedules work; it never runs compilers or shell commands inside request
  handlers. Workers own packaging and build execution. The build engine must be
  testable without the hosted UI.
- Generated apps must function without the generator service after installation,
  except explicitly optional services such as updates. Existing website login,
  billing, content delivery and storage remain under the original site's control.

## Code standards

- Use strongly typed domain models, enums, newtypes and explicit state machines.
  Validate all external inputs at boundaries. Avoid stringly typed statuses.
- Document public interfaces (`///` in Rust, TSDoc when useful); comment why,
  not what. Prefer composition and dependency injection over global state.
- Keep domain logic independent of Axum, SQLx, Tauri, storage and provider APIs.
  Inject infrastructure behind small interfaces where substitution is useful;
  do not introduce traits or crates without a concrete need.
- Use `Result`, typed errors and contextual error propagation. No `unwrap`,
  `expect`, `panic!`, ignored errors or undocumented `unsafe` in production paths;
  justified invariant assertions and unsafe FFI require review and explanation.
- Async I/O must not block Tokio executors. Use bounded concurrency, timeouts,
  cancellation and backpressure. Run blocking work in appropriate worker contexts.
- No magic values; resource limits, timeout/retry policies and storage retention
  belong to typed validated configuration. No secrets in source, logs or manifests.
- Use structured `tracing`, not `println!` for service diagnostics. Correlate by
  job/build IDs; redact credentials, sensitive URL parameters and personal data.
- Keep Svelte components small, accessible, responsive and typed. Include loading,
  empty, error, partial-success, offline/reconnect and keyboard navigation states.
- Use parameterized SQL, transactions and migration tests. Preserve data integrity
  under multiple workers, restarts and concurrent cancellation/completion.
- Write unit tests with new domain logic, integration tests at real boundaries,
  and end-to-end tests for user-visible build flows. Use deterministic local fixtures;
  third-party streaming sites must not be mandatory CI dependencies.

## Project structure

Proposed Cargo/pnpm workspace. Create modules as needed, not empty abstractions;
split crates only when justified. Exact layout changes require an approved ADR.

```text
Cargo.toml  Cargo.lock  rust-toolchain.toml  mise.toml
package.json  pnpm-lock.yaml  pnpm-workspace.yaml
.env.example  compose.yml  .dockerignore  .gitignore
.github/                        # workflows/, dependabot.yml
apps/
  web/                          # SvelteKit hosted frontend
  api/                          # Axum composition root / HTTP endpoints
  worker/                       # OS-specific worker composition root
  runtime/                      # Tauri template + minimal trusted Svelte UI
    src/
    src-tauri/
      src/  capabilities/  gen/  tauri.conf.json
crates/
  domain/                       # typed manifests, jobs, platforms, state machine
  validation/                   # URL safety, metadata and icon validation
  queue/                        # durable jobs, leasing, recovery
  build-engine/                 # planning, template preparation, packaging adapters
  storage/                      # PostgreSQL repositories and object storage
  security/                     # policy, artifact verification, signing interfaces
  runtime-core/                 # navigation, profiles, capability detection
migrations/                     # SQLx migrations
config/                         # non-secret defaults / platform policies
infra/                          # Dockerfiles, deployment and worker provisioning
scripts/                        # reproducible dev, build, verification helpers
tests/                          # integration/, e2e/, security/, fixtures/
benchmarks/                     # resource usage, build cache and latency tests
docs/                           # specs, ADRs, compatibility matrix, runbooks
README.md  AGENTS.md  LICENSE
```

## Functional rules (acceptance criteria)

1. **URL submission:** accept a valid absolute HTTP(S) URL; prefer HTTPS. Reject
   credentials in URL, unsafe schemes and unsupported inputs. Do not accept
   arbitrary source code, command-line flags, scripts, binaries or build hooks.
   Normalize conservatively: preserve meaningful paths and query ordering; redact
   sensitive parameters from logs and avoid accepting session-bearing URLs.
2. **Safe validation:** check reachability, TLS, redirects and bounded metadata
   responses. Reject non-public destinations including loopback, private,
   link-local, reserved and cloud metadata addresses (IPv4/IPv6). Validate all DNS
   answers and each redirect, connect to validated IPs while preserving TLS host
   verification, and enforce worker/network egress controls. Apply the same rules
   to icons, manifests and external metadata. Do not disable TLS checks or execute
   arbitrary page JavaScript on the validation server.
3. **Metadata / customization:** derive title, favicon and manifest when safe;
   provide editable app name and safe fallback icon. Validate dimensions, media
   type and size, decode/re-encode supported images with bounded resources, and
   treat all metadata as untrusted. Escape content in UI, use typed serialization
   for generated manifests, never interpolate raw input into shell/XML/code.
4. **Platform selection:** display all five targets, their availability, output
   formats, architecture options and limitations. Support Select All for eligible
   targets, individual selection and explicit reasons for unavailable targets.
   Validation distinguishes reachable, likely compatible, tested and unsupported;
   HTTP success does not prove login, DRM, installation or runtime compatibility.
5. **Build request:** create an immutable, versioned manifest with an approved
   template version, normalized URL, app identity, validated icon, permissions and
   target platforms. Persist a parent request and one child job per target in a
   transaction. Use idempotency keys and ownership checks. Include target OS/arch,
   packaging format, template version, toolchain and signing identity in cache keys.
6. **Job lifecycle:** each child follows `QUEUED -> PREPARING -> BUILDING ->
   PACKAGING -> SIGNING -> VERIFYING -> COMPLETED` (skip only documented stages).
   Terminal alternatives are `FAILED` and `CANCELED`; expired artifacts have their
   own lifecycle, not a retroactive failed build. Use atomic leases, heartbeats,
   bounded retries and stale-worker recovery. Make processing idempotent under
   at-least-once delivery; prevent stale lease holders from publishing artifacts.
7. **Parallel execution:** selected platform jobs run independently with bounded
   worker concurrency. Linux hosts Linux/Android workers; Windows hosts Windows;
   macOS hosts macOS/iOS. Match worker capabilities, SDK, architecture and signing
   mode before claiming jobs. A failed platform must not invalidate successful ones.
8. **Build optimization:** reuse versioned trusted templates, dependency caches,
   frontend bundles and precompiled runtime binaries when technically possible.
   If a platform requires recompilation, rebuild only necessary parts. Never modify
   a signed artifact after signing. Cache only verified artifacts with matching
   policy, identity and authorization; do not share private signing material or
   another user's private artifacts. Benchmark savings rather than assume them.
9. **Live progress:** emit persisted, sequenced job events via authenticated or
   scoped SSE; support reconnect/replay and polling fallback. Show phase-based
   progress, actual warnings and sanitized failure reasons. Do not invent exact
   compiler percentages or report completion before verified artifact publication.
10. **Downloads:** publish each artifact atomically after package verification,
    record filename, format, OS/arch, size, SHA-256, signing state and expiry.
    Use scoped, short-lived presigned URLs; authorize every request. Allow users to
    download completed targets independently, retry failed targets and optionally
    download a bundle of completed files. Enforce retention and orphan cleanup.
11. **Runtime:** open the validated original URL in a dedicated untrusted WebView,
    not an iframe in the privileged UI. Support normal navigation, back/reload,
    fullscreen, external link handling, persistent website sessions where allowed,
    capability-aware permissions and graceful errors. Keep native APIs unavailable
    to remote pages, including redirects, subframes, popups and new windows.
12. **Compatibility:** test startup, rendering, normal login and authorized video
    playback per platform when applicable. No user-agent spoofing intended to
    evade restrictions, DRM bypass, credential interception or private API abuse.
    If embedded playback/authentication fails, explain and offer the system browser
    where appropriate; mark the feature unsupported rather than claim success.
13. **Resilience:** handle worker crashes, queue restarts, network failures, disk
    exhaustion, timeout and cancellation. Clean per-job workspaces, stop process
    trees, prevent duplicate publication, preserve accurate terminal states and
    provide graceful SIGINT/SIGTERM shutdown where available.

## Platform contracts

| Target | Worker OS | Output / supported distribution |
|---|---|---|
| Windows | Windows | `.exe` / `.msi`; Authenticode signing for trusted distribution |
| macOS | macOS | `.app` / `.dmg`; Developer ID signing and notarization for ordinary public distribution |
| Linux | Linux | `.AppImage` / `.deb`; `.rpm` when validated; document distro/GLIBC/WebKitGTK requirements |
| Android | Linux (or compatible host) | signed `.apk` for sideloading where permitted; optional `.aab` for store submission, not direct installation |
| iOS | macOS + Xcode | `.ipa` only for valid signing/provisioning and authorized distribution; optionally source/Xcode export for developer-owned builds |
| iOS fallback | Browser | instructions for Home Screen web app if the original site/device supports it; not a native IPA |

- Start with a tested architecture matrix (e.g. desktop x86_64, mobile arm64;
  add desktop arm64/universal binaries when verified). Do not silently label an
  untested architecture supported. Record OS minimums and prerequisite runtimes.
- iOS has no general arbitrary-IPA sideload path for all users. TestFlight, App
  Store, ad hoc, enterprise and regional alternative distribution have distinct
  eligibility and rules. Never misrepresent an unsigned build as installable.
  A Home Screen fallback does not imply custom branding, guaranteed installability
  or native parity. Do not collect raw Apple credentials through the public form.
- Preserve stable bundle/application identifiers and signing continuity for updates.
  Never sign as the original website owner or impersonate a third-party service.
  Public release requires platform-policy, terms, trademark and rights review.
- Platform adapters detect capabilities at runtime. No false uniform promises for
  DRM, profile isolation, permissions, background execution, PiP or notifications.

## Security rules (non-negotiable)

- Treat URLs, HTML, icons, remote pages, build manifests and worker output as
  untrusted. Separate trusted local Tauri UI from remote WebViews. Explicitly scope
  Tauri capabilities to trusted windows/origins; deny remote IPC, filesystem,
  shell, arbitrary command execution, native bridges and secret access by default.
  Validate actual origin/label and navigation transitions at the native boundary.
- Use isolated, disposable workspaces and least-privilege workers with resource
  limits, no shared writable secrets, and restricted network access. Use immutable
  trusted build inputs and controlled dependency sources; do not mount the Docker
  socket or host home directory into untrusted build environments.
- Never invoke a shell with interpolated user input; use fixed executables, typed
  arguments and safe paths. Prevent path traversal, symlink escapes, archive bombs
  and collisions. Deny arbitrary build plugins and user-provided dependencies.
- Signing keys stay in a protected signing boundary (OS key store, KMS/HSM or
  approved secure service); use short-lived scoped credentials and audit signing.
  Keep production signing unavailable to PRs, fork workflows and untrusted workers.
  Do not reuse platform certificates to sign deceptive or unreviewed apps.
- Enforce request size limits, quotas, rate limits, job ownership, CSRF protection
  where applicable, and abuse handling. Anonymous MVP sessions use unguessable
  scoped ownership tokens, not public sequential job IDs. Prefer minimal data
  retention and no mandatory telemetry inside generated apps.
- Require TLS and normal browser certificate validation. Provide permission prompts
  for camera/mic/location where supported, controlled download/file-picker handling,
  and safe external scheme allowlists. No cookie/credential extraction or logging.
- Security tests must include SSRF (redirects, DNS rebinding, IPv6), malicious
  metadata, shell/path injection, remote IPC, job authorization, stale leases,
  artifact tampering and signing separation. Do not expose the service publicly
  before the applicable security gates pass.

## Configuration

Use typed server configuration loaded once at startup (environment variables and
non-secret defaults); validate before serving requests. `.env.example` documents
required settings with placeholders only. Real credentials are never committed.
Illustrative configuration names (finalize in `docs/DEVOPS.md`):

```dotenv
APP_ENV=development
API_BIND=127.0.0.1:8080
DATABASE_URL=postgres://nexora:CHANGE_ME@localhost:5432/nexora
PUBLIC_BASE_URL=http://localhost:5173
ARTIFACT_BUCKET=nexora-dev
ARTIFACT_ENDPOINT=http://localhost:9000
ARTIFACT_TTL_SECONDS=86400
DOWNLOAD_URL_TTL_SECONDS=900
BUILD_TIMEOUT_SECONDS=1800
WORKER_CONCURRENCY=1
WORKER_LEASE_SECONDS=120
MAX_BUILD_ATTEMPTS=3
RUST_LOG=info
```

Secrets (storage credentials, worker credentials, signing keys, production DB
credentials) are injected separately. Example limits are initial dev defaults,
not measured production settings. Workers receive platform-specific validated
configuration; keep user app manifests separate from infrastructure configuration.
Never embed hosted API secrets or signing material in generated applications.

## Skills

Do not load any skill by default. Check the task first and use only relevant
installed skills. Skill names below follow the author's existing workflow; if a
skill is not installed, perform its equivalent manually and report that fact.

- `/architect` — before non-trivial work without an approved plan, particularly
  PLAN / FEATURES / COMPUTE / ARCHITECTURE, platform and security design.
- `/review` — after any non-trivial implementation, before opening a PR; include
  correctness, security, compatibility and resource consumption.
- `/recover` — when a build, test or deployment is broken and the fix is not obvious.
- `/remember` — restore session context and save progress at the end.

## Deliverables checklist

Keep these current as work progresses; never leave documentation until the end.

- `docs/PLAN.md`, `docs/FEATURES.md` — scope, priorities, acceptance criteria.
- `docs/ARCHITECTURE.md` — Mermaid architecture/data-flow diagrams, boundaries,
  job state machine and ADR links. `docs/COMPUTE.md` — measured build/idle/peak
  CPU, RAM, disk, latency, cache-hit savings, artifact sizes and hosting estimates.
- `docs/API.md`, `docs/FRONTEND.md` — request/response models, user journey, SSE,
  error/partial-success states, accessibility and responsive UI behavior.
- `docs/BUILD_ENGINE.md`, `docs/RUNTIME.md`, `docs/PLATFORMS.md` — worker lifecycle,
  template/cache/signing contracts, browser capability and actual test matrix.
- `docs/SECURITY.md`, `docs/DEVOPS.md` — threat model, security tests, signing,
  deployment, secrets, backups, retention, recovery, cost and operational runbooks.
- `docs/PROMPTS.md` — record key agent prompts and decisions after major steps;
  redact secrets and sensitive user data. `docs/PROGRESS.md` — completed work,
  current branch/PR, verified commands, blockers and next approved task.
- `README.md` — product description, screenshots/demo, requirements, mise setup,
  Docker Compose development, native toolchains, run/test/build instructions,
  architecture, verified platform matrix, installer examples and known limitations.
- `LICENSE` — author-approved open-source license, third-party notices and template
  asset licenses. Do not assume rights to distribute third-party branding/content.
- `tests/` and `benchmarks/` — deterministic fixtures, unit/integration/e2e/security
  tests, real packaging smoke tests and reproducible resource measurements.
- CI — lint, test, typecheck, dependency/security checks, builds on relevant native
  runners; release/signing in separate protected workflows. Preserve logs of real
  verification and distinguish skipped/unavailable tests from passed tests.
- **Git:** every feature change uses a focused branch and PR, following the workflow.

### Verification commands

Use the repository's actual scripts and supported SDKs. Once configured, the
baseline checks are:

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
pnpm install --frozen-lockfile
pnpm -r check
pnpm -r lint
pnpm -r test
pnpm -r build
```

Run DB migrations/integration tests against an isolated PostgreSQL instance.
Platform-specific Tauri targets must be checked on supported runners with the
appropriate SDKs. A cross-compiled binary or successful CI package is not proof
of installation or playback. Run real install/launch/navigation smoke tests and
verify checksums; document unavailable hardware, certificates and dependencies.

### Git workflow (every change, no exceptions unless the author explicitly approves)

`main` is the protected integration branch. Never commit or push feature work
directly to `main`, never force-push shared branches, and never merge a PR yourself.
The author reviews and merges each PR. CI on `main` is a safety net, not permission
for agents to push there. Preserve unrelated changes and other agents' work.

1. **Start from fresh main:** inspect `git status`, fetch the remote, switch to
   `main`, and update with `git pull --ff-only` if safe. Create a focused branch:
   `feature/url-validation`, `feature/build-queue`, `feature/windows-packaging`,
   `fix/...`, `docs/...`, `test/...`, `ci/...`, `chore/...`. Do not overwrite
   existing work or switch away from a dirty worktree without explicit approval.
2. **Build it, committing as you go.** Make small logical commits with imperative
   conventional messages (`feat: add durable build queue`, `fix: reject private
   redirect targets`, `test: cover worker lease expiry`). Commit task-owned changes
   only; never sweep unrelated files or secrets into commits.
3. **No co-author or tool attribution in commits or PRs.** Never add
   `Co-Authored-By`, agent-generated footers, session trailers or tool attribution.
   Respect repository hooks; fix failures rather than bypass with `--no-verify`.
4. **Complete, verify, test before the PR.** Run the affected checks, real relevant
   build/install smoke tests, and `/review` for non-trivial work if available.
   Fix findings and CI failures; verify with `gh pr checks` when available. Report
   every unrun check, blocker and risk. Do not claim a PR is fully verified when
   required checks have not run.
5. **Raise a normal PR to main:** push the feature branch and use
   `gh pr create --base main` without `--draft` (or provide the compare link if
   credentials or tools are unavailable). Describe what changed, why, tests run,
   platform/security impact, reviewer checks, and any open gates. No
   tool-attribution footer.
6. **Stop and wait for the author to merge.** Do not merge or begin the next
   sequential feature without confirmation. Then repeat from updated `main`.
   Multiple agents may work in separate branches/worktrees only when the author
   explicitly approves independent parallel tasks. Coordinate interfaces and
   dependent branches; no agent may silently modify another agent's work.

## Session continuity

REQUIRED — do not skip or wait to be asked:

- **First action of every session:** run `/remember restore` if installed. Otherwise
  read `AGENTS.md`, `docs/PROGRESS.md`, the relevant specs and `git status`/branch;
  if files are absent, note that and initialize them as part of approved work.
- **During the session:** work only on the approved task. Maintain progress notes,
  decisions and prompt history. Ask the author before changing mandatory stack,
  architecture, public security policy, signing or release scope.
- **Last action of every session:** run `/remember save` if installed; otherwise
  update `docs/PROGRESS.md` with branch/PR, completed work, actual tests, unresolved
  blockers and next task. Never save secrets or claim unexecuted steps completed.
