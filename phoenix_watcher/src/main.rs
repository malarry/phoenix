//! Фоновый watcher: при появлении Discord Phoenix подгружает `phoenix_gate.dll`.

#![windows_subsystem = "windows"]

use anyhow::{Context, Result};
use phoenix_gate::{discord, inject};
use std::collections::HashSet;
use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;
use std::path::PathBuf;
use std::thread;
use std::time::Duration;
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_FORMAT, PROCESS_QUERY_LIMITED_INFORMATION,
};

const POLL_MS: u64 = 250;

fn main() {
    if run().is_err() {
        std::process::exit(1);
    }
}

fn run() -> Result<()> {
    ensure_gate_assets()?;

    let root = discord::discord_root()?;
    discord::prepare_phoenix_launch(&root)?;
    let dll = inject::phoenix_gate_dll_path()?;

    let mut touched: HashSet<u32> = HashSet::new();
    let phoenix_root = root.to_string_lossy().to_ascii_lowercase();

    loop {
        for (pid, image) in list_process_images()? {
            if pid == std::process::id() {
                continue;
            }
            let lower = image.to_string_lossy().to_ascii_lowercase();
            if !lower.ends_with("discord.exe") {
                continue;
            }
            if !lower.contains(&phoenix_root) || !lower.contains("\\phoenix-") {
                continue;
            }
            if touched.contains(&pid) {
                continue;
            }
            if inject::inject_dll_running(pid, &dll).is_ok() {
                touched.insert(pid);
            }
        }

        touched.retain(|pid| process_alive(*pid));
        thread::sleep(Duration::from_millis(POLL_MS));
    }
}

fn ensure_gate_assets() -> Result<()> {
    let dll = inject::phoenix_gate_dll_path()?;
    let dll_dir = dll.parent().context("dll dir")?;
    let manifest = dll_dir.join("access_gate_manifest.json");
    if manifest.is_file() {
        return Ok(());
    }
    let src = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../access_gate/access_gate_manifest.json");
    if src.is_file() {
        std::fs::copy(&src, &manifest).ok();
        let fb = src.with_file_name("access_gate_manifest.fallback.json");
        if fb.is_file() {
            let _ = std::fs::copy(&fb, dll_dir.join("access_gate_manifest.fallback.json"));
        }
    }
    Ok(())
}

fn process_alive(pid: u32) -> bool {
    unsafe {
        OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid)
            .map(|h| {
                let _ = CloseHandle(h);
                true
            })
            .unwrap_or(false)
    }
}

fn list_process_images() -> Result<Vec<(u32, PathBuf)>> {
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0).context("CreateToolhelp32Snapshot")?;
        let mut entry = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut out = Vec::new();
        if Process32FirstW(snap, &mut entry).is_ok() {
            loop {
                let pid = entry.th32ProcessID;
                if let Some(path) = process_image_path(pid) {
                    out.push((pid, path));
                }
                if Process32NextW(snap, &mut entry).is_err() {
                    break;
                }
            }
        }
        let _ = CloseHandle(snap);
        Ok(out)
    }
}

fn process_image_path(pid: u32) -> Option<PathBuf> {
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 32_768];
        let mut size = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_FORMAT(0),
            windows::core::PWSTR(buf.as_mut_ptr()),
            &mut size,
        );
        let _ = CloseHandle(handle);
        if ok.is_err() || size == 0 {
            return None;
        }
        Some(OsString::from_wide(&buf[..size as usize]).into())
    }
}