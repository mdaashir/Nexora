# Proposal: public pre-send peer-verification hook for Reqwest

- **Status:** Proposed upstream API request; not submitted upstream and not implemented locally.
- **Date:** 2026-12-04 (reviewed against Reqwest 0.12.28 and 0.13.5 source)
- **Related:** [ADR 0002 connector peer-verification gate](0002-ssrf-validation-implementation-blueprint.md#connector-peer-verification-gate), [ADR 0004 connector boundary](0004-pinned-connector-boundary.md).

## Problem

Nexora is required to use Reqwest + rustls for server-side URL validation. The pinned Reqwest 0.12.28 public connector layer wraps private sealed request/connection types; its public `Response::remote_addr()` appears only after receiving a response. Neither offers Nexora a supported way to reject a connected-peer mismatch **before any HTTP request bytes are sent**. Private-field access, layout assumptions, reflection, `unsafe` downcasts, and post-response checks are not acceptable substitutes.

## Proposed API contract

Request a stable public, fallible connection-validation hook in the Reqwest connector path. The hook must receive immutable, typed metadata containing:

- original request scheme, normalized hostname and effective port;
- the connector-selected/connected `SocketAddr` peer;
- whether the connection is direct or proxied;
- the connection attempt identity needed to distinguish retries/reconnects.

The hook must complete before Reqwest/Hyper writes request headers or body. A rejection must close the stream, return a typed connect/security error, and prohibit fallback hostname resolution or retry on a different peer unless the application explicitly starts a new fully validated attempt. The API must not let a callback replace TLS hostname verification or mutate the request authority. For HTTPS, SNI and certificate verification continue to use the original hostname; HTTP `Host`/`:authority` remains the original origin. Proxy use must be explicit and distinguishable; the initial Nexora policy remains direct-only.

Reqwest maintainers should choose the least disruptive API shape: for example, an opt-in `ClientBuilder` callback over a public `ConnectionInfo` value invoked after socket connect and before TLS/HTTP request writes. Naming and exact Rust types are intentionally left to maintainers; the ordering and failure semantics above are mandatory. The hook must be documented for DNS overrides, multiple A/AAAA answers, IPv4/IPv6, retries, pool reuse, TLS and proxies. If pooled connections cannot be validated against an authorization token without exposing unsafe reuse, the API should support disabling reuse for the request/client or associating immutable validation context with each pooled connection.

## Required upstream test contract

- Local fake resolver returns an approved address; instrumented connector reports the actual peer.
- Matching peer permits the request and fixture observes the expected origin/authority.
- Mismatched peer rejects before the fixture receives **any** HTTP bytes; assert zero request headers/body, not merely an error response.
- DNS answers change between validation and connection; connection uses only the pinned approved peer, with no second unvalidated lookup.
- Redirects remain independently controlled and create a fresh validation/connection attempt.
- HTTPS verifies the original hostname while TCP connects to the selected peer; wrong-host and untrusted certificates fail before HTTP data.
- Proxy settings cannot silently divert a direct-only request; pooling/retry behavior does not bypass validation.
- Timeout and cancellation close the stream without leaking tasks or reusing an unvalidated connection.

The upstream tests should use deterministic loopback fixtures and avoid public destinations. API acceptance is not evidence that Nexora's worker egress policy is enforced.

## Source review result

A bounded crates.io lookup identified stable Reqwest 0.13.5 (MSRV 1.85, compatible with this workspace's Rust 1.92). Source inspection of both 0.12.28 and 0.13.5 shows `ClientBuilder::connector_layer` remains bounded by Reqwest-private boxed service, `Unnameable` request and `Conn` response types; the URI and underlying connection fields remain private. `Response::remote_addr()` remains post-response. No supported pre-send peer-verification hook was found in 0.13.5. A bounded search of the official Reqwest repository's recent commits and issues found no matching public hook/discussion; that search is not exhaustive and no upstream issue was filed. This is a source/API review, not a runtime test; do not infer that a minor-version upgrade solves peer enforcement.

## Nexora decision until resolved

The author authorized submitting this request upstream; it was filed as [Reqwest issue #3158](https://github.com/seanmonstar/reqwest/issues/3158). This does not change the mandatory stack, add a fork, or authorize production fetching. Continue treating `FetchPolicy` outcomes as non-authorizing. Public URL fetching remains disabled until Reqwest exposes a supported hook, a loopback prototype proves the negative peer-mismatch case before request bytes, the full ADR 0002 matrix passes, and a default-deny worker egress gate is separately verified. If upstream declines or cannot provide the hook, seek an explicit author decision before considering a maintained fork or stack deviation.

## References

- [Reqwest 0.12.28 ClientBuilder](https://docs.rs/reqwest/0.12.28/reqwest/struct.ClientBuilder.html)
- [ADR 0002 SSRF validation implementation blueprint](0002-ssrf-validation-implementation-blueprint.md)
- [ADR 0004 pinned connector boundary](0004-pinned-connector-boundary.md)
- [AGENTS.md mandatory URL validation and SSRF requirements](../../AGENTS.md#L183)
- [AGENTS.md mandatory technology stack](../../AGENTS.md#L28)
