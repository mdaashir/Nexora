# ADR 0002: SSRF validation implementation blueprint

- **Status:** Proposed implementation blueprint — requires review before code
- **Date:** 2026-12-02
- **Depends on:** [ADR 0001](0001-ssrf-safe-url-validation.md)
- **Scope:** A future, still-disabled server-side metadata-fetch boundary. This record does not enable fetching.

## Current boundary and non-goals

`SubmittedHttpUrl` is a syntax parser. It accepts private and loopback IP literals and must not be used as a network authorization decision. There is no hosted API, DNS resolver, HTTP client, worker, or egress policy in the repository. Do not add a fetch path to the generated desktop runtime. This blueprint does not claim an implementation or security pass, select a client crate, or authorize public URL intake.

## Proposed module and typed flow

Keep the policy pure in `crates/domain` (or a small validation crate once there is a concrete consumer); keep DNS and sockets out of domain code. At the application boundary, use a `UrlFetchService` only after an explicitly approved worker/API composition root exists. Conceptual pipeline:

```text
raw user input
  -> SubmittedHttpUrl (syntax only)
  -> FetchPolicy::authorize(parsed URL)
  -> resolver.resolve_all(host) with a deadline
  -> classify every A and AAAA answer
  -> AuthorizedEndpoint { original URL/hostname, selected SocketAddr, scheme/port, policy version }
  -> pinned connector connects to exactly that SocketAddr
  -> TLS verifies certificate + SNI against original hostname; HTTP authority remains original hostname
  -> bounded response reader (wire bytes and decoded bytes)
```

Do not expose a `ValidatedUrl` that can be passed to arbitrary clients and mistaken for a pinned connection. Keep `AuthorizedEndpoint` and the pinned connector owned by the fetch boundary. A public API may accept the syntax type, but only the fetch service can create an authorized endpoint. The connector must fail closed if the HTTP client re-resolves the hostname, uses a proxy, changes peer address, or loses the hostname used for TLS/authority.

The client must have automatic redirects disabled. On each response, explicitly parse `Location` relative to the prior URL, enforce a small configured hop cap, run the full scheme/credential/port/address/DNS policy again, and create a new pinned connection. Do not forward authorization headers or ambient cookies across redirects. Reject HTTPS-to-HTTP downgrade. Apply identical fetch policy to icons, manifests, and transitive external metadata; do not execute page scripts.

## Address policy ownership

Maintain an explicit, reviewed IPv4/IPv6 special-purpose table tied to IANA registry sources. Reject non-global, reserved, loopback, private, link-local, unspecified, multicast, documentation and metadata ranges, plus IPv4-mapped IPv6 and unsupported transition/tunneling forms. Match IANA per-prefix `Globally Reachable` exceptions rather than blanket-denying an enclosing block (for example, do not reject all of `192.0.0.0/24` when `.9` and `.10` are designated globally reachable). Conversely, ensure separately registered non-global subranges such as `192.0.0.170/31` are rejected. The IANA `64:ff9b::/96` well-known NAT64 prefix is marked globally reachable, while `64:ff9b:1::/48` is local-use; mapped and translation-address behavior still requires dedicated policy and tests. Avoid treating `std::net::IpAddr::is_private` or a hard-coded metadata hostname list as a complete policy. Public-address classification is a policy version, not an eternal property: track registry freshness and review changes before deployment.

For DNS names, query both A and AAAA through an injected resolver, apply bounded answer counts/time and reject if any answer is forbidden. Select an approved address only after all answers are checked. Connect to that exact address, retain the original hostname for TLS SNI, certificate verification and HTTP Host/authority, and inspect the connected peer address before sending application data. Do not fall back to ordinary hostname resolution on connection failure. Decide IPv4/IPv6 selection and retries explicitly without weakening checks.

## Port, proxy and worker boundary

**Approved initial port policy:** permit only HTTP port 80 and HTTPS port 443. Reject any other explicit port before resolution or connection. This is a product security policy, not a property inferred from a URL library. Any future port expansion requires separate threat review and tests.

**Approved initial route:** direct outbound connections only. Ignore/disable proxy configuration from the environment; explicitly test upper- and lowercase `HTTP_PROXY`, `HTTPS_PROXY`, `ALL_PROXY`, and `NO_PROXY`, including library-specific precedence, in a safe subprocess or isolated test environment. The initial implementation must not silently use a system proxy. A source inspection of Reqwest `.no_proxy()` is not a substitute for this environment matrix. If deployment later requires a proxy, it needs a separate reviewed, policy-aware connector that validates and pins the destination at the enforcement point and prevents proxy-side re-resolution to a forbidden peer. Never assume setting the URL resolver alone pins a socket or constrains an HTTP proxy.

Workers must enforce a default-deny egress policy independently of application checks: deny loopback, RFC1918, IPv6 unique-local, link-local, metadata, host/service subnets and other non-public ranges for IPv4/IPv6; allow only explicitly required DNS and destination egress through a documented boundary. Revalidate the policy against actual worker routing, NAT, proxy, IPv6 and DNS setup. No deployment/network policy currently exists; do not claim this defense in depth is present.

## Connector peer-verification gate

The proposed transport-boundary comparison and its acceptance gates are recorded in [ADR 0004](0004-pinned-connector-boundary.md); it does not authorize a production fetcher.

Reqwest 0.12.28's public `ClientBuilder::connector_layer` wraps its sealed private connector request/connection types. The prototype verifies `Response::remote_addr()` only after a response is received. That is useful diagnostic evidence but is too late to enforce the required rule: reject an actual peer-address mismatch before sending HTTP request bytes. Do not treat the custom DNS resolver, `remote_addr()`, or a generic Tower layer as this enforcement.

Before a production fetch service is approved, either prove an explicitly reviewed connector integration can compare the selected authorized `SocketAddr` to the connected socket peer before the HTTP client writes request data, or select a reviewed lower-level connector architecture that owns that sequence. Add a loopback negative test where the connector reaches a deliberately mismatched peer and the fixture proves it received zero HTTP bytes. This design decision must preserve the approved 80/443-only policy, original-host TLS verification and HTTP authority, no-proxy route, deadlines, and cancellation. No such production connector exists in this repository yet; public fetching remains disabled.

## Resource and data policy

Create typed startup-validated configuration for DNS timeout/answer cap, connection/TLS timeout, per-read idle timeout, total request deadline, redirect cap, compressed wire-byte cap, decoded-byte cap, concurrency/backpressure and cancellation. Each page/icon/manifest fetch has an independent bounded budget; decompression must not evade the decoded-byte limit. Avoid unbounded buffering and redirects. Redact credentials and sensitive query values in structured logs; do not persist fetched HTML or secrets by default. Do not execute JavaScript. Use ordinary certificate verification and platform roots; no “accept invalid certs” switch is allowed.

## Deterministic test plan

### Pure policy tests

- Absolute HTTP and HTTPS; unsupported schemes, missing/ambiguous authority, userinfo, unsafe ports and parser-normalization edge cases.
- Table-driven special IPv4/IPv6 addresses and boundaries: loopback, private, link-local, unspecified, multicast, documentation, reserved, metadata, mapped IPv4, zone IDs, transition/tunnel cases, and representative global addresses.
- Preserve path, percent-encoding, query ordering and fragments; redact secret-like query values in logging tests.

### Resolver/connector tests with local fakes

- Mixed public/private A and AAAA: reject before connecting; empty/error/too-many answers and timeout.
- Rebinding: first answer is public, subsequent resolver answer is private; prove the connector is invoked once with only the already-authorized `SocketAddr` and never resolves the name again.
- Connector peer mismatch/failure: reject before sending HTTP bytes; no unpinned retry or fallback.
- TLS: assert original host is used for SNI/verification and HTTP authority while TCP connects to the pinned IP; negative certificate/hostname tests retain standard verification.
- Proxy environment matrix (upper/lower case): environment variables do not change the chosen direct route; if a proxy is configured, verify policy enforcement at the proxy boundary or fail closed.
- Redirect server matrix: relative and absolute redirects, limit, loop, malformed Location, userinfo, unsupported scheme, HTTPS downgrade and redirects to loopback/private/link-local/metadata or mixed DNS. Assert every hop receives a fresh authorization/resolve/pin and there is no automatic redirect.
- Body/time budgets: wire and decompressed expansion limits, slow DNS/connect/TLS/headers/body, total timeout, concurrency, cancellation and backpressure. Assert bounded buffering and resources after abort.
- Every external metadata resource follows the same rules; no page JavaScript executes.

Fixtures must bind only to test-controlled loopback sockets and inject DNS answers. Tests must never contact public third-party services. Unit tests demonstrate code behavior but do not prove deployed worker egress controls; keep a separate isolated-network integration gate and logs.

## Implementation phases and blocking questions

1. **No-fetch preparation (approved port/route decisions):** add a pure `FetchPolicy` that applies the 80/443 scheme-port pair, classifies literal IPv4/IPv6 addresses against the reviewed special-address snapshot, returns `RequiresDnsValidation` for hostnames, and evaluates a caller-supplied complete DNS answer set. Empty or mixed/non-global sets are denied; all-candidate answers return `ConnectionCandidatesRequired`, never an authorized destination. Add deterministic boundary tests. It must not perform DNS or network I/O, or be used to authorize a connection before a pinned connector exists. Direct-only routing means the later client must demonstrably ignore proxy environment configuration; this pure policy alone cannot enforce that property.
2. **Transport decision:** compare stable Rust/Tokio HTTP stacks for fixed-IP connection, TLS server-name preservation, peer-address observability, disabled redirects, disabled ambient proxy, streaming limits, platform support, MSRV and licenses. Prototype with local fixtures and lock versions. Verify the exact APIs and integration; do not infer pinning from resolver overrides.
3. **Fetch-service implementation:** only after a separately reviewed architecture approval, place the resolver/connector/fetcher at the API or worker boundary and add the full deterministic matrix.
4. **Egress gate:** configure an authorized disposable worker/network with default-deny policy and verify IPv4, IPv6, redirects, proxies and metadata targets cannot escape the boundary.
5. **Enablement gate:** keep public URL fetching disabled until all code tests and worker egress tests pass, budgets are startup-validated, logging is redacted, and an operator runbook exists.

The initial 80/443-only port policy and direct-only route were approved by the author on 2026-12-02. Open choices requiring review before phase 3 remain: concrete HTTP client/connector stack; public-address/IANA registry update procedure; worker network platform/ownership and egress enforcement; metadata content types, redirect budget and response limits; storage/redaction and data-retention policy. Any proxy support or port expansion requires separate threat review and approval. Record measured limits and deployment details; do not invent defaults or claim public readiness.

## Consequences

- This is an implementation blueprint, not authorization to change security policy or add outbound networking.
- No server-side fetch is safe merely because the input is `SubmittedHttpUrl` or has a public DNS answer.
- DNS pinning, TLS hostname verification, per-hop redirects, bounded I/O, proxy policy and egress controls are independent required gates.
- If any gate cannot be implemented or tested on the authorized worker, retain the limitation: disable server-side fetching and use a documented browser-side/manual fallback where product requirements allow.

## References

- [AGENTS.md URL submission](../../AGENTS.md#L183), [safe validation](../../AGENTS.md#L188), and [request/rate-limit requirements](../../AGENTS.md#L293)
- [Accepted SSRF architecture decision](0001-ssrf-safe-url-validation.md)
- [OWASP SSRF Prevention Cheat Sheet](https://cheatsheetseries.owasp.org/cheatsheets/Server_Side_Request_Forgery_Prevention_Cheat_Sheet.html)
- [IANA IPv4 Special-Purpose Address Registry](https://www.iana.org/assignments/iana-ipv4-special-registry/iana-ipv4-special-registry.xhtml)
- [IANA IPv6 Special-Purpose Address Registry](https://www.iana.org/assignments/iana-ipv6-special-registry/iana-ipv6-special-registry.xhtml)
