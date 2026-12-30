// cargo run --release --example recipe <edits.json> <out.jpg> <photo x0 y0 x1 y1>...   Tries a list of edits on part of each photo. The first column is the automatic fix.
use selenium::{engine::*, photo};
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect(); let edits: Vec<Edit> = serde_json::from_str(&std::fs::read_to_string(&a[0]).unwrap()).unwrap(); let n = edits.len() + 1; let rows = (a.len() - 2) / 5; let (tw, th) = (2700 / n, 2700 / n * 9 / 20);
    let mut out = image::RgbImage::new((tw * n) as u32, (th * rows) as u32);
    for r in 0..rows {
        let v = &a[2 + r * 5..]; let q: Vec<f32> = v[1..5].iter().map(|s| s.parse().unwrap()).collect(); let crop = Crop { x: q[0], y: q[1], w: q[2] - q[0], h: q[3] - q[1] };
        let s = photo::small_rgba(photo::load_small(v[0].as_ref(), 1800).unwrap().img); let g = guides(&s); let auto = auto_adjust(&measure(&s)); if r < 9 { println!("{} {auto:?}", v[0]); }
        for c in 0..n { let mut e = if c == 0 { Edit { adj: auto, ..Default::default() } } else { edits[c - 1].clone() }; e.crop = crop; let p = shrink(&render(&s, &e, &g, None), tw);
            let mut blue: Vec<[u8; 3]> = p.px.chunks_exact(4).filter(|p| p[2] as i32 > p[0] as i32 + 45 && (p[2] as f32) > p[1] as f32 * 1.25).map(|p| [p[0], p[1], p[2]]).collect(); blue.sort_by_key(|p| p[2]); if !blue.is_empty() { println!("  column {c}: blue parts from {:?} to {:?}, middle {:?}", blue[blue.len() / 10], blue[blue.len() * 9 / 10], blue[blue.len() / 2]); }
            for y in 0..p.h.min(th) { for x in 0..p.w { let i = (y * p.w + x) * 4; out.put_pixel((c * tw + x) as u32, (r * th + y) as u32, image::Rgb([p.px[i], p.px[i + 1], p.px[i + 2]])); } } }
    } out.save(&a[1]).unwrap();
}
