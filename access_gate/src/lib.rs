//! Phoenix ClientAccessGate: manifest + xref-сканер (как phoenix-gate).
//! При обновлении Discord достаточно положить свежий `access_gate_manifest.json`
//! рядом с DLL или задать `DIS_ACC_GATE_MANIFEST`.

use endcord_sigscan::{Image, Layout, Manifest, XrefIndex};
use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use windows::core::PCWSTR;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Memory::{VirtualProtect, PAGE_EXECUTE_READWRITE, PAGE_PROTECTION_FLAGS};

const PATCH: [u8; 3] = [0xB0, 0x02, 0xC3];
const GATE_READ: &str = "client.access.read";
const EMBEDDED_MANIFEST: &str = include_str!("../access_gate_manifest.json");
const FALLBACK_MANIFEST: &str = include_str!("../access_gate_manifest.fallback.json");

const GATE_DLL_NAMES: &[&str] = &["phoenix_gate.dll", "dis_acc_hook.dll"];

pub fn open_phoenix_access_gate() -> bool {
    unsafe {
        let base = match GetModuleHandleW(PCWSTR::null()) {
            Ok(h) => h.0 as usize,
            Err(_) => return false,
        };
        let image_bytes = match mapped_image_bytes(base) {
            Some(b) => b,
            None => return false,
        };
        let mut image = match Image::parse(image_bytes, Layout::Mapped) {
            Ok(i) => i,
            Err(_) => return false,
        };
        image.image_base = base as u64;

        let index = XrefIndex::build(&image);
        let table = image.str_table();

        for manifest_text in manifest_candidates() {
            let manifest = match Manifest::parse(&manifest_text) {
                Ok(m) => m,
                Err(_) => continue,
            };
            let gates = manifest.resolve_gates(&image, &index, &table, &[]);
            let Some(read) = gates
                .iter()
                .find(|g| g.name == GATE_READ)
                .and_then(|g| g.outcome.found())
            else {
                continue;
            };
            let addr = base + read.begin as usize;
            if patch_bytes(addr, &PATCH) {
                return true;
            }
        }
        false
    }
}

fn manifest_candidates() -> Vec<String> {
    let mut out = Vec::new();
    if let Some(path) = external_manifest_path() {
        if let Ok(raw) = std::fs::read_to_string(&path) {
            out.push(raw);
        }
    }
    out.push(EMBEDDED_MANIFEST.to_string());
    out.push(FALLBACK_MANIFEST.to_string());
    out
}

fn external_manifest_path() -> Option<PathBuf> {
    let mut candidates = Vec::new();
    if let Some(p) = std::env::var_os("DIS_ACC_GATE_MANIFEST") {
        candidates.push(PathBuf::from(p));
    }
    for name in GATE_DLL_NAMES {
        let wide: Vec<u16> = OsStr::new(name).encode_wide().chain(std::iter::once(0)).collect();
        if let Ok(h) = unsafe { GetModuleHandleW(PCWSTR(wide.as_ptr())) } {
            if let Some(dir) = module_dir(h) {
                candidates.push(dir.join("access_gate_manifest.json"));
            }
        }
    }
    if let Some(cfg) = std::env::var_os("DIS_ACC_HOOK_CFG") {
        let hook = PathBuf::from(cfg);
        if let Some(parent) = hook.parent() {
            candidates.push(parent.join("access_gate_manifest.json"));
        }
    }
    candidates.into_iter().find(|p| p.is_file())
}

fn module_dir(module: windows::Win32::Foundation::HMODULE) -> Option<PathBuf> {
    use windows::Win32::System::LibraryLoader::GetModuleFileNameW;
    let mut buf = [0u16; 520];
    let len = unsafe { GetModuleFileNameW(module, &mut buf) };
    if len == 0 {
        return None;
    }
    let path = String::from_utf16(&buf[..len as usize]).ok()?;
    Path::new(&path).parent().map(|p| p.to_path_buf())
}

unsafe fn mapped_image_bytes(base: usize) -> Option<&'static [u8]> {
    let dos = base as *const u8;
    if *dos != 0x4D || *dos.add(1) != 0x5A {
        return None;
    }
    let e_lfanew = std::ptr::read_unaligned(dos.add(0x3C) as *const u32) as usize;
    let pe = dos.add(e_lfanew);
    if std::ptr::read_unaligned(pe as *const u32) != 0x0000_4550 {
        return None;
    }
    let size_of_image =
        std::ptr::read_unaligned(pe.add(0x18 + 56) as *const u32) as usize;
    if size_of_image == 0 || size_of_image > 1024 * 1024 * 1024 {
        return None;
    }
    Some(std::slice::from_raw_parts(dos, size_of_image))
}

unsafe fn patch_bytes(addr: usize, patch: &[u8]) -> bool {
    if std::slice::from_raw_parts(addr as *const u8, patch.len()) == patch {
        return true;
    }
    let mut old = PAGE_PROTECTION_FLAGS(0);
    if VirtualProtect(
        addr as *const _,
        patch.len(),
        PAGE_EXECUTE_READWRITE,
        &mut old,
    )
    .is_err()
    {
        return false;
    }
    std::ptr::copy_nonoverlapping(patch.as_ptr(), addr as *mut u8, patch.len());
    let _ = VirtualProtect(addr as *const _, patch.len(), old, &mut old);
    true
}