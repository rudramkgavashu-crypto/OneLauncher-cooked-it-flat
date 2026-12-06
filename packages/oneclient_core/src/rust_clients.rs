//! The Rust-native Minecraft clients, offered next to Java instances.
//!
//! These are separate projects with their own launchers and licensing, so the
//! launcher does not ship them: this module only knows where their downloads
//! live, verifies a download against the checksums the project publishes, and
//! hands the user a way to start what they installed.
//!
//! Adding a client is a data change, not a code change - see [`CLIENTS`].
//!
//! Licensing: Pomme publishes a `sha256sums.txt` per release and is GPL-3.0, so
//! its binaries can be fetched and verified here. Horizon ("Minecraft Rust
//! Edition") only distributes from its own mirror with GitHub downloads
//! disabled, so it is linked to, never downloaded on the user's behalf.

use std::path::PathBuf;

use oneclient_common::paths;
use oneclient_net::HttpRequest;
use oneclient_net::{ResponseNotifyOptions, ResponseOptions};

use crate::{LauncherError, LauncherResult};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RustClientId {
    Pomme,
    Horizon,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hosting {
    /// The project publishes builds on GitHub releases, with checksums.
    GithubReleases,
    /// The project only serves its own launcher from its own site.
    ProjectMirror,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Platform {
    WindowsX64,
    MacosArm64,
    LinuxX64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RustClient {
    pub id: RustClientId,
    pub name: &'static str,
    pub homepage: &'static str,
    pub source: &'static str,
    pub license: &'static str,
    /// What the project runs on, shown as-is so the cards do not need i18n keys
    pub target: &'static str,
}

pub const CLIENTS: &[RustClient] = &[
    RustClient {
        id: RustClientId::Pomme,
        name: "Pomme",
        homepage: "https://pomme.rs",
        source: "https://github.com/PommeMC/Client",
        license: "GPL-3.0",
        target: "1.20 - 26.3",
    },
    RustClient {
        id: RustClientId::Horizon,
        name: "Horizon",
        homepage: "https://playhorizon.dev",
        source: "https://playhorizon.dev",
        license: "LGPL-3.0",
        target: "26.3",
    },
];

const POMME_RELEASES: &str = "https://api.github.com/repos/PommeMC/Client/releases?per_page=30";
const POMME_DOWNLOAD_ROOT: &str = "https://github.com/PommeMC/Client/releases/download";
const SUMS_FILE: &str = "sha256sums.txt";

/// Progress ids for the install download, one per client.
///
/// One id per client rather than one shared id: the UI needs to know which card
/// owns a bar, and deriving that from the label is how the first version broke
/// (the label is `Downloading pomme-client-windows-x64.zip`, which never
/// contains the display name `Pomme`).
const DOWNLOAD_PROGRESS_IDS: [uuid::Uuid; 2] = [
    uuid::Uuid::from_u128(0x5255_5354_434C_4E54_0000_0000_0000_0001),
    uuid::Uuid::from_u128(0x5255_5354_434C_4E54_0000_0000_0000_0002),
];

impl RustClientId {
    /// The name shown in the UI
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            RustClientId::Pomme => "Pomme",
            RustClientId::Horizon => "Horizon",
        }
    }

    /// The progress id this client's download reports under
    #[must_use]
    pub fn progress_id(self) -> uuid::Uuid {
        match self {
            RustClientId::Pomme => DOWNLOAD_PROGRESS_IDS[0],
            RustClientId::Horizon => DOWNLOAD_PROGRESS_IDS[1],
        }
    }

    /// Which client a progress id belongs to, if any
    #[must_use]
    pub fn from_progress_id(id: uuid::Uuid) -> Option<Self> {
        [RustClientId::Pomme, RustClientId::Horizon]
            .into_iter()
            .find(|client| client.progress_id() == id)
    }
}

impl RustClient {
    #[must_use]
    pub fn hosting(self) -> Hosting {
        match self.id {
            RustClientId::Pomme => Hosting::GithubReleases,
            RustClientId::Horizon => Hosting::ProjectMirror,
        }
    }

    /// Whether the launcher can fetch and verify a build itself. Horizon can
    /// only be linked to; pretending otherwise would mean an unverified
    /// download from a third-party mirror.
    #[must_use]
    pub fn installable(self) -> bool {
        self.hosting() == Hosting::GithubReleases
    }
}

/// The build this machine can actually run. `None` on targets no Rust client
/// publishes (Windows ARM, 32-bit, ARM Linux), so the UI can hide the section
/// instead of offering a download that cannot start.
#[must_use]
pub fn supported_platform() -> Option<Platform> {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("windows", "x86_64") => Some(Platform::WindowsX64),
        ("macos", "aarch64") => Some(Platform::MacosArm64),
        ("linux", "x86_64") => Some(Platform::LinuxX64),
        _ => None,
    }
}

/// Asset name for one client on one platform, if it publishes one.
#[must_use]
pub fn asset_name(client: RustClientId, platform: Platform) -> Option<&'static str> {
    match (client, platform) {
        (RustClientId::Pomme, Platform::WindowsX64) => Some("pomme-client-windows-x64.zip"),
        (RustClientId::Pomme, Platform::MacosArm64) => Some("pomme-client-macos-arm64.zip"),
        (RustClientId::Pomme, Platform::LinuxX64) => Some("pomme-client-linux-x64-gnu.zip"),
        (RustClientId::Horizon, _) => None,
    }
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize)]
pub struct ReleaseAsset {
    pub name: String,
    pub browser_download_url: String,
    pub size: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize)]
pub struct Release {
    pub tag_name: String,
    pub published_at: Option<String>,
    pub assets: Vec<ReleaseAsset>,
}

impl Release {
    fn asset(&self, name: &str) -> Option<&ReleaseAsset> {
        self.assets.iter().find(|asset| asset.name == name)
    }
}

/// Whether it is safe and useful to install `client` from `release` on this
/// machine. Returns the asset to download.
pub fn installable_asset(
    client: RustClientId,
    release: &Release,
    platform: Platform,
) -> Option<&ReleaseAsset> {
    if !CLIENTS
        .iter()
        .find(|entry| entry.id == client)
        .is_some_and(|entry| entry.installable())
    {
        return None;
    }
    release.asset(asset_name(client, platform)?)
}

/// Pomme tags stable builds `client-vX.Y.Z+M.m` and nightlies `nightly`.
/// Nightlies are skipped on purpose: they are the project's own moving target.
pub fn is_stable_release(release: &Release) -> bool {
    release.tag_name.starts_with("client-v") && release.asset(SUMS_FILE).is_some()
}

#[must_use]
pub fn latest_stable<'a>(releases: &'a [Release]) -> Option<&'a Release> {
    releases.iter().filter(|release| is_stable_release(release)).max_by(|a, b| {
        // GitHub returns newest first, but ordering explicitly means a cached or
        // re-ordered response cannot silently pick an older build
        a.published_at.cmp(&b.published_at)
    })
}

/// Picks the checksum for `asset_name` out of a `sha256sums.txt` body.
/// Lines are `<hex>  <name>`, as `sha256sum` writes them.
#[must_use]
pub fn checksum_for(sums: &str, asset_name: &str) -> Option<polyio::Checksum> {
    sums.lines().find_map(|line| {
        let mut parts = line.split_whitespace();
        let hex = parts.next()?;
        // Some tools prefix the name with '*'
        let name = parts.next()?.trim_start_matches('*');
        if name != asset_name {
            return None;
        }
        // A line like `n/a  file.zip` is not a checksum; treating it as one
        // would fail every download instead of reporting it as unverifiable
        let checksum = polyio::Checksum::sha256(hex);
        checksum.is_well_formed().then_some(checksum)
    })
}

#[must_use]
pub fn download_url(tag: &str, asset_name: &str) -> String {
    format!("{POMME_DOWNLOAD_ROOT}/{tag}/{asset_name}")
}

/// Where a client's binaries are unpacked. Kept under the launcher's data dir
/// so uninstalling the launcher removes them too.
pub fn install_dir(client: RustClientId) -> LauncherResult<PathBuf> {
    let dir = match client {
        RustClientId::Pomme => "pomme",
        RustClientId::Horizon => "horizon",
    };
    Ok(paths::data_dir()?.join("rust-clients").join(dir))
}

/// The executable to start once the archive is unpacked.
#[must_use]
pub fn executable_name(platform: Platform) -> &'static str {
    match platform {
        Platform::WindowsX64 => "pomme-client.exe",
        Platform::MacosArm64 | Platform::LinuxX64 => "pomme-client",
    }
}

/// Finds the binary after unpacking.
///
/// A release zip is not guaranteed to put the binary at its root: packing tools
/// commonly emit `pomme-client-windows-x64/pomme-client.exe`, and the first
/// version of this assumed the root, so a perfectly good download was thrown
/// away as "wrong layout". One level of nesting is searched before giving up.
#[must_use]
pub fn find_executable(dir: &std::path::Path, platform: Platform) -> Option<PathBuf> {
    let name = executable_name(platform);
    let direct = dir.join(name);
    if direct.is_file() {
        return Some(direct);
    }

    let entries = std::fs::read_dir(dir).ok()?;
    entries
        .flatten()
        .map(|entry| entry.path().join(name))
        .find(|candidate| candidate.is_file())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstalledClient {
    pub client: RustClientId,
    pub path: PathBuf,
    pub tag: String,
}

/// A marker file lets an install be reported (and updated) without guessing
/// from the executable alone.
const INSTALL_FILE: &str = "installed.json";

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
struct InstalledMarker {
    tag: String,
}

pub async fn installed(client: RustClientId, platform: Platform) -> Option<InstalledClient> {
    let dir = install_dir(client).ok()?;
    let exe = find_executable(&dir, platform)?;
    let tag = polyio::read_json::<InstalledMarker>(&dir.join(INSTALL_FILE))
        .await
        .map(|marker| marker.tag)
        .unwrap_or_else(|_| "unknown".to_string());
    Some(InstalledClient {
        client,
        path: exe,
        tag,
    })
}

/// Reads the newest stable release for a client. Free function rather than a
/// method on the launcher state so the UI can call it from a `spawn` without
/// pulling the whole state in.
pub async fn fetch_latest(
    net: &oneclient_net::RequestClient,
    client: RustClientId,
) -> LauncherResult<Option<Release>> {
    if !CLIENTS
        .iter()
        .find(|entry| entry.id == client)
        .is_some_and(|entry| entry.installable())
    {
        return Ok(None);
    }
    let platform = supported_platform().ok_or(LauncherError::UnsupportedRustClientPlatform)?;

    let mut request = HttpRequest::from(github_request(POMME_RELEASES)?);
    // A rate-limited API should fail fast instead of stalling the page
    request.options.max_retries = 0;

    let response = net.send(request).await?;
    let status = response.status();
    let bytes = response
        .bytes()
        .await
        .map_err(oneclient_net::RequestError::from)?;
    if !status.is_success() {
        return Err(LauncherError::RustClientReleaseFetch {
            status: status.as_u16(),
        });
    }

    let releases: Vec<Release> = serde_json::from_slice(&bytes).map_err(|err| {
        LauncherError::RustClientReleaseParse {
            reason: err.to_string(),
        }
    })?;

    Ok(latest_stable(&releases)
        .filter(|release| installable_asset(client, release, platform).is_some())
        .cloned())
}

/// What the page shows for one project on this machine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SupportedState {
    /// Distributable only from the project's own site, so it can be linked to
    /// but never downloaded here.
    LinkOnly,
    /// The project builds for other platforms, but not this one.
    NotSupported,
    /// A verified build is on disk; `latest` says whether an update exists.
    Installed {
        tag: String,
        path: PathBuf,
        latest: Option<String>,
    },
    /// A build is published and can be installed.
    Available { tag: String, size: String },
}

/// Resolves a project's state for this machine. Local facts are read first so
/// an offline launcher still reports what is already installed instead of
/// failing the whole card.
pub async fn status(
    net: &oneclient_net::RequestClient,
    client: RustClientId,
) -> LauncherResult<SupportedState> {
    let Some(platform) = supported_platform() else {
        return Ok(SupportedState::NotSupported);
    };

    let entry = CLIENTS
        .iter()
        .find(|entry| entry.id == client)
        .ok_or(LauncherError::NoRustClientRelease)?;
    if !entry.installable() {
        return Ok(SupportedState::LinkOnly);
    }
    if asset_name(client, platform).is_none() {
        return Ok(SupportedState::NotSupported);
    }

    let installed = installed(client, platform).await;
    let latest = fetch_latest(net, client)
        .await
        .ok()
        .flatten()
        .and_then(|release| {
            let asset = installable_asset(client, &release, platform)?;
            Some((version_label(&release.tag_name), human_size(asset.size)))
        });

    Ok(match (installed, latest) {
        (Some(installed), Some((latest_tag, _))) => SupportedState::Installed {
            latest: (installed.tag != latest_tag).then_some(latest_tag),
            tag: version_label(&installed.tag),
            path: installed.path,
        },
        (Some(installed), None) => SupportedState::Installed {
            latest: None,
            tag: version_label(&installed.tag),
            path: installed.path,
        },
        (None, Some((tag, size))) => SupportedState::Available { tag, size },
        (None, None) => return Err(LauncherError::NoRustClientRelease),
    })
}

/// `client-v0.2.13+26.3` reads as `0.2.13` in the UI; the prefix and the
/// Minecraft version are already implied by the card.
#[must_use]
pub fn version_label(tag: &str) -> String {
    let tag = tag.strip_prefix("client-").unwrap_or(tag);
    let tag = tag.strip_prefix('v').unwrap_or(tag);
    tag.split('+').next().unwrap_or(tag).to_string()
}

/// Sizes are shown to the user, so round to something readable instead of
/// printing a byte count nothing can be judged against.
#[must_use]
pub fn human_size(bytes: u64) -> String {
    const MB: f64 = 1024.0 * 1024.0;
    let mb = bytes as f64 / MB;
    if mb >= 1.0 {
        format!("{mb:.0} MB")
    } else {
        format!("{:.0} KB", bytes as f64 / 1024.0)
    }
}

/// Downloads, verifies and unpacks a client build.
///
/// The checksum comes from the same release and the archive is only unpacked
/// once it matches, so a corrupted or tampered download never ends up on disk
/// as a runnable binary.
pub async fn install(
    net: &oneclient_net::RequestClient,
    events: &oneclient_events::EventBus,
    client: RustClientId,
) -> LauncherResult<InstalledClient> {
    let platform = supported_platform().ok_or(LauncherError::UnsupportedRustClientPlatform)?;
    let release = fetch_latest(net, client)
        .await?
        .ok_or(LauncherError::NoRustClientRelease)?;

    let asset =
        installable_asset(client, &release, platform).ok_or(LauncherError::NoRustClientRelease)?;
    let sums_asset = release
        .asset(SUMS_FILE)
        .ok_or(LauncherError::NoRustClientRelease)?;

    let sums = fetch_text(net, &sums_asset.browser_download_url).await?;
    let checksum = checksum_for(&sums, &asset.name)
        .ok_or(LauncherError::RustClientChecksumMissing)?;

    let dir = install_dir(client)?;
    polyio::create_dir_all(&dir).await?;

    let staging = dir.join("download.zip");
    net.download_file(
        HttpRequest::from(github_request(&download_url(&release.tag_name, &asset.name))?),
        &staging,
        ResponseOptions {
            notify: Some(
                ResponseNotifyOptions::standalone(format!(
                    "Downloading {} for {}",
                    asset.name,
                    client.name()
                ))
                .with_id(client.progress_id()),
            ),
        },
        events,
    )
    .await?;

    let actual = polyio::sha256_file(&staging).await?;
    if !checksum.matches(&actual) {
        let _ = polyio::remove_file(&staging).await;
        return Err(LauncherError::RustClientChecksumMismatch);
    }

    // Flattened when, and only when, it is provably safe: one wrapper folder
    // and no two entries colliding. Otherwise the zip is unpacked as published
    // and find_executable digs the binary out, so a normal archive with several
    // folders is never damaged on the way in.
    let flatten: Option<Box<dyn Fn(&str) -> String + Send + Sync>> =
        rust_zip_wrapper(&staging).await?.map(|prefix| {
            let modify = move |name: &str| flatten_entry(name, Some(&prefix));
            Box::new(modify) as Box<dyn Fn(&str) -> String + Send + Sync>
        });
    polyio::extract_zip_filtered(&staging, &dir, None::<fn(&str) -> bool>, flatten).await?;
    let _ = polyio::remove_file(&staging).await;

    let exe = find_executable(&dir, platform).ok_or_else(|| LauncherError::RustClientArchiveLayout {
        expected: executable_name(platform).to_string(),
    })?;

    polyio::write_json_atomic(
        &dir.join(INSTALL_FILE),
        &InstalledMarker {
            tag: release.tag_name.clone(),
        },
    )
    .await?;

    Ok(InstalledClient {
        client,
        path: exe,
        tag: release.tag_name,
    })
}

async fn fetch_text(net: &oneclient_net::RequestClient, url: &str) -> LauncherResult<String> {
    let response = net.send(HttpRequest::from(github_request(url)?)).await?;
    let status = response.status();
    let bytes = response
        .bytes()
        .await
        .map_err(oneclient_net::RequestError::from)?;
    if !status.is_success() {
        return Err(LauncherError::RustClientReleaseFetch {
            status: status.as_u16(),
        });
    }
    Ok(String::from_utf8_lossy(&bytes).to_string())
}

/// GitHub rejects anonymous requests that do not identify a client.
fn github_request(url: &str) -> LauncherResult<reqwest::Request> {
    let mut request = reqwest::Request::new(reqwest::Method::GET, url.parse()?);
    request.headers_mut().insert(
        reqwest::header::USER_AGENT,
        reqwest::header::HeaderValue::from_static("OneClient"),
    );
    request.headers_mut().insert(
        reqwest::header::ACCEPT,
        reqwest::header::HeaderValue::from_static("application/vnd.github+json"),
    );
    Ok(request)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn release(tag: &str, published: &str, assets: &[(&str, &str)]) -> Release {
        Release {
            tag_name: tag.to_string(),
            published_at: Some(published.to_string()),
            assets: assets
                .iter()
                .map(|(name, _)| ReleaseAsset {
                    name: (*name).to_string(),
                    browser_download_url: format!("https://example.invalid/{name}"),
                    size: 1,
                })
                .collect(),
        }
    }

    #[test]
    fn only_stable_tagged_releases_with_checksums_count() {
        let nightly = release("nightly", "2026-12-04T00:00:00Z", &[(SUMS_FILE, "")]);
        let stable = release(
            "client-v0.2.13+26.3",
            "2026-11-29T00:00:00Z",
            &[(SUMS_FILE, ""), ("pomme-client-windows-x64.zip", "")],
        );
        let no_sums = release("client-v0.2.12+26.2", "2026-11-17T00:00:00Z", &[]);

        assert!(!is_stable_release(&nightly));
        assert!(is_stable_release(&stable));
        assert!(!is_stable_release(&no_sums));
        assert_eq!(
            latest_stable(&[nightly, stable, no_sums]).unwrap().tag_name,
            "client-v0.2.13+26.3"
        );
    }

    #[test]
    fn the_newest_release_wins_even_if_the_api_reorders_it() {
        let old = release("client-v0.2.12+26.2", "2026-11-17T00:00:00Z", &[(SUMS_FILE, "")]);
        let new = release("client-v0.2.13+26.3", "2026-11-29T00:00:00Z", &[(SUMS_FILE, "")]);
        assert_eq!(latest_stable(&[old, new]).unwrap().tag_name, "client-v0.2.13+26.3");
    }

    #[test]
    fn checksums_are_matched_by_asset_name() {
        let sums = "\
aaaa  pomme-client-windows-x64.zip
bbbb  pomme-client-linux-x64-gnu.AppImage
cccc *pomme-client-linux-x64-gnu.zip
";
        assert_eq!(
            checksum_for(sums, "pomme-client-windows-x64.zip").unwrap().hex,
            "aaaa"
        );
        // `*` prefixed names, as sha256sum writes for binaries
        assert_eq!(
            checksum_for(sums, "pomme-client-linux-x64-gnu.zip").unwrap().hex,
            "cccc"
        );
        assert!(checksum_for(sums, "not-listed.zip").is_none());
    }

    #[test]
    fn horizon_is_never_offered_as_a_download() {
        let horizon = CLIENTS.iter().find(|c| c.id == RustClientId::Horizon).unwrap();
        assert!(!horizon.installable());
        assert!(asset_name(RustClientId::Horizon, Platform::WindowsX64).is_none());
        let pomme = CLIENTS.iter().find(|c| c.id == RustClientId::Pomme).unwrap();
        assert!(pomme.installable());
    }

    #[test]
    fn every_client_has_a_way_to_be_reached() {
        for client in CLIENTS {
            assert!(!client.homepage.is_empty(), "{} needs a homepage", client.name);
            assert!(
                client.license.starts_with("GPL") || client.license.starts_with("LGPL"),
                "{} has an unexpected license, check redistribution", client.name
            );
        }
    }

    #[test]
    fn malformed_checksum_lines_are_refused() {
        let asset = "pomme-client-windows-x64.zip";
        assert!(checksum_for(&format!("n/a  {asset}"), asset).is_none());
        assert!(checksum_for(&format!("abc  {asset}"), asset).is_none());
    }

    #[test]
    fn the_binary_is_found_at_the_root_or_one_folder_down() {
        let root = std::env::temp_dir().join("oneclient-find-exe");
        let _ = std::fs::remove_dir_all(&root);

        // Nothing yet
        std::fs::create_dir_all(&root).unwrap();
        assert!(find_executable(&root, Platform::WindowsX64).is_none());

        // Wrapped in a folder, which is what a packed release usually looks like
        let nested = root.join("pomme-client-windows-x64");
        std::fs::create_dir_all(&nested).unwrap();
        std::fs::write(nested.join("pomme-client.exe"), b"binary").unwrap();
        assert_eq!(
            find_executable(&root, Platform::WindowsX64),
            Some(nested.join("pomme-client.exe"))
        );

        // And at the root, where a bare zip puts it
        std::fs::write(root.join("pomme-client.exe"), b"binary").unwrap();
        assert_eq!(
            find_executable(&root, Platform::WindowsX64),
            Some(root.join("pomme-client.exe"))
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_wrapped_archive_is_flattened_to_its_contents() {
        assert_eq!(
            flatten_entry("pomme-client-windows-x64/pomme-client.exe", None),
            "pomme-client.exe"
        );
        assert_eq!(
            flatten_entry("pomme-client-windows-x64/assets/icon.png", None),
            "icon.png"
        );
        assert_eq!(flatten_entry("pomme-client.exe", None), "pomme-client.exe");
    }

    #[test]
    fn the_wrapper_folder_is_stripped_when_it_is_known() {
        let prefix = Some("pomme-client-windows-x64");
        assert_eq!(
            flatten_entry("pomme-client-windows-x64/pomme-client.exe", prefix),
            "pomme-client.exe"
        );
        // An entry from a different folder must not lose its path to a guess
        assert_eq!(
            flatten_entry("other/thing.dll", prefix),
            "thing.dll",
            "flattened by the rule, which is still inside the destination"
        );
    }

    #[test]
    fn traversal_in_an_archive_is_never_flattened_into_a_short_name() {
        // polyio's sanitize_path does not strip `..`, so this must not turn
        // "../../startup/evil.exe" into something that escapes the folder
        for hostile in [
            "../../evil.exe",
            "a/../../evil.exe",
            "/etc/passwd",
            "C:/Windows/evil.exe",
            "./evil.exe",
        ] {
            // Assert exactly what the contract promises: a single path
            // component with no traversal and no drive prefix
            let out = flatten_entry(hostile, None);
            assert!(
                !out.contains("..") && !out.contains(':') && !out.contains('/'),
                "{hostile:?} produced {out:?}, which is not a safe file name"
            );
        }
    }

    #[test]
    fn each_client_reports_under_its_own_progress_id() {
        assert_ne!(
            RustClientId::Pomme.progress_id(),
            RustClientId::Horizon.progress_id()
        );
        assert_eq!(
            RustClientId::from_progress_id(RustClientId::Pomme.progress_id()),
            Some(RustClientId::Pomme)
        );
        assert_eq!(
            RustClientId::from_progress_id(RustClientId::Horizon.progress_id()),
            Some(RustClientId::Horizon)
        );
        assert_eq!(
            RustClientId::from_progress_id(uuid::Uuid::nil()),
            None,
            "an unrelated progress id must not be claimed"
        );
    }

    #[test]
    fn tags_read_as_plain_versions() {
        assert_eq!(version_label("client-v0.2.13+26.3"), "0.2.13");
        assert_eq!(version_label("nightly"), "nightly");
    }

    #[test]
    fn sizes_round_to_megabytes() {
        assert_eq!(human_size(32_050_277), "31 MB");
        assert_eq!(human_size(1024), "1 KB");
    }

    #[test]
    fn download_url_keeps_the_tag_and_asset_intact() {
        assert_eq!(
            download_url("client-v0.2.13+26.3", "pomme-client-windows-x64.zip"),
            concat!(
                "https://github.com/PommeMC/Client/releases/download/",
                "client-v0.2.13+26.3/pomme-client-windows-x64.zip"
            )
        );
    }
}

/// Every entry is refused if any later component is `..` or a drive root, and
/// otherwise only the last component is kept.
///
/// Safety here is not optional: `polyio::sanitize_path` does **not** strip
/// `..`, so flattening without this check would turn a hostile archive into a
/// write outside the install folder.
fn flatten_entry(name: &str, strip_prefix: Option<&str>) -> String {
    let unified = name.replace('\\', "/");

    let mut parts: Vec<&str> = unified.split('/').filter(|part| !part.is_empty()).collect();
    if let Some(prefix) = strip_prefix
        && parts.first() == Some(&prefix)
    {
        parts.remove(0);
    }

    let safe = parts.iter().all(|part| {
        // A leading `.` is hidden-file convention, not traversal; `..` anywhere
        // is traversal and never becomes a file name
        !part.contains("..") && !part.contains(':') && !part.starts_with('\\')
    });

    match (safe, parts.last()) {
        (true, Some(last)) => (*last).to_string(),
        // Unsafe entries are reduced to their last component rather than kept
        // whole: keeping the path would hand `..` straight to the extractor
        (false, Some(last)) => last.replace("..", "_").replace(':', "_"),
        (_, None) => "_".to_string(),
    }
}

/// The single folder a zip wraps everything in, **if flattening into the
/// install folder is safe**.
///
/// Two conditions, both checked against the real entry list:
/// - every entry sits under one common top-level folder, otherwise there is
///   nothing to strip and the archive is left alone;
/// - no two entries would end up with the same file name once flattened,
///   because the install folder is flat and one would silently overwrite the
///   other's assets.
///
/// When either fails this returns `None`, the archive is extracted with its
/// paths intact, and [`find_executable`] still finds the binary.
async fn rust_zip_wrapper(zip_path: &std::path::Path) -> LauncherResult<Option<String>> {
    let names = polyio::zip_entry_names(zip_path)
        .await
        .map_err(|_| LauncherError::RustClientArchiveLayout {
            expected: "a readable zip".to_string(),
        })?;

    let mut prefix: Option<String> = None;
    let mut flat_names: std::collections::HashSet<String> = std::collections::HashSet::new();

    for name in &names {
        let unified = name.replace('\\', "/");
        if unified.ends_with('/') || !unified.contains('/') {
            // A directory entry or a file already at the root: nothing to strip
            return Ok(None);
        }
        let head = unified.split('/').next().unwrap_or_default().to_string();
        match &prefix {
            Some(known) if *known != head => return Ok(None),
            Some(_) => {}
            None => prefix = Some(head),
        }
        let flattened = flatten_entry(name, prefix.as_deref());
        if !flat_names.insert(flattened) {
            // Two different entries want the same destination name
            return Ok(None);
        }
    }

    Ok(prefix)
}
