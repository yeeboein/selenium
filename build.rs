fn main() {
    println!("cargo:rerun-if-changed=icons/icon.ico"); // or a new logo never reaches the taskbar
    tauri_build::build()
}
