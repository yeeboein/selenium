// cargo run --release --example plane <out.jpg> <style id> <photo x0 y0 x1 y1>...   Before, automatic fix, and one style.
use selenium::{engine::*, photo};
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect(); let rows = (a.len() - 2) / 5; let (tw, th) = (860usize, 430usize); let mut out = image::RgbImage::new((tw * 3) as u32, (th * rows) as u32);
    for r in 0..rows {
        let v = &a[2 + r * 5..]; let q: Vec<f32> = v[1..5].iter().map(|s| s.parse().unwrap()).collect(); let crop = Crop { x: q[0], y: q[1], w: q[2] - q[0], h: q[3] - q[1] };
        let s = photo::small_rgba(photo::load_small(v[0].as_ref(), 1800).unwrap().img); let g = guides(&s); let st = styles(&s); let one = st.iter().find(|x| x.id == a[1]).unwrap();
        println!("{} styles; {} is number {}", st.len(), a[1], st.iter().position(|x| x.id == a[1]).unwrap() + 1);
        for (c, mut e) in [Edit::default(), Edit { adj: auto_adjust(&measure(&s)), ..Default::default() }, one.edit()].into_iter().enumerate() { e.crop = crop; let p = shrink(&render(&s, &e, &g, None), tw);
            for y in 0..p.h.min(th) { for x in 0..p.w.min(tw) { let i = (y * p.w + x) * 4; out.put_pixel((c * tw + x) as u32, (r * th + y) as u32, image::Rgb([p.px[i], p.px[i + 1], p.px[i + 2]])); } } }
    } out.save(&a[0]).unwrap();
}
