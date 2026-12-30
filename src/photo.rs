//! Reading and writing photo files.
use crate::engine::Rgba;
use fast_image_resize as fr;
use image::{DynamicImage, ImageDecoder, ImageReader};
use std::{fs, io::Cursor, path::Path};

pub type R<T> = Result<T, String>;
pub const NATIVE: [&str; 9] = ["jpg", "jpeg", "jfif", "png", "webp", "gif", "bmp", "tif", "tiff"];
/// Shown through the preview Windows makes for them. They can be sorted, not edited.
pub const PREVIEW_ONLY: [&str; 13] = ["heic", "heif", "avif", "dng", "cr2", "cr3", "nef", "arw", "raf", "orf", "rw2", "pef", "srw"];

pub fn ext(p: &Path) -> String { p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default() }
pub fn editable(p: &Path) -> bool { NATIVE.contains(&ext(p).as_str()) }
pub fn is_photo(p: &Path) -> bool { editable(p) || PREVIEW_ONLY.contains(&ext(p).as_str()) }
pub fn is_jpeg(p: &Path) -> bool { matches!(ext(p).as_str(), "jpg" | "jpeg" | "jfif") }

/* ---------- EXIF ---------- */
struct Tiff<'a> { b: &'a [u8], le: bool }
impl<'a> Tiff<'a> {
    fn new(b: &'a [u8]) -> Option<Self> { (b.len() > 8).then(|| Tiff { b, le: &b[..2] == b"II" }) }
    fn u16(&self, o: usize) -> Option<u16> { let v: [u8; 2] = self.b.get(o..o + 2)?.try_into().ok()?; Some(if self.le { u16::from_le_bytes(v) } else { u16::from_be_bytes(v) }) }
    fn u32(&self, o: usize) -> Option<u32> { let v: [u8; 4] = self.b.get(o..o + 4)?.try_into().ok()?; Some(if self.le { u32::from_le_bytes(v) } else { u32::from_be_bytes(v) }) }
    /// Where a tag's entry starts.
    fn entry(&self, ifd: usize, tag: u16) -> Option<usize> { (0..self.u16(ifd)? as usize).map(|n| ifd + 2 + n * 12).find(|o| self.u16(*o) == Some(tag)) }
}
fn orientation(exif: &[u8]) -> u16 { (|| { let t = Tiff::new(exif)?; let e = t.entry(t.u32(4)? as usize, 0x0112)?; t.u16(e + 8) })().unwrap_or(1) }
/// How much brighter (+) or darker (-) the camera was told to shoot.
pub fn exposure_bias(exif: &[u8]) -> f32 {
    (|| { let t = Tiff::new(exif)?; let sub = t.u32(t.entry(t.u32(4)? as usize, 0x8769)? + 8)? as usize; let at = t.u32(t.entry(sub, 0x9204)? + 8)? as usize; let (a, b) = (t.u32(at)? as i32, t.u32(at + 4)? as i32); (b != 0).then(|| a as f32 / b as f32) })().unwrap_or(0.)
}
/// The saved picture is already upright and has no old thumbnail, so say so.
fn tidy_exif(mut x: Vec<u8>) -> Vec<u8> {
    let found = (|| { let t = Tiff::new(&x)?; let ifd = t.u32(4)? as usize; let n = t.u16(ifd)? as usize; Some((t.entry(ifd, 0x0112), ifd + 2 + n * 12, t.le)) })();
    if let Some((turn, next, le)) = found {
        if let Some(e) = turn { let v = if le { 1u16.to_le_bytes() } else { 1u16.to_be_bytes() }; if let Some(s) = x.get_mut(e + 8..e + 10) { s.copy_from_slice(&v); } }
        if let Some(s) = x.get_mut(next..next + 4) { s.fill(0); }
    }
    x
}
fn upright(img: DynamicImage, o: u16) -> DynamicImage {
    match o { 2 => img.fliph(), 3 => img.rotate180(), 4 => img.flipv(), 5 => img.rotate90().fliph(), 6 => img.rotate90(), 7 => img.rotate270().fliph(), 8 => img.rotate270(), _ => img }
}

/* ---------- reading ---------- */
#[derive(Default)]
pub struct Meta { pub exif: Vec<u8>, pub icc: Vec<u8> }
fn rgba(i: DynamicImage) -> Rgba { let i = i.into_rgba8(); Rgba { w: i.width() as usize, h: i.height() as usize, px: i.into_raw() } }
fn decode(path: &Path) -> R<(DynamicImage, Meta)> {
    let bad = |_| "This file could not be read as a photo.".to_string();
    let mut d = ImageReader::open(path).map_err(|e| crate::files::why(&e))?.with_guessed_format().map_err(|e| crate::files::why(&e))?.into_decoder().map_err(bad)?;
    let meta = Meta { exif: d.exif_metadata().ok().flatten().unwrap_or_default(), icc: d.icc_profile().ok().flatten().unwrap_or_default() };
    let img = DynamicImage::from_decoder(d).map_err(bad)?;
    Ok((upright(img, orientation(&meta.exif)), meta))
}
pub fn load(path: &Path) -> R<(Rgba, Meta)> { decode(path).map(|(i, m)| (rgba(i), m)) }

fn fit(img: DynamicImage, long: u32) -> R<DynamicImage> {
    let (w, h) = (img.width(), img.height()); let k = long as f64 / w.max(h) as f64;
    if k >= 1. { return Ok(img); }
    let (nw, nh) = (((w as f64 * k).round() as u32).max(1), ((h as f64 * k).round() as u32).max(1));
    let img = if img.color().has_alpha() { DynamicImage::ImageRgba8(img.into_rgba8()) } else { DynamicImage::ImageRgb8(img.into_rgb8()) };
    let mut out = DynamicImage::new(nw, nh, img.color());
    fr::Resizer::new().resize(&img, &mut out, &fr::ResizeOptions::new().resize_alg(fr::ResizeAlg::Convolution(fr::FilterType::Hamming))).map_err(|e| e.to_string())?;
    Ok(out)
}
pub struct Small { pub img: DynamicImage, pub w: u32, pub h: u32, pub meta: Meta }
/// A reduced copy, plus the full size. JPEGs are shrunk while decoding, which is quick and needs little memory.
pub fn load_small(path: &Path, long: u32) -> R<Small> {
    if !editable(path) { let img = crate::files::shell_preview(path, long)?; return Ok(Small { w: img.width(), h: img.height(), img, meta: Meta::default() }); }
    if is_jpeg(path) {
        let bytes = fs::read(path).map_err(|e| crate::files::why(&e))?;
        let mut d = jpeg_decoder::Decoder::new(Cursor::new(&bytes));
        if d.read_info().is_ok() {
            let full = d.info().unwrap(); let k = long as f32 / full.width.max(full.height) as f32;
            if full.pixel_format != jpeg_decoder::PixelFormat::CMYK32 {
                if k < 1. { let _ = d.scale((full.width as f32 * k).ceil() as u16, (full.height as f32 * k).ceil() as u16); }
                if let Ok(px) = d.decode() {
                    let i = d.info().unwrap(); let (w, h) = (i.width as u32, i.height as u32);
                    let img = match i.pixel_format { jpeg_decoder::PixelFormat::RGB24 => image::RgbImage::from_raw(w, h, px).map(DynamicImage::ImageRgb8), jpeg_decoder::PixelFormat::L8 => image::GrayImage::from_raw(w, h, px).map(DynamicImage::ImageLuma8), _ => None };
                    if let Some(img) = img {
                        let exif = d.exif_data().map(<[u8]>::to_vec).unwrap_or_default(); let o = orientation(&exif); let (fw, fh) = if o >= 5 { (full.height, full.width) } else { (full.width, full.height) };
                        return Ok(Small { img: upright(fit(img, long)?, o), w: fw as u32, h: fh as u32, meta: Meta { exif, icc: vec![] } });
                    }
                }
            }
        }
    }
    let (img, meta) = decode(path)?; let (w, h) = (img.width(), img.height());
    Ok(Small { img: fit(img, long)?, w, h, meta })
}
pub fn small_rgba(s: DynamicImage) -> Rgba { rgba(s) }

/// A reduced copy ready for the screen, as a JPEG or PNG file in memory.
pub fn preview_file(path: &Path, long: u32) -> R<(Vec<u8>, &'static str)> {
    let img = load_small(path, long)?.img; let mut out = vec![];
    if img.color().has_alpha() { img.write_to(&mut Cursor::new(&mut out), image::ImageFormat::Png).map_err(|e| e.to_string())?; return Ok((out, "image/png")); }
    let img = img.into_rgb8();
    jpeg_encoder::Encoder::new(&mut out, if long > 600 { 88 } else { 80 }).encode(img.as_raw(), img.width() as u16, img.height() as u16, jpeg_encoder::ColorType::Rgb).map_err(|e| e.to_string())?;
    Ok((out, "image/jpeg"))
}

/* ---------- writing ---------- */
/// Files with see-through parts and PNGs stay PNG. Everything else becomes JPEG.
pub fn save_ext(source: &Path) -> &'static str { if ext(source) == "png" || ext(source) == "gif" || ext(source) == "webp" { "png" } else { "jpg" } }
pub fn encode(img: &Rgba, meta: Meta, ext: &str) -> R<Vec<u8>> {
    let mut out = vec![]; let text = |e: &dyn std::fmt::Display| e.to_string();
    if ext == "png" {
        use image::ImageEncoder;
        let mut e = image::codecs::png::PngEncoder::new_with_quality(&mut out, image::codecs::png::CompressionType::Fast, image::codecs::png::FilterType::Adaptive);
        if !meta.icc.is_empty() { let _ = e.set_icc_profile(meta.icc); }
        e.write_image(&img.px, img.w as u32, img.h as u32, image::ExtendedColorType::Rgba8).map_err(|e| text(&e))?;
        return Ok(out);
    }
    if img.w > 65535 || img.h > 65535 { return Err("This photo is too large to save as a JPEG.".into()); }
    let mut e = jpeg_encoder::Encoder::new(&mut out, 94);
    e.set_sampling_factor(jpeg_encoder::SamplingFactor::R_4_2_2);
    if !meta.exif.is_empty() && meta.exif.len() < 65000 { let mut x = b"Exif\0\0".to_vec(); x.extend(tidy_exif(meta.exif)); let _ = e.add_app_segment(1, &x); }
    if !meta.icc.is_empty() { let _ = e.add_icc_profile(&meta.icc); }
    e.encode(&img.px, img.w as u16, img.h as u16, jpeg_encoder::ColorType::Rgba).map_err(|e| text(&e))?;
    Ok(out)
}

/// Width and height the right way up, read from the start of the file only.
pub fn dims(path: &Path) -> R<(u32, u32)> {
    let mut d = ImageReader::open(path).map_err(|e| crate::files::why(&e))?.with_guessed_format().map_err(|e| crate::files::why(&e))?.into_decoder().map_err(|e| e.to_string())?;
    let (w, h) = d.dimensions(); let o = d.exif_metadata().ok().flatten().map(|x| orientation(&x)).unwrap_or(1); Ok(if o >= 5 { (h, w) } else { (w, h) })
}
