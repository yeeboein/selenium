// cargo run --release --example fit <original> <edited> <out.png>   Works out which settings turn one photo into the other.
use selenium::{engine::*, photo};
fn load(p: &str, long: u32) -> Rgba { photo::small_rgba(photo::load_small(p.as_ref(), long).unwrap().img) }
fn lum(p: &Rgba) -> Vec<f32> { p.px.chunks_exact(4).map(|c| c[0] as f32 * 0.3 + c[1] as f32 * 0.6 + c[2] as f32 * 0.1).collect() }
fn edges(p: &Rgba) -> Vec<f32> { let l = lum(p); (0..p.w * p.h).map(|i| if i % p.w == 0 || i < p.w { 0. } else { ((l[i] - l[i - 1]).abs() + (l[i] - l[i - p.w]).abs()).min(60.) }).collect() }
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect(); let src = load(&a[0], 1100); let (full, cut) = (photo::dims(a[0].as_ref()).unwrap(), photo::dims(a[1].as_ref()).unwrap());
    let es = edges(&src); let (mut top, mut at, mut target) = (0., (0, 0), Rgba::default());
    for pct in [100] { // tilting a photo zooms it slightly
        let t = load(&a[1], (cut.0 as f32 / full.0 as f32 * 1100. * 100. / pct as f32).round() as u32); let et = edges(&t); let n: f32 = et.iter().map(|v| v * v).sum::<f32>().sqrt(); if t.w > src.w || t.h > src.h { continue; }
        for step in [(0, src.h - t.h, 0, src.w - t.w, 2)] { for y in (step.0..=step.1).step_by(step.4) { for x in (step.2..=step.3).step_by(step.4) {
            let (mut s, mut m) = (0f32, 0f32); for yy in (0..t.h).step_by(2) { for xx in (0..t.w).step_by(2) { let q = es[(y + yy) * src.w + x + xx]; s += q * et[yy * t.w + xx]; m += q * q; } } let v = s / (m.sqrt() * n + 1.); if v > top { top = v; at = (x, y); target = Rgba { w: t.w, h: t.h, px: t.px.clone() }; }
        } } } println!("size {pct}%: best match so far {top:.3} at {at:?}");
    }
    let g = guides(&src); let auto = auto_adjust(&measure(&src)); println!("auto {auto:?}");
    let crop = Crop { x: at.0 as f32 / src.w as f32, y: at.1 as f32 / src.h as f32, w: target.w as f32 / src.w as f32, h: target.h as f32 / src.h as f32 };
    let err = |e: &Edit| { let r = render(&src, e, &g, None); let (mut s, mut n) = (0f32, 0f32); for y in (0..r.h.min(target.h)).step_by(3) { for x in (0..r.w.min(target.w)).step_by(3) { let (i, j) = ((y * r.w + x) * 4, (y * target.w + x) * 4); s += (0..3).map(|k| (r.px[i + k] as f32 - target.px[j + k] as f32).abs().min(60.)).sum::<f32>(); n += 3.; } } s / n };
    let mut all = vec![];
    for look in ["none", "cool", "soft"] {
        let mut e = Edit { adj: Adj { sky: 50., ..auto }, look: look.into(), amount: 50., crop, ..Default::default() }; let mut best = err(&e);
        for size in [24f32, 12., 6., 3.] { for _ in 0..4 { let mut moved = false; for k in 0..23 { for d in [size, -size] {
            let mut t = e.clone(); let a = &mut t.adj;
            let (v, lo) = match k { 0 => (&mut a.bright, -100.), 1 => (&mut a.contrast, -100.), 2 => (&mut a.color, -100.), 3 => (&mut a.warmth, -100.), 4 => (&mut a.tint, -100.), 5 => (&mut a.shadows, -100.), 6 => (&mut a.highlights, -100.), 7 => (&mut a.rescue, 0.), 8 => (&mut a.haze, 0.), 9 => (&mut a.blacks, -35.), 10 => (&mut a.whites, -100.), 11 => (&mut a.vibrance, -100.), 12 => (&mut a.clarity, -100.), 13 => (&mut a.sky, 0.), 14 => (&mut a.vignette, 0.), 15 => (&mut t.amount, 0.), 16 => (&mut a.detail, -100.), _ => { let j = k - 17; (&mut t.mix[3 + j / 3][j % 3], -100.) } };
            *v = (*v + d).clamp(lo, 100.); let s = err(&t); if s < best - 0.003 { best = s; e = t; moved = true; break; } } } if !moved { break; } } }
        println!("{look}: average difference {best:.2}"); all.push((best, e));
    }
    all.sort_by(|a, b| a.0.total_cmp(&b.0)); for (b, e) in all.iter().take(2) { println!("{b:.2} {} {:.0} {:?} {:?}", e.look, e.amount, e.adj, &e.mix[3..5]); }
    let r = render(&src, &all[0].1, &g, None); let o = render(&src, &Edit { crop, ..Default::default() }, &g, None); let mut s = image::RgbaImage::new(r.w as u32 * 3, r.h as u32);
    for (k, p) in [&o, &target, &r].iter().enumerate() { for y in 0..p.h.min(r.h) { for x in 0..p.w.min(r.w) { let i = (y * p.w + x) * 4; s.put_pixel((k * r.w + x) as u32, y as u32, image::Rgba(p.px[i..i + 4].try_into().unwrap())); } } } s.save(&a[2]).unwrap();
}
