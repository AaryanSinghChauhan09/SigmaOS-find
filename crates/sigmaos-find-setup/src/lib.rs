//! Setting SigmaOS Find up, step by step, without asking: the callers (`sigmaos-find setup` with cliclack prompts, the window's first-run
//! screen) do the asking. Every step is safe to repeat.

pub mod download;
pub mod hypr;

use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result};
use sigmaos_find_core::config::Config;

/// The folders worth offering, with what they hold (surveyed side by side, bounded).
pub fn candidate_folders(config: &Config) -> Vec<(sigmaos_find_index::survey::Survey, bool)> {
    let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
    let names = [
        "Pictures",
        "Documents",
        "Downloads",
        "Videos",
        "Music",
        "Desktop",
        "Notes",
        "Books",
        "Screenshots",
    ];
    let chosen = config.folders();
    let mut paths: Vec<PathBuf> = names
        .iter()
        .map(|n| home.join(n))
        .filter(|p| p.is_dir())
        .collect();
    for extra in &chosen {
        if !paths.contains(extra) {
            paths.push(extra.clone());
        }
    }
    let surveys = sigmaos_find_index::survey::survey_all(&paths, false);
    surveys
        .into_iter()
        .map(|s| {
            let default_on = chosen.is_empty()
                && matches!(
                    s.path.file_name().and_then(|n| n.to_str()),
                    Some("Pictures" | "Documents" | "Screenshots")
                );
            let on = default_on || chosen.contains(&s.path);
            (s, on)
        })
        .collect()
}

/// Folders that look like where code lives, for the optional code index.
pub fn candidate_code_folders(config: &Config) -> Vec<(sigmaos_find_index::survey::Survey, bool)> {
    let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
    let names = [
        "dev", "src", "code", "projects", "Projects", "repos", "work", "Code",
    ];
    let chosen = config.code_roots();
    let mut paths: Vec<PathBuf> = names
        .iter()
        .map(|n| home.join(n))
        .filter(|p| p.is_dir())
        .collect();
    for extra in &chosen {
        if !paths.contains(extra) {
            paths.push(extra.clone());
        }
    }
    let surveys = sigmaos_find_index::survey::survey_all(&paths, true);
    surveys
        .into_iter()
        .map(|s| {
            let on = chosen.contains(&s.path);
            (s, on)
        })
        .collect()
}

/// Saves the folders and tells the daemon, when it runs.
pub fn set_folders(folders: &[PathBuf], code: &[PathBuf]) -> Result<()> {
    let mut config = Config::load().unwrap_or_default();
    config.set_folders(folders, code);
    config.save()?;
    if sigmaos_find_client::Client::is_running() {
        let mut client = sigmaos_find_client::Client::connect()?;
        client.simple(&sigmaos_find_client::Request::SetRoots {
            folders: folders.to_vec(),
            code: code.to_vec(),
        })?;
    }
    Ok(())
}

/// Saves when indexing pauses for power and tells the daemon, when it runs.
pub fn set_power(power: sigmaos_find_core::config::PowerConfig) -> Result<()> {
    let mut config = Config::load().unwrap_or_default();
    config.power = power.clone();
    config.save()?;
    if sigmaos_find_client::Client::is_running() {
        let mut client = sigmaos_find_client::Client::connect()?;
        client.simple(&sigmaos_find_client::Request::SetPower {
            pause_in_power_saver: power.pause_in_power_saver,
            wait_for_ac: power.wait_for_ac,
        })?;
    }
    Ok(())
}

/// The user unit, pointing at this build's `sigmaos-findd`, unless a packaged unit exists in /usr/lib/systemd/user.
pub fn install_unit(sigmaos-findd: &Path) -> Result<()> {
    if Path::new("/usr/lib/systemd/user/sigmaos-findd.service").exists() {
        return Ok(());
    }
    let unit = include_str!("../../../systemd/sigmaos-findd.service")
        .replace("/usr/bin/sigmaos-findd", &sigmaos-findd.to_string_lossy());
    let dir = sigmaos_find_core::paths::config_dir()
        .parent()
        .context("config dir")?
        .join("systemd/user");
    std::fs::create_dir_all(&dir)?;
    std::fs::write(dir.join("sigmaos-findd.service"), unit)?;
    Ok(())
}

/// Enables and starts the daemon with systemd. `sigmaos-findd_beside` is the daemon binary next to the caller.
pub fn start_daemon(sigmaos-findd_beside: &Path) -> Result<()> {
    install_unit(sigmaos-findd_beside)?;
    let ok = Command::new("systemctl")
        .args(["--user", "daemon-reload"])
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
        && Command::new("systemctl")
            .args(["--user", "enable", "--now", "sigmaos-findd"])
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
    anyhow::ensure!(ok, "systemctl --user enable --now sigmaos-findd failed");
    Ok(())
}

pub fn daemon_enabled() -> bool {
    Command::new("systemctl")
        .args(["--user", "is-enabled", "sigmaos-findd"])
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim() == "enabled")
        .unwrap_or(false)
}

/// Writes `~/.config/hypr/sigmaos_find.lua` and reloads Hyprland when anything changed. The window rules and the autostart
/// line always go in: without them the window is an ordinary tiled one and the first search waits for it to start.
/// The keybinding is the one choice, since it takes a key from the user's own set.
pub fn install_hyprland(shortcut: bool) -> Result<bool> {
    let changed = hypr::install(hypr::Parts {
        binding: shortcut,
        rules: true,
        autostart: true,
    })?;
    if changed {
        hypr::reload();
    }
    Ok(changed)
}

/// Starts `sigmaos-find-app` (beside the caller) if no window exists.
pub fn start_app(app_beside: &Path) -> Result<bool> {
    let has_window = Command::new("hyprctl")
        .args(["-j", "clients"])
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).contains("\"class\": \"sigmaos-find\""))
        .unwrap_or(false);
    if has_window {
        return Ok(false);
    }
    let program = if app_beside.exists() {
        app_beside.to_path_buf()
    } else {
        PathBuf::from("sigmaos-find-app")
    };
    Command::new("setsid")
        .arg("-f")
        .arg(program)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .context("starting sigmaos-find-app")?;
    Ok(true)
}
