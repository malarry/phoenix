//! `phoenix_gate.dll` — только обход Phoenix ClientAccessGate.

#![allow(non_snake_case)]

pub mod discord;
pub mod inject;

use windows::Win32::Foundation::{BOOL, HINSTANCE, TRUE};
use windows::Win32::System::LibraryLoader::DisableThreadLibraryCalls;
use windows::Win32::System::SystemServices::DLL_PROCESS_ATTACH;

#[no_mangle]
pub unsafe extern "system" fn DllMain(hinst: HINSTANCE, reason: u32, _: *mut ()) -> BOOL {
    if reason == DLL_PROCESS_ATTACH {
        let _ = DisableThreadLibraryCalls(hinst);
        let _ = access_gate::open_phoenix_access_gate();
    }
    TRUE
}