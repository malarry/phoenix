use anyhow::{Context, Result};
use std::collections::HashMap;
use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use windows::core::PCWSTR;
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows::Win32::System::Memory::{
    VirtualAllocEx, VirtualFreeEx, MEM_COMMIT, MEM_RELEASE, MEM_RESERVE, PAGE_READWRITE,
};
use windows::Win32::System::Threading::{
    CreateProcessW, CreateRemoteThread, OpenProcess, QueueUserAPC, ResumeThread, WaitForSingleObject,
    CREATE_SUSPENDED, CREATE_UNICODE_ENVIRONMENT, INFINITE, PROCESS_INFORMATION, PROCESS_QUERY_INFORMATION,
    PROCESS_CREATE_THREAD, PROCESS_VM_OPERATION, PROCESS_VM_WRITE, STARTUPINFOW,
};

fn env_block_with_overrides(overrides: &[(&str, &Path)]) -> Vec<u16> {
    let mut map: HashMap<String, String> = std::env::vars().collect();
    for (k, v) in overrides {
        map.insert(k.to_string(), v.to_string_lossy().into_owned());
    }
    let mut block = Vec::new();
    for (k, v) in map {
        block.extend(k.encode_utf16());
        block.push(b'=' as u16);
        block.extend(v.encode_utf16());
        block.push(0);
    }
    block.push(0);
    block
}

pub fn phoenix_gate_dll_path() -> Result<PathBuf> {
    let exe_dir = std::env::current_exe()
        .context("current_exe")?
        .parent()
        .context("exe dir")?
        .to_path_buf();
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let candidates = [
        exe_dir.join("phoenix_gate.dll"),
        manifest.join("../build/release-fast/phoenix_gate.dll"),
        manifest.join("../build/release/phoenix_gate.dll"),
        manifest.join("../build/debug/phoenix_gate.dll"),
    ];
    for p in candidates {
        if p.is_file() {
            return Ok(p.canonicalize().unwrap_or(p));
        }
    }
    anyhow::bail!(
        "не найден phoenix_gate.dll — сначала: cargo build -p phoenix_gate --profile release-fast"
    )
}

/// Инжект в уже работающий процесс (для watcher).
pub fn inject_dll_running(pid: u32, dll: &Path) -> Result<()> {
    if dll_loaded_in_process(pid, "phoenix_gate.dll") {
        return Ok(());
    }
    let dll_wide: Vec<u16> = OsStr::new(dll)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    unsafe {
        let process = OpenProcess(
            PROCESS_CREATE_THREAD | PROCESS_QUERY_INFORMATION | PROCESS_VM_OPERATION | PROCESS_VM_WRITE,
            false,
            pid,
        )
        .context("OpenProcess")?;
        let remote = VirtualAllocEx(
            process,
            None,
            dll_wide.len() * 2,
            MEM_COMMIT | MEM_RESERVE,
            PAGE_READWRITE,
        );
        if remote.is_null() {
            let _ = CloseHandle(process);
            anyhow::bail!("VirtualAllocEx");
        }
        let ok = windows::Win32::System::Diagnostics::Debug::WriteProcessMemory(
            process,
            remote,
            dll_wide.as_ptr() as *const _,
            dll_wide.len() * 2,
            None,
        );
        if ok.is_err() {
            let _ = VirtualFreeEx(process, remote, 0, MEM_RELEASE);
            let _ = CloseHandle(process);
            anyhow::bail!("WriteProcessMemory");
        }
        let k32 = GetModuleHandleW(windows::core::w!("kernel32.dll")).context("kernel32")?;
        let load_lib =
            GetProcAddress(k32, windows::core::s!("LoadLibraryW")).context("LoadLibraryW")?;
        let thread = CreateRemoteThread(
            process,
            None,
            0,
            Some(std::mem::transmute(load_lib)),
            Some(remote as *const _),
            0,
            None,
        )
        .context("CreateRemoteThread")?;
        let _ = WaitForSingleObject(thread, INFINITE);
        let _ = CloseHandle(thread);
        let _ = CloseHandle(process);
    }
    Ok(())
}

fn dll_loaded_in_process(pid: u32, dll_name: &str) -> bool {
    use windows::Win32::Foundation::{CloseHandle, HANDLE};
    use windows::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Module32FirstW, Module32NextW, MODULEENTRY32W, TH32CS_SNAPMODULE,
        TH32CS_SNAPMODULE32,
    };
    let name_lower = dll_name.to_ascii_lowercase();
    unsafe {
        let snap = match CreateToolhelp32Snapshot(TH32CS_SNAPMODULE | TH32CS_SNAPMODULE32, pid) {
            Ok(h) => h,
            Err(_) => return false,
        };
        let mut entry = MODULEENTRY32W {
            dwSize: std::mem::size_of::<MODULEENTRY32W>() as u32,
            ..Default::default()
        };
        let mut found = false;
        if Module32FirstW(snap, &mut entry).is_ok() {
            loop {
                let file = String::from_utf16_lossy(
                    &entry
                        .szModule
                        .iter()
                        .take_while(|&&c| c != 0)
                        .copied()
                        .collect::<Vec<_>>(),
                );
                if file.to_ascii_lowercase() == name_lower {
                    found = true;
                    break;
                }
                if Module32NextW(snap, &mut entry).is_err() {
                    break;
                }
            }
        }
        let _ = CloseHandle(HANDLE(snap.0));
        found
    }
}

pub fn inject_dll_apc(
    process: windows::Win32::Foundation::HANDLE,
    thread: windows::Win32::Foundation::HANDLE,
    dll: &Path,
) -> Result<()> {
    let dll_wide: Vec<u16> = OsStr::new(dll)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    unsafe {
        let remote = VirtualAllocEx(
            process,
            None,
            dll_wide.len() * 2,
            MEM_COMMIT | MEM_RESERVE,
            PAGE_READWRITE,
        );
        if remote.is_null() {
            anyhow::bail!("VirtualAllocEx");
        }
        let ok = windows::Win32::System::Diagnostics::Debug::WriteProcessMemory(
            process,
            remote,
            dll_wide.as_ptr() as *const _,
            dll_wide.len() * 2,
            None,
        );
        if ok.is_err() {
            let _ = VirtualFreeEx(process, remote, 0, MEM_RELEASE);
            anyhow::bail!("WriteProcessMemory");
        }
        let k32 = GetModuleHandleW(windows::core::w!("kernel32.dll")).context("kernel32")?;
        let load_lib =
            GetProcAddress(k32, windows::core::s!("LoadLibraryW")).context("LoadLibraryW")?;
        if QueueUserAPC(
            Some(std::mem::transmute(load_lib)),
            thread,
            remote as usize,
        ) == 0
        {
            anyhow::bail!("QueueUserAPC");
        }
    }
    Ok(())
}

/// Запуск exe с инжектом DLL на главном потоке до ResumeThread.
pub fn spawn_suspended_inject_resume(
    exe: &Path,
    cwd: &Path,
    env: &[(&str, &Path)],
    dll: &Path,
) -> Result<u32> {
    let exe_wide: Vec<u16> = exe
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let cwd_wide: Vec<u16> = cwd
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let cmd = format!("\"{}\" --multi-instance", exe.display());
    let mut cmdline: Vec<u16> = cmd.encode_utf16().chain(std::iter::once(0)).collect();

    let custom_env = !env.is_empty();
    let env_block = env_block_with_overrides(env);
    let mut creation_flags = CREATE_SUSPENDED;
    if custom_env {
        creation_flags |= CREATE_UNICODE_ENVIRONMENT;
    }

    unsafe {
        let mut si = STARTUPINFOW::default();
        si.cb = std::mem::size_of::<STARTUPINFOW>() as u32;
        let mut pi = PROCESS_INFORMATION::default();

        CreateProcessW(
            PCWSTR(exe_wide.as_ptr()),
            windows::core::PWSTR(cmdline.as_mut_ptr()),
            None,
            None,
            false,
            creation_flags,
            if custom_env {
                Some(env_block.as_ptr() as *const _)
            } else {
                None
            },
            PCWSTR(cwd_wide.as_ptr()),
            &si,
            &mut pi,
        )
        .context("CreateProcessW suspended")?;

        let pid = pi.dwProcessId;
        if let Err(e) = inject_dll_apc(pi.hProcess, pi.hThread, dll) {
            let _ = windows::Win32::System::Threading::TerminateProcess(pi.hProcess, 1);
            let _ = CloseHandle(pi.hThread);
            let _ = CloseHandle(pi.hProcess);
            return Err(e);
        }
        ResumeThread(pi.hThread);
        let _ = CloseHandle(pi.hThread);
        let _ = CloseHandle(pi.hProcess);
        Ok(pid)
    }
}