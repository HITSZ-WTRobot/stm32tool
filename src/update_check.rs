use std::{
    env, fs,
    fs::{File, OpenOptions},
    io::{self, IsTerminal, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use anyhow::{Context, Result};
use semver::Version;
use serde::{Deserialize, Serialize};

use crate::cli::AutoCheckMode;

const CHECK_INTERVAL: u64 = 24 * 60 * 60;
const HTTP_TIMEOUT: Duration = Duration::from_secs(3);
const DISABLE_ENV: &str = "STM32TOOL_NO_UPDATE_CHECK";

#[derive(Deserialize, Serialize)]
struct Configuration {
    enabled: bool,
}

#[derive(Deserialize, Serialize)]
struct Cache {
    #[serde(default)]
    last_success: Option<u64>,
    latest_version: Option<String>,
}

#[derive(Deserialize, Serialize)]
struct Notification {
    version: String,
}

/// Starts due network work without waiting for the detached worker.
pub fn before_command() {
    let _ = before_command_inner();
}

fn before_command_inner() -> Result<()> {
    let Some(directory) = automatic_check_directory()? else {
        return Ok(());
    };
    let cache = read_optional::<Cache>(&directory.join("update-check.json"))?;
    if !check_due(
        cache.as_ref().and_then(|cache| cache.last_success),
        unix_time()?,
    ) {
        return Ok(());
    }

    let mut command = Command::new(env::current_exe()?);
    command
        .arg("__check-update")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // No console inheritance/window, and no dependency on the CLI's console group.
        const DETACHED_PROCESS: u32 = 0x0000_0008;
        const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
        command.creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP);
    }
    // Dropping Child does not wait; even DNS/TLS failures stay in the detached worker.
    let _ = command.spawn();
    Ok(())
}

/// Consumes completed results only; pending workers are never awaited or restarted.
pub fn after_command() {
    let _ = after_command_inner();
}

fn after_command_inner() -> Result<()> {
    let Some(directory) = automatic_check_directory()? else {
        return Ok(());
    };
    let current = Version::parse(env!("CARGO_PKG_VERSION"))?;
    if let Some(latest) = take_notification(&directory, &current)? {
        // A broken stderr must not change the business command's result.
        let _ = writeln!(
            io::stderr().lock(),
            "stm32tool update available: {current} -> {latest}. Run `stm32tool update` to install. \
             Disable automatic checks with `stm32tool update --auto-check off` \
             (or use `--no-update-check` / {DISABLE_ENV})."
        );
    }
    Ok(())
}

fn automatic_check_directory() -> Result<Option<PathBuf>> {
    if !io::stdin().is_terminal()
        || !io::stdout().is_terminal()
        || !io::stderr().is_terminal()
        || !environment_allows_check()
        || !configuration_allows_check(&configuration_path()?)
    {
        return Ok(None);
    }
    Ok(Some(cache_directory()?))
}

/// Hidden subprocess entry point: deliberately silent, including all local I/O errors.
pub fn run_worker() {
    let _ = (|| -> Result<()> {
        if !environment_allows_check() {
            return Ok(());
        }
        let config = configuration_path()?;
        let directory = cache_directory()?;
        worker_cycle(
            &directory,
            unix_time,
            || environment_allows_check() && configuration_allows_check(&config),
            || crate::update::latest_stable_version(HTTP_TIMEOUT),
        )
    })();
}

/// Explicit local-only configuration; unlike automatic work, errors are actionable.
pub fn configure(mode: AutoCheckMode) -> Result<()> {
    let path = configuration_path()?;
    match mode {
        AutoCheckMode::On | AutoCheckMode::Off => {
            let enabled = matches!(mode, AutoCheckMode::On);
            atomic_write(&path, &Configuration { enabled }).with_context(|| {
                format!(
                    "failed to save update-check configuration: {}",
                    path.display()
                )
            })?;
            writeln!(
                io::stdout().lock(),
                "Automatic update checks: {} ({}).",
                if enabled { "on" } else { "off" },
                path.display()
            )?;
        }
        AutoCheckMode::Status => {
            let enabled = read_configuration(&path).with_context(|| {
                format!(
                    "invalid update-check configuration at {}; automatic checks are disabled; \
                     use `stm32tool update --auto-check on` or `off` to replace it",
                    path.display()
                )
            })?;
            writeln!(
                io::stdout().lock(),
                "Automatic update checks: {} ({}).",
                if enabled { "on" } else { "off" },
                path.display()
            )?;
        }
    }
    writeln!(
        io::stdout().lock(),
        "{DISABLE_ENV}: {}. Its presence overrides the saved setting for automatic checks; \
         explicit `stm32tool update --check` is unaffected.",
        if env::var_os(DISABLE_ENV).is_some() {
            "set (automatic checks disabled)"
        } else {
            "not set"
        }
    )?;
    Ok(())
}

fn environment_allows_check() -> bool {
    env::var_os(DISABLE_ENV).is_none()
        && env::var_os("CI").is_none()
        && !env::args_os().any(|argument| argument == "--no-update-check")
}

fn configuration_allows_check(path: &Path) -> bool {
    // Missing configuration opts in; malformed or unreadable configuration fails closed.
    read_configuration(path).unwrap_or(false)
}

fn read_configuration(path: &Path) -> Result<bool> {
    Ok(read_optional::<Configuration>(path)?.is_none_or(|config| config.enabled))
}

fn absolute_environment_path(name: &str) -> Option<PathBuf> {
    env::var_os(name)
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
}

fn configuration_path() -> Result<PathBuf> {
    #[cfg(windows)]
    let root = absolute_environment_path("APPDATA");
    #[cfg(not(windows))]
    let root = absolute_environment_path("XDG_CONFIG_HOME")
        .or_else(|| absolute_environment_path("HOME").map(|home| home.join(".config")));
    root.map(|root| root.join("stm32tool/update-check.json"))
        .context("cannot locate user configuration: an absolute APPDATA (Windows), or XDG_CONFIG_HOME/HOME (Linux/macOS), is required; no project-directory fallback is used")
}

fn cache_directory() -> Result<PathBuf> {
    #[cfg(windows)]
    let root = absolute_environment_path("LOCALAPPDATA");
    #[cfg(not(windows))]
    let root = absolute_environment_path("XDG_CACHE_HOME")
        .or_else(|| absolute_environment_path("HOME").map(|home| home.join(".cache")));
    root.map(|root| root.join("stm32tool"))
        .context("cannot locate user cache: an absolute LOCALAPPDATA (Windows), or XDG_CACHE_HOME/HOME (Linux/macOS), is required; no project-directory fallback is used")
}

fn unix_time() -> Result<u64> {
    Ok(SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs())
}

fn check_due(last_success: Option<u64>, now: u64) -> bool {
    // Future timestamps / clock rollback conservatively suppress, rather than repeat, checks.
    last_success.is_none_or(|last| {
        now.checked_sub(last)
            .is_some_and(|age| age >= CHECK_INTERVAL)
    })
}

fn stable_version(text: &str) -> Option<Version> {
    Version::parse(text)
        .ok()
        .filter(|version| version.pre.is_empty())
}

fn notification_candidate(
    current: &Version,
    latest: Option<&str>,
    notified: Option<&str>,
) -> Option<Version> {
    let latest = stable_version(latest?)?;
    if !latest.cmp_precedence(current).is_gt() {
        return None;
    }
    if let Some(notified) = notified {
        // A broken notification record fails closed instead of repeatedly printing.
        if !latest.cmp_precedence(&stable_version(notified)?).is_gt() {
            return None;
        }
    }
    Some(latest)
}

fn take_notification(directory: &Path, current: &Version) -> Result<Option<Version>> {
    let cache_path = directory.join("update-check.json");
    let Some(cache) = read_optional::<Cache>(&cache_path)? else {
        return Ok(None);
    };
    if notification_candidate(current, cache.latest_version.as_deref(), None).is_none() {
        return Ok(None);
    }
    let Some(_lock) = FileLock::acquire(&directory.join("update-notification.lock"))? else {
        return Ok(None);
    };
    // Notification state is separate from the worker cache: neither process can clobber
    // the other's successful-check / already-notified writes.
    let notification_path = directory.join("update-notification.json");
    let notified = read_optional::<Notification>(&notification_path)?;
    let candidate = notification_candidate(
        current,
        cache.latest_version.as_deref(),
        notified
            .as_ref()
            .map(|notification| notification.version.as_str()),
    );
    if let Some(latest) = &candidate {
        atomic_write(
            &notification_path,
            &Notification {
                version: latest.to_string(),
            },
        )?;
    }
    Ok(candidate)
}

fn worker_cycle(
    directory: &Path,
    clock: impl Fn() -> Result<u64>,
    allowed: impl Fn() -> bool,
    fetch: impl FnOnce() -> Result<Version>,
) -> Result<()> {
    if !allowed() {
        return Ok(());
    }
    let Some(_lock) = FileLock::acquire(&directory.join("update-check.lock"))? else {
        return Ok(());
    };
    let path = directory.join("update-check.json");
    let previous = read_optional::<Cache>(&path)?;
    if !check_due(
        previous.as_ref().and_then(|cache| cache.last_success),
        clock()?,
    ) {
        return Ok(());
    }
    if !allowed() {
        return Ok(());
    }
    if let Ok(version) = fetch()
        && version.pre.is_empty()
    {
        let cache = Cache {
            last_success: Some(clock()?),
            latest_version: Some(version.to_string()),
        };
        // Only a successfully persisted stable result starts the daily interval.
        atomic_write(&path, &cache)?;
    }
    Ok(())
}

fn read_optional<T: serde::de::DeserializeOwned>(path: &Path) -> Result<Option<T>> {
    match fs::read(path) {
        Ok(bytes) => Ok(Some(serde_json::from_slice(&bytes)?)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error.into()),
    }
}

fn atomic_write(path: &Path, value: &impl Serialize) -> Result<()> {
    let parent = path
        .parent()
        .context("state file has no parent directory")?;
    fs::create_dir_all(parent)?;
    let temporary = parent.join(format!(".update-check-{:016x}.tmp", rand::random::<u64>()));
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temporary)?;
    let result = (|| -> Result<()> {
        serde_json::to_writer(&mut file, value)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&temporary, path)?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    result
}

struct FileLock {
    _file: File,
}

impl FileLock {
    fn acquire(path: &Path) -> Result<Option<Self>> {
        fs::create_dir_all(path.parent().context("lock has no parent directory")?)?;
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(path)?;
        // Keep the same inode: removing a stale lock can race with another worker's
        // recovery. This never waits, and the OS releases it even after a crash.
        if file.try_lock().is_err() {
            return Ok(None);
        }
        Ok(Some(Self { _file: file }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use anyhow::bail;
    use std::cell::Cell;

    struct TemporaryDirectory(PathBuf);

    impl TemporaryDirectory {
        fn new() -> Self {
            let path = env::temp_dir().join(format!(
                "stm32tool-update-test-{:016x}",
                rand::random::<u64>()
            ));
            fs::create_dir(&path).unwrap();
            Self(path)
        }
    }

    impl Drop for TemporaryDirectory {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn daily_boundary_and_clock_rollback() {
        assert!(check_due(None, 0));
        assert!(!check_due(Some(100), 100 + CHECK_INTERVAL - 1));
        assert!(check_due(Some(100), 100 + CHECK_INTERVAL));
        assert!(!check_due(Some(100), 99));
        assert!(!check_due(Some(u64::MAX), 0));
    }

    #[test]
    fn failed_requests_without_cache_are_retried_without_recording_success() {
        let directory = TemporaryDirectory::new();
        let calls = Cell::new(0);
        let fetch = || {
            calls.set(calls.get() + 1);
            bail!("offline")
        };
        worker_cycle(&directory.0, || Ok(100), || true, fetch).unwrap();
        worker_cycle(&directory.0, || Ok(101), || true, fetch).unwrap();
        assert_eq!(calls.get(), 2);
        assert!(!directory.0.join("update-check.json").exists());
    }

    #[test]
    fn failed_refresh_preserves_expired_success_bytes_and_can_retry() {
        let directory = TemporaryDirectory::new();
        let path = directory.0.join("update-check.json");
        let previous = b"{\n  \"last_success\": 100, \"latest_version\": \"2.0.0\"\n}";
        fs::write(&path, previous).unwrap();
        let calls = Cell::new(0);
        let fetch = || {
            calls.set(calls.get() + 1);
            bail!("offline")
        };
        for now in [100 + CHECK_INTERVAL, 101 + CHECK_INTERVAL] {
            worker_cycle(&directory.0, || Ok(now), || true, fetch).unwrap();
            assert_eq!(fs::read(&path).unwrap(), previous);
        }
        assert_eq!(calls.get(), 2);
    }

    #[test]
    fn successful_completion_starts_daily_interval_and_is_immediately_notifiable() {
        let directory = TemporaryDirectory::new();
        let path = directory.0.join("update-check.json");
        let current = Version::parse("1.0.0").unwrap();
        let now = Cell::new(100);
        let calls = Cell::new(0);
        let fetch = || {
            calls.set(calls.get() + 1);
            now.set(now.get() + 50);
            Ok(Version::parse("2.0.0").unwrap())
        };
        assert!(take_notification(&directory.0, &current).unwrap().is_none());
        worker_cycle(&directory.0, || Ok(now.get()), || true, fetch).unwrap();
        let cache = read_optional::<Cache>(&path).unwrap().unwrap();
        assert_eq!(cache.last_success, Some(150));
        assert_eq!(cache.latest_version.as_deref(), Some("2.0.0"));
        assert_eq!(
            take_notification(&directory.0, &current).unwrap(),
            Some(Version::parse("2.0.0").unwrap())
        );
        now.set(150 + CHECK_INTERVAL - 1);
        worker_cycle(&directory.0, || Ok(now.get()), || true, fetch).unwrap();
        assert_eq!(calls.get(), 1);
        now.set(150 + CHECK_INTERVAL);
        worker_cycle(&directory.0, || Ok(now.get()), || true, fetch).unwrap();
        assert_eq!(calls.get(), 2);
        let cache = read_optional::<Cache>(&path).unwrap().unwrap();
        assert_eq!(cache.last_success, Some(200 + CHECK_INTERVAL));
    }

    #[test]
    fn successful_check_without_newer_version_is_also_rate_limited() {
        let directory = TemporaryDirectory::new();
        let current = Version::parse("2.0.0").unwrap();
        worker_cycle(&directory.0, || Ok(100), || true, || Ok(current.clone())).unwrap();
        worker_cycle(
            &directory.0,
            || Ok(101),
            || true,
            || panic!("a successful up-to-date result must suppress the next request"),
        )
        .unwrap();
        assert!(take_notification(&directory.0, &current).unwrap().is_none());
        let cache = read_optional::<Cache>(&directory.0.join("update-check.json"))
            .unwrap()
            .unwrap();
        assert_eq!(cache.last_success, Some(100));
    }

    #[test]
    fn legacy_cache_keeps_latest_version_without_suppressing_refresh() {
        let directory = TemporaryDirectory::new();
        let path = directory.0.join("update-check.json");
        fs::write(
            &path,
            br#"{"last_attempt":18446744073709551615,"latest_version":"2.0.0"}"#,
        )
        .unwrap();
        let cache = read_optional::<Cache>(&path).unwrap().unwrap();
        assert_eq!(cache.last_success, None);
        assert_eq!(
            take_notification(&directory.0, &Version::parse("1.0.0").unwrap()).unwrap(),
            Some(Version::parse("2.0.0").unwrap())
        );
        worker_cycle(
            &directory.0,
            || Ok(100),
            || true,
            || Ok(Version::parse("2.1.0").unwrap()),
        )
        .unwrap();
        let cache = read_optional::<Cache>(&path).unwrap().unwrap();
        assert_eq!(cache.last_success, Some(100));
        assert_eq!(cache.latest_version.as_deref(), Some("2.1.0"));
    }

    #[test]
    fn unstable_results_are_not_recorded_and_can_retry() {
        let directory = TemporaryDirectory::new();
        let calls = Cell::new(0);
        let fetch = || {
            calls.set(calls.get() + 1);
            Ok(Version::parse("2.0.0-rc.1").unwrap())
        };
        worker_cycle(&directory.0, || Ok(100), || true, fetch).unwrap();
        worker_cycle(&directory.0, || Ok(101), || true, fetch).unwrap();
        assert_eq!(calls.get(), 2);
        assert!(!directory.0.join("update-check.json").exists());
    }

    #[test]
    fn failed_cache_write_does_not_record_success_or_suppress_retry() {
        let directory = TemporaryDirectory::new();
        let path = directory.0.join("update-check.json");
        let calls = Cell::new(0);
        let result = worker_cycle(
            &directory.0,
            || Ok(100),
            || true,
            || {
                calls.set(calls.get() + 1);
                fs::create_dir(&path)?;
                Ok(Version::parse("2.0.0").unwrap())
            },
        );
        assert!(result.is_err());
        assert!(path.is_dir());
        fs::remove_dir(&path).unwrap();
        worker_cycle(
            &directory.0,
            || Ok(101),
            || true,
            || {
                calls.set(calls.get() + 1);
                Ok(Version::parse("2.0.0").unwrap())
            },
        )
        .unwrap();
        assert_eq!(calls.get(), 2);
        let cache = read_optional::<Cache>(&path).unwrap().unwrap();
        assert_eq!(cache.last_success, Some(101));
    }

    #[test]
    fn worker_lock_covers_fetch_without_publishing_pending_success() {
        let directory = TemporaryDirectory::new();
        worker_cycle(
            &directory.0,
            || Ok(100),
            || true,
            || {
                worker_cycle(
                    &directory.0,
                    || Ok(100),
                    || true,
                    || panic!("a pending worker must exclude a competing request"),
                )?;
                assert!(take_notification(&directory.0, &Version::parse("1.0.0")?)?.is_none());
                Ok(Version::parse("2.0.0")?)
            },
        )
        .unwrap();
        assert_eq!(
            take_notification(&directory.0, &Version::parse("1.0.0").unwrap()).unwrap(),
            Some(Version::parse("2.0.0").unwrap())
        );
    }

    #[test]
    fn disabled_or_corrupt_configuration_prevents_network() {
        let directory = TemporaryDirectory::new();
        let config = directory.0.join("config.json");
        let cache = directory.0.join("cache");
        atomic_write(&config, &Configuration { enabled: false }).unwrap();
        worker_cycle(
            &cache,
            || Ok(100),
            || configuration_allows_check(&config),
            || panic!("disabled configuration must not request releases"),
        )
        .unwrap();
        assert!(!cache.exists());
        fs::write(&config, b"{broken").unwrap();
        worker_cycle(
            &cache,
            || Ok(100),
            || configuration_allows_check(&config),
            || panic!("corrupt configuration must fail closed"),
        )
        .unwrap();
        assert!(!cache.exists());
    }

    #[test]
    fn notification_rejects_unstable_terminal_text_and_build_only_changes() {
        let current = Version::parse("1.2.3").unwrap();
        for latest in [
            "1.2.2",
            "1.2.3",
            "1.2.3+new",
            "2.0.0-rc.1",
            "2.0.0\u{1b}[31m",
        ] {
            assert!(notification_candidate(&current, Some(latest), None).is_none());
        }
        assert!(notification_candidate(&current, Some("2.0.0"), Some("2.0.0+old")).is_none());
        assert!(notification_candidate(&current, Some("2.0.0"), Some("3.0.0")).is_none());
        assert!(notification_candidate(&current, Some("2.0.0"), Some("broken")).is_none());
    }

    #[test]
    fn notification_is_persisted_once_without_overwriting_success_state() {
        let directory = TemporaryDirectory::new();
        let path = directory.0.join("update-check.json");
        atomic_write(
            &path,
            &Cache {
                last_success: Some(100),
                latest_version: Some("2.0.0+release".into()),
            },
        )
        .unwrap();
        let current = Version::parse("1.0.0").unwrap();
        assert_eq!(
            take_notification(&directory.0, &current)
                .unwrap()
                .unwrap()
                .to_string(),
            "2.0.0+release"
        );
        assert!(take_notification(&directory.0, &current).unwrap().is_none());
        let cache = read_optional::<Cache>(&path).unwrap().unwrap();
        assert_eq!(cache.last_success, Some(100));
        assert_eq!(cache.latest_version.as_deref(), Some("2.0.0+release"));
    }

    #[test]
    fn notification_requires_successfully_persisted_state() {
        let directory = TemporaryDirectory::new();
        atomic_write(
            &directory.0.join("update-check.json"),
            &Cache {
                last_success: Some(100),
                latest_version: Some("2.0.0".into()),
            },
        )
        .unwrap();
        fs::create_dir(directory.0.join("update-notification.json")).unwrap();
        assert!(take_notification(&directory.0, &Version::parse("1.0.0").unwrap()).is_err());
    }

    #[test]
    fn lock_excludes_competitors_and_releases_with_owner_handle() {
        let directory = TemporaryDirectory::new();
        let path = directory.0.join("check.lock");
        let first = FileLock::acquire(&path).unwrap().unwrap();
        assert!(FileLock::acquire(&path).unwrap().is_none());
        drop(first);
        let successor = FileLock::acquire(&path).unwrap().unwrap();
        assert!(FileLock::acquire(&path).unwrap().is_none());
        drop(successor);
        assert!(FileLock::acquire(&path).unwrap().is_some());
    }
}
