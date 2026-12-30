// cargo run --release --example dab <out.jpg> <photo x0 y0 x1 y1 width>...   Shows one smart brush stroke from one point to another.
use selenium::{engine::*, photo, select};
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect(); let n = (a.len() - 1) / 6; let (tw, th) = (900usize, 680usize); let mut out = image::RgbImage::new((tw * 2) as u32, (th * n.div_ceil(2)) as u32);
    for r in 0..n { let v = &a[1 + r * 6..]; let q: Vec<f32> = v[1..6].iter().map(|s| s.parse().unwrap()).collect(); let s = photo::small_rgba(photo::load_small(v[0].as_ref(), 1800).unwrap().img); let pts: Vec<[f32; 2]> = (0..=30).map(|i| { let t = i as f32 / 30.; [q[0] + (q[2] - q[0]) * t, q[1] + (q[3] - q[1]) * t] }).collect();
        let t = std::time::Instant::now(); let m = select::brush(&s, &pts, q[4]).unwrap(); println!("{} ms", t.elapsed().as_millis()); let mut p = s.clone();
        for (i, (c, m)) in p.px.chunks_exact_mut(4).zip(&m.px).enumerate() { let k = *m as f32 / 255. * 0.5; for (j, v) in [255., 40., 140.].iter().enumerate() { c[j] = (c[j] as f32 * (1. - k) + v * k) as u8; } let (x, y) = ((i % s.w) as f32, (i / s.w) as f32); if pts.iter().any(|q| (q[0] * s.w as f32 - x).hypot(q[1] * s.h as f32 - y) < 3.) { c[0] = 0; c[1] = 0; c[2] = 0; } }
        let p = shrink(&p, tw); for y in 0..p.h.min(th) { for x in 0..p.w.min(tw) { let i = (y * p.w + x) * 4; out.put_pixel((r % 2 * tw + x) as u32, (r / 2 * th + y) as u32, image::Rgb([p.px[i], p.px[i + 1], p.px[i + 2]])); } } } out.save(&a[0]).unwrap();
}
