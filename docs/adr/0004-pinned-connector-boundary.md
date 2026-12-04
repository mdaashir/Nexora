# ADR 0004: Peer-verifying connector boundary for SSRF-safe fetching

- **Status:** Proposed design; no implementation authorized by this record.
- **Date:** 2026-12-04
- **Context:** [ADR 0001](0001-ssrf-safe-url-validation.md), [ADR 0002](0002-ssrf-validation-implementation-blueprint.md), [ADR 0003](0003-url-transport-prototype.md).

## Decision required

The future server-side fetch boundary must validate the connected socket peer against a previously approved `SocketAddr` **before any HTTP request bytes are sent**. The local Reqwest 0.12.28 prototype verifies DNS override, HTTP authority, redirect policy, TLS hostname behavior, timeouts, and a test-only byte cap. `Response::remote_addr()` is available only after a response, so it cannot enforce this invariant. Reqwest's public `connector_layer` wraps private sealed connector types and does not expose a supported hook that compares the request's authorized destination with the live socket peer before Hyper begins writing.

There is no API or worker crate in the current workspace. The only Tauri runtime is an installed-app template and must not gain a privileged remote-fetch surface. Therefore this record proposes a future boundary and a decision gate; it does not add networking or select an implementation to ship.

## Candidate boundaries

| Candidate | Advantages | Risks / required proof |
|---|---|---|
| Reqwest 0.12.28 with custom `connector_layer` around its public boxed connector | Keeps the mandatory Reqwest API and most HTTP behavior | The wrapped request/connection are sealed. A layer can observe success/failure but cannot safely inspect the URI and concrete peer together before request transmission using supported public APIs. Do not use layout tricks, reflection, `unsafe` downcasts, or post-response `remote_addr()` as a substitute. Reject unless a supported public peer-verification hook is demonstrated. |
| Hyper 1 + hyper-util legacy client + custom connector + rustls | Public `Service<Uri>` connector can own name-to-address selection and return a wrapped `TcpStream`; a connector could inspect `peer_addr()` before returning success to the client | The pinned hyper-util `Connection::connected()` hook returns metadata after connector success; it is not itself a rejection hook. Hyper 1.6.0 source is not cached in this environment; other cached Hyper versions were not substituted, so the exact ordering relative to request-body writes remains unverified. A prototype must demonstrate peer rejection before HTTP bytes, TLS identity, pooling/origin isolation, cancellation/timeouts, streaming, redirect suppression and proxy absence. Higher integration/maintenance cost. |
| Maintained custom Reqwest fork or upstream API | Could preserve Reqwest ergonomics and expose an explicit pre-send peer-verification hook | Fork maintenance or upstream acceptance is uncertain; no dependency or security claim until API, release, MSRV and license are verified. |

## Proposed prototype boundary (design only)

Evaluate a small **server-side validation transport module**, outside Tauri and outside any untrusted WebView. Its API should accept only a private, unforgeable `AuthorizedEndpoint` produced by the resolver/address-policy phase. The value binds the normalized URL, original hostname, approved `SocketAddr`, scheme/port and address-policy version. It must not be constructible from `SubmittedHttpUrl` alone.

For a test-only Hyper candidate, prototype the low-level `hyper::client::conn` sequence rather than beginning with hyper-util's pooled legacy client:

1. Parse the origin from the authorized URL and require its host/port to match the bound hostname and approved port.
2. Open TCP only to the exact approved `SocketAddr`; never resolve or reconnect by hostname and never use an environment/system proxy.
3. Read the connected stream's `peer_addr()` and require exact equality with the approved `SocketAddr`. On mismatch, drop the stream and fail.
4. For HTTPS, wrap the already peer-checked stream in rustls using the original hostname for SNI and certificate verification. Reject invalid, wrong-host, expired or untrusted certificates; do not offer a disable-verification option.
5. Only after peer verification and TLS validation, perform the HTTP/1 or HTTP/2 connection handshake and invoke `send_request`. A negative fixture must prove the deliberately mismatched peer receives **zero HTTP bytes**.
6. Preserve the original hostname as HTTP `Host`/`:authority`; initially disable pooling in the prototype. Before enabling pooling, prove connections are partitioned by scheme, hostname, port, policy version and approved peer.
7. Apply bounded DNS/connect/TLS/read/total deadlines and cancellation. Disable automatic redirects; the higher-level validator must authorize each redirect hop and supply a fresh `AuthorizedEndpoint`.
8. Stream response data under separate wire-byte and decompressed-byte caps. Cancel the read and close/release the connection on limit, timeout or request cancellation.

This is a prototype shape, not a production client selection. Confirm exact Hyper 1.6 APIs, HTTP/1 and HTTP/2 handshake behavior, and bytes-on-wire ordering from the pinned source before coding. If the low-level APIs cannot guarantee validation-before-write while preserving mandatory Reqwest compatibility, stop and return for architecture review rather than silently replacing the required HTTP stack.

The fetch service belongs in a future API/worker composition boundary, not `apps/runtime`: generated apps connect to the original site and must not receive a privileged Nexora fetch capability. Public URL submission and server-side fetching remain disabled until that boundary, abuse controls, authentication/ownership, redacted logging and worker network policy exist.

## Reqwest 0.12.28 public API feasibility finding

Source inspection of the pinned Reqwest 0.12.28 confirms that `ClientBuilder::connector_layer` exposes a Tower layer but its public layer bounds mention only Reqwest-private `BoxedConnectorService`, `Unnameable` and `Conn` types. The URI wrapper's inner field and the connection wrapper's socket field are private. `Conn` forwards Hyper `Read`/`Write` and provides connection metadata through `Connection::connected()`; it does not expose a supported method for retrieving and validating the concrete peer inside the connector layer before Hyper writes request bytes. `Response::remote_addr()` remains post-response only. Therefore the configured resolver plus public connector layer cannot currently implement ADR 0002's pre-send peer-mismatch rejection in this pinned Reqwest version without private API access or unsafe workarounds. Do not add either workaround.

This is a pinned-source API finding, not a runtime experiment or proof about undocumented future Reqwest releases. Revisit if Reqwest adds a supported pre-send peer-verification hook or the project explicitly approves a maintained fork/stack deviation. Until then, do not enable server-side fetching.

## Prototype acceptance gates

Before selecting Hyper or any alternative, a standalone test-only package must prove, using loopback-only fixtures and a pinned lockfile:

- A fake resolver supplies a checked answer and the connector dials exactly that `SocketAddr` without another lookup.
- A deliberately mismatched or instrumented connector peer is rejected before the fixture observes **any** HTTP request bytes.
- DNS answer changes after authorization do not change the active socket destination; reconnect requires a new complete validation.
- TLS uses the original hostname for SNI/certificate verification and HTTP authority while TCP uses the pinned peer; wrong-host and untrusted certificates fail before HTTP data.
- Redirects are not automatic; every hop needs new authorization. Test downgrade, credentials, loops, relative/absolute locations and denied targets.
- Proxy environment values cannot alter the direct route, and no system proxy is selected. Test process-environment precedence using a safe child process or isolated runner without mutating the parent process.
- Connect/TLS/read/total timeouts and cancellation are deterministic; streamed wire and decoded byte caps stop consumption within their budgets.
- Pooling never crosses host/port/policy-version/peer authorization boundaries.

Run these tests with external network disabled. Record toolchain, dependency versions, exact commands and fixture observations. A passing test-only adapter is not a production fetch service and does not prove deployed worker egress.

## Reqwest-compatible option

A concrete upstream API contract is proposed in [ADR 0005](0005-reqwest-pre-send-peer-hook-proposal.md). It has not been submitted to Reqwest or implemented; do not treat it as available in Reqwest 0.12.28.

## Security and release gates

This ADR does not supersede ADR 0002. Production fetching still requires a reviewed IANA address-policy freshness process, standards review, bounded resolver behavior, the full deterministic SSRF suite, request/authentication/abuse policy, redacted logs, startup-validated budgets, and an independently enforced default-deny worker egress policy. Test the actual deployment's routing, NAT, IPv4/IPv6, proxy and DNS behavior. Do not enable public fetching until every gate passes and is separately approved.

## References

- [Reqwest 0.12.28 `ClientBuilder`](https://docs.rs/reqwest/0.12.28/reqwest/struct.ClientBuilder.html)
- [Hyper 1 client](https://docs.rs/hyper/1.6.0/hyper/client/index.html)
- [hyper-util legacy client connector](https://docs.rs/hyper-util/0.1.17/hyper_util/client/legacy/connect/index.html)
- [Rustls 0.23 client configuration](https://docs.rs/rustls/0.23.37/rustls/client/struct.ClientConfig.html)
- [ADR 0002 SSRF validation implementation blueprint](0002-ssrf-validation-implementation-blueprint.md)
- [AGENTS.md security and URL validation requirements](../../AGENTS.md#L183)
- [AGENTS.md runtime and WebView boundary](../../AGENTS.md#L240)
- [AGENTS.md platform worker model](../../AGENTS.md#L132)
- [AGENTS.md release gates](../../AGENTS.md#L74)

The cited crate API versions are review targets, not a selected production dependency graph. Verify current compatible stable versions, MSRV and license before implementation.

## Consequences

This makes the key missing enforcement point explicit: post-response peer reporting is diagnostic only. Reqwest remains the mandatory general HTTP stack, but its current public connector surface may not satisfy Nexora's pre-send peer check. A lower-level Hyper connector is only a proposed evaluation candidate, not an approved stack deviation. No user URL is fetched and no production code changes until the connector decision and its negative peer-mismatch test are reviewed.