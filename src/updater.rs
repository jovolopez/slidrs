use crate::i18n::Strings;
use rune::Waker;
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex, mpsc};
use std::thread;
use std::time::{Duration, Instant};
use ureq::Agent;
use ureq::tls::{RootCerts, TlsConfig, TlsProvider};

pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Optional environment variable override (`SLIDRS_TEST_VERSION=0.1.0`) for testing
/// the full GitHub check → download → self-replace → restart flow locally.
const TEST_VERSION_ENV: &str = "SLIDRS_TEST_VERSION";

pub fn effective_version() -> String {
    std::env::var(TEST_VERSION_ENV)
        .ok()
        .map(|v| v.trim().to_string())
        .filter(|v| parse_semver(v).is_some())
        .unwrap_or_else(|| CURRENT_VERSION.to_string())
}

const GITHUB_LATEST_RELEASE_URL: &str =
    "https://api.github.com/repos/jovolopez/slidrs/releases/latest";
const USER_AGENT: &str = concat!("slidrs/", env!("CARGO_PKG_VERSION"));
const MAX_DOWNLOAD_BYTES: u64 = 256 * 1024 * 1024;
const PROGRESS_EMIT_INTERVAL: Duration = Duration::from_millis(60);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleaseInfo {
    pub tag: String,
    pub asset_name: String,
    pub download_url: String,
    pub asset_size: u64,
    pub checksums_url: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateError {
    Network(String),
    Download(String),
    ChecksumMismatch,
    NoMatchingAsset,
    Install(String),
}

impl UpdateError {
    pub fn message(&self, t: &Strings) -> String {
        match self {
            UpdateError::Network(detail) => t.err_update_network(detail),
            UpdateError::Download(detail) => t.err_update_download(detail),
            UpdateError::ChecksumMismatch => t.err_update_checksum.to_string(),
            UpdateError::NoMatchingAsset => t.err_update_no_asset.to_string(),
            UpdateError::Install(detail) => t.err_update_install(detail),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum UpdateState {
    #[default]
    Idle,
    Checking {
        silent: bool,
    },
    UpToDate,
    Available(ReleaseInfo),
    Downloading {
        release: ReleaseInfo,
        downloaded: u64,
        total: Option<u64>,
    },
    ReadyToRestart {
        release: ReleaseInfo,
        staged_path: PathBuf,
    },
    Failed {
        release: Option<ReleaseInfo>,
        error: UpdateError,
    },
}

impl UpdateState {
    /// Progress in `[0.0, 1.0]` when downloading with a known total size.
    pub fn download_fraction(&self) -> Option<f32> {
        match self {
            UpdateState::Downloading {
                downloaded,
                total: Some(total),
                ..
            } if *total > 0 => Some((*downloaded as f32 / *total as f32).clamp(0.0, 1.0)),
            _ => None,
        }
    }

    pub fn download_percent(&self) -> Option<u8> {
        self.download_fraction()
            .map(|f| (f * 100.0).round().clamp(0.0, 100.0) as u8)
    }

    /// Whether the toolbar should show the compact update icon button.
    pub fn show_toolbar_button(&self) -> bool {
        matches!(
            self,
            UpdateState::Available(_)
                | UpdateState::Downloading { .. }
                | UpdateState::ReadyToRestart { .. }
                | UpdateState::Failed {
                    release: Some(_),
                    ..
                }
        )
    }
}

pub enum UpdateEvent {
    CheckUpToDate,
    CheckAvailable(ReleaseInfo),
    CheckFailed {
        error: UpdateError,
        silent: bool,
    },
    DownloadProgress {
        downloaded: u64,
        total: Option<u64>,
    },
    DownloadReady {
        release: ReleaseInfo,
        staged_path: PathBuf,
    },
    DownloadFailed {
        release: ReleaseInfo,
        error: UpdateError,
    },
}

pub struct Updater {
    event_tx: mpsc::Sender<UpdateEvent>,
    event_rx: mpsc::Receiver<UpdateEvent>,
    waker: Arc<Mutex<Option<Waker>>>,
}

impl Updater {
    pub fn new() -> Self {
        let (event_tx, event_rx) = mpsc::channel();
        Self {
            event_tx,
            event_rx,
            waker: Arc::new(Mutex::new(None)),
        }
    }

    pub fn attach_waker(&self, w: Waker) {
        if let Ok(mut guard) = self.waker.lock() {
            *guard = Some(w);
        }
        wake_ui(&self.waker);
    }

    pub fn poll_events(&self) -> Vec<UpdateEvent> {
        let mut events = Vec::new();
        while let Ok(ev) = self.event_rx.try_recv() {
            events.push(ev);
        }
        events
    }

    pub fn check_for_updates(&self, silent: bool, delay: Duration) {
        let tx = self.event_tx.clone();
        let waker = Arc::clone(&self.waker);
        let _ = thread::Builder::new()
            .name("update-checker".into())
            .spawn(move || {
                if !delay.is_zero() {
                    thread::sleep(delay);
                }
                let current = effective_version();
                let ev = match fetch_latest_release(&current) {
                    Ok(Some(release)) => UpdateEvent::CheckAvailable(release),
                    Ok(None) => UpdateEvent::CheckUpToDate,
                    Err(error) => UpdateEvent::CheckFailed { error, silent },
                };
                let _ = tx.send(ev);
                wake_ui(&waker);
            });
    }

    pub fn start_download(&self, release: ReleaseInfo) {
        let tx = self.event_tx.clone();
        let waker = Arc::clone(&self.waker);
        let _ = thread::Builder::new()
            .name("update-downloader".into())
            .spawn(move || {
                let res = download_and_stage_release(&release, |downloaded, total| {
                    let _ = tx.send(UpdateEvent::DownloadProgress { downloaded, total });
                    wake_ui(&waker);
                });
                let ev = match res {
                    Ok(staged_path) => UpdateEvent::DownloadReady {
                        release,
                        staged_path,
                    },
                    Err(error) => UpdateEvent::DownloadFailed { release, error },
                };
                let _ = tx.send(ev);
                wake_ui(&waker);
            });
    }
}

fn wake_ui(slot: &Arc<Mutex<Option<Waker>>>) {
    if let Ok(guard) = slot.lock()
        && let Some(waker) = guard.as_ref()
    {
        waker();
    }
}

fn build_tls_config() -> TlsConfig {
    #[cfg(windows)]
    {
        TlsConfig::builder()
            .provider(TlsProvider::NativeTls)
            .root_certs(RootCerts::PlatformVerifier)
            .build()
    }
    #[cfg(not(windows))]
    {
        // Intentionally use `ring` on Linux to avoid pulling `aws-lc-rs` / CMake into
        // portable release builds.
        #[allow(deprecated)]
        let crypto_provider = rustls::crypto::ring::default_provider();
        TlsConfig::builder()
            .provider(TlsProvider::Rustls)
            .unversioned_rustls_crypto_provider(Arc::new(crypto_provider))
            .root_certs(RootCerts::WebPki)
            .build()
    }
}

fn build_api_agent() -> Agent {
    Agent::config_builder()
        .tls_config(build_tls_config())
        .timeout_global(Some(Duration::from_secs(15)))
        .user_agent(USER_AGENT)
        .build()
        .into()
}

fn build_download_agent() -> Agent {
    Agent::config_builder()
        .tls_config(build_tls_config())
        .timeout_connect(Some(Duration::from_secs(15)))
        .timeout_recv_response(Some(Duration::from_secs(30)))
        .timeout_per_read(Some(Duration::from_secs(30)))
        .user_agent(USER_AGENT)
        .build()
        .into()
}

/// Queries GitHub Releases API for the latest stable release and returns `Some(ReleaseInfo)`
/// only when a newer version with a matching platform asset is available.
fn fetch_latest_release(current_version: &str) -> Result<Option<ReleaseInfo>, UpdateError> {
    let agent = build_api_agent();
    let mut resp = agent
        .get(GITHUB_LATEST_RELEASE_URL)
        .header("Accept", "application/vnd.github+json")
        .call()
        .map_err(|e| UpdateError::Network(e.to_string()))?;

    let body = resp
        .body_mut()
        .read_to_string()
        .map_err(|e| UpdateError::Network(e.to_string()))?;

    parse_github_release_json(
        &body,
        current_version,
        std::env::consts::OS,
        std::env::consts::ARCH,
    )
}

pub fn expected_asset_suffix_for(os: &str, arch: &str) -> Option<&'static str> {
    match (os, arch) {
        ("windows", "x86_64") => Some("-windows-x64.exe"),
        ("windows", "aarch64") => Some("-windows-arm64.exe"),
        ("linux", "x86_64") => Some("-linux-x64.tar.gz"),
        ("linux", "aarch64") => Some("-linux-arm64.tar.gz"),
        _ => None,
    }
}

/// Parses a stable semver tag like `"v0.2.1"` or `"0.2.1"` into `(major, minor, patch)`.
/// Rejects pre-release tags containing `'-'`.
pub fn parse_semver(raw: &str) -> Option<(u64, u64, u64)> {
    let trimmed = raw.trim();
    let stripped = trimmed
        .strip_prefix('v')
        .or_else(|| trimmed.strip_prefix('V'))
        .unwrap_or(trimmed);
    let no_build = stripped.split('+').next().unwrap_or(stripped);
    if no_build.contains('-') {
        return None;
    }

    let mut parts = no_build.split('.');
    let major = parts.next()?.parse::<u64>().ok()?;
    let minor = parts.next()?.parse::<u64>().ok()?;
    let patch = match parts.next() {
        Some(p) => p.parse::<u64>().ok()?,
        None => 0,
    };
    if parts.next().is_some() {
        return None;
    }
    Some((major, minor, patch))
}

pub fn is_newer_version(current: &str, candidate: &str) -> bool {
    match (parse_semver(current), parse_semver(candidate)) {
        (Some(cur), Some(cand)) => cand > cur,
        _ => false,
    }
}

pub fn parse_github_release_json(
    json_str: &str,
    current_version: &str,
    os: &str,
    arch: &str,
) -> Result<Option<ReleaseInfo>, UpdateError> {
    let root: serde_json::Value =
        serde_json::from_str(json_str).map_err(|e| UpdateError::Network(e.to_string()))?;

    if root.get("draft").and_then(|v| v.as_bool()).unwrap_or(false)
        || root
            .get("prerelease")
            .and_then(|v| v.as_bool())
            .unwrap_or(false)
    {
        return Ok(None);
    }

    let tag = root
        .get("tag_name")
        .and_then(|v| v.as_str())
        .ok_or_else(|| UpdateError::Network("missing tag_name".into()))?;

    if !is_newer_version(current_version, tag) {
        return Ok(None);
    }

    let suffix = expected_asset_suffix_for(os, arch).ok_or(UpdateError::NoMatchingAsset)?;
    let assets = root
        .get("assets")
        .and_then(|v| v.as_array())
        .ok_or(UpdateError::NoMatchingAsset)?;

    let mut matched_asset: Option<(String, String, u64)> = None;
    let mut checksums_url: Option<String> = None;

    for asset in assets {
        let Some(name) = asset.get("name").and_then(|v| v.as_str()) else {
            continue;
        };
        let Some(url) = asset.get("browser_download_url").and_then(|v| v.as_str()) else {
            continue;
        };

        if name.eq_ignore_ascii_case("SHA256SUMS.txt") {
            checksums_url = Some(url.to_string());
            continue;
        }

        let name_lower = name.to_ascii_lowercase();
        if name_lower.starts_with("slidrs-") && name_lower.ends_with(suffix) {
            let size = asset.get("size").and_then(|v| v.as_u64()).unwrap_or(0);
            matched_asset = Some((name.to_string(), url.to_string(), size));
        }
    }

    let (asset_name, download_url, asset_size) =
        matched_asset.ok_or(UpdateError::NoMatchingAsset)?;

    Ok(Some(ReleaseInfo {
        tag: tag.to_string(),
        asset_name,
        download_url,
        asset_size,
        checksums_url,
    }))
}

pub fn parse_sha256_sums(contents: &str, asset_name: &str) -> Option<String> {
    for line in contents.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let mut parts = trimmed.splitn(2, char::is_whitespace);
        let hash = parts.next()?.trim();
        let file = parts
            .next()?
            .trim()
            .trim_start_matches('*');
        if file == asset_name
            && hash.len() == 64
            && hash.bytes().all(|b| b.is_ascii_hexdigit())
        {
            return Some(hash.to_ascii_lowercase());
        }
    }
    None
}

fn format_hex_lower(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

fn sanitize_tag_for_filename(tag: &str) -> String {
    tag.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

fn download_and_stage_release(
    release: &ReleaseInfo,
    mut on_progress: impl FnMut(u64, Option<u64>),
) -> Result<PathBuf, UpdateError> {
    let expected_sha = if let Some(url) = &release.checksums_url {
        let api_agent = build_api_agent();
        let mut resp = api_agent
            .get(url)
            .call()
            .map_err(|e| UpdateError::Download(e.to_string()))?;
        let text = resp
            .body_mut()
            .read_to_string()
            .map_err(|e| UpdateError::Download(e.to_string()))?;
        parse_sha256_sums(&text, &release.asset_name)
    } else {
        None
    };

    let stage_dir = std::env::temp_dir().join("slidrs-update");
    fs::create_dir_all(&stage_dir).map_err(|e| UpdateError::Download(e.to_string()))?;

    let safe_tag = sanitize_tag_for_filename(&release.tag);
    let part_path = stage_dir.join(format!("slidrs-{safe_tag}.part"));
    let _ = fs::remove_file(&part_path);

    let agent = build_download_agent();
    let mut resp = agent
        .get(&release.download_url)
        .call()
        .map_err(|e| UpdateError::Download(e.to_string()))?;

    let total = resp
        .body()
        .content_length()
        .filter(|&n| n > 0)
        .or_else(|| (release.asset_size > 0).then_some(release.asset_size));

    on_progress(0, total);

    let mut file = File::create(&part_path).map_err(|e| UpdateError::Download(e.to_string()))?;
    let mut reader = resp.body_mut().as_reader();
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    let mut downloaded: u64 = 0;
    let mut last_emit = Instant::now();

    loop {
        let n = reader.read(&mut buf).map_err(|e| {
            let _ = fs::remove_file(&part_path);
            UpdateError::Download(e.to_string())
        })?;
        if n == 0 {
            break;
        }
        downloaded += n as u64;
        if downloaded > MAX_DOWNLOAD_BYTES {
            let _ = fs::remove_file(&part_path);
            return Err(UpdateError::Download("file exceeds maximum allowed size".into()));
        }
        file.write_all(&buf[..n]).map_err(|e| {
            let _ = fs::remove_file(&part_path);
            UpdateError::Download(e.to_string())
        })?;
        hasher.update(&buf[..n]);

        if last_emit.elapsed() >= PROGRESS_EMIT_INTERVAL {
            on_progress(downloaded, total);
            last_emit = Instant::now();
        }
    }

    file.flush().map_err(|e| {
        let _ = fs::remove_file(&part_path);
        UpdateError::Download(e.to_string())
    })?;
    drop(file);

    if downloaded == 0 {
        let _ = fs::remove_file(&part_path);
        return Err(UpdateError::Download("empty response body".into()));
    }
    on_progress(downloaded, total.or(Some(downloaded)));

    let actual_sha = format_hex_lower(&hasher.finalize());
    if let Some(expected) = expected_sha
        && actual_sha != expected
    {
        let _ = fs::remove_file(&part_path);
        return Err(UpdateError::ChecksumMismatch);
    }

    let final_path = finalize_staged_binary(&part_path, &stage_dir, &safe_tag)?;
    verify_binary_magic(&final_path).inspect_err(|_| {
        let _ = fs::remove_file(&final_path);
    })?;

    Ok(final_path)
}

#[cfg(windows)]
fn finalize_staged_binary(
    part_path: &Path,
    stage_dir: &Path,
    safe_tag: &str,
) -> Result<PathBuf, UpdateError> {
    let dest = stage_dir.join(format!("slidrs-{safe_tag}.exe"));
    let _ = fs::remove_file(&dest);
    fs::rename(part_path, &dest).map_err(|e| {
        let _ = fs::remove_file(part_path);
        UpdateError::Download(e.to_string())
    })?;
    Ok(dest)
}

#[cfg(not(windows))]
fn finalize_staged_binary(
    part_path: &Path,
    stage_dir: &Path,
    safe_tag: &str,
) -> Result<PathBuf, UpdateError> {
    let dest = stage_dir.join(format!("slidrs-{safe_tag}"));
    let _ = fs::remove_file(&dest);
    let res = extract_binary_from_targz(part_path, &dest);
    let _ = fs::remove_file(part_path);
    res?;
    Ok(dest)
}

#[cfg(not(windows))]
fn extract_binary_from_targz(archive_path: &Path, dest: &Path) -> Result<(), UpdateError> {
    use flate2::read::GzDecoder;
    use std::os::unix::fs::PermissionsExt;
    use tar::Archive;

    let file = File::open(archive_path).map_err(|e| UpdateError::Download(e.to_string()))?;
    let gz = GzDecoder::new(file);
    let mut archive = Archive::new(gz);

    for entry in archive
        .entries()
        .map_err(|e| UpdateError::Download(e.to_string()))?
    {
        let mut entry = entry.map_err(|e| UpdateError::Download(e.to_string()))?;
        let path = entry
            .path()
            .map_err(|e| UpdateError::Download(e.to_string()))?;
        let is_slidrs_bin = path
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n == "slidrs")
            && entry.header().entry_type().is_file();
        if is_slidrs_bin {
            let mut out = File::create(dest).map_err(|e| UpdateError::Download(e.to_string()))?;
            std::io::copy(&mut entry, &mut out)
                .map_err(|e| UpdateError::Download(e.to_string()))?;
            out.flush()
                .map_err(|e| UpdateError::Download(e.to_string()))?;
            drop(out);
            fs::set_permissions(dest, fs::Permissions::from_mode(0o755))
                .map_err(|e| UpdateError::Download(e.to_string()))?;
            return Ok(());
        }
    }

    Err(UpdateError::Download(
        "slidrs binary not found in archive".into(),
    ))
}

fn verify_binary_magic(path: &Path) -> Result<(), UpdateError> {
    let mut file = File::open(path).map_err(|e| UpdateError::Download(e.to_string()))?;
    let mut magic = [0u8; 4];
    file.read_exact(&mut magic)
        .map_err(|e| UpdateError::Download(e.to_string()))?;

    #[cfg(windows)]
    let valid = &magic[..2] == b"MZ";
    #[cfg(target_os = "linux")]
    let valid = &magic == b"\x7fELF";
    #[cfg(not(any(windows, target_os = "linux")))]
    let valid = true;

    if !valid {
        return Err(UpdateError::Download("invalid executable binary".into()));
    }
    Ok(())
}

fn backup_path_for(exe_path: &Path) -> PathBuf {
    let mut name = exe_path
        .file_name()
        .map(|n| n.to_os_string())
        .unwrap_or_else(|| "slidrs".into());
    name.push(".old");
    exe_path.with_file_name(name)
}

fn sibling_tmp_path_for(exe_path: &Path) -> PathBuf {
    let exe_name = exe_path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "slidrs".to_string());
    exe_path.with_file_name(format!(".{exe_name}.update.tmp"))
}

/// Atomically replaces `current_exe` with `staged_binary`.
///
/// Copies into a sibling temp file next to `current_exe` first so write permissions and
/// same-volume rename invariants are verified before touching the running binary.
pub fn replace_executable(current_exe: &Path, staged_binary: &Path) -> Result<(), UpdateError> {
    if !staged_binary.is_file() {
        return Err(UpdateError::Install("staged update file missing".into()));
    }

    let sibling_tmp = sibling_tmp_path_for(current_exe);
    let _ = fs::remove_file(&sibling_tmp);
    fs::copy(staged_binary, &sibling_tmp).map_err(|e| UpdateError::Install(e.to_string()))?;

    #[cfg(windows)]
    {
        let backup = backup_path_for(current_exe);
        let _ = fs::remove_file(&backup);

        if let Err(e) = fs::rename(current_exe, &backup) {
            let _ = fs::remove_file(&sibling_tmp);
            return Err(UpdateError::Install(e.to_string()));
        }

        if let Err(e) = fs::rename(&sibling_tmp, current_exe) {
            // Roll back so the user is never left without a working binary.
            let _ = fs::rename(&backup, current_exe);
            let _ = fs::remove_file(&sibling_tmp);
            return Err(UpdateError::Install(e.to_string()));
        }
    }

    #[cfg(not(windows))]
    {
        use std::os::unix::fs::PermissionsExt;
        if let Err(e) = fs::set_permissions(&sibling_tmp, fs::Permissions::from_mode(0o755)) {
            let _ = fs::remove_file(&sibling_tmp);
            return Err(UpdateError::Install(e.to_string()));
        }
        if let Err(e) = fs::rename(&sibling_tmp, current_exe) {
            let _ = fs::remove_file(&sibling_tmp);
            return Err(UpdateError::Install(e.to_string()));
        }
    }

    Ok(())
}

/// Replaces the running executable with `staged_binary` and launches the updated binary.
///
/// The newly spawned instance receives `RUNE_RELAUNCH_AFTER=<pid>` so Rune waits for the
/// current process to finish exiting cleanly before presenting the new window.
pub fn apply_update_and_spawn(staged_binary: &Path) -> Result<(), UpdateError> {
    let current_exe = std::env::current_exe().map_err(|e| UpdateError::Install(e.to_string()))?;
    replace_executable(&current_exe, staged_binary)?;
    let _ = fs::remove_file(staged_binary);
    spawn_updated_executable(&current_exe)
}

fn spawn_updated_executable(exe_path: &Path) -> Result<(), UpdateError> {
    let pid = std::process::id().to_string();
    let mut cmd = Command::new(exe_path);
    cmd.env("RUNE_RELAUNCH_AFTER", &pid)
        .env_remove("RUNE_INSTANCE_HANDED")
        .env_remove("RUNE_INSPECT_SOCKET")
        .env_remove("RUNE_INSPECT_BACKGROUND")
        .env_remove(TEST_VERSION_ENV)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());

    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const DETACHED_PROCESS: u32 = 0x0000_0008;
        const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
        const CREATE_BREAKAWAY_FROM_JOB: u32 = 0x0100_0000;
        let flags = DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP;
        if cmd
            .creation_flags(flags | CREATE_BREAKAWAY_FROM_JOB)
            .spawn()
            .is_ok()
        {
            return Ok(());
        }
        cmd.creation_flags(flags);
    }

    cmd.spawn()
        .map(drop)
        .map_err(|e| UpdateError::Install(e.to_string()))
}

/// Removes leftover `.old` / `.update.tmp` files left behind by a Windows self-update.
/// Runs asynchronously on startup so it never delays app launch.
pub fn cleanup_old_binary() {
    let Ok(current_exe) = std::env::current_exe() else {
        return;
    };
    let backup = backup_path_for(&current_exe);
    let sibling_tmp = sibling_tmp_path_for(&current_exe);
    if !backup.exists() && !sibling_tmp.exists() {
        return;
    }

    let _ = thread::Builder::new()
        .name("update-cleanup".into())
        .spawn(move || {
            for _ in 0..15 {
                let mut pending = false;
                for path in [&backup, &sibling_tmp] {
                    if path.exists() && fs::remove_file(path).is_err() {
                        pending = true;
                    }
                }
                if !pending {
                    break;
                }
                thread::sleep(Duration::from_millis(200));
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semver_parsing_and_comparison() {
        assert_eq!(parse_semver("0.2.0"), Some((0, 2, 0)));
        assert_eq!(parse_semver("v0.2.1"), Some((0, 2, 1)));
        assert_eq!(parse_semver("V1.10.3"), Some((1, 10, 3)));
        assert_eq!(parse_semver("v0.3"), Some((0, 3, 0)));
        assert_eq!(parse_semver("v0.3.0+build123"), Some((0, 3, 0)));
        assert_eq!(parse_semver("v0.3.0-rc1"), None);
        assert_eq!(parse_semver("nightly"), None);

        assert!(is_newer_version("0.2.0", "v0.2.1"));
        assert!(is_newer_version("0.2.0", "v0.10.0"));
        assert!(is_newer_version("0.2.0", "v1.0.0"));
        assert!(!is_newer_version("0.2.0", "v0.2.0"));
        assert!(!is_newer_version("0.2.0", "v0.1.9"));
        assert!(!is_newer_version("0.2.0", "v0.3.0-beta.1"));
    }

    #[test]
    fn parses_github_release_for_each_platform() {
        let sample = r#"{
            "tag_name": "v0.3.0",
            "draft": false,
            "prerelease": false,
            "assets": [
                {
                    "name": "SHA256SUMS.txt",
                    "size": 390,
                    "browser_download_url": "https://example.com/SHA256SUMS.txt"
                },
                {
                    "name": "slidrs-v0.3.0-windows-x64.exe",
                    "size": 17000000,
                    "browser_download_url": "https://example.com/slidrs-v0.3.0-windows-x64.exe"
                },
                {
                    "name": "slidrs-v0.3.0-windows-arm64.exe",
                    "size": 15000000,
                    "browser_download_url": "https://example.com/slidrs-v0.3.0-windows-arm64.exe"
                },
                {
                    "name": "slidrs-v0.3.0-linux-x64.tar.gz",
                    "size": 10000000,
                    "browser_download_url": "https://example.com/slidrs-v0.3.0-linux-x64.tar.gz"
                },
                {
                    "name": "slidrs-v0.3.0-linux-arm64.tar.gz",
                    "size": 9500000,
                    "browser_download_url": "https://example.com/slidrs-v0.3.0-linux-arm64.tar.gz"
                }
            ]
        }"#;

        let win64 = parse_github_release_json(sample, "0.2.0", "windows", "x86_64")
            .unwrap()
            .unwrap();
        assert_eq!(win64.tag, "v0.3.0");
        assert_eq!(win64.asset_name, "slidrs-v0.3.0-windows-x64.exe");
        assert_eq!(
            win64.checksums_url.as_deref(),
            Some("https://example.com/SHA256SUMS.txt")
        );

        let win_arm = parse_github_release_json(sample, "0.2.0", "windows", "aarch64")
            .unwrap()
            .unwrap();
        assert_eq!(win_arm.asset_name, "slidrs-v0.3.0-windows-arm64.exe");

        let linux64 = parse_github_release_json(sample, "0.2.0", "linux", "x86_64")
            .unwrap()
            .unwrap();
        assert_eq!(linux64.asset_name, "slidrs-v0.3.0-linux-x64.tar.gz");

        let linux_arm = parse_github_release_json(sample, "0.2.0", "linux", "aarch64")
            .unwrap()
            .unwrap();
        assert_eq!(linux_arm.asset_name, "slidrs-v0.3.0-linux-arm64.tar.gz");

        // Already up to date -> None
        assert_eq!(
            parse_github_release_json(sample, "0.3.0", "windows", "x86_64").unwrap(),
            None
        );

        // Unsupported OS -> NoMatchingAsset
        assert_eq!(
            parse_github_release_json(sample, "0.2.0", "macos", "aarch64"),
            Err(UpdateError::NoMatchingAsset)
        );
    }

    #[test]
    fn skips_draft_and_prerelease_releases() {
        let pre = r#"{"tag_name":"v0.9.0","draft":false,"prerelease":true,"assets":[]}"#;
        assert_eq!(
            parse_github_release_json(pre, "0.2.0", "windows", "x86_64").unwrap(),
            None
        );

        let draft = r#"{"tag_name":"v0.9.0","draft":true,"prerelease":false,"assets":[]}"#;
        assert_eq!(
            parse_github_release_json(draft, "0.2.0", "windows", "x86_64").unwrap(),
            None
        );
    }

    #[test]
    fn parses_sha256sums_txt() {
        let sums = "\
96ae040ad8f97201a41c3c1f91e9f5ffbe9378d28fbf697e7eb7fbcfbadb400f  slidrs-v0.2.0-linux-arm64.tar.gz\n\
DE0DF9A224391EDFC91172707F877D17E675FBD4081B9C48695EDC03353958B3 *slidrs-v0.2.0-windows-x64.exe\n";

        assert_eq!(
            parse_sha256_sums(sums, "slidrs-v0.2.0-windows-x64.exe").as_deref(),
            Some("de0df9a224391edfc91172707f877d17e675fbd4081b9c48695edc03353958b3")
        );
        assert_eq!(
            parse_sha256_sums(sums, "slidrs-v0.2.0-linux-arm64.tar.gz").as_deref(),
            Some("96ae040ad8f97201a41c3c1f91e9f5ffbe9378d28fbf697e7eb7fbcfbadb400f")
        );
        assert_eq!(parse_sha256_sums(sums, "missing.exe"), None);
    }

    #[test]
    fn replace_executable_swaps_binary_cleanly() {
        let dir = std::env::temp_dir().join("slidrs_updater_replace_test");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        let current_exe = dir.join("slidrs.exe");
        let staged = dir.join("staged_new.exe");
        fs::write(&current_exe, b"OLD_BINARY_BYTES").unwrap();
        fs::write(&staged, b"NEW_BINARY_BYTES").unwrap();

        replace_executable(&current_exe, &staged).unwrap();

        assert_eq!(fs::read(&current_exe).unwrap(), b"NEW_BINARY_BYTES");
        #[cfg(windows)]
        {
            let backup = backup_path_for(&current_exe);
            assert_eq!(fs::read(&backup).unwrap(), b"OLD_BINARY_BYTES");
        }
        assert!(!sibling_tmp_path_for(&current_exe).exists());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "hits live GitHub Releases API and downloads release binary"]
    fn live_github_release_check_and_download() {
        let release = fetch_latest_release("0.0.1")
            .expect("GitHub API fetch should succeed")
            .expect("latest release should be newer than 0.0.1");
        assert!(release.tag.starts_with('v'));
        assert!(release.checksums_url.is_some());

        let mut progress_calls = 0usize;
        let mut last_bytes = 0u64;
        let staged = download_and_stage_release(&release, |downloaded, total| {
            progress_calls += 1;
            assert!(downloaded >= last_bytes);
            last_bytes = downloaded;
            if let Some(t) = total {
                assert!(downloaded <= t);
            }
        })
        .expect("download + SHA-256 verification + binary validation should succeed");

        assert!(progress_calls >= 2);
        assert!(staged.is_file());
        assert!(fs::metadata(&staged).unwrap().len() > 1_000_000);
        let _ = fs::remove_file(&staged);
    }
}
