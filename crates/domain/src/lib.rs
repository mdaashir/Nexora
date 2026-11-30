//! Typed inputs for Nexora's controlled runtime proof, independent of Tauri.

use serde::Deserialize;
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

#[cfg(test)]
mod tests {
    use super::*;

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
