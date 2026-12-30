// cargo run --release --example find <out.jpg> <photo>...   Shows the first three things auto detect finds in each photo.
use selenium::{engine::*, photo, select};
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect(); let (tw, th) = (560usize, 420usize); let mut out = image::RgbImage::new((tw * 4) as u32, (th * (a.len() - 1).div_ceil(2)) as u32);
    for (r, f) in a[1..].iter().enumerate() { let s = photo::small_rgba(photo::load_small(f.as_ref(), 1800).unwrap().img);
        for c in 0..2 { let t = std::time::Instant::now(); let Some((m, n)) = select::find(&s, c) else { println!("{f}: nothing"); break }; let ms = t.elapsed().as_millis(); println!("{} #{c} of {n}: {ms} ms, {} KB", &f[f.len() - 14..], select::pack(&m).len() / 1000); if c >= n { break; }
            let mut p = s.clone(); for (q, m) in p.px.chunks_exact_mut(4).zip(&m.px) { let k = *m as f32 / 255. * 0.6; for (j, v) in [255., 40., 140.].iter().enumerate() { q[j] = (q[j] as f32 * (1. - k) * if *m < 128 { 0.75 } else { 1. } + v * k) as u8; } }
            let p = shrink(&p, tw); for y in 0..p.h.min(th) { for x in 0..p.w.min(tw) { let i = (y * p.w + x) * 4; out.put_pixel(((r % 2 * 2 + c) * tw + x) as u32, (r / 2 * th + y) as u32, image::Rgb([p.px[i], p.px[i + 1], p.px[i + 2]])); } } }
    } out.save(&a[0]).unwrap();
}
