// cargo run --release --example style <out.jpg> <photo>...   Before, just-fixed, then every auto style, best first.
use selenium::{engine::*, photo};
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect(); let (tw, th) = (300u32, 225u32); let mut sheet = image::RgbImage::new(tw * 10, th * 3 * (a.len() as u32 - 1));
    for (row, p) in a[1..].iter().enumerate() {
        let s = photo::small_rgba(photo::load_small(p.as_ref(), 900).unwrap().img); let g = guides(&s); let m = measure(&s); let t = std::time::Instant::now(); let mut styles = styles(&s); println!("{} styles", styles.len()); styles.truncate(if std::env::var_os("TWO").is_some() { 2 } else { 27 });
        println!("{row} {} washed {} white {:.2} {:?} {}", p.rsplit(['/', '\\']).next().unwrap(), m.washed, m.white, t.elapsed(), styles.iter().map(|s| format!("{} {:.2}", s.name, s.score)).collect::<Vec<_>>().join(", "));
        let mut list = vec![Edit::default(), Edit { adj: auto_adjust(&m), ..Default::default() }]; list.pop(); list.extend(styles.into_iter().map(|s| s.edit()));
        for (col, e) in list.iter().enumerate() { let o = shrink(&render(&s, e, &g, None), tw as usize); for y in 0..o.h.min(th as usize) { for x in 0..o.w.min(tw as usize) { let i = (y * o.w + x) * 4; sheet.put_pixel(col as u32 % 10 * tw + x as u32, (row as u32 * 3 + col as u32 / 10) * th + y as u32, image::Rgb([o.px[i], o.px[i + 1], o.px[i + 2]])); } } }
    }
    sheet.save(&a[0]).unwrap();
}
