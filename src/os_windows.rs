//! The parts only Windows can do: the Recycle Bin, previews for unusual photo files, and showing a file in Explorer.
use crate::photo::R;
use std::{os::windows::{ffi::OsStrExt, process::CommandExt}, path::Path, process::Command};
use windows::{core::PCWSTR, Win32::{Foundation::*, Graphics::Gdi::*, Storage::FileSystem::GetDriveTypeW, System::Com::*, UI::Shell::*}};

/// What Windows answers when a file is busy, the drive is locked, the drive is full, or a move goes to another drive.
pub const BUSY: &[i32] = &[32, 33]; pub const LOCKED: i32 = 19; pub const FULL: &[i32] = &[112, 39]; pub const OTHER_DRIVE: i32 = 17;

fn wide(p: &Path) -> Vec<u16> { p.as_os_str().encode_wide().chain([0]).collect() }
/// Gives the taskbar a name for the app. Without one it goes by where the file is, and keeps showing the first logo it ever saw there.
pub fn name_app() { unsafe { let _ = SetCurrentProcessExplicitAppUserModelID(windows::core::w!("yeeboein.Selenium")); } }
/// USB sticks, memory cards and network drives have no Recycle Bin.
pub fn has_bin(p: &Path) -> bool {
    let Some(root) = p.ancestors().last().filter(|r| r.has_root()) else { return false };
    unsafe { GetDriveTypeW(PCWSTR(wide(root).as_ptr())) == 3 }
}
pub fn same_file(a: &Path, b: &Path) -> bool { matches!((a.canonicalize(), b.canonicalize()), (Ok(x), Ok(y)) if x == y) }
pub fn show(path: &Path) { let mut c = Command::new("explorer.exe"); if path.is_dir() { c.arg(path); } else { c.raw_arg(format!("/select,\"{}\"", path.display())); } let _ = c.spawn(); }
/// COM needs its own thread with the right setup.
fn com<T: Send>(f: impl FnOnce() -> windows::core::Result<T> + Send) -> R<T> {
    std::thread::scope(|s| s.spawn(|| unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE).ok()?; let r = f(); CoUninitialize(); r }).join()).map_err(|_| "Windows stopped responding.".to_string())?.map_err(|e| e.message())
}
pub fn recycle(p: &Path) -> R<()> {
    let w = wide(p);
    com(move || unsafe {
        let op: IFileOperation = CoCreateInstance(&FileOperation, None, CLSCTX_ALL)?;
        op.SetOperationFlags(FOF_ALLOWUNDO | FOF_NO_UI | FOFX_RECYCLEONDELETE | FOFX_EARLYFAILURE)?;
        let item: IShellItem = SHCreateItemFromParsingName(PCWSTR(w.as_ptr()), None)?;
        op.DeleteItem(&item, None)?; op.PerformOperations()?;
        if op.GetAnyOperationsAborted()?.as_bool() { return Err(windows::core::Error::from(E_ABORT)); }
        Ok(())
    })
}

/// The preview Windows itself has for a file, used for HEIC and camera RAW.
pub fn preview(p: &Path, long: u32) -> R<image::DynamicImage> {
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
