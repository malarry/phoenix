//! Запуск Discord Phoenix с инжектом `phoenix_gate.dll` (только ClientAccessGate).

use anyhow::{Context, Result};
use phoenix_gate::{discord, inject};
use std::path::PathBuf;

fn main() -> Result<()> {
    let root = discord::discord_root()?;
    discord::prepare_phoenix_launch(&root)?;

    let exe = discord::find_phoenix_exe()?;
    let dll = inject::phoenix_gate_dll_path()?;

    println!("exe: {}", exe.display());
    println!("cwd: {}", root.display());
    println!("dll: {}", dll.display());

    copy_gate_manifest_beside_dll(&dll)?;

    let pid = inject::spawn_suspended_inject_resume(&exe, &root, &[], &dll)?;
    println!("запущен Discord Phoenix, PID {pid}");
    Ok(())
}

/// Рядом с DLL ищется manifest из target dir (если есть).
fn copy_gate_manifest_beside_dll(dll: &std::path::Path) -> Result<()> {
    let dll_dir = dll.parent().context("dll parent")?;
    let manifest = dll_dir.join("access_gate_manifest.json");
    if manifest.is_file() {
        return Ok(());
    }
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let from_target = [
        manifest_dir.join("../build/release-fast/access_gate_manifest.json"),
        manifest_dir.join("../build/release/access_gate_manifest.json"),
        manifest_dir.join("../build/debug/access_gate_manifest.json"),
        manifest_dir.join("../access_gate/access_gate_manifest.json"),
    ];
    for src in from_target {
        if src.is_file() {
            std::fs::copy(&src, &manifest).with_context(|| format!("copy {}", src.display()))?;
            let fb_name = "access_gate_manifest.fallback.json";
            let fb_src = src.with_file_name(fb_name);
            if fb_src.is_file() {
                let _ = std::fs::copy(&fb_src, dll_dir.join(fb_name));
            }
            println!("manifest: {}", manifest.display());
            break;
        }
    }
    Ok(())
}