//! Nexora's typed domain rules, independent of Tauri, web servers and storage.

pub mod job;
pub mod manifest;

use serde::Deserialize;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use thiserror::Error;
use url::{Host, Url};

/// The fixed development port is not part of a production URL policy.
const FIXTURE_PORT: u16 = 8765;

/// A supported manifest whose URL belongs to the controlled development fixture.
#[derive(Debug, Deserialize)]
#[serde(tag = "schema_version", deny_unknown_fields)]
pub enum FixtureManifest {
    /// Version one defines only the start page; package identity is template-owned.
    #[serde(rename = "1")]
    V1 {
        /// The start page on the fixed loopback origin.
        start_url: FixtureUrl,
    },
}

impl FixtureManifest {
    /// Parse a bundled manifest. Unsupported versions and fields are rejected.
    pub fn from_json(input: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(input)
    }

    /// Return the validated start URL and navigation boundary.
    pub fn start_url(&self) -> &FixtureUrl {
        match self {
            Self::V1 { start_url } => start_url,
        }
    }
}

/// A validated URL on the proof fixture origin, not a public website URL.
#[derive(Clone, Debug, Deserialize)]
#[serde(try_from = "String")]
pub struct FixtureUrl(Url);

/// Reasons for refusing a fixture address.
#[derive(Debug, Error)]
pub enum FixtureUrlError {
    /// The address was not an absolute URL.
    #[error("invalid fixture URL: {0}")]
    Parse(#[from] url::ParseError),
    /// The address did not meet the deliberately narrow fixture policy.
    #[error("expected the HTTP loopback fixture origin without URL credentials")]
    OutsideFixture,
}

impl TryFrom<String> for FixtureUrl {
    type Error = FixtureUrlError;

    fn try_from(raw: String) -> Result<Self, Self::Error> {
        let url = Url::parse(&raw)?;
        if url.scheme() == "http"
            && matches!(url.host(), Some(Host::Ipv4(ip)) if ip.octets() == [127, 0, 0, 1])
            && url.port() == Some(FIXTURE_PORT)
            && has_no_credentials(&url)
        {
            Ok(Self(url))
        } else {
            Err(FixtureUrlError::OutsideFixture)
        }
    }
}

impl FixtureUrl {
    /// The parsed URL used to create the remote WebView.
    pub fn as_url(&self) -> &Url {
        &self.0
    }

    /// Whether a top-level navigation may stay inside this fixture origin.
    pub fn allows_navigation(&self, destination: &Url) -> bool {
        // Origin alone is insufficient: a blob URL can inherit the same origin.
        destination.scheme() == self.0.scheme()
            && destination.origin() == self.0.origin()
            && has_no_credentials(destination)
    }
}

fn has_no_credentials(url: &Url) -> bool {
    url.username().is_empty() && url.password().is_none()
}

/// A syntactically valid absolute HTTP(S) URL submitted as untrusted input.
///
/// This parser rejects unsupported URL syntax and credentials, and preserves the
/// parsed URL. It does not resolve DNS, classify destination IP addresses, pin a
/// connection, validate redirects, or establish SSRF safety.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SubmittedHttpUrl(Url);

/// Reasons a submitted URL is rejected by the syntax-only HTTP URL parser.
#[derive(Debug, Error)]
pub enum SubmittedHttpUrlError {
    /// The input could not be parsed as an absolute URL.
    #[error("invalid absolute URL: {0}")]
    Parse(#[from] url::ParseError),
    /// The URL scheme is not HTTP or HTTPS.
    #[error("only absolute HTTP(S) URLs are accepted")]
    UnsupportedScheme,
    /// URL userinfo is rejected to avoid accepting embedded credentials.
    #[error("credentials in URLs are not accepted")]
    Credentials,
    /// Ambiguous or missing HTTP authority syntax is rejected rather than normalized.
    #[error("HTTP(S) URLs must use an explicit, non-empty authority")]
    MalformedAuthority,
}

impl TryFrom<&str> for SubmittedHttpUrl {
    type Error = SubmittedHttpUrlError;

    fn try_from(raw: &str) -> Result<Self, Self::Error> {
        // Reject parser-recoverable forms such as `https:///host` before WHATWG
        // normalization silently turns them into a different absolute URL.
        if has_ambiguous_http_authority(raw) {
            return Err(SubmittedHttpUrlError::MalformedAuthority);
        }
        let url = Url::parse(raw)?;
        if !matches!(url.scheme(), "http" | "https") {
            return Err(SubmittedHttpUrlError::UnsupportedScheme);
        }
        if !has_no_credentials(&url) {
            return Err(SubmittedHttpUrlError::Credentials);
        }
        Ok(Self(url))
    }
}

fn has_ambiguous_http_authority(raw: &str) -> bool {
    let Some((scheme, rest)) = raw.split_once(':') else {
        return false;
    };
    if !scheme.eq_ignore_ascii_case("http") && !scheme.eq_ignore_ascii_case("https") {
        return false;
    }
    let Some(authority_and_path) = rest.strip_prefix("//") else {
        return true;
    };
    matches!(
        authority_and_path.as_bytes().first(),
        None | Some(b'/') | Some(b'?') | Some(b'#')
    )
}

impl SubmittedHttpUrl {
    /// Return the parsed URL without rewriting its meaningful path or query order.
    pub fn as_url(&self) -> &Url {
        &self.0
    }
}

/// Outcome of the pure URL-policy preflight; no variant performs a network request.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UrlPreflight {
    /// Scheme and explicit-port policy failed.
    Denied,
    /// One literal IP is outside the checked non-global address table.
    /// This is only a candidate; it is not authorization to connect.
    LiteralAddressCandidate(IpAddr),
    /// A hostname requires DNS-answer validation and connection pinning.
    RequiresDnsValidation,
}

/// Outcome when applying the literal-address table to a caller-supplied DNS answer set.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DnsAnswerPreflight {
    /// No answers were supplied, or at least one answer is non-global by policy.
    Denied,
    /// Every supplied answer is a candidate; all answers must still be pinned/checked.
    ConnectionCandidatesRequired,
}

/// Pure policy for syntax-parsed URLs and already-resolved address literals.
///
/// This type never performs DNS or network I/O. Its literal ranges are a manually
/// reviewed policy snapshot, not a live IANA registry check. A public-looking
/// literal or a hostname is never authorized to connect by this preflight alone.
#[derive(Clone, Copy, Debug, Default)]
pub struct FetchPolicy;

impl FetchPolicy {
    /// Construct the initial direct-fetch policy (ports 80 and 443 only).
    pub const fn new() -> Self {
        Self
    }

    /// Check scheme/port policy and classify a literal; request DNS validation for names.
    pub fn preflight(self, url: &SubmittedHttpUrl) -> UrlPreflight {
        let port = url.0.port_or_known_default();
        let port_allowed = matches!(
            (url.0.scheme(), port),
            ("http", Some(80)) | ("https", Some(443))
        );
        if !port_allowed {
            return UrlPreflight::Denied;
        }
        match url.0.host() {
            Some(Host::Ipv4(address)) if is_ipv4_candidate(address) => {
                UrlPreflight::LiteralAddressCandidate(IpAddr::V4(address))
            }
            Some(Host::Ipv6(address)) if is_ipv6_candidate(address) => {
                UrlPreflight::LiteralAddressCandidate(IpAddr::V6(address))
            }
            Some(Host::Ipv4(_) | Host::Ipv6(_)) | None => UrlPreflight::Denied,
            Some(Host::Domain(_)) => UrlPreflight::RequiresDnsValidation,
        }
    }

    /// Classify a supplied DNS answer set for a hostname requiring DNS validation.
    ///
    /// Literal URL hosts are not accepted by this DNS-answer path. Empty or
    /// mixed/non-global answer sets fail closed. A positive result still requires
    /// a connector that pins the actual socket to one checked answer.
    pub fn preflight_answers(
        self,
        url: &SubmittedHttpUrl,
        answers: &[IpAddr],
    ) -> DnsAnswerPreflight {
        if !matches!(self.preflight(url), UrlPreflight::RequiresDnsValidation)
            || answers.is_empty()
            || answers.iter().any(|answer| !is_ip_candidate(*answer))
        {
            DnsAnswerPreflight::Denied
        } else {
            DnsAnswerPreflight::ConnectionCandidatesRequired
        }
    }
}

fn is_ip_candidate(address: IpAddr) -> bool {
    match address {
        IpAddr::V4(address) => is_ipv4_candidate(address),
        IpAddr::V6(address) => is_ipv6_candidate(address),
    }
}

fn is_ipv4_candidate(address: Ipv4Addr) -> bool {
    // Other IANA globally reachable service blocks remain candidates by default;
    // the explicit fail-closed parent ranges below override only their rows.
    let value = u32::from(address);
    // IANA marks the parent 192.0.0.0/24 non-global but explicitly marks
    // .9 and .10 globally reachable. Preserve only those exact exceptions.
    const GLOBALLY_REACHABLE_EXCEPTIONS: &[u32] = &[0xc000_0009, 0xc000_000a];
    if GLOBALLY_REACHABLE_EXCEPTIONS.contains(&value) {
        return true;
    }
    const NON_GLOBAL: &[(u32, u8)] = &[
        (0x0000_0000, 8),  // 0.0.0.0/8, this network
        (0x0a00_0000, 8),  // 10.0.0.0/8, private
        (0x6440_0000, 10), // 100.64.0.0/10, shared address space
        (0x7f00_0000, 8),  // 127.0.0.0/8, loopback
        (0xa9fe_0000, 16), // 169.254.0.0/16, link local and metadata
        (0xac10_0000, 12), // 172.16.0.0/12, private
        (0xc000_0000, 24), // 192.0.0.0/24, non-global except explicit IANA exceptions below
        (0xc058_6300, 24), // 192.88.99.0/24, reachability unspecified; fail closed
        (0xc000_0200, 24), // 192.0.2.0/24, documentation
        (0xc0a8_0000, 16), // 192.168.0.0/16, private
        (0xc612_0000, 15), // 198.18.0.0/15, benchmarking
        (0xc633_6400, 24), // 198.51.100.0/24, documentation
        (0xcb00_7100, 24), // 203.0.113.0/24, documentation
        (0xe000_0000, 4),  // 224.0.0.0/4, multicast
        (0xf000_0000, 4),  // 240.0.0.0/4, reserved
    ];
    let value = u32::from(address);
    !NON_GLOBAL
        .iter()
        .any(|(network, prefix)| in_ipv4_prefix(value, *network, *prefix))
}

fn in_ipv4_prefix(address: u32, network: u32, prefix: u8) -> bool {
    let mask = u32::MAX.checked_shl(u32::from(32 - prefix)).unwrap_or(0);
    address & mask == network & mask
}

fn is_ipv6_candidate(address: Ipv6Addr) -> bool {
    let value = u128::from(address);
    // Never treat an IPv4-mapped IPv6 literal as a globally reachable IPv6
    // destination; classify it through a separately reviewed dual-stack policy.
    if address.to_ipv4_mapped().is_some() {
        return false;
    }
    // Global unicast is currently allocated from 2000::/3. The well-known
    // globally reachable NAT64 prefix 64:ff9b::/96 is an explicit exception.
    // Apply the special-purpose table to either accepted allocation below.
    let in_global_unicast = in_ipv6_prefix(value, 0x2000_0000_0000_0000_0000_0000_0000_0000, 3);
    let in_well_known_nat64 = in_ipv6_prefix(value, 0x0064_ff9b_0000_0000_0000_0000_0000_0000, 96);
    if !in_global_unicast && !in_well_known_nat64 {
        return false;
    }
    // Manual IANA snapshot checked 2026-12-10: 2001::/23 is non-global;
    // allow only the listed globally reachable service/anycast exceptions.
    const GLOBALLY_REACHABLE_2001_EXCEPTIONS: &[(u128, u8)] = &[
        (0x2001_0001_0000_0000_0000_0000_0000_0001, 128), // PCP anycast
        (0x2001_0001_0000_0000_0000_0000_0000_0002, 128), // TURN anycast
        (0x2001_0001_0000_0000_0000_0000_0000_0003, 128), // DNS-SD anycast
        (0x2001_0003_0000_0000_0000_0000_0000_0000, 32),  // AMT
        (0x2001_0004_0112_0000_0000_0000_0000_0000, 48),  // AS112-v6
        (0x2001_0020_0000_0000_0000_0000_0000_0000, 28),  // ORCHIDv2
        (0x2001_0030_0000_0000_0000_0000_0000_0000, 28),  // Drone Remote ID DETs
    ];
    if in_ipv6_prefix(value, 0x2001_0000_0000_0000_0000_0000_0000_0000, 23) {
        return GLOBALLY_REACHABLE_2001_EXCEPTIONS
            .iter()
            .any(|(network, prefix)| in_ipv6_prefix(value, *network, *prefix));
    }
    const NON_GLOBAL: &[(u128, u8)] = &[
        (0x0000_0000_0000_0000_0000_0000_0000_0000, 128), // unspecified
        (0x0000_0000_0000_0000_0000_0000_0000_0001, 128), // loopback
        (0x0000_0000_0000_0000_0000_0000_0000_0000, 96),  // IPv4-mapped
        (0x0064_ff9b_0001_0000_0000_0000_0000_0000, 48),  // local-use NAT64
        (0x2001_0000_0000_0000_0000_0000_0000_0000, 32),  // Teredo
        (0x2002_0000_0000_0000_0000_0000_0000_0000, 16),  // 6to4
        (0x0100_0000_0000_0000_0000_0000_0000_0000, 64),  // discard-only
        (0x0100_0000_0000_0000_0000_0001_0000_0000, 64),  // dummy prefix
        (0x2001_0002_0000_0000_0000_0000_0000_0000, 48),  // benchmarking
        (0x2001_0db8_0000_0000_0000_0000_0000_0000, 32),  // documentation
        (0x3fff_0000_0000_0000_0000_0000_0000_0000, 20),  // documentation
        (0x5f00_0000_0000_0000_0000_0000_0000_0000, 16),  // SRv6 SIDs
        (0xfc00_0000_0000_0000_0000_0000_0000_0000, 7),   // unique local
        (0xfe80_0000_0000_0000_0000_0000_0000_0000, 10),  // link local
        (0xff00_0000_0000_0000_0000_0000_0000_0000, 8),   // multicast
    ];
    let value = u128::from(address);
    !NON_GLOBAL
        .iter()
        .any(|(network, prefix)| in_ipv6_prefix(value, *network, *prefix))
}

fn in_ipv6_prefix(address: u128, network: u128, prefix: u8) -> bool {
    let mask = u128::MAX.checked_shl(u32::from(128 - prefix)).unwrap_or(0);
    address & mask == network & mask
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn submitted_http_url_preserves_path_query_order_and_fragment() {
        for input in [
            "https://example.test/a%2Fb?z=2&a=1#section",
            "http://192.168.1.2:8080/private",
            "https://[::1]/loopback",
        ] {
            let parsed = SubmittedHttpUrl::try_from(input).unwrap();
            assert_eq!(parsed.as_url().as_str(), input);
        }
    }

    #[test]
    fn submitted_http_url_rejects_relative_unsafe_and_credentialed_inputs() {
        for input in [
            "/relative/path",
            "javascript:alert(1)",
            "file:///etc/passwd",
            "ftp://example.test/file",
            "http://user@example.test/",
            "https://:password@example.test/",
            "https://user:password@example.test/",
        ] {
            assert!(SubmittedHttpUrl::try_from(input).is_err(), "{input}");
        }
    }

    #[test]
    fn submitted_http_url_requires_an_absolute_http_authority() {
        for input in ["", "http:", "https:///missing-host", "http://[::1"] {
            assert!(SubmittedHttpUrl::try_from(input).is_err(), "{input}");
        }
    }

    #[test]
    fn fetch_policy_allows_only_http_80_and_https_443_syntax() {
        let policy = FetchPolicy::new();
        for (input, allowed) in [
            ("http://example.test/", true),
            ("http://example.test:80/", true),
            ("https://example.test/", true),
            ("https://example.test:443/", true),
            ("http://example.test:443/", false),
            ("https://example.test:80/", false),
            ("http://example.test:8080/", false),
        ] {
            let url = SubmittedHttpUrl::try_from(input).unwrap();
            let expected = if allowed {
                UrlPreflight::RequiresDnsValidation
            } else {
                UrlPreflight::Denied
            };
            assert_eq!(policy.preflight(&url), expected, "{input}");
        }
    }

    #[test]
    fn fetch_policy_rejects_non_global_ipv4_and_ipv6_literals() {
        let policy = FetchPolicy::new();
        for input in [
            "http://0.1.2.3/",
            "http://10.0.0.1/",
            "http://100.64.0.1/",
            "http://127.0.0.1/",
            "http://127.1/",
            "http://0177.0.0.1/",
            "http://0x7f000001/",
            "http://2130706433/",
            "http://169.254.1.1/",
            "http://172.16.0.1/",
            "http://192.0.0.1/",
            "http://192.0.0.8/",
            "http://192.0.0.11/",
            "http://192.0.0.169/",
            "http://192.0.0.172/",
            "http://192.88.99.1/",
            "http://192.88.99.2/",
            "http://192.88.99.3/",
            "http://192.0.0.170/",
            "http://192.0.0.171/",
            "http://192.0.2.1/",
            "http://192.88.99.2/",
            "http://192.168.1.1/",
            "http://198.18.0.1/",
            "http://198.51.100.1/",
            "http://203.0.113.1/",
            "http://224.0.0.1/",
            "http://240.0.0.1/",
            "http://255.255.255.255/",
            "http://[::]/",
            "http://[::1]/",
            "http://[::ffff:192.0.2.1]/",
            "http://[::ffff:8.8.8.8]/",
            "http://[64:ff9b:1::1]/",
            "http://[2001:0::1]/",
            "http://[2002:0808:0808::]/",
            "http://[100::1]/",
            "http://[2001:db8::1]/",
            "http://[3fff::1]/",
            "http://[5f00::1]/",
            "http://[fc00::1]/",
            "http://[fe80::1]/",
            "http://[ff02::1]/",
        ] {
            let url = SubmittedHttpUrl::try_from(input).unwrap();
            assert_eq!(policy.preflight(&url), UrlPreflight::Denied, "{input}");
        }
    }

    #[test]
    fn fetch_policy_marks_representative_public_ip_literals_as_candidates() {
        let policy = FetchPolicy::new();
        for (input, address) in [
            ("https://8.8.8.8/", IpAddr::V4(Ipv4Addr::new(8, 8, 8, 8))),
            (
                "https://192.0.0.9/",
                IpAddr::V4(Ipv4Addr::new(192, 0, 0, 9)),
            ),
            (
                "https://192.0.0.10/",
                IpAddr::V4(Ipv4Addr::new(192, 0, 0, 10)),
            ),
            (
                "https://192.31.196.1/",
                IpAddr::V4(Ipv4Addr::new(192, 31, 196, 1)),
            ),
            (
                "https://192.52.193.1/",
                IpAddr::V4(Ipv4Addr::new(192, 52, 193, 1)),
            ),
            (
                "https://192.175.48.1/",
                IpAddr::V4(Ipv4Addr::new(192, 175, 48, 1)),
            ),
            (
                "https://[2001:1::1]/",
                IpAddr::V6("2001:1::1".parse().unwrap()),
            ),
            (
                "https://[2001:1::2]/",
                IpAddr::V6("2001:1::2".parse().unwrap()),
            ),
            (
                "https://[2001:1::3]/",
                IpAddr::V6("2001:1::3".parse().unwrap()),
            ),
            (
                "https://[2001:3::1]/",
                IpAddr::V6("2001:3::1".parse().unwrap()),
            ),
            (
                "https://[2001:4:112::1]/",
                IpAddr::V6("2001:4:112::1".parse().unwrap()),
            ),
            (
                "https://[2001:20::1]/",
                IpAddr::V6("2001:20::1".parse().unwrap()),
            ),
            (
                "https://[2001:30::1]/",
                IpAddr::V6("2001:30::1".parse().unwrap()),
            ),
            (
                "https://[64:ff9b::808:808]/",
                IpAddr::V6("64:ff9b::808:808".parse().unwrap()),
            ),
            (
                "https://[2606:4700:4700::1111]/",
                IpAddr::V6("2606:4700:4700::1111".parse().unwrap()),
            ),
        ] {
            let url = SubmittedHttpUrl::try_from(input).unwrap();
            assert_eq!(
                policy.preflight(&url),
                UrlPreflight::LiteralAddressCandidate(address),
                "{input}"
            );
        }

        let hostname = SubmittedHttpUrl::try_from("https://example.test/").unwrap();
        assert_eq!(
            policy.preflight(&hostname),
            UrlPreflight::RequiresDnsValidation
        );
        // The pure policy requests DNS validation; it does not authorize a connection.
    }

    #[test]
    fn fetch_policy_requires_dns_validation_for_hostnames() {
        let policy = FetchPolicy::new();
        for input in ["http://example.test/", "https://example.test:443/"] {
            let url = SubmittedHttpUrl::try_from(input).unwrap();
            assert_eq!(policy.preflight(&url), UrlPreflight::RequiresDnsValidation);
        }
    }

    #[test]
    fn fetch_policy_rejects_non_global_ipv6_allocations() {
        let policy = FetchPolicy::new();
        for input in [
            "http://[3fff::1]/",
            "http://[4000::1]/",
            "http://[2001::1]/",       // IANA 2001::/23, no global exception
            "http://[2001:1::4]/",     // adjacent to assigned anycast exceptions
            "http://[2001:2::1]/",     // benchmarking
            "http://[2001:4:111::1]/", // outside AS112-v6 /48
            "http://[2001:10::1]/",    // reachability unspecified/deprecated
            "http://[2001:1f::1]/",    // outside ORCHIDv2 /28
            "http://[2001:40::1]/",    // outside DETs /28
        ] {
            let url = SubmittedHttpUrl::try_from(input).unwrap();
            assert_eq!(policy.preflight(&url), UrlPreflight::Denied, "{input}");
        }
        for input in ["http://[2000::1]/", "https://[2606:4700:4700::1111]/"] {
            let url = SubmittedHttpUrl::try_from(input).unwrap();
            assert!(
                matches!(
                    policy.preflight(&url),
                    UrlPreflight::LiteralAddressCandidate(_)
                ),
                "{input}"
            );
        }
    }

    #[test]
    fn fetch_policy_dns_answers_fail_closed_for_empty_or_mixed_sets() {
        let policy = FetchPolicy::new();
        let hostname = SubmittedHttpUrl::try_from("https://example.test/").unwrap();
        assert_eq!(
            policy.preflight_answers(&hostname, &[]),
            DnsAnswerPreflight::Denied
        );

        let mixed_ipv4 = ["8.8.8.8".parse().unwrap(), "10.0.0.1".parse().unwrap()];
        assert_eq!(
            policy.preflight_answers(&hostname, &mixed_ipv4),
            DnsAnswerPreflight::Denied
        );

        let mixed_dual_stack = [
            "2606:4700:4700::1111".parse().unwrap(),
            "::1".parse().unwrap(),
        ];
        assert_eq!(
            policy.preflight_answers(&hostname, &mixed_dual_stack),
            DnsAnswerPreflight::Denied
        );
    }

    #[test]
    fn fetch_policy_dns_answers_require_connection_pinning() {
        let policy = FetchPolicy::new();
        let hostname = SubmittedHttpUrl::try_from("https://example.test/").unwrap();
        let public_answers = [
            "8.8.8.8".parse().unwrap(),
            "2606:4700:4700::1111".parse().unwrap(),
        ];
        assert_eq!(
            policy.preflight_answers(&hostname, &public_answers),
            DnsAnswerPreflight::ConnectionCandidatesRequired
        );
    }

    #[test]
    fn fetch_policy_dns_answers_apply_2001_registry_exceptions_fail_closed() {
        let policy = FetchPolicy::new();
        let hostname = SubmittedHttpUrl::try_from("https://example.test/").unwrap();
        let global_exceptions = [
            "2001:1::1".parse().unwrap(),
            "2001:3::1".parse().unwrap(),
            "2001:4:112::1".parse().unwrap(),
            "2001:20::1".parse().unwrap(),
            "2001:30::1".parse().unwrap(),
        ];
        assert_eq!(
            policy.preflight_answers(&hostname, &global_exceptions),
            DnsAnswerPreflight::ConnectionCandidatesRequired
        );

        let mixed = ["2001:1::1".parse().unwrap(), "2001::1".parse().unwrap()];
        assert_eq!(
            policy.preflight_answers(&hostname, &mixed),
            DnsAnswerPreflight::Denied
        );
    }

    #[test]
    fn fetch_policy_dns_answers_apply_iana_2001_exceptions_without_authorizing() {
        let policy = FetchPolicy::new();
        let hostname = SubmittedHttpUrl::try_from("https://example.test/").unwrap();
        let globally_reachable_exceptions = [
            "2001:1::1".parse().unwrap(),
            "2001:1::2".parse().unwrap(),
            "2001:1::3".parse().unwrap(),
            "2001:3::1".parse().unwrap(),
            "2001:4:112::1".parse().unwrap(),
            "2001:20::1".parse().unwrap(),
            "2001:30::1".parse().unwrap(),
        ];
        assert_eq!(
            policy.preflight_answers(&hostname, &globally_reachable_exceptions),
            DnsAnswerPreflight::ConnectionCandidatesRequired
        );

        let mixed = ["2001:1::1".parse().unwrap(), "2001::1".parse().unwrap()];
        assert_eq!(
            policy.preflight_answers(&hostname, &mixed),
            DnsAnswerPreflight::Denied
        );
    }

    #[test]
    fn fetch_policy_dns_answers_cannot_authorize_literal_url_hosts() {
        let policy = FetchPolicy::new();
        let literal = SubmittedHttpUrl::try_from("https://8.8.8.8/").unwrap();
        let answers = ["8.8.8.8".parse().unwrap()];
        assert_eq!(
            policy.preflight_answers(&literal, &answers),
            DnsAnswerPreflight::Denied
        );
    }

    #[test]
    fn fetch_policy_dns_answers_reject_special_purpose_ipv6_allocations() {
        let policy = FetchPolicy::new();
        let hostname = SubmittedHttpUrl::try_from("https://example.test/").unwrap();
        for answer in ["2001:db8::1", "fc00::1", "fe80::1", "::ffff:8.8.8.8"] {
            let parsed: IpAddr = answer.parse().unwrap();
            assert_eq!(
                policy.preflight_answers(&hostname, &[parsed]),
                DnsAnswerPreflight::Denied,
                "{answer}"
            );
        }
    }

    #[test]
    fn manifest_preserves_path_query_and_fragment() {
        let manifest = FixtureManifest::from_json(
            r#"{"schema_version":"1","start_url":"http://127.0.0.1:8765/index.html?b=2&a=1#top"}"#,
        )
        .unwrap();
        assert_eq!(
            manifest.start_url().as_url().as_str(),
            "http://127.0.0.1:8765/index.html?b=2&a=1#top"
        );
    }

    #[test]
    fn manifest_rejects_unknown_versions_and_fields() {
        for input in [
            r#"{"schema_version":"2","start_url":"http://127.0.0.1:8765/"}"#,
            r#"{"schema_version":"1","start_url":"http://127.0.0.1:8765/","extra":true}"#,
            r#"{"schema_version":"1"}"#,
        ] {
            assert!(FixtureManifest::from_json(input).is_err(), "{input}");
        }
    }

    #[test]
    fn fixture_rejects_other_origins_and_credentials() {
        for input in [
            "/index.html",
            "https://127.0.0.1:8765/",
            "http://localhost:8765/",
            "http://127.0.0.1/",
            "http://[::1]:8765/",
            "http://user:password@127.0.0.1:8765/",
        ] {
            assert!(FixtureUrl::try_from(input.to_owned()).is_err(), "{input}");
        }
    }

    #[test]
    fn navigation_only_allows_credential_free_http_on_the_fixture_origin() {
        let fixture = FixtureUrl::try_from("http://127.0.0.1:8765/".to_owned()).unwrap();
        for (input, allowed) in [
            ("http://127.0.0.1:8765/next.html#anchor", true),
            ("http://127.0.0.1:8766/", false),
            ("http://localhost:8765/", false),
            ("https://127.0.0.1:8765/", false),
            ("blob:http://127.0.0.1:8765/test", false),
            ("file:///index.html", false),
            ("http://user@127.0.0.1:8765/", false),
        ] {
            assert_eq!(
                fixture.allows_navigation(&Url::parse(input).unwrap()),
                allowed,
                "{input}"
            );
        }
    }
}
