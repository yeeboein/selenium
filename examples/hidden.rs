// cargo run --release --example hidden <out.jpg> <photo x0 y0 x1 y1 width>...   Original, strong contrast view, a smart brush stroke on it, and the marked part brought out.
use selenium::{engine::*, photo, select};
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect(); let n = (a.len() - 1) / 6; let (tw, th) = (900usize, 680usize); let mut out = image::RgbImage::new((tw * 2) as u32, (th * n * 2) as u32);
    for r in 0..n { let v = &a[1 + r * 6..]; let q: Vec<f32> = v[1..6].iter().map(|s| s.parse().unwrap()).collect(); let s = photo::small_rgba(photo::load_small(v[0].as_ref(), 1800).unwrap().img);
        let pts: Vec<[f32; 2]> = (0..=30).map(|i| { let t = i as f32 / 30.; [q[0] + (q[2] - q[0]) * t, q[1] + (q[3] - q[1]) * t] }).collect();
        let t = std::time::Instant::now(); let see = select::reveal(&s); print!("see {} ms", t.elapsed().as_millis()); let t = std::time::Instant::now(); let m = select::brush(&see, &pts, q[4]).unwrap(); println!(", brush {} ms", t.elapsed().as_millis());
        let look = Rgba { w: s.w, h: s.h, px: select::calm(&see) }; let mut p = look.clone(); for (c, m) in p.px.chunks_exact_mut(4).zip(&m.px) { let k = *m as f32 / 255. * 0.5; for (j, v) in [255., 40., 140.].iter().enumerate() { c[j] = (c[j] as f32 * (1. - k) + v * k) as u8; } }
        let on = m.px.iter().filter(|v| **v > 127).count() as f32; let edge = (0..m.px.len() - s.w).filter(|i| (m.px[*i] > 127) != (m.px[i + 1] > 127) || (m.px[*i] > 127) != (m.px[i + s.w] > 127)).count() as f32;
        let mut f: Vec<f32> = m.px.iter().map(|v| *v as f32).collect(); box_blur(s.w, s.h, &mut f, ((2. * on / edge.max(1.) / 6.) as usize).max(1), 3); let rim = Gray { w: s.w, h: s.h, px: f.iter().map(|v| *v as u8).collect() };
        let e = Edit { out: 70., ..Default::default() }; let done = render(&s, &e, &guides(&s), Some((&m, &rim)));
        for (k, p) in [s, look, p, done].iter().enumerate() { let p = shrink(p, tw); for y in 0..p.h.min(th) { for x in 0..p.w.min(tw) { let i = (y * p.w + x) * 4; out.put_pixel((k % 2 * tw + x) as u32, ((r * 2 + k / 2) * th + y) as u32, image::Rgb([p.px[i], p.px[i + 1], p.px[i + 2]])); } } } } out.save(&a[0]).unwrap();
}
