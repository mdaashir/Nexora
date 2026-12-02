# ADR 0001: Server-side HTTP URL validation and connection pinning

- **Status:** Accepted — design only; implementation not authorized by this ADR
- **Date:** 2026-12-02
- **Scope:** Future URL submission and bounded metadata fetches by a hosted Nexora API or worker

## Context

`crates/domain::SubmittedHttpUrl` is a syntax-only parser for absolute HTTP(S) URLs. It rejects URL userinfo and malformed authority syntax and preserves the parsed URL. It accepts private and loopback literals; it does not resolve DNS, classify destinations, fetch resources, follow redirects, pin connections, or establish SSRF safety. `FixtureUrl` is a separate compile-time policy for the local runtime fixture. Neither parser is authorization to make a server-side request.

A normal HTTP client can resolve a validated name again at connect time, follow redirects automatically, consult proxy environment variables, and decompress an unbounded response. Validating the first URL or its first DNS answer does not prevent a later request reaching a loopback, private, link-local, reserved, or cloud metadata destination. Accordingly, no hosted server-side URL fetcher exists or may be enabled based on parsing alone.

## Decision

When server-side fetching is separately implemented, compose two distinct stages:

1. **Parse and authorize a destination.** Accept only absolute HTTP(S); reject credentials, ambiguous authorities, unsupported ports, unsafe schemes, and any destination that does not meet the documented network policy. Preserve meaningful URL path and query ordering. Redact secret-like query values in logs. Do not treat URL-parser canonicalization as proof that the raw input had an unambiguous authority.
2. **Connect only through a checked, pinned plan.** Use an injectable resolver and connector. Resolve every A and AAAA answer before connection; reject a hostname if any answer violates policy. Pin the selected approved socket address into the actual connection rather than allowing a second ambient DNS lookup. Retain the original hostname for TLS SNI and certificate verification and for HTTP authority/Host. Keep standard certificate and hostname verification enabled. Do not permit environment-controlled proxies to bypass the pin; default to no proxy, or require a separately validated policy-aware proxy.

The address classifier must conservatively reject loopback, private, link-local, unspecified, multicast, reserved, documentation, cloud metadata, IPv4-mapped IPv6, and other non-global or transition forms on both address families. Maintain an explicit, reviewed special-purpose range corpus with the policy version; do not rely on only `is_private` or `is_loopback` helpers as the security policy.

Redirects are disabled in the underlying client. Handle each redirect explicitly: cap hops; resolve `Location` relative to the current URL; parse and authorize it as a new untrusted URL; resolve and classify all new DNS answers; pin the next connection; reject credentials, non-HTTP schemes, unsafe ports and HTTPS-to-HTTP downgrade. Reapply limits and cancellation at every hop.

All operations are resource-bounded and cancellation-aware: DNS, connect, TLS handshake, headers, body/idle and overall timeouts; redirect count; compressed wire bytes; decompressed bytes; response concurrency; and cancellation/backpressure. Apply the same policy to the submitted page, icons, manifests, and every external metadata resource. Do not execute remote JavaScript. Worker network egress restrictions remain mandatory defense in depth; this client policy does not replace firewall or worker isolation.

## Required test gates before enabling any fetch

All tests are deterministic and use injected resolvers/connectors and local fixtures. No third-party website or public service is a required CI dependency.

- Scheme and syntax: absolute HTTP/HTTPS only; reject credentials, unsupported ports, malformed and ambiguous authorities, control characters, unsafe encodings, and forbidden schemes. Verify path and query ordering preservation and safe log redaction.
- Address policy: table-driven IPv4/IPv6 literals for special-use ranges, including mapped IPv4, zone identifiers, transition encodings, documentation, multicast, unspecified and metadata addresses.
- DNS and pinning: reject mixed public/private A/AAAA answers; test empty/error/timeout resolver results; change the fixture DNS answer between validation and connect and assert the connector still uses only the approved pinned socket address; assert TLS SNI, certificate verification and HTTP authority retain the URL hostname.
- Redirects: each hop independently resolves and pins; test relative and absolute redirects, loops and hop limit, credentials, unsafe schemes, private/loopback/link-local/metadata targets, mixed DNS answers, malformed `Location`, downgrade, and cancellation during a hop. Assert the standard client did not follow a redirect implicitly.
- Proxy behavior: hostile upper- and lower-case `HTTP_PROXY`, `HTTPS_PROXY`, `ALL_PROXY`, and `NO_PROXY` environment values must not alter or bypass the pinned route; test the explicit no-proxy default and reject an unapproved proxy configuration.
- Resource behavior: oversized and compressed expansion bodies, slow DNS, slow connect/TLS, slow headers/body, total timeout, concurrency limit, backpressure, and cancellation; prove response memory remains bounded.
- External resource reuse: icons, manifests and metadata URLs receive the same address, redirect, timeout, size and logging policy.
- Network boundary: on an isolated worker, verify egress controls block forbidden ranges independently of the application and document permitted destinations.

A parser test, mocked policy test, successful HTTP status, package build, or the runtime WebView's navigation callback alone never passes these gates or certifies SSRF protection.

## Consequences

- Public URL fetching stays disabled until a reviewable implementation satisfies every test gate and the deployment has verified egress restrictions.
- `SubmittedHttpUrl` remains explicitly syntax-only; do not add destination-authorization meaning to it without a separately reviewed API and typed model.
- Resolver, connector and policy dependencies must be injectable for deterministic DNS-rebinding and connection-pinning tests.
- Timeouts, byte limits, redirect limits, concurrency, and cancellation policy must be typed configuration with conservative validated defaults, not scattered magic constants.
- This ADR does not choose an HTTP client crate, proxy architecture, accepted port set, public-address registry update process, or worker firewall implementation. Those require an implementation proposal with verified compatibility and must be settled before fetching is enabled.
- This ADR does not authorize fetching, public deployment, or handling credentials, cookies, session-bearing URLs, or private network access.

## References

- [AGENTS.md URL submission requirement (line 183)](../../AGENTS.md#L183) and [safe validation requirement (line 188)](../../AGENTS.md#L188)
- [Security implementation gates](../SECURITY.md#future-public-url-validation-gate-p0)
- [Rust `url` crate](https://docs.rs/url/2.5.9/url/)
- [OWASP SSRF Prevention Cheat Sheet](https://cheatsheetseries.owasp.org/cheatsheets/Server_Side_Request_Forgery_Prevention_Cheat_Sheet.html)
- [IANA IPv4 Special-Purpose Address Registry](https://www.iana.org/assignments/iana-ipv4-special-registry/iana-ipv4-special-registry.xhtml)
- [IANA IPv6 Special-Purpose Address Registry](https://www.iana.org/assignments/iana-ipv6-special-registry/iana-ipv6-special-registry.xhtml)
