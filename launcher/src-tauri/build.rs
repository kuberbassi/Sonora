use std::fs;
use std::path::Path;

fn main() {
    println!("cargo:rerun-if-changed=icons");
    println!("cargo:rerun-if-changed=icons/icon.ico");
    println!("cargo:rerun-if-changed=icons/icon.png");
    println!("cargo:rerun-if-changed=tauri.conf.json");
    println!("cargo:rerun-if-changed=../dist");
    let pubkey_src = Path::new("../../keys/desktop-update-ed25519.pem");
    println!("cargo:rerun-if-changed={}", pubkey_src.display());
    let out_dir = std::env::var("OUT_DIR").expect("OUT_DIR not set");
    let pubkey_dst = Path::new(&out_dir).join("update_pubkey.pem");
    let profile = std::env::var("PROFILE").unwrap_or_default();
    let pem = fs::read_to_string(pubkey_src).unwrap_or_default();
    let trimmed = pem.trim();
    if profile == "release" {
        if trimmed.is_empty()
            || !trimmed.starts_with("-----BEGIN PUBLIC KEY-----")
            || !trimmed.ends_with("-----END PUBLIC KEY-----")
        {
            panic!(
                "Release build requires a valid Ed25519 public key at keys/desktop-update-ed25519.pem"
            );
        }
    }
    fs::write(pubkey_dst, trimmed).expect("failed to write update_pubkey.pem");
    tauri_build::build()
}
