use chrono::{DateTime, Duration, Utc};
use serde::Deserialize;
use std::io::Read;
use std::process::{Command, Stdio};

const RELEASES_API_URL: &str = "https://api.github.com/repos/NobinSijo7T/clipcraft/releases/latest";
const MAX_RESPONSE_BYTES: usize = 1024 * 1024;
const MAX_RELEASE_TEXT_BYTES: usize = 8 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateRelease {
    pub version: String,
    pub title: String,
    pub notes: String,
    pub published_at: String,
    pub release_url: String,
}

#[derive(Debug, Deserialize)]
struct GitHubRelease {
    tag_name: String,
    draft: bool,
    prerelease: bool,
    published_at: Option<String>,
    name: Option<String>,
    body: Option<String>,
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
        return Err(format!(
            "The update check failed (curl exit status {status})"
        ));
    }

    parse_release_response(&response)
}

pub fn parse_release_response(response: &[u8]) -> Result<UpdateRelease, String> {
    let release: GitHubRelease = serde_json::from_slice(response)
        .map_err(|error| format!("GitHub returned invalid release data: {error}"))?;
    if release.draft || release.prerelease {
        return Err("GitHub did not return a published stable release".to_string());
    }

    let version = parse_stable_version(&release.tag_name)
        .ok_or_else(|| "GitHub returned an invalid stable version tag".to_string())?;
    let published_at = release
        .published_at
        .filter(|value| DateTime::parse_from_rfc3339(value).is_ok())
        .ok_or_else(|| "GitHub returned an invalid release date".to_string())?;
    let version_text = format!("{}.{}.{}", version.major, version.minor, version.patch);
    let title = truncate_text(
        release
            .name
            .filter(|name| !name.trim().is_empty())
            .unwrap_or_else(|| format!("ClipCraft v{version_text}")),
        MAX_RELEASE_TEXT_BYTES,
    );
    let notes = truncate_text(release.body.unwrap_or_default(), MAX_RELEASE_TEXT_BYTES);

    Ok(UpdateRelease {
        version: version_text.clone(),
        title,
        notes,
        published_at,
        release_url: format!(
            "https://github.com/NobinSijo7T/clipcraft/releases/tag/v{version_text}"
        ),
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
        let response = br#"{
            "tag_name":"v1.10.1",
            "draft":false,
            "prerelease":false,
            "published_at":"2026-11-28T10:00:00Z",
            "name":"ClipCraft v1.10.1",
            "body":"Fixes and improvements."
        }"#;

        let release = parse_release_response(response).unwrap();
        assert_eq!(release.version, "1.10.1");
        assert_eq!(release.title, "ClipCraft v1.10.1");
        assert_eq!(
            release.release_url,
            "https://github.com/NobinSijo7T/clipcraft/releases/tag/v1.10.1"
        );

        let prerelease = br#"{"tag_name":"v1.10.2-rc.1","draft":false,"prerelease":true,"published_at":"2026-11-28T10:00:00Z"}"#;
        assert!(parse_release_response(prerelease).is_err());
        let draft = br#"{"tag_name":"v1.10.2","draft":true,"prerelease":false,"published_at":"2026-11-28T10:00:00Z"}"#;
        assert!(parse_release_response(draft).is_err());
    }

    #[test]
    fn release_response_rejects_invalid_versions_and_dates() {
        let invalid_version = br#"{"tag_name":"v1.10.1;echo","draft":false,"prerelease":false,"published_at":"2026-11-28T10:00:00Z"}"#;
        assert!(parse_release_response(invalid_version).is_err());
        let invalid_date = br#"{"tag_name":"v1.10.1","draft":false,"prerelease":false,"published_at":"yesterday"}"#;
        assert!(parse_release_response(invalid_date).is_err());
    }

    #[test]
    fn stable_versions_compare_numerically_and_check_window_is_enforced() {
        assert!(is_newer_version("1.9.9", "1.10.0").unwrap());
        assert!(!is_newer_version("1.10.0", "1.9.9").unwrap());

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
}
