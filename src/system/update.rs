use chrono::{DateTime, Duration, Utc};
use serde::Deserialize;
use std::fs;
use std::io::Read;
use std::process::{Command, Stdio};

const RELEASES_API_URL: &str =
    "https://api.github.com/repos/NobinSijo7T/clipcraft/releases?per_page=100";
const MAX_RESPONSE_BYTES: usize = 1024 * 1024;
const MAX_RELEASE_TEXT_BYTES: usize = 8 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateRelease {
    pub version: String,
    pub title: String,
    pub notes: String,
    pub published_at: String,
    pub release_url: String,
    pub rpm_asset: Option<UpdateAsset>,
    pub deb_asset: Option<UpdateAsset>,
    pub checksums_asset: Option<UpdateAsset>,
    pub checksums_signature_asset: Option<UpdateAsset>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateAsset {
    pub name: String,
    pub url: String,
}

#[derive(Debug, Deserialize)]
struct GitHubRelease {
    tag_name: String,
    draft: bool,
    prerelease: bool,
    published_at: Option<String>,
    name: Option<String>,
    body: Option<String>,
    html_url: Option<String>,
    assets: Option<Vec<GitHubAsset>>,
}

#[derive(Debug, Deserialize)]
struct GitHubAsset {
    name: String,
    browser_download_url: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct StableVersion {
    major: u64,
    minor: u64,
    patch: u64,
}

pub fn fetch_latest_release() -> Result<UpdateRelease, String> {
    let mut child = Command::new("/usr/bin/curl")
        .args([
            "--silent",
            "--show-error",
            "--fail",
            "--proto",
            "=https",
            "--connect-timeout",
            "5",
            "--max-time",
            "10",
            "--max-filesize",
            &MAX_RESPONSE_BYTES.to_string(),
            "--user-agent",
            concat!("ClipCraft/", env!("CARGO_PKG_VERSION")),
            "--header",
            "Accept: application/vnd.github+json",
            RELEASES_API_URL,
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| format!("Could not start the update check: {error}"))?;

    let mut response = Vec::with_capacity(4096);
    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| "Could not read the update response".to_string())?;
    stdout
        .take((MAX_RESPONSE_BYTES + 1) as u64)
        .read_to_end(&mut response)
        .map_err(|error| format!("Could not read the update response: {error}"))?;

    if response.len() > MAX_RESPONSE_BYTES {
        let _ = child.kill();
        let _ = child.wait();
        return Err("The update response exceeded the size limit".to_string());
    }

    let status = child
        .wait()
        .map_err(|error| format!("Could not finish the update check: {error}"))?;
    if !status.success() {
        if status.code() == Some(22) {
            return Err(
                "GitHub rejected the update check. You may be offline or rate-limited".to_string(),
            );
        }
        return Err(format!(
            "The update check failed (curl exit status {status})"
        ));
    }

    parse_release_response(&response)
}

pub fn parse_release_response(response: &[u8]) -> Result<UpdateRelease, String> {
    let releases: serde_json::Value = serde_json::from_slice(response)
        .map_err(|error| format!("GitHub returned invalid release data: {error}"))?;
    let releases: Vec<GitHubRelease> = serde_json::from_value(releases)
        .map_err(|error| format!("GitHub returned invalid release data: {error}"))?;

    let mut candidates: Vec<(StableVersion, GitHubRelease)> = Vec::new();
    for release in releases {
        if release.draft || release.prerelease {
            continue;
        }
        let Some(version) = parse_stable_version(&release.tag_name) else {
            continue;
        };
        if release
            .published_at
            .as_deref()
            .is_some_and(|value| DateTime::parse_from_rfc3339(value).is_ok())
        {
            candidates.push((version, release));
        }
    }

    candidates.sort_by_key(|candidate| std::cmp::Reverse(candidate.0));
    let Some((version, release)) = candidates.into_iter().next() else {
        return Err("GitHub has no published stable release".to_string());
    };

    let version_text = format!("{}.{}.{}", version.major, version.minor, version.patch);
    let title = truncate_text(
        release
            .name
            .filter(|name| !name.trim().is_empty())
            .unwrap_or_else(|| format!("ClipCraft v{version_text}")),
        MAX_RELEASE_TEXT_BYTES,
    );
    let notes = truncate_text(release.body.unwrap_or_default(), MAX_RELEASE_TEXT_BYTES);
    let published_at = release.published_at.unwrap_or_default();
    let release_url = release
        .html_url
        .filter(|url| is_official_github_url(url))
        .unwrap_or_else(|| {
            format!("https://github.com/NobinSijo7T/clipcraft/releases/tag/v{version_text}")
        });

    let assets: Vec<UpdateAsset> = release
        .assets
        .unwrap_or_default()
        .into_iter()
        .filter_map(|asset| {
            let url = asset.browser_download_url?;
            is_official_github_url(&url).then_some(UpdateAsset {
                name: asset.name,
                url,
            })
        })
        .collect();
    let arch = std::env::consts::ARCH;
    let rpm_asset = assets
        .iter()
        .find(|asset| {
            let name = asset.name.to_ascii_lowercase();
            name.starts_with("clipcraft-")
                && name.ends_with(".rpm")
                && (name.contains(arch) || name.contains("x86_64"))
        })
        .cloned();
    let deb_asset = assets
        .iter()
        .find(|asset| {
            let name = asset.name.to_ascii_lowercase();
            name.starts_with("clipcraft_")
                && name.ends_with(".deb")
                && (name.contains("amd64") || arch == "aarch64")
        })
        .cloned();
    let checksums_asset = assets
        .iter()
        .find(|asset| asset.name.eq_ignore_ascii_case("SHA256SUMS"))
        .cloned();
    let checksums_signature_asset = assets
        .iter()
        .find(|asset| asset.name.eq_ignore_ascii_case("SHA256SUMS.asc"))
        .cloned();

    Ok(UpdateRelease {
        version: version_text,
        title,
        notes,
        published_at,
        release_url,
        rpm_asset,
        deb_asset,
        checksums_asset,
        checksums_signature_asset,
    })
}

pub fn is_newer_version(installed: &str, latest: &str) -> Result<bool, String> {
    let installed = parse_stable_version(installed)
        .ok_or_else(|| "The installed application version is invalid".to_string())?;
    let latest = parse_stable_version(latest)
        .ok_or_else(|| "The available application version is invalid".to_string())?;
    Ok(latest > installed)
}

pub fn open_official_release(version: &str) -> Result<(), String> {
    let version = parse_stable_version(version)
        .ok_or_else(|| "The available application version is invalid".to_string())?;
    let release_url = format!(
        "https://github.com/NobinSijo7T/clipcraft/releases/tag/v{}.{}.{}",
        version.major, version.minor, version.patch
    );
    Command::new("xdg-open")
        .arg(release_url)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(|_| ())
        .map_err(|error| format!("Could not open the official release page: {error}"))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstallationSource {
    OfficialRpmRepository,
    StandaloneRpm,
    OfficialAptRepository,
    StandaloneDeb,
    Unknown,
}

pub fn detect_installation_source() -> InstallationSource {
    if rpm_repository_is_configured() {
        return InstallationSource::OfficialRpmRepository;
    }
    if apt_repository_is_configured() {
        return InstallationSource::OfficialAptRepository;
    }
    if rpm_is_installed() {
        return InstallationSource::StandaloneRpm;
    }
    if deb_is_installed() {
        return InstallationSource::StandaloneDeb;
    }
    InstallationSource::Unknown
}

fn rpm_repository_is_configured() -> bool {
    let mut configured = false;
    if let Ok(entries) = fs::read_dir("/etc/yum.repos.d") {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|value| value.to_str()) != Some("repo") {
                continue;
            }
            if let Ok(text) = fs::read_to_string(path) {
                if rpm_repository_config_text_is_valid(&text) {
                    configured = true;
                }
            }
        }
    }
    configured
}

fn apt_repository_is_configured() -> bool {
    let mut files = vec![std::path::PathBuf::from("/etc/apt/sources.list")];
    if let Ok(entries) = fs::read_dir("/etc/apt/sources.list.d") {
        files.extend(entries.flatten().map(|entry| entry.path()));
    }
    for path in files {
        if let Ok(text) = fs::read_to_string(path) {
            if apt_repository_config_text_is_valid(&text) {
                return true;
            }
        }
    }
    false
}

fn rpm_repository_config_text_is_valid(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    lower.contains("[clipcraft]")
        && lower.contains("name=clipcraft")
        && lower.contains("gpgcheck=1")
        && lower.contains("repo_gpgcheck=1")
        && lower.contains("enabled=1")
}

fn apt_repository_config_text_is_valid(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    lower.contains("clipcraft")
        && lower.contains("types: deb")
        && lower.contains("signed-by:")
        && lower.contains("clipcraft-archive-keyring.gpg")
}

fn rpm_is_installed() -> bool {
    Command::new("/usr/bin/rpm")
        .args(["-q", "clipcraft"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}

fn deb_is_installed() -> bool {
    Command::new("/usr/bin/dpkg-query")
        .args(["-W", "-f=${Status}", "clipcraft"])
        .stdin(Stdio::null())
        .output()
        .is_ok_and(|output| {
            output.status.success()
                && String::from_utf8_lossy(&output.stdout).contains("install ok installed")
        })
}

fn is_official_github_url(url: &str) -> bool {
    let Ok(url) = url::Url::parse(url) else {
        return false;
    };
    url.scheme() == "https"
        && url.host_str() == Some("github.com")
        && (url.path().starts_with("/NobinSijo7T/clipcraft/")
            || url
                .path()
                .starts_with("/NobinSijo7T/clipcraft/releases/download/"))
}

pub fn automatic_check_is_due(
    enabled: bool,
    last_checked_at: Option<&str>,
    now: DateTime<Utc>,
) -> bool {
    if !enabled {
        return false;
    }

    let Some(last_checked_at) = last_checked_at else {
        return true;
    };
    let Ok(last_checked_at) = DateTime::parse_from_rfc3339(last_checked_at) else {
        return true;
    };

    now.signed_duration_since(last_checked_at.with_timezone(&Utc)) >= Duration::hours(24)
}

fn parse_stable_version(value: &str) -> Option<StableVersion> {
    let value = value.strip_prefix('v').unwrap_or(value);
    let mut components = value.split('.');
    let major = parse_version_component(components.next()?)?;
    let minor = parse_version_component(components.next()?)?;
    let patch = parse_version_component(components.next()?)?;
    if components.next().is_some() {
        return None;
    }

    Some(StableVersion {
        major,
        minor,
        patch,
    })
}

fn parse_version_component(value: &str) -> Option<u64> {
    if value.is_empty() || (value.len() > 1 && value.starts_with('0')) {
        return None;
    }
    value.parse().ok()
}

fn truncate_text(mut text: String, max_bytes: usize) -> String {
    if text.len() <= max_bytes {
        return text;
    }
    let mut end = max_bytes;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    text.truncate(end);
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn release_response_accepts_only_published_stable_versions() {
        let response = br#"[
        {
            "tag_name":"v1.10.1",
            "draft":false,
            "prerelease":false,
            "published_at":"2026-11-28T10:00:00Z",
            "name":"ClipCraft v1.10.1",
            "body":"Fixes and improvements.",
            "html_url":"https://github.com/NobinSijo7T/clipcraft/releases/tag/v1.10.1",
            "assets":[
                {"name":"clipcraft-1.10.1-1.x86_64.rpm","browser_download_url":"https://github.com/NobinSijo7T/clipcraft/releases/download/v1.10.1/clipcraft-1.10.1-1.x86_64.rpm"},
                {"name":"clipcraft_1.10.1_amd64.deb","browser_download_url":"https://github.com/NobinSijo7T/clipcraft/releases/download/v1.10.1/clipcraft_1.10.1_amd64.deb"},
                {"name":"SHA256SUMS","browser_download_url":"https://github.com/NobinSijo7T/clipcraft/releases/download/v1.10.1/SHA256SUMS"},
                {"name":"SHA256SUMS.asc","browser_download_url":"https://github.com/NobinSijo7T/clipcraft/releases/download/v1.10.1/SHA256SUMS.asc"}
            ]
        },
        {"tag_name":"v1.11.0-rc.1","draft":false,"prerelease":true,"published_at":"2026-11-29T10:00:00Z"},
        {"tag_name":"v999.0.0","draft":true,"prerelease":false,"published_at":"2026-11-29T10:00:00Z"}
        ]"#;

        let release = parse_release_response(response).unwrap();
        assert_eq!(release.version, "1.10.1");
        assert_eq!(release.title, "ClipCraft v1.10.1");
        assert_eq!(
            release.release_url,
            "https://github.com/NobinSijo7T/clipcraft/releases/tag/v1.10.1"
        );

        let prerelease = br#"[
            {"tag_name":"v1.10.2-rc.1","draft":false,"prerelease":true,"published_at":"2026-11-28T10:00:00Z"},
            {"tag_name":"not-a-version","draft":false,"prerelease":false,"published_at":"2026-11-28T10:00:00Z"}
        ]"#;
        assert!(parse_release_response(prerelease).is_err());
        let draft = br#"[
            {"tag_name":"v1.10.2","draft":true,"prerelease":false,"published_at":"2026-11-28T10:00:00Z"}
        ]"#;
        assert!(parse_release_response(draft).is_err());
    }

    #[test]
    fn release_response_rejects_invalid_versions_and_dates() {
        let invalid_version = br#"[
            {"tag_name":"v1.10.1;echo","draft":false,"prerelease":false,"published_at":"2026-11-28T10:00:00Z"}
        ]"#;
        assert!(parse_release_response(invalid_version).is_err());
        let invalid_date = br#"[
            {"tag_name":"v1.10.1","draft":false,"prerelease":false,"published_at":"yesterday"}
        ]"#;
        assert!(parse_release_response(invalid_date).is_err());
    }

    #[test]
    fn stable_versions_compare_numerically_and_check_window_is_enforced() {
        assert!(is_newer_version("1.9.9", "1.10.0").unwrap());
        assert!(!is_newer_version("1.10.0", "1.9.9").unwrap());
        assert!(is_newer_version("1.0.0", "1.0.1").unwrap());
        assert!(!is_newer_version("1.0.1", "1.0.0").unwrap());
        assert!(!is_newer_version("1.0.0", "1.0.0").unwrap());

        let now = DateTime::parse_from_rfc3339("2026-11-29T10:00:00Z")
            .unwrap()
            .with_timezone(&Utc);
        assert!(!automatic_check_is_due(false, None, now));
        assert!(!automatic_check_is_due(
            true,
            Some("2026-11-28T10:00:01Z"),
            now
        ));
        assert!(automatic_check_is_due(
            true,
            Some("2026-11-28T10:00:00Z"),
            now
        ));
    }

    #[test]
    fn repository_detection_requires_complete_official_configuration() {
        assert!(rpm_repository_config_text_is_valid(
            "[clipcraft]\nname=ClipCraft stable packages\nenabled=1\ngpgcheck=1\nrepo_gpgcheck=1"
        ));
        assert!(!rpm_repository_config_text_is_valid(
            "[clipcraft]\nenabled=1\ngpgcheck=0"
        ));
        assert!(apt_repository_config_text_is_valid(
            "Types: deb\nURIs: https://packages.example/apt\nSuites: stable\nSigned-By: /usr/share/keyrings/clipcraft-archive-keyring.gpg"
        ));
        assert!(!apt_repository_config_text_is_valid(
            "Types: deb\nURIs: https://packages.example/apt\nSuites: stable"
        ));
    }

    #[test]
    fn no_release_or_api_error_returns_a_safe_error() {
        assert!(parse_release_response(b"[]").is_err());
        assert!(parse_release_response(br#"{"message":"API rate limit exceeded"}"#).is_err());
        assert!(parse_release_response(b"not json").is_err());
    }
}
