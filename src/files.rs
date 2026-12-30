//! Finding, moving, deleting and replacing files. Nothing here removes a file until its copy is known to be good.
use crate::photo::{self, R};
use serde::Serialize;
use std::{cmp::Ordering, fs, io, os::windows::{ffi::OsStrExt, fs::MetadataExt}, path::{Path, PathBuf}, time::UNIX_EPOCH};
use windows::{core::PCWSTR, Win32::{Foundation::*, Graphics::Gdi::*, Storage::FileSystem::GetDriveTypeW, System::Com::*, UI::Shell::*}};

pub const SEPARATION: &str = "Separation stack";
#[derive(Serialize, Clone)]
pub struct Photo { pub path: PathBuf, pub name: String, pub dir: PathBuf, pub size: u64, pub mtime: u64, pub editable: bool }
#[derive(Serialize)]
pub struct Folder { pub dir: PathBuf, pub name: String, pub here: Vec<Photo>, pub nested: Vec<Photo> }
#[derive(Serialize)]
pub struct Done { pub path: PathBuf, pub ok: bool, #[serde(skip_serializing_if = "Option::is_none")] pub to: Option<PathBuf>, #[serde(skip_serializing_if = "Option::is_none")] pub error: Option<String> }

pub fn why(e: &io::Error) -> String {
    match (e.kind(), e.raw_os_error()) {
        (io::ErrorKind::NotFound, _) => "The file is no longer there.".into(),
        (_, Some(32 | 33)) => "The file is open in another app.".into(),
        (_, Some(19)) => "This drive is locked. Check the little lock switch on the memory card.".into(),
        (io::ErrorKind::PermissionDenied, _) => "Windows would not allow it. The file may be open or read-only.".into(),
        (_, Some(112 | 39)) => "The drive is full.".into(),
        _ => e.to_string(),
    }
}
pub fn name(p: &Path) -> String { p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| p.display().to_string()) }
pub fn describe(p: &Path) -> R<Photo> {
    let m = fs::metadata(p).map_err(|e| why(&e))?;
    let mtime = m.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_millis() as u64).unwrap_or(0);
    Ok(Photo { name: name(p), dir: p.parent().unwrap_or(p).into(), size: m.len(), mtime, editable: photo::editable(p), path: p.into() })
}
/// IMG_2 comes before IMG_10.
fn natural(a: &str, b: &str) -> Ordering {
    let (a, b) = (a.to_lowercase(), b.to_lowercase()); let (mut x, mut y) = (a.chars().peekable(), b.chars().peekable());
    loop {
        match (x.peek().copied(), y.peek().copied()) {
            (None, None) => return Ordering::Equal, (None, _) => return Ordering::Less, (_, None) => return Ordering::Greater,
            (Some(p), Some(q)) if p.is_ascii_digit() && q.is_ascii_digit() => {
                let take = |i: &mut std::iter::Peekable<std::str::Chars>| { let mut s = String::new(); while let Some(c) = i.next_if(|c| c.is_ascii_digit()) { s.push(c); } s.trim_start_matches('0').to_string() };
                let (m, n) = (take(&mut x), take(&mut y)); let o = m.len().cmp(&n.len()).then(m.cmp(&n)); if o.is_ne() { return o; }
            }
            (Some(p), Some(q)) => { if p != q { return p.cmp(&q); } x.next(); y.next(); }
        }
    }
}
pub fn scan(root: &Path) -> R<Folder> {
    fn walk(dir: &Path, top: bool, here: &mut Vec<PathBuf>, nested: &mut Vec<PathBuf>) -> io::Result<()> {
        for e in fs::read_dir(dir)?.flatten() {
            let (p, n) = (e.path(), e.file_name().to_string_lossy().into_owned()); if n.starts_with(['.', '$']) { continue; }
            let Ok(t) = e.file_type() else { continue };
            if t.is_dir() { if n != SEPARATION { let _ = walk(&p, false, here, nested); } } else if t.is_file() && photo::is_photo(&p) { if top { here.push(p) } else { nested.push(p) } }
        }
        Ok(())
    }
    let (mut here, mut nested) = (vec![], vec![]); walk(root, true, &mut here, &mut nested).map_err(|e| why(&e))?;
    let list = |mut v: Vec<PathBuf>| { v.sort_by(|a, b| natural(&a.to_string_lossy(), &b.to_string_lossy())); v.iter().filter_map(|p| describe(p).ok()).collect() };
    Ok(Folder { dir: root.into(), name: name(root), here: list(here), nested: list(nested) })
}

fn wide(p: &Path) -> Vec<u16> { p.as_os_str().encode_wide().chain([0]).collect() }
/// USB sticks, memory cards and network drives have no Recycle Bin.
pub fn has_bin(p: &Path) -> bool {
    if std::env::var_os("SELENIUM_TEST_NO_BIN").is_some() { return false; } // lets the tests act out a USB stick
    let Some(root) = p.ancestors().last().filter(|r| r.has_root()) else { return false };
    unsafe { GetDriveTypeW(PCWSTR(wide(root).as_ptr())) == 3 }
}
/// COM needs its own thread with the right setup.
fn com<T: Send>(f: impl FnOnce() -> windows::core::Result<T> + Send) -> R<T> {
    std::thread::scope(|s| s.spawn(|| unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE).ok()?; let r = f(); CoUninitialize(); r }).join()).map_err(|_| "Windows stopped responding.".to_string())?.map_err(|e| e.message())
}
/// Moves files to the Recycle Bin. A file that cannot go there is left alone, never erased instead.
pub fn recycle(p: &Path) -> R<()> {
    if !p.exists() { return Err("The file is no longer there.".into()); }
    if !has_bin(p) { return Err("This drive has no Recycle Bin, so the photo was left where it is.".into()); }
    if let Some(dir) = std::env::var_os("SELENIUM_TEST_BIN") { fs::create_dir_all(&dir).map_err(|e| why(&e))?; return move_file(p, &free(Path::new(&dir), &name(p))); }
    let w = wide(p);
    com(move || unsafe {
        let op: IFileOperation = CoCreateInstance(&FileOperation, None, CLSCTX_ALL)?;
        op.SetOperationFlags(FOF_ALLOWUNDO | FOF_NO_UI | FOFX_RECYCLEONDELETE | FOFX_EARLYFAILURE)?;
        let item: IShellItem = SHCreateItemFromParsingName(PCWSTR(w.as_ptr()), None)?;
        op.DeleteItem(&item, None)?; op.PerformOperations()?;
        if op.GetAnyOperationsAborted()?.as_bool() { return Err(windows::core::Error::from(E_ABORT)); }
        Ok(())
    }).map_err(|_| "It could not go to the Recycle Bin, so it was left where it is.".to_string())?;
    if p.exists() { Err("It could not go to the Recycle Bin, so it was left where it is.".into()) } else { Ok(()) }
}
pub fn erase(p: &Path) -> R<()> { if has_bin(p) { return Err("This drive has a Recycle Bin, so use that instead.".into()); } fs::remove_file(p).map_err(|e| why(&e)) }

pub fn free(dir: &Path, file: &str) -> PathBuf {
    let f = Path::new(file); let stem = f.file_stem().unwrap_or_default().to_string_lossy(); let e = f.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
    (1..).map(|n| dir.join(if n == 1 { file.to_string() } else { format!("{stem} ({n}){e}") })).find(|p| !p.exists()).unwrap()
}
fn copy_checked(from: &Path, to: &Path) -> R<()> {
    let n = fs::copy(from, to).map_err(|e| { let _ = fs::remove_file(to); why(&e) })?; let m = fs::metadata(from).map_err(|e| why(&e))?;
    if n != m.file_size() || fs::metadata(to).map(|t| t.len()).unwrap_or(0) != m.len() { let _ = fs::remove_file(to); return Err("The copy did not finish, so the photo was left where it is.".into()); }
    if let (Ok(t), Ok(f)) = (m.modified(), fs::File::options().write(true).open(to)) { let _ = f.set_modified(t); }
    Ok(())
}
pub fn move_file(from: &Path, to: &Path) -> R<()> {
    if to.exists() { return Err("Another file now has that name.".into()); }
    match fs::rename(from, to) { Ok(()) => Ok(()), Err(e) if e.raw_os_error() == Some(17) => { copy_checked(from, to)?; fs::remove_file(from).map_err(|e| why(&e)) } Err(e) => Err(why(&e)) }
}
pub fn move_into(p: &Path, dir: &Path) -> R<PathBuf> { if p.parent() == Some(dir) { return Ok(p.into()); } let to = free(dir, &name(p)); move_file(p, &to)?; Ok(to) }

/// A name typed by a person, made safe for Windows. No folders, no odd characters.
pub fn safe_name(typed: &str) -> R<String> {
    let s: String = typed.chars().filter(|c| !c.is_control() && !r#"<>:"/\|?*"#.contains(*c)).collect(); let s = s.trim().trim_end_matches(['.', ' ']).to_string();
    let first = s.split('.').next().unwrap_or("").trim().to_uppercase();
    let taken = ["CON", "PRN", "AUX", "NUL"].contains(&first.as_str()) || (first.len() == 4 && (first.starts_with("COM") || first.starts_with("LPT")) && first.ends_with(|c: char| c.is_ascii_digit()));
    if s.is_empty() || s.starts_with('.') || taken { return Err("That name can't be used. Try another one.".into()); }
    if s.chars().count() > 150 { return Err("That name is too long.".into()); }
    Ok(s)
}
/// Swaps in the edited photo, as `target` in the same folder, which may be a new name. The old one goes to the Recycle Bin, or, on a drive without one, is copied to `backup` first.
pub fn replace(source: &Path, target: &Path, bytes: &[u8], backup: &Path) -> R<Option<PathBuf>> {
    // Windows sees IMG.jpg and img.JPG as one file, so only a truly different name can clash.
    let same = source.to_string_lossy().to_lowercase() == target.to_string_lossy().to_lowercase();
    if !same && target.exists() { return Err(format!("Nothing was changed. There is already a photo called {}.", name(target))); }
    let dir = source.parent().ok_or("That folder is missing.")?; let temp = free(dir, &format!("{}.saving", name(source)));
    let undo = |e: String| { let _ = fs::remove_file(&temp); format!("Nothing was changed. {e}") };
    fs::write(&temp, bytes).map_err(|e| undo(why(&e)))?;
    if fs::metadata(&temp).map(|m| m.len()).unwrap_or(0) != bytes.len() as u64 { return Err(undo("The new photo did not save fully.".into())); }
    let kept = if has_bin(source) { recycle(source).map_err(undo)?; None } else { fs::create_dir_all(backup).map_err(|e| undo(why(&e)))?; let to = free(backup, &name(source)); copy_checked(source, &to).map_err(undo)?; Some(to) };
    let first = if same { source } else { target };
    fs::rename(&temp, first).map_err(|e| if source.exists() { undo(why(&e)) } else { format!("Your edited photo was saved as {}. {}", name(&temp), why(&e)) })?;
    if same { if source != target { fs::rename(source, target).map_err(|e| why(&e))?; } }
    // Without a Recycle Bin the old file is still here. It is safely copied by now, so take it away.
    else if source.exists() { fs::remove_file(source).map_err(|e| format!("Saved as {}, but the old photo could not be removed. {}", name(target), why(&e)))?; }
    Ok(kept)
}

/// Saves the edited photo in a new place and only then takes the original away: to the Recycle Bin, or, on a drive without one, into `backup`.
pub fn relocate(source: &Path, target: &Path, bytes: &[u8], backup: &Path) -> R<Option<PathBuf>> {
    if same_file(source, target) { return Err("Nothing was changed. That is where the original already is, so pick another folder or name.".into()); }
    write_checked(target, bytes).map_err(|e| format!("The original was not touched. {e}"))?;
    let stuck = |e: String| format!("Saved as {}, but the original is still there. {e}", name(target));
    if has_bin(source) { recycle(source).map_err(stuck)?; return Ok(None); }
    fs::create_dir_all(backup).map_err(|e| stuck(why(&e)))?; let to = free(backup, &name(source)); copy_checked(source, &to).map_err(stuck)?;
    if fs::read(source).ok() != fs::read(&to).ok() { return Err(stuck("Its backup copy did not match.".into())); }
    fs::remove_file(source).map_err(|e| stuck(why(&e)))?; Ok(Some(to))
}
pub fn same_file(a: &Path, b: &Path) -> bool { matches!((a.canonicalize(), b.canonicalize()), (Ok(x), Ok(y)) if x == y) }
/// Writes under a temporary name first and reads it back, so a full or unplugged drive never leaves half a photo.
fn write_checked(target: &Path, bytes: &[u8]) -> R<()> {
    use io::Write; let dir = target.parent().ok_or("That folder is missing.")?; let temp = free(dir, &format!("{}.saving", name(target))); let undo = |e: String| { let _ = fs::remove_file(&temp); e };
    fs::File::create(&temp).and_then(|mut f| { f.write_all(bytes)?; f.sync_all() }).map_err(|e| undo(why(&e)))?;
    if fs::read(&temp).map_or(true, |b| b != bytes) { return Err(undo("The new photo did not save fully.".into())); }
    fs::rename(&temp, target).map_err(|e| undo(why(&e)))
}

/// The preview Windows itself has for a file, used for HEIC and camera RAW.
pub fn shell_preview(p: &Path, long: u32) -> R<image::DynamicImage> {
    let w = wide(p); let long = long.min(1800) as i32;
    let (w, h, px) = com(move || unsafe {
        let f: IShellItemImageFactory = SHCreateItemFromParsingName(PCWSTR(w.as_ptr()), None)?;
        let bmp = f.GetImage(SIZE { cx: long, cy: long }, SIIGBF_THUMBNAILONLY | SIIGBF_BIGGERSIZEOK)?;
        let mut b = BITMAP::default(); GetObjectW(bmp.into(), std::mem::size_of::<BITMAP>() as i32, Some(&mut b as *mut _ as *mut _));
        let (w, h) = (b.bmWidth, b.bmHeight.abs()); let mut px = vec![0u8; (w * h * 4) as usize];
        let mut i = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: 40, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
        let dc = GetDC(None); GetDIBits(dc, bmp, 0, h as u32, Some(px.as_mut_ptr() as *mut _), &mut i, DIB_RGB_COLORS); ReleaseDC(None, dc); let _ = DeleteObject(bmp.into());
        Ok((w as u32, h as u32, px))
    }).map_err(|_| "Windows has no preview for this photo.".to_string())?;
    let rgb = px.chunks_exact(4).flat_map(|p| [p[2], p[1], p[0]]).collect();
    image::RgbImage::from_raw(w, h, rgb).map(image::DynamicImage::ImageRgb8).ok_or("Windows has no preview for this photo.".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn sorts_like_people_do() { let mut v = vec!["IMG_10.jpg", "img_9.jpg", "IMG_1.jpg"]; v.sort_by(|a, b| natural(a, b)); assert_eq!(v, ["IMG_1.jpg", "img_9.jpg", "IMG_10.jpg"]); }
    #[test] fn names_are_safe() { assert_eq!(safe_name(" Ryan/air: 737?. ").unwrap(), "Ryanair 737"); for bad in ["", "..", "con", "LPT1.x", "///"] { assert!(safe_name(bad).is_err(), "{bad}"); } }
    #[test] fn relocate_is_careful() { let d = std::env::temp_dir().join("selenium-unit-move"); let _ = fs::remove_dir_all(&d); fs::create_dir_all(d.join("b")).unwrap(); let (x, keep) = (d.join("x.jpg"), d.join("keep")); fs::write(&x, "old").unwrap();
        assert!(relocate(&x, &d.join("b/../X.JPG"), b"new", &keep).is_err()); assert!(relocate(&x, &d.join("gone/x.jpg"), b"new", &keep).is_err()); assert_eq!(fs::read(&x).unwrap(), b"old"); assert_eq!(fs::read_dir(&d).unwrap().count(), 2); let _ = fs::remove_dir_all(&d); }
    #[test] fn move_never_overwrites() { let d = std::env::temp_dir().join("selenium-unit"); let _ = fs::remove_dir_all(&d); fs::create_dir_all(d.join("b")).unwrap(); fs::write(d.join("x.jpg"), "new").unwrap(); fs::write(d.join("b/x.jpg"), "old").unwrap();
        let to = move_into(&d.join("x.jpg"), &d.join("b")).unwrap(); assert_eq!(name(&to), "x (2).jpg"); assert_eq!(fs::read(d.join("b/x.jpg")).unwrap(), b"old"); assert!(!d.join("x.jpg").exists()); let _ = fs::remove_dir_all(&d); }
}
