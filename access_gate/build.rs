use std::path::PathBuf;

fn main() {
    let dir = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let manifest = dir.join("access_gate_manifest.json");
    let fallback = dir.join("access_gate_manifest.fallback.json");
    println!("cargo:rerun-if-changed={}", manifest.display());
    println!("cargo:rerun-if-changed={}", fallback.display());

    if let (Ok(target_root), Ok(profile)) =
        (std::env::var("CARGO_TARGET_DIR"), std::env::var("PROFILE"))
    {
        let dest = PathBuf::from(target_root)
            .join(profile)
            .join("access_gate_manifest.json");
        if let Some(parent) = dest.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let _ = std::fs::copy(&manifest, &dest);
        let _ = std::fs::copy(&fallback, dest.with_file_name("access_gate_manifest.fallback.json"));
    }
}