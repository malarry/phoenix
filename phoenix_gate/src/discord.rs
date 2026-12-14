use anyhow::{Context, Result};
use std::fs;
use std::path::{Path, PathBuf};

pub fn discord_root() -> Result<PathBuf> {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .map(|p| p.join("Discord"))
        .context("нет LOCALAPPDATA")
}

pub fn find_phoenix_exe() -> Result<PathBuf> {
    let root = discord_root()?;
    resolve_phoenix_exe(&root).with_context(|| {
        format!(
            "не найден phoenix-*/Discord.exe в {}",
            root.display()
        )
    })
}

/// Сброс handoff/boot-state и distribution=phoenix — иначе после сбоев стартует Electron.
pub fn prepare_phoenix_launch(root: &Path) -> Result<()> {
    fs::write(
        root.join("launcher_settings.toml"),
        "distribution = \"phoenix\"\n",
    )
    .context("launcher_settings.toml")?;

    let state = root.join("install-state");
    let handoff = state.join("handoff.toml");
    if handoff.is_file() {
        fs::remove_file(&handoff).context("удалить handoff.toml")?;
        println!("удалён install-state/handoff.toml (откат на Electron)");
    }

    let app_state = state.join("app.toml");
    let app_disabled = state.join("app.toml.phoenix-gate-launcher-disabled");
    if app_state.is_file() && !app_disabled.is_file() {
        fs::rename(&app_state, &app_disabled).ok();
    }

    if reset_phoenix_boot_state(root)? {
        println!("сброшен phoenix/boot-state (attempts=0)");
    }

    Ok(())
}

fn reset_phoenix_boot_state(root: &Path) -> Result<bool> {
    let boot_state = root.join("phoenix").join("boot-state");
    if !boot_state.is_file() && !boot_state.parent().map(|p| p.is_dir()).unwrap_or(false) {
        return Ok(false);
    }
    let ver = phoenix_version_string(root).unwrap_or_else(|| "2.0.101321".to_string());
    let json = format!(
        "{{\"schema\":1,\"version\":\"{ver}\",\"attempts\":0,\"started_at\":0}}\n"
    );
    if let Some(parent) = boot_state.parent() {
        fs::create_dir_all(parent).ok();
    }
    fs::write(&boot_state, json).with_context(|| format!("write {}", boot_state.display()))?;
    Ok(true)
}

fn phoenix_version_string(root: &Path) -> Option<String> {
    let text = fs::read_to_string(root.join("install-state").join("phoenix.toml")).ok()?;
    for line in text.lines() {
        let line = line.trim();
        let ver = line
            .strip_prefix("next = ")
            .or_else(|| line.strip_prefix("next="))
            .map(|s| s.trim().trim_matches('"'))?;
        return Some(ver.to_string());
    }
    None
}

fn resolve_phoenix_exe(root: &Path) -> Option<PathBuf> {
    if let Some(dir) = phoenix_dir_from_state(root) {
        let exe = dir.join("Discord.exe");
        if exe.is_file() {
            return Some(exe);
        }
    }
    let mut phoenix_bins: Vec<PathBuf> = Vec::new();
    if let Ok(rd) = fs::read_dir(root) {
        for entry in rd.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with("phoenix-") {
                let exe = entry.path().join("Discord.exe");
                if exe.is_file() {
                    phoenix_bins.push(exe);
                }
            }
        }
    }
    phoenix_bins.sort();
    phoenix_bins.pop()
}

fn phoenix_dir_from_state(root: &Path) -> Option<PathBuf> {
    let text = fs::read_to_string(root.join("install-state").join("phoenix.toml")).ok()?;
    for line in text.lines() {
        let line = line.trim();
        let ver = line
            .strip_prefix("next = ")
            .or_else(|| line.strip_prefix("next="))
            .map(|s| s.trim().trim_matches('"'))?;
        let dir = root.join(format!("phoenix-{ver}"));
        if dir.is_dir() {
            return Some(dir);
        }
    }
    None
}