//! The immutable, versioned description of what one build request should produce.
//!
//! A manifest is untrusted wherever it is read, so reading one from JSON applies
//! the same checks as creating one. Accepting a manifest does **not** show that
//! its URL is safe to fetch: hostnames are not resolved here.
//!
//! Icons and permissions are not part of version 1, because nothing validates
//! them yet. Version 1 is not frozen until something persists it.

use crate::job::{BuildJob, SigningRequirement};
use crate::{FetchPolicy, SubmittedHttpUrl, SubmittedHttpUrlError, UrlPreflight};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::fmt;
use std::num::NonZeroU32;
use thiserror::Error;

/// Longest accepted start URL, in bytes of its parsed form.
const MAX_URL_BYTES: usize = 2048;
/// Longest accepted application name, in characters.
const MAX_APP_NAME_CHARS: usize = 64;
/// Longest accepted application identifier, in bytes.
const MAX_APP_ID_BYTES: usize = 127;

/// Characters that are unsafe in a file name on a supported platform.
const RESERVED_NAME_CHARS: [char; 9] = ['<', '>', ':', '"', '/', '\\', '|', '?', '*'];

/// Words Java forbids as package segments, which would break an Android build.
const JAVA_RESERVED: [&str; 53] = [
    "abstract",
    "assert",
    "boolean",
    "break",
    "byte",
    "case",
    "catch",
    "char",
    "class",
    "const",
    "continue",
    "default",
    "do",
    "double",
    "else",
    "enum",
    "extends",
    "false",
    "final",
    "finally",
    "float",
    "for",
    "goto",
    "if",
    "implements",
    "import",
    "instanceof",
    "int",
    "interface",
    "long",
    "native",
    "new",
    "null",
    "package",
    "private",
    "protected",
    "public",
    "return",
    "short",
    "static",
    "strictfp",
    "super",
    "switch",
    "synchronized",
    "this",
    "throw",
    "throws",
    "transient",
    "true",
    "try",
    "void",
    "volatile",
    "while",
];

/// One platform, architecture and package format that can be requested.
///
/// The variants are the initial architecture matrix, not a support claim; see
/// [`Target::blocked_reason`] and the platform verification matrix in the docs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Deserialize, Serialize)]
pub enum Target {
    /// Windows x86_64, NSIS `.exe` installer.
    #[serde(rename = "windows-x64-nsis")]
    WindowsX64Nsis,
    /// macOS x86_64, `.dmg`.
    #[serde(rename = "macos-x64-dmg")]
    MacosX64Dmg,
    /// Linux x86_64, `.deb`.
    #[serde(rename = "linux-x64-deb")]
    LinuxX64Deb,
    /// Android arm64, `.apk`.
    #[serde(rename = "android-arm64-apk")]
    AndroidArm64Apk,
    /// iOS arm64, `.ipa`.
    #[serde(rename = "ios-arm64-ipa")]
    IosArm64Ipa,
}

impl Target {
    /// Every target, including blocked ones, so a UI can explain each.
    pub const ALL: [Self; 5] = [
        Self::WindowsX64Nsis,
        Self::MacosX64Dmg,
        Self::LinuxX64Deb,
        Self::AndroidArm64Apk,
        Self::IosArm64Ipa,
    ];

    /// Why this target cannot be requested, or `None` if it is eligible.
    ///
    /// Eligible means only that nothing known forbids it. A worker must still
    /// match it, and no eligible target is claimed as a supported release.
    pub fn blocked_reason(self) -> Option<&'static str> {
        match self {
            Self::WindowsX64Nsis | Self::LinuxX64Deb => None,
            Self::AndroidArm64Apk => Some("popup denial and WebView isolation are unverified"),
            Self::MacosX64Dmg => Some("no macOS build, signing or notarization is verified"),
            Self::IosArm64Ipa => Some("no iOS build, provisioning or distribution is verified"),
        }
    }

    /// The targets that "Select All" means.
    pub fn eligible() -> impl Iterator<Item = Self> {
        Self::ALL
            .into_iter()
            .filter(|target| target.blocked_reason().is_none())
    }
}

/// An approved runtime template. Unknown versions cannot be represented.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub enum TemplateVersion {
    /// The first runtime template.
    #[serde(rename = "1")]
    V1,
}

/// A display name for the generated application.
///
/// It is free text for display. Never use it in a shell command or build markup
/// or code from it by string concatenation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppName(String);

impl AppName {
    /// The name exactly as accepted.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<&str> for AppName {
    type Error = ManifestError;

    fn try_from(raw: &str) -> Result<Self, Self::Error> {
        let length = raw.chars().count();
        let acceptable = (1..=MAX_APP_NAME_CHARS).contains(&length)
            && raw.trim() == raw
            && !raw.starts_with('.')
            && !raw.ends_with('.')
            && !is_windows_device_name(raw)
            && !raw
                .chars()
                .any(|c| c.is_control() || is_deceptive(c) || RESERVED_NAME_CHARS.contains(&c));
        if acceptable {
            Ok(Self(raw.to_owned()))
        } else {
            Err(ManifestError::AppName)
        }
    }
}

// Characters that reorder, break or hide text without being Unicode "control"
// characters. Zero-width joiners stay allowed: scripts and emoji need them.
fn is_deceptive(c: char) -> bool {
    matches!(
        c,
        // Bidirectional controls.
        '\u{061C}' | '\u{200E}' | '\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}'
        // Line and paragraph separators.
        | '\u{2028}' | '\u{2029}'
        // Invisible characters.
        | '\u{200B}' | '\u{2060}' | '\u{FEFF}'
    )
}

// Windows reserves these as file names, with or without an extension.
fn is_windows_device_name(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or(name).trim_end();
    let stem = stem.to_ascii_lowercase();
    matches!(stem.as_str(), "con" | "prn" | "aux" | "nul")
        || stem
            .strip_prefix("com")
            .or_else(|| stem.strip_prefix("lpt"))
            .is_some_and(|number| matches!(number.as_bytes(), [b'1'..=b'9']))
}

/// A reverse-DNS application identifier accepted by all five platforms.
///
/// It must stay the same across updates of one application. This type checks
/// syntax only, not that the requester owns the domain it resembles.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppId(String);

impl AppId {
    /// The identifier.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<&str> for AppId {
    type Error = ManifestError;

    fn try_from(raw: &str) -> Result<Self, Self::Error> {
        // Lowercase letters and digits only: Android rejects hyphens and Apple
        // rejects underscores.
        let valid_segment = |segment: &str| {
            segment.starts_with(|c: char| c.is_ascii_lowercase())
                && segment
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
                && !JAVA_RESERVED.contains(&segment)
        };
        if raw.len() <= MAX_APP_ID_BYTES
            && raw.contains('.')
            && !is_windows_device_name(raw)
            && raw.split('.').all(valid_segment)
        {
            Ok(Self(raw.to_owned()))
        } else {
            Err(ManifestError::AppId)
        }
    }
}

/// Why a manifest was refused. Messages never include the submitted URL.
#[derive(Debug, Error)]
pub enum ManifestError {
    /// The start URL is not an acceptable absolute HTTP(S) URL.
    #[error("start URL is invalid: {0}")]
    Url(#[from] SubmittedHttpUrlError),
    /// The start URL exceeds the size limit.
    #[error("start URL is longer than {MAX_URL_BYTES} bytes")]
    UrlTooLong,
    /// The port or literal address is refused by [`FetchPolicy`].
    #[error("start URL must use HTTP on 80 or HTTPS on 443 and a public destination")]
    UrlDenied,
    /// The application name is empty, too long or has refused characters.
    #[error("application name is not acceptable")]
    AppName,
    /// The application identifier is not portable reverse-DNS.
    #[error("application identifier is not a portable reverse-DNS name")]
    AppId,
    /// A build must request at least one target.
    #[error("no target was requested")]
    NoTargets,
    /// Each target may be requested once.
    #[error("target {0:?} was requested more than once")]
    DuplicateTarget(Target),
    /// The target cannot currently be built.
    #[error("target {target:?} is unavailable: {reason}")]
    TargetUnavailable {
        /// The refused target.
        target: Target,
        /// Why it is refused.
        reason: &'static str,
    },
}

/// A validated, immutable build request description.
#[derive(Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(try_from = "Wire", into = "Wire")]
pub struct BuildManifest {
    template_version: TemplateVersion,
    start_url: SubmittedHttpUrl,
    app_name: AppName,
    app_id: AppId,
    // Ordered, so equal requests serialize identically.
    targets: BTreeSet<Target>,
}

impl BuildManifest {
    /// Check the parts of a request and combine them.
    pub fn new(
        template_version: TemplateVersion,
        start_url: SubmittedHttpUrl,
        app_name: AppName,
        app_id: AppId,
        targets: impl IntoIterator<Item = Target>,
    ) -> Result<Self, ManifestError> {
        if start_url.as_url().as_str().len() > MAX_URL_BYTES {
            return Err(ManifestError::UrlTooLong);
        }
        if FetchPolicy::new().preflight(&start_url) == UrlPreflight::Denied {
            return Err(ManifestError::UrlDenied);
        }
        let mut unique = BTreeSet::new();
        for target in targets {
            if let Some(reason) = target.blocked_reason() {
                return Err(ManifestError::TargetUnavailable { target, reason });
            }
            if !unique.insert(target) {
                return Err(ManifestError::DuplicateTarget(target));
            }
        }
        if unique.is_empty() {
            return Err(ManifestError::NoTargets);
        }
        Ok(Self {
            template_version,
            start_url,
            app_name,
            app_id,
            targets: unique,
        })
    }

    /// Parse and fully validate a manifest. Unknown versions and fields are rejected.
    pub fn from_json(input: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(input)
    }

    /// The runtime template to build from.
    pub fn template_version(&self) -> TemplateVersion {
        self.template_version
    }

    /// The URL the generated application opens. It may carry a sensitive query.
    pub fn start_url(&self) -> &SubmittedHttpUrl {
        &self.start_url
    }

    /// The display name.
    pub fn app_name(&self) -> &AppName {
        &self.app_name
    }

    /// The stable application identifier.
    pub fn app_id(&self) -> &AppId {
        &self.app_id
    }

    /// The requested targets, without duplicates and in a fixed order.
    pub fn targets(&self) -> impl Iterator<Item = Target> + '_ {
        self.targets.iter().copied()
    }

    /// One queued job for each target.
    ///
    /// The caller decides signing per target, because it depends on the signing
    /// service and release policy, which a manifest must not control.
    pub fn new_jobs(
        &self,
        max_attempts: NonZeroU32,
        signing: impl Fn(Target) -> SigningRequirement,
    ) -> Vec<(Target, BuildJob)> {
        self.targets()
            .map(|target| (target, BuildJob::new(signing(target), max_attempts)))
            .collect()
    }
}

// A derived `Debug` would put the URL's path and query into logs.
impl fmt::Debug for BuildManifest {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("BuildManifest")
            .field("template_version", &self.template_version)
            .field(
                "start_origin",
                &self.start_url.as_url().origin().ascii_serialization(),
            )
            .field("app_name", &self.app_name)
            .field("app_id", &self.app_id)
            .field("targets", &self.targets)
            .finish()
    }
}

/// The JSON form, before validation.
#[derive(Deserialize, Serialize)]
#[serde(tag = "schema_version", deny_unknown_fields)]
enum Wire {
    #[serde(rename = "1")]
    V1 {
        template_version: TemplateVersion,
        start_url: String,
        app_name: String,
        app_id: String,
        targets: Vec<Target>,
    },
}

impl TryFrom<Wire> for BuildManifest {
    type Error = ManifestError;

    fn try_from(wire: Wire) -> Result<Self, Self::Error> {
        let Wire::V1 {
            template_version,
            start_url,
            app_name,
            app_id,
            targets,
        } = wire;
        Self::new(
            template_version,
            SubmittedHttpUrl::try_from(start_url.as_str())?,
            AppName::try_from(app_name.as_str())?,
            AppId::try_from(app_id.as_str())?,
            targets,
        )
    }
}

impl From<BuildManifest> for Wire {
    fn from(manifest: BuildManifest) -> Self {
        Self::V1 {
            template_version: manifest.template_version,
            start_url: manifest.start_url.as_url().as_str().to_owned(),
            app_name: manifest.app_name.0,
            app_id: manifest.app_id.0,
            targets: manifest.targets.into_iter().collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::job::{JobState, Stage};
    use serde_json::{Value, json};

    const URL: &str = "https://example.test/app?z=2&a=1#start";

    fn manifest(url: &str, targets: &[Target]) -> Result<BuildManifest, ManifestError> {
        BuildManifest::new(
            TemplateVersion::V1,
            SubmittedHttpUrl::try_from(url)?,
            AppName::try_from("Example")?,
            AppId::try_from("test.example.app")?,
            targets.iter().copied(),
        )
    }

    fn wire() -> Value {
        json!({
            "schema_version": "1",
            "template_version": "1",
            "start_url": URL,
            "app_name": "Example",
            "app_id": "test.example.app",
            "targets": ["linux-x64-deb", "windows-x64-nsis"],
        })
    }

    fn parse(value: &Value) -> Result<BuildManifest, serde_json::Error> {
        BuildManifest::from_json(&value.to_string())
    }

    #[test]
    fn json_round_trips_with_targets_in_a_fixed_order() {
        let parsed = parse(&wire()).unwrap();
        let mut expected = wire();
        expected["targets"] = json!(["windows-x64-nsis", "linux-x64-deb"]);
        let serialized = serde_json::to_value(&parsed).unwrap();
        assert_eq!(serialized, expected);
        assert_eq!(parse(&serialized).unwrap(), parsed);
        assert_eq!(parsed.start_url().as_url().as_str(), URL);
    }

    #[test]
    fn json_is_validated_like_a_new_manifest() {
        for (field, value) in [
            ("schema_version", json!("2")),
            ("template_version", json!("2")),
            ("start_url", json!("file:///etc/passwd")),
            ("start_url", json!("https://user:secret@example.test/")),
            ("start_url", json!("http://127.0.0.1/")),
            ("app_name", json!("../escape")),
            ("app_id", json!("Example")),
            ("targets", json!([])),
            ("targets", json!(["linux-x64-deb", "linux-x64-deb"])),
            ("targets", json!(["android-arm64-apk"])),
            ("targets", json!(["plan9-x64"])),
            ("build_hook", json!("rm -rf /")),
        ] {
            let mut input = wire();
            input[field] = value;
            assert!(parse(&input).is_err(), "accepted {field}: {}", input[field]);
        }
    }

    #[test]
    fn repeated_json_keys_are_rejected() {
        let valid = wire().to_string();
        for repeated in [r#""schema_version":"1""#, r#""app_name":"Other""#] {
            let input = valid.replacen('{', &format!("{{{repeated},"), 1);
            assert!(
                BuildManifest::from_json(&input).is_err(),
                "accepted {repeated}"
            );
        }
    }

    #[test]
    fn every_missing_field_is_rejected() {
        for field in wire().as_object().unwrap().keys() {
            let mut input = wire();
            input.as_object_mut().unwrap().remove(field);
            assert!(parse(&input).is_err(), "accepted without {field}");
        }
    }

    #[test]
    fn start_url_must_satisfy_the_fetch_policy_and_size_limit() {
        let target = [Target::LinuxX64Deb];
        for url in [
            "http://10.0.0.1/",
            "http://169.254.169.254/latest",
            "https://[::1]/",
            "https://example.test:8443/",
            "http://example.test:443/",
        ] {
            assert!(
                matches!(manifest(url, &target), Err(ManifestError::UrlDenied)),
                "accepted {url}"
            );
        }
        let prefix = "https://example.test/";
        let longest = format!("{prefix}{}", "a".repeat(MAX_URL_BYTES - prefix.len()));
        assert!(manifest(&longest, &target).is_ok());
        assert!(matches!(
            manifest(&format!("{longest}a"), &target),
            Err(ManifestError::UrlTooLong)
        ));
    }

    #[test]
    fn only_eligible_targets_can_be_requested() {
        let all: Vec<_> = Target::eligible().collect();
        assert_eq!(all, [Target::WindowsX64Nsis, Target::LinuxX64Deb]);
        assert!(manifest(URL, &all).is_ok());

        for target in Target::ALL {
            match target.blocked_reason() {
                None => assert!(manifest(URL, &[target]).is_ok()),
                Some(expected) => assert!(matches!(
                    manifest(URL, &[target]),
                    Err(ManifestError::TargetUnavailable { reason, .. }) if reason == expected
                )),
            }
        }
    }

    #[test]
    fn application_names_are_checked() {
        for name in [
            "Example",
            "Café 音楽 & News",
            "Console",
            "COM10",
            "👩\u{200D}💻",
            &"a".repeat(MAX_APP_NAME_CHARS),
        ] {
            assert!(AppName::try_from(name).is_ok(), "refused {name}");
        }
        for name in [
            "",
            " ",
            " padded",
            "padded ",
            ".hidden",
            "trailing.",
            "a/b",
            "a\\b",
            "a:b",
            "line\nbreak",
            "nul\0",
            "evil\u{202E}txt",
            "line\u{2028}break",
            "para\u{2029}break",
            "\u{200B}",
            "con",
            "NUL.txt",
            "Com1",
            "lpt9",
            &"a".repeat(MAX_APP_NAME_CHARS + 1),
        ] {
            assert!(AppName::try_from(name).is_err(), "accepted {name:?}");
        }
    }

    #[test]
    fn application_identifiers_are_portable_reverse_dns() {
        for id in ["test.example", "io.example.app2"] {
            assert!(AppId::try_from(id).is_ok(), "refused {id}");
        }
        let too_long = format!("a.{}", "b".repeat(MAX_APP_ID_BYTES - 1));
        for id in [
            "",
            "example",
            ".example.app",
            "example.app.",
            "example..app",
            "Example.app",
            "example.my-app",
            "example.my_app",
            "example.2app",
            "example.new",
            "example.éapp",
            "con.example",
            &too_long,
        ] {
            assert!(AppId::try_from(id).is_err(), "accepted {id:?}");
        }
    }

    #[test]
    fn each_target_gets_an_independent_queued_job() {
        let request = manifest(URL, &[Target::LinuxX64Deb, Target::WindowsX64Nsis]).unwrap();
        let mut jobs = request.new_jobs(NonZeroU32::MIN, |target| match target {
            Target::WindowsX64Nsis => SigningRequirement::Required,
            _ => SigningRequirement::NotRequired,
        });
        assert_eq!(
            jobs.iter().map(|(target, _)| *target).collect::<Vec<_>>(),
            [Target::WindowsX64Nsis, Target::LinuxX64Deb]
        );
        assert!(jobs.iter().all(|(_, job)| job.state() == JobState::Queued));

        jobs[1].1.cancel().unwrap();
        let windows = &mut jobs[0].1;
        let attempt = windows.claim().unwrap();
        for stage in [Stage::Building, Stage::Packaging, Stage::Signing] {
            windows.advance(attempt, stage).unwrap();
        }
    }

    #[test]
    fn debug_output_omits_the_url_path_and_query() {
        let request = manifest(
            "https://example.test/private-path?token=secret",
            &[Target::LinuxX64Deb],
        )
        .unwrap();
        let debug = format!("{request:?}");
        assert!(debug.contains("https://example.test"));
        assert!(!debug.contains("private-path") && !debug.contains("secret"));
    }
}
