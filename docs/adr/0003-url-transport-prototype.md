# ADR 0003: Evaluate a pinned-IP HTTP transport before production fetching

- **Status:** Proposed evaluation plan; no client selected and no fetching authorized
- **Date:** 2026-12-02
- **Depends on:** [ADR 0001](0001-ssrf-safe-url-validation.md), [ADR 0002](0002-ssrf-validation-implementation-blueprint.md)
- **Scope:** Disposable local-fixture prototype only. This decision does not add a production HTTP client, resolver, fetch service, API endpoint, or worker egress policy.

## Context

The workspace implements syntax parsing and a pure `FetchPolicy`, not DNS resolution or network access. ADR 0002 requires a connector to use exactly a previously approved socket address while retaining the original hostname for TLS SNI, certificate verification, and HTTP authority. It also requires redirects and ambient proxies to be disabled. A client's DNS override API alone does not prove those wire-level properties. No production worker/API composition root or isolated egress environment exists.

The mandatory stack calls for `reqwest` with `rustls`; it does not authorize weakening the connection-pinning boundary to accommodate a client API. Tokio `TcpStream` plus Hyper and rustls are a fallback evaluation candidate only if the required stack cannot demonstrate the invariant and a separate architecture decision approves the deviation.

## Decision under evaluation

Evaluate an exact locked Reqwest/rustls version first. Prototype only against local fixtures using an injected test resolver and local test certificate authority. Compare Reqwest's resolver override plus connector facilities against an explicit custom connector. Do not select a transport based only on docs, mock tests, a successful HTTP response, or a resolver override.

The prototype must express two distinct values:

- **TLS/HTTP origin:** original validated hostname, scheme, and approved port; used for SNI, certificate hostname verification, and HTTP Host/`:authority`.
- **Pinned transport destination:** a specific `SocketAddr` selected from the complete checked DNS answer set; used by the socket connect operation.

These must not be collapsed into a rewritten IP-literal URL. The prototype will instrument the test connector and fixture server to assert which address was connected and which host was used for TLS and HTTP. If the client cannot reliably preserve both or cannot expose enough evidence to test the invariant, reject that client configuration and evaluate a lower-level connector before proposing a production choice.

## Required prototype cases

1. **DNS answer installation:** a local fake resolver supplies a test hostname with deterministic addresses. A mixed allowed/denied set is rejected before the connector is called. A successful set results in exactly one connection to an approved answer; there is no second uncontrolled hostname lookup, fallback, or unpinned retry.
2. **Rebinding:** change the fake resolver's answer after validation. Prove the active connector still uses only the previously checked socket address. A reconnect must begin a fresh complete validation, not reuse a stale authorization.
3. **TLS identity:** use a local CA and a certificate for the test hostname. Connect TCP to the pinned IP but require the original hostname for SNI and certificate verification. Assert the HTTP Host/`:authority` remains the hostname. A certificate for another hostname and an untrusted certificate must fail.
4. **Redirect handling:** client automatic redirects are explicitly disabled. Return a fixture redirect and verify no second request occurs until application code separately validates and pins the next hop. Test relative/absolute `Location`, HTTPS downgrade, credentials, redirect loops/limit, and redirect to a denied IP.
5. **Proxy isolation:** run with hostile uppercase and lowercase proxy environment values, including `NO_PROXY`, and assert requests still use the instrumented direct pinned connector. The client must explicitly disable system/environment proxies. Any required proxy is a separate policy-aware boundary, not part of this prototype.
6. **Peer and lifecycle assertions:** inspect the actual connected peer before transmitting the HTTP request; reject mismatch. Exercise DNS/connect/TLS/read/total timeouts and cancellation locally. Do not buffer an unbounded response; apply separate wire-byte and decompressed-byte caps in the eventual streaming boundary.
7. **Safety and reproducibility:** use loopback-only fixtures, deterministic fake DNS and local certificates; never contact a public site. Pin all prototype dependencies. Do not log credentials, full sensitive query values, test private keys, or environment proxy values.

## Candidate comparison and gates

| Candidate | Potential advantage | Required proof / unresolved concern |
|---|---|---|
| Reqwest + rustls + fixed resolver answers/custom connector | Aligns with mandatory Reqwest/rustls stack and supplies HTTP/TLS features | Prove fixed answers reach the exact socket, preserve URL-host TLS identity, prevent environment proxy bypass, and expose the peer for assertions. DNS override alone is not proof. |
| Hyper + custom pinned connector + rustls | Explicit control of URI origin and socket destination at the connection service | More protocol/pool/TLS integration responsibility; confirm redirects, proxy absence, pooling partition, timeouts, streaming and MSRV/licences before proposing any approved deviation. |

Do not commit the final transport selection until the prototype matrix passes on the exact locked versions and the author reviews compatibility and dependency implications. A passing local prototype verifies only the tested connector behavior; it does not establish worker egress enforcement or authorize a production fetcher.

## Out of scope and status

No production fetcher, DNS resolver, URL endpoint, SSRF claim, or worker/network configuration is included. Approved initial policies remain HTTP port 80 / HTTPS port 443 and direct connections with proxy environment ignored; changes require separate approval. The address table remains a manual IANA-informed snapshot, DNS-answer outcomes remain non-authorizing, and public fetching stays disabled.

**Prototype result (2026-12-03; disposable Linux Docker, `--network none`):** the HTTP peer/authority test, redirect-disabled test, and local TLS hostname test passed with the pinned Reqwest 0.12.28/rustls graph. The custom resolver was called once; Reqwest reported the fixture's configured socket address after receiving a response, and the fixture recorded its bound local address, the client's source address as loopback, the expected Host and request target. This is post-response observability only: it does not inspect or reject a connected-peer mismatch before the client sends HTTP bytes. The self-signed test identity for `pin-probe.test` was trusted only by the local test client; the request succeeded while resolving TCP to the controlled fixture. The 302 response was returned without an automatic second request. The standalone test at `tests/transport-prototype/tests/transport.rs` configures an explicit hostile proxy endpoint and verifies that `.no_proxy()` still reaches only the loopback fixture; Reqwest source documents that this method clears configured proxies and disables automatic system-proxy selection. A hostile process-environment proxy matrix was not run. Mutating process-global environment is unsafe under Rust 2024, so the prototype does not change proxy environment variables. The environment-precedence gate remains open until a safe, documented process-isolation mechanism is approved and verified. This demonstrates the prototype's configured loopback behavior only; it is not a production fetcher, not proof against a public or adversarial network path, and not worker egress validation.

Rustfmt passed. Standalone Clippy could not run because the Rust Docker image lacks the Clippy component and networking is disabled. Do not enable external container networking to install it. The earlier Windows-host ESET interception remains documented in [PROGRESS.md](../PROGRESS.md); the Docker loopback run avoids that host-filter path without disabling or bypassing ESET.

Retry any extended transport tests only with the approved isolation. First verify fixture receipt, peer and Host observations, redirect suppression, TLS name verification, and proxy isolation. If those transport invariants cannot be observed reliably, reject the candidate and revise the design. Do not weaken assertions, change ports, or bypass/disable endpoint protection to force a pass.

The loopback fixture delays a response beyond the bounded Reqwest total timeout; the request reaches the fixture and Reqwest returns an error before the fixture's delay elapses. A delayed injected DNS resolver also exceeds Reqwest's configured connect timeout, and the fixture records no accepted socket; this is a DNS-resolution/connect-timeout probe, not a separate TCP connect or read-timeout test. Both timeout cases passed. A test-only streaming probe accumulates no more than a configured 256 wire bytes, stops on the first chunk that would exceed the limit, drops the response stream, and verifies the loopback fixture sent less than its 4 KiB body. The full nine-case standalone suite passed in Docker `--network none`. This cap helper is test code only; it is not connected to a fetcher, does not cap decompressed bytes, and does not prove production resource enforcement. Separate TLS negative tests verify that a wrong-host certificate and an untrusted local certificate fail before HTTP data; certificate expiry/revocation, redirect-to-denied-origin policy, DNS rebinding, and external routing remain untested.

A successful prototype would not authorize a production fetcher. Production URL fetching requires separate review and all ADR 0002 deterministic tests plus verified worker egress controls.

## References

- [ADR 0001: server-side HTTP URL validation and connection pinning](0001-ssrf-safe-url-validation.md)
- [ADR 0002: SSRF validation implementation blueprint](0002-ssrf-validation-implementation-blueprint.md)
- [Project safe URL validation requirement](../../AGENTS.md#L188)
- [Reqwest client builder API](https://docs.rs/reqwest/latest/reqwest/struct.ClientBuilder.html)
- [Hyper client connectors](https://docs.rs/hyper-util/latest/hyper_util/client/legacy/connect/index.html)
- [Rustls client configuration](https://docs.rs/rustls/latest/rustls/client/struct.ClientConfig.html)
