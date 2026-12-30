//! The parts macOS and Linux do their own way: the Trash, previews for unusual photo files, and showing a file in its folder.
use crate::photo::{self, R};
use std::{fs, os::unix::fs::MetadataExt, path::{Path, PathBuf}, process::Command, sync::atomic::{AtomicU32, Ordering::SeqCst}};

/// What the system answers when a file is busy, the drive is locked, the drive is full, or a move goes to another drive.
pub const BUSY: &[i32] = &[16, 26]; pub const LOCKED: i32 = 30; pub const FULL: &[i32] = &[28]; pub const OTHER_DRIVE: i32 = 18;

fn drive(p: &Path) -> Option<u64> { p.ancestors().find_map(|a| fs::metadata(a).ok()).map(|m| m.dev()) }
/// Only the drive your own files are on. A Trash on a USB stick would keep filling up the stick.
pub fn has_bin(p: &Path) -> bool { let Some(home) = std::env::var_os("HOME") else { return false }; let d = drive(p); d.is_some() && d == drive(Path::new(&home)) }
/// Linux sees IMG.jpg and img.JPG as two photos, macOS mostly as one, so ask the drive instead of comparing names.
pub fn same_file(a: &Path, b: &Path) -> bool { matches!((fs::metadata(a), fs::metadata(b)), (Ok(x), Ok(y)) if x.dev() == y.dev() && x.ino() == y.ino()) }
pub fn recycle(p: &Path) -> R<()> {
    #[allow(unused_mut)] let mut t = trash::TrashContext::default();
    #[cfg(target_os = "macos")] { use trash::macos::{DeleteMethod, TrashContextExtMacos}; t.set_delete_method(DeleteMethod::NsFileManager); }
    t.delete(p).map_err(|e| e.to_string())
}
#[cfg(target_os = "macos")]
pub fn show(path: &Path) { let mut c = Command::new("open"); if !path.is_dir() { c.arg("-R"); } let _ = c.arg(path).spawn(); }
#[cfg(not(target_os = "macos"))]
pub fn show(path: &Path) {
    const PLAIN: &percent_encoding::AsciiSet = &percent_encoding::NON_ALPHANUMERIC.remove(b'/').remove(b'.').remove(b'-').remove(b'_');
    let uri = format!("file://{}", percent_encoding::utf8_percent_encode(&path.to_string_lossy(), PLAIN));
    let asked = !path.is_dir() && Command::new("dbus-send").args(["--session", "--print-reply", "--dest=org.freedesktop.FileManager1", "/org/freedesktop/FileManager1", "org.freedesktop.FileManager1.ShowItems", &format!("array:string:{uri}"), "string:"]).output().is_ok_and(|o| o.status.success());
    if !asked { let _ = Command::new("xdg-open").arg(if path.is_dir() { path } else { path.parent().unwrap_or(path) }).spawn(); }
}

/// Whatever the system can make of a HEIC or camera RAW file.
pub fn preview(p: &Path, long: u32) -> R<image::DynamicImage> {
    static N: AtomicU32 = AtomicU32::new(0); let long = long.min(1800).to_string();
    let out: PathBuf = std::env::temp_dir().join(format!("selenium-{}-{}.{}", std::process::id(), N.fetch_add(1, SeqCst), if cfg!(target_os = "macos") { "jpg" } else { "png" }));
    let mut c = if cfg!(target_os = "macos") { let mut c = Command::new("/usr/bin/sips"); c.args(["-s", "format", "jpeg", "-Z", &long]).arg(p).arg("--out").arg(&out); c } else { let mut c = Command::new("gdk-pixbuf-thumbnailer"); c.args(["-s", &long]).arg(p).arg(&out); c };
    let made = c.output().is_ok_and(|o| o.status.success()); let img = if made { photo::load_small(&out, u32::MAX).map(|s| s.img) } else { Err(String::new()) }; let _ = fs::remove_file(&out);
    img.map_err(|_| if cfg!(target_os = "macos") { "macOS has no preview for this photo." } else { "Linux has no preview for this photo. Installing HEIC or RAW support for your system may help." }.into())
}
