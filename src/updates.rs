use serde_json::Value;

#[derive(Debug, Clone)]
pub struct PendingUpdate {
    pub version: String,
    pub installer_path: std::path::PathBuf,
}

pub fn is_newer_version(candidate: &str, current: &str) -> bool {
    match (parse_version(candidate), parse_version(current)) {
        (Some(c), Some(cur)) => c > cur,
        _ => false,
    }
}

pub fn parse_version(text: &str) -> Option<(u64, u64, u64)> {
    let trimmed = text.trim().trim_start_matches('v');
    let mut parts = trimmed.split('.');
    let major = parts.next()?.parse::<u64>().ok()?;
    let minor = parts.next()?.parse::<u64>().ok()?;
    let patch = parts.next()?.parse::<u64>().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some((major, minor, patch))
}

pub fn tag_version(tag: &str) -> Option<String> {
    let version = tag.trim().trim_start_matches('v');
    parse_version(version)?;
    Some(version.to_string())
}

pub fn find_setup_asset_url(release: &Value, version: &str) -> Option<String> {
    let assets = release.get("assets")?.as_array()?;
    let target = format!("ToastBar-{version}-Setup.exe");
    assets
        .iter()
        .find(|asset| asset.get("name").and_then(|n| n.as_str()) == Some(target.as_str()))
        .and_then(|asset| asset.get("browser_download_url"))
        .and_then(|url| url.as_str())
        .map(str::to_string)
}

pub fn check(current: &str) -> Option<PendingUpdate> {
    let client = reqwest::blocking::Client::builder()
        .timeout(std::time::Duration::from_secs(15))
        .build()
        .ok()?;
    let response = client
        .get("https://api.github.com/repos/CrowKing63/ToastBar/releases/latest")
        .header("User-Agent", "ToastBar")
        .send()
        .ok()?;
    let release: Value = response.json().ok()?;
    if release.get("prerelease").and_then(|p| p.as_bool()).unwrap_or(false) {
        return None;
    }
    let tag = release.get("tag_name")?.as_str()?;
    let version = tag_version(tag)?;
    if !is_newer_version(&version, current) {
        return None;
    }
    let url = find_setup_asset_url(&release, &version)?;
    let bytes = client.get(url).send().ok()?.bytes().ok()?;
    let path = std::env::temp_dir().join(format!("ToastBar-{version}-Setup.exe"));
    std::fs::write(&path, &bytes).ok()?;
    Some(PendingUpdate {
        version,
        installer_path: path,
    })
}

pub fn apply(update: &PendingUpdate) -> bool {
    let flag = std::env::temp_dir().join("toastbar-update-restart.flag");
    if std::fs::write(&flag, b"1").is_err() {
        return false;
    }
    std::process::Command::new(&update.installer_path)
        .args(["/VERYSILENT", "/SUPPRESSMSGBOXES"])
        .spawn()
        .is_ok()
}
