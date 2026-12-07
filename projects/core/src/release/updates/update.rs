//! Updating the binary from the GitHub releases. The stable channel follows the full
//! releases (tags `vX.Y.Z`); the dev channel follows every release, pre-releases too.
//! An update downloads the archive built for this target, checks it against the
//! SHA-256 digest GitHub keeps for every release asset, and moves the new binary over the running one, which goes on
//! until it is started again. Prompts and skills that ship with dusk are brought up to
//! date at that start, see `builtin`.

use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::Duration,
};

use anyhow::{Context, Result, ensure};
use dusk_protocol::text::sha256_hex;
use reqwest::Client;
use serde::Deserialize;
use tokio::sync::watch;

use super::super::apps;
use crate::{config::Config, init::paths::Paths};

pub use dusk_protocol::release::{
    App, Channel, InstallProgress, InstallStage, Installed, UpdateInfo,
};

pub(in crate::release) const REPOSITORY: &str = "DroBov1Tya/dusk_code";
const API: &str = "https://api.github.com/repos";
const DOWNLOADS: &str = "https://github.com";
const TARGET: &str = env!("DUSK_TARGET");
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
/// Far above the size of a release archive, so a wrong file is not read without end.
const MAX_ARCHIVE_BYTES: usize = 128 * 1024 * 1024;
/// Far above GitHub's largest answer read (a comparison lists its files' changes, a
/// repository tree is at most 7 MB),
/// so a wrong answer is not read without end either.
const MAX_ANSWER_BYTES: usize = 16 * 1024 * 1024;
/// GitHub's error answers are a short JSON message.
const MAX_ERROR_BYTES: usize = 64 * 1024;
const TIMEOUT: Duration = Duration::from_secs(120);

/// The newest version on `channel`, how far the running one is behind it, and where
/// each installed app stands against it.
pub async fn check_update(channel: Channel) -> Result<UpdateInfo> {
    let client = client()?;
    let release = newest(&client, channel).await?;
    let found = tokio::task::spawn_blocking(|| apps::installed(&apps::Places::of_this_machine()))
        .await
        .context("cannot look for the installed apps")?;
    let mut info = info_of(release.as_ref(), channel, &found);
    // A build of an untagged commit has nothing to compare from.
    if info.newer {
        let compare = format!("compare/{}...{}", info.current, info.latest);
        info.commits_behind = get_json::<Comparison>(&client, &compare)
            .await
            .ok()
            .map(|comparison| comparison.ahead_by);
    }
    Ok(info)
}

/// What a release index answered for `channel`, read as `check_update` reads GitHub's.
#[cfg(test)]
fn info_from_index(index: &[u8], channel: Channel, found: &[apps::Found]) -> Result<UpdateInfo> {
    let release = match channel {
        Channel::Stable => Some(serde_json::from_slice::<Release>(index)?),
        Channel::Dev => newest_with_build(serde_json::from_slice(index)?, build_name),
    };
    Ok(info_of(release.as_ref(), channel, found))
}

/// The running version and the installed apps against `release`, without commits.
fn info_of(release: Option<&Release>, channel: Channel, found: &[apps::Found]) -> UpdateInfo {
    let current = format!("v{VERSION}");
    let apps = found.iter().map(apps::Found::to_version).collect();
    // No release carries a build for this program: nothing to offer, and not an error.
    let Some(release) = release else {
        return UpdateInfo {
            newer: false,
            ready: false,
            latest: current.clone(),
            current,
            channel,
            prerelease: false,
            commits_behind: None,
            apps,
        };
    };
    UpdateInfo {
        newer: version(&release.tag_name) > version(&current),
        ready: release.ready(),
        current,
        channel,
        latest: release.tag_name.clone(),
        prerelease: release.prerelease,
        commits_behind: None,
        apps,
    }
}

#[derive(Deserialize)]
pub(in crate::release) struct Release {
    pub(in crate::release) tag_name: String,
    prerelease: bool,
    draft: bool,
    #[serde(default)]
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
    /// `sha256:<hex>`, computed by GitHub on upload.
    digest: Option<String>,
}

impl Release {
    /// The archive for this target is uploaded and GitHub has its digest.
    pub(in crate::release) fn ready(&self) -> bool {
        self.digest().is_some()
    }

    /// The SHA-256 of this target's archive, in lowercase hex.
    fn digest(&self) -> Option<String> {
        self.digest_of(&format!("duskcode-{}.tar.gz", terminal_target()))
    }

    fn has_asset(&self, name: &str) -> bool {
        self.assets.iter().any(|asset| asset.name == name)
    }

    /// The SHA-256 of the asset called `name`, in lowercase hex.
    pub(in crate::release) fn digest_of(&self, name: &str) -> Option<String> {
        let asset = self.assets.iter().find(|asset| asset.name == name)?;
        let hex = asset.digest.as_deref()?.strip_prefix("sha256:")?;
        Some(hex.to_ascii_lowercase())
    }
}

#[derive(Deserialize)]
struct Comparison {
    ahead_by: u64,
}

/// Where the newest release of a channel is listed.
pub(in crate::release) fn releases_url(channel: Channel) -> String {
    let path = match channel {
        Channel::Stable => "releases/latest",
        Channel::Dev => "releases?per_page=20",
    };
    format!("{API}/{REPOSITORY}/{path}")
}

async fn newest(client: &Client, channel: Channel) -> Result<Option<Release>> {
    let response = client
        .get(releases_url(channel))
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .context("cannot reach GitHub")?;
    if !response.status().is_success() {
        let error = refused(response).await;
        return Err(error.context(match channel {
            Channel::Stable => "cannot read the newest full release",
            Channel::Dev => "cannot read the releases",
        }));
    }
    newest_from(response, channel).await
}

/// The newest release in a successful answer to `releases_url` that carries this program's
/// build, or `None`. A full release carries every build; a nightly may carry only some, so
/// the dev channel looks back through the page (20 releases) instead of stopping at the first.
pub(in crate::release) async fn newest_from(
    response: reqwest::Response,
    channel: Channel,
) -> Result<Option<Release>> {
    Ok(match channel {
        Channel::Stable => Some(read_json::<Release>(response).await?),
        Channel::Dev => newest_with_build(read_json::<Vec<Release>>(response).await?, build_name),
    })
}

/// The first published release that has the asset `asset_of(tag)` names.
fn newest_with_build(releases: Vec<Release>, asset_of: impl Fn(&str) -> String) -> Option<Release> {
    releases
        .into_iter()
        .find(|release| !release.draft && release.has_asset(&asset_of(&release.tag_name)))
}

/// The file of release `tag` that updates the running program: the disk image for the
/// desktop app, the archive for the terminal client.
fn build_name(tag: &str) -> String {
    match super::super::app_update::running_bundle() {
        Some(_) => super::super::app_update::image_name(tag),
        None => format!("duskcode-{}.tar.gz", terminal_target()),
    }
}

/// The update channel the settings file names, read without the rest of it: `--update`
/// must work when the file is of a newer format this version cannot parse.
pub fn configured_channel(paths: &Paths) -> Channel {
    let Ok(bytes) = fs::read(paths.config_file()) else {
        return Channel::default();
    };
    if let Ok(config) = Config::parse(&bytes) {
        return config.update_channel();
    }
    String::from_utf8_lossy(&bytes)
        .lines()
        .find_map(|line| line.strip_prefix("update_channel:"))
        .map_or(Channel::default(), |value| {
            match value.trim().trim_matches(['"', '\'']) {
                "dev" => Channel::Dev,
                _ => Channel::Stable,
            }
        })
}

/// Downloads `tag` and puts it in place of each app of this machine that is older: the
/// running one first, then the other one if it is installed. Returns a line per app and
/// what stayed old; fails, changing nothing, only when the running app is not updated.
pub async fn install(tag: &str) -> Result<Installed> {
    let (progress, _) = watch::channel(InstallProgress::default());
    install_with_progress(tag, progress).await
}

/// Like `install`, with the latest stage and download counts in a bounded channel.
/// Closing the receiver does not cancel an installation.
pub async fn install_with_progress(
    tag: &str,
    progress: watch::Sender<InstallProgress>,
) -> Result<Installed> {
    ensure!(
        tag.starts_with('v') && version(tag).is_some(),
        "invalid version {tag}"
    );
    // Telling the other app's version runs it.
    let found = tokio::task::spawn_blocking(|| apps::installed(&apps::Places::of_this_machine()))
        .await
        .context("cannot look for the installed apps")?;
    let tag_owned = tag.to_owned();
    super::super::both::install_all(tag, found, progress, move |found, progress| {
        let tag = tag_owned.clone();
        async move { install_app(&tag, found, progress).await }
    })
    .await
}

/// Puts release `tag` of one app in place, with the same download and checks whichever
/// app asks.
pub async fn install_app(
    tag: &str,
    found: apps::Found,
    progress: watch::Sender<InstallProgress>,
) -> Result<PathBuf> {
    match found.app {
        App::Desktop => super::super::app_update::install(tag, found.path, progress).await,
        App::Terminal => install_terminal(tag, found.path, progress).await,
    }
}

/// The terminal client's archive name. On Linux its release build is static (musl), even
/// when the desktop app asks, whose own build is not.
pub(in crate::release) fn terminal_target() -> String {
    TARGET.replace("-linux-gnu", "-linux-musl")
}

/// Downloads `tag` of the terminal client and puts it in place of `binary`.
async fn install_terminal(
    tag: &str,
    binary: PathBuf,
    progress: watch::Sender<InstallProgress>,
) -> Result<PathBuf> {
    ensure!(!TARGET.is_empty(), "this build does not know its target");
    let target = terminal_target();
    let client = client()?;
    let release = get_json::<Release>(&client, &format!("releases/tags/{tag}"))
        .await
        .with_context(|| format!("cannot read release {tag}"))?;
    let name = format!("duskcode-{target}");
    let expected = release
        .digest_of(&format!("{name}.tar.gz"))
        .with_context(|| {
            format!(
                "{tag} has no build for {target} yet; right after a release is tagged its \
                 builds take a few minutes on GitHub, so try again later"
            )
        })?;
    let base = format!("{DOWNLOADS}/{REPOSITORY}/releases/download/{tag}/{name}.tar.gz");
    let archive = fetch(&client, &base, &progress).await.with_context(|| {
        format!(
            "cannot download the {tag} build for {target}; right after a release is \
             tagged its builds take a few minutes on GitHub, so try again later"
        )
    })?;
    let tag = tag.to_owned();
    // Hashing, tar, and filesystem work must not stop the caller's event loop.
    // Once started, this block finishes replacement and cleanup even if the caller exits.
    tokio::task::spawn_blocking(move || {
        put_terminal(&archive, &expected, &name, &binary, &tag, &progress)?;
        Ok(binary)
    })
    .await
    .context("the update installer stopped")?
}

/// Checks `archive` against `expected` and moves its binary over `binary`.
pub(in crate::release) fn put_terminal(
    archive: &[u8],
    expected: &str,
    name: &str,
    binary: &Path,
    tag: &str,
    progress: &watch::Sender<InstallProgress>,
) -> Result<()> {
    progress.send_modify(|value| value.stage = InstallStage::Verifying);
    ensure!(
        sha256_hex(archive) == expected,
        "the download does not match its checksum; nothing was changed"
    );
    progress.send_modify(|value| value.stage = InstallStage::Installing);
    // The archive holds the terminal client; another binary, such as the desktop
    // app in its bundle, would be replaced by it.
    ensure!(
        binary.file_name().is_some_and(|name| name == "duskcode"),
        "this build is updated from its release download, not in place"
    );
    let directory = binary.parent().context("the binary has no folder")?;
    let work = directory.join(format!(".duskcode-update-{}", uuid::Uuid::now_v7()));
    let installed = unpack_into(archive, &work, name, binary, tag);
    // The work folder holds only what this update wrote.
    let _ = fs::remove_dir_all(&work);
    installed?;
    progress.send_modify(|value| value.stage = InstallStage::Complete);
    Ok(())
}

/// Unpacks the archive in `work` and moves its binary over `binary`, in the same folder
/// so the move is one rename.
fn unpack_into(archive: &[u8], work: &Path, name: &str, binary: &Path, tag: &str) -> Result<()> {
    fs::create_dir(work).context("cannot write next to the binary")?;
    let file = work.join("archive.tar.gz");
    fs::write(&file, archive).context("cannot write the download")?;
    let unpacked = Command::new("tar")
        .arg("-xzmf")
        .arg(&file)
        .arg("-C")
        .arg(work)
        .stdin(Stdio::null())
        .output()
        .context("tar is needed to unpack the update")?;
    ensure!(
        unpacked.status.success(),
        "cannot unpack the download: {}",
        String::from_utf8_lossy(&unpacked.stderr).trim()
    );
    let new = work.join(name).join("duskcode");
    ensure!(new.is_file(), "the download has no duskcode binary");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&new, fs::Permissions::from_mode(0o755))
            .context("cannot make the new binary runnable")?;
    }
    // As install-tui.sh does: the new binary runs here and is the release it says.
    let says = apps::terminal_version(&new);
    ensure!(
        says.as_deref() == Some(tag),
        "the downloaded binary does not say it is {tag}; nothing was changed"
    );
    // The new binary stages its own resources, so a newer resource format never meets
    // an older updater. Missing or changed files are fetched from the tag; offline the
    // archive stands. If staging fails, the running binary and all existing snapshots
    // stay intact; a later rename failure leaves only a harmless unused snapshot.
    let resources = work.join(name).join("resources");
    let staged = Command::new(&new)
        .arg("--install-resources")
        .arg(&resources)
        .stdin(Stdio::null())
        .output()
        .context("cannot run the new binary")?;
    ensure!(
        staged.status.success(),
        "the new binary cannot stage its resources: {}",
        String::from_utf8_lossy(&staged.stderr).trim()
    );
    fs::rename(&new, binary).context("cannot replace the binary")
}

pub(in crate::release) fn client() -> Result<Client> {
    Client::builder()
        .user_agent(format!("duskcode/{VERSION}"))
        .timeout(TIMEOUT)
        .https_only(true)
        .build()
        .context("cannot set up HTTPS")
}

/// The release tagged `tag`.
pub(in crate::release) async fn release(client: &Client, tag: &str) -> Result<Release> {
    get_json::<Release>(client, &format!("releases/tags/{tag}"))
        .await
        .with_context(|| format!("cannot read release {tag}"))
}

/// Where a release keeps the asset `name`.
pub(in crate::release) fn asset_url(tag: &str, name: &str) -> String {
    format!("{DOWNLOADS}/{REPOSITORY}/releases/download/{tag}/{name}")
}

async fn get_json<T: serde::de::DeserializeOwned>(client: &Client, path: &str) -> Result<T> {
    let url = format!("{API}/{REPOSITORY}/{path}");
    let response = client
        .get(&url)
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .context("cannot reach GitHub")?;
    if !response.status().is_success() {
        return Err(refused(response).await);
    }
    read_json(response).await
}

/// A successful answer of GitHub's API, read up to `MAX_ANSWER_BYTES`.
pub(in crate::release) async fn read_json<T: serde::de::DeserializeOwned>(
    response: reqwest::Response,
) -> Result<T> {
    let bytes = crate::net::read_limited(response, MAX_ANSWER_BYTES)
        .await
        .map_err(|error| error.about("GitHub's answer"))?;
    serde_json::from_slice(&bytes).context("unexpected answer from GitHub")
}

/// Downloads `url`, reporting how far it got.
pub(in crate::release) async fn fetch(
    client: &Client,
    url: &str,
    progress: &watch::Sender<InstallProgress>,
) -> Result<Vec<u8>> {
    let response = client
        .get(url)
        .send()
        .await
        .context("cannot reach GitHub")?;
    if !response.status().is_success() {
        return Err(refused(response).await);
    }
    progress.send_replace(InstallProgress {
        stage: InstallStage::Downloading,
        downloaded: 0,
        total: response.content_length().filter(|total| *total > 0),
    });
    crate::net::read_limited_reporting(response, MAX_ARCHIVE_BYTES, |read| {
        progress.send_modify(|value| value.downloaded = read as u64);
    })
    .await
    .map_err(|error| error.about("the download"))
}

/// Why GitHub said no, in words: a missing release, a used-up rate limit with the time
/// it lifts, or GitHub's own message, cut short.
pub(in crate::release) async fn refused(response: reqwest::Response) -> anyhow::Error {
    const MAX_MESSAGE: usize = 300;
    let status = response.status();
    let header = |name: &str| {
        response
            .headers()
            .get(name)
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.parse::<u64>().ok())
    };
    let limited = header("x-ratelimit-remaining") == Some(0);
    let reset = header("x-ratelimit-reset");
    let message = crate::net::read_limited(response, MAX_ERROR_BYTES)
        .await
        .ok()
        .and_then(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).ok())
        .and_then(|body| body.get("message")?.as_str().map(str::to_owned))
        .map(|message| message.chars().take(MAX_MESSAGE).collect::<String>());
    let code = status.as_u16();
    if limited || code == 429 {
        let wait = reset
            .and_then(|reset| reset.checked_sub(now_seconds()))
            .map_or("later".to_owned(), |seconds| {
                format!("in {} min", seconds.div_ceil(60).max(1))
            });
        return anyhow::anyhow!(
            "GitHub allows 60 requests an hour without a token and they are used up \
             ({status}); it answers again {wait}"
        );
    }
    let what = match code {
        404 => "not found: the release or its build is not on GitHub (yet)".to_owned(),
        403 => "access refused".to_owned(),
        500..=599 => "GitHub has a problem on its side; try again later".to_owned(),
        _ => "unexpected answer".to_owned(),
    };
    match message {
        Some(message) => anyhow::anyhow!("GitHub answered {status}, {what}: {message}"),
        None => anyhow::anyhow!("GitHub answered {status}, {what}"),
    }
}

pub(in crate::release) fn now_seconds() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.as_secs())
}

/// `v1.2.3` or `v1.2.3-beta.1`, for ordering; `None` for anything else.
pub(in crate::release) fn version(tag: &str) -> Option<dusk_protocol::release::TagVersion> {
    dusk_protocol::release::tag_version(tag)
}

#[cfg(test)]
pub(in crate::release) mod tests {
    use super::*;

    #[test]
    fn versions_order_by_number() {
        assert!(version("v0.60.0") > version("v0.9.9"));
        assert_eq!(version("v1.2"), None);
        assert_eq!(version("1.2.3"), None);
        assert_eq!(version("v1.2.3.4"), None);
    }

    /// The dev channel offers a pre-release by its suffixed tag; it is older than its
    /// own full release and newer than the release before.
    #[test]
    fn the_dev_channel_offers_a_prerelease() {
        assert!(version("v0.79.1-beta.1") > version("v0.79.0"));
        assert!(version("v0.79.1-beta.2") > version("v0.79.1-beta.1"));
        assert!(version("v0.79.1") > version("v0.79.1-beta.2"));
        let archive = format!("duskcode-{}.tar.gz", terminal_target());
        let index = serde_json::json!([{
            "tag_name": "v999.0.0-beta.1", "prerelease": true, "draft": false,
            "assets": [{"name": archive, "digest": "sha256:AB12"}]
        }]);
        let bytes = serde_json::to_vec(&index).unwrap();
        let info = info_from_index(&bytes, Channel::Dev, &[]).unwrap();
        assert!(info.newer && info.prerelease, "{info:?}");
        assert_eq!(info.latest, "v999.0.0-beta.1");
        // The running version is not behind a pre-release of an older one.
        let index = serde_json::json!([{
            "tag_name": "v0.0.1-beta.1", "prerelease": true, "draft": false,
            "assets": [{"name": archive, "digest": "sha256:AB12"}]
        }]);
        let bytes = serde_json::to_vec(&index).unwrap();
        assert!(!info_from_index(&bytes, Channel::Dev, &[]).unwrap().newer);
    }

    /// An answer that says it is past the cap is refused before its body is read.
    #[tokio::test]
    async fn an_answer_past_the_cap_is_refused_unread() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};

        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/", listener.local_addr().unwrap());
        tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut request = [0u8; 1024];
            let _ = socket.read(&mut request).await;
            let length = MAX_ANSWER_BYTES + 1;
            let head = format!("HTTP/1.1 200 OK\r\nContent-Length: {length}\r\n\r\n");
            let _ = socket.write_all(head.as_bytes()).await;
        });
        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        let response = client.get(&url).send().await.unwrap();
        let error = read_json::<Release>(response).await.err().unwrap();
        assert_eq!(error.to_string(), "GitHub's answer is too large");
    }

    fn release(tag: &str, assets: &[&str]) -> Release {
        let assets: Vec<_> = assets
            .iter()
            .map(|name| serde_json::json!({"name": name}))
            .collect();
        serde_json::from_value(serde_json::json!({
            "tag_name": tag, "prerelease": true, "draft": false, "assets": assets
        }))
        .unwrap()
    }

    #[test]
    fn dev_channel_skips_releases_without_the_build() {
        let asset_of = |_: &str| "duskcode.tar.gz".to_owned();
        let listed = || {
            vec![
                release("v0.77.0", &["other.dmg"]),
                release("v0.76.0", &["duskcode.tar.gz"]),
                release("v0.75.0", &["duskcode.tar.gz"]),
            ]
        };
        let picked = newest_with_build(listed(), asset_of).unwrap();
        assert_eq!(picked.tag_name, "v0.76.0");
        assert!(newest_with_build(vec![release("v0.77.0", &[])], asset_of).is_none());
    }

    #[test]
    fn a_release_index_says_what_an_update_would_change() {
        let archive = format!("duskcode-{}.tar.gz", terminal_target());
        let index = serde_json::json!({
            "tag_name": "v999.0.0", "prerelease": false, "draft": false,
            "assets": [{"name": archive, "digest": "sha256:AB12"}]
        });
        let found = |app, version: &str| apps::Found {
            app,
            path: PathBuf::from("/apps"),
            version: Some(version.to_owned()),
            blocked: None,
        };
        let both = [
            found(App::Terminal, "v0.78.1"),
            found(App::Desktop, "v0.78.1"),
        ];
        let bytes = serde_json::to_vec(&index).unwrap();
        let info = info_from_index(&bytes, Channel::Stable, &both).unwrap();
        assert!(info.newer && info.ready && info.to_install());
        assert_eq!(
            info.app_lines(),
            [
                "Terminal 0.78.1 \u{2192} 999.0.0",
                "Desktop 0.78.1 \u{2192} 999.0.0"
            ]
        );
        // Nothing newer: the same index read by the release itself offers nothing.
        let current = [found(App::Terminal, "v999.0.0")];
        let info = info_from_index(&bytes, Channel::Stable, &current).unwrap();
        assert_eq!(info.app_lines(), ["Terminal 999.0.0, up to date"]);
    }

    /// A release archive as the release workflow makes it, around a binary that answers
    /// as `version` and stages resources by writing a mark beside them.
    #[cfg(unix)]
    pub(in crate::release) fn fake_archive(work: &Path, name: &str, version: &str) -> Vec<u8> {
        use std::os::unix::fs::PermissionsExt;
        let package = work.join(name);
        fs::create_dir_all(package.join("resources")).unwrap();
        let script = format!(
            "#!/bin/sh\ncase \"$1\" in\n--version) echo 'duskcode {version}' ;;\n\
             --install-resources) touch \"$2/staged\" ;;\nesac\n"
        );
        fs::write(package.join("duskcode"), script).unwrap();
        fs::set_permissions(package.join("duskcode"), fs::Permissions::from_mode(0o755)).unwrap();
        let file = work.join("archive.tar.gz");
        let made = Command::new("tar")
            .arg("-czf")
            .arg(&file)
            .arg("-C")
            .arg(work)
            .arg(name)
            .status()
            .unwrap();
        assert!(made.success());
        fs::read(file).unwrap()
    }

    #[cfg(unix)]
    #[test]
    fn the_terminal_binary_is_replaced_only_by_a_checked_archive() {
        let dir = crate::testing::temp_dir("put_terminal");
        let name = format!("duskcode-{}", terminal_target());
        fs::create_dir_all(dir.join("work")).unwrap();
        let archive = fake_archive(&dir.join("work"), &name, "999.0.0");
        let binary = dir.join("bin/duskcode");
        apps::tests::fake_terminal(&binary, "0.78.1");
        let (progress, _) = watch::channel(InstallProgress::default());
        let wrong = put_terminal(&archive, "00", &name, &binary, "v999.0.0", &progress);
        assert!(wrong.unwrap_err().to_string().contains("checksum"));
        assert_eq!(apps::terminal_version(&binary).as_deref(), Some("v0.78.1"));
        // An archive whose binary says another version is refused too.
        let digest = sha256_hex(&archive);
        let other = put_terminal(&archive, &digest, &name, &binary, "v998.0.0", &progress);
        assert!(
            other
                .unwrap_err()
                .to_string()
                .contains("does not say it is v998.0.0")
        );
        assert_eq!(apps::terminal_version(&binary).as_deref(), Some("v0.78.1"));
        put_terminal(&archive, &digest, &name, &binary, "v999.0.0", &progress).unwrap();
        assert_eq!(apps::terminal_version(&binary).as_deref(), Some("v999.0.0"));
        assert_eq!(progress.borrow().stage, InstallStage::Complete);
        // Nothing of the work folder is left beside the binary.
        let left: Vec<_> = fs::read_dir(dir.join("bin")).unwrap().collect();
        assert_eq!(left.len(), 1);
    }
}
