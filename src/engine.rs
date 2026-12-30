//! The photo engine: colour, geometry, spot fixing and automatic styling.
//! `shade` must stay in step with the preview shader in ui/gl.js; tests/parity.mjs compares the two.
use rayon::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Default)]
pub struct Rgba { pub w: usize, pub h: usize, pub px: Vec<u8> }
#[derive(Clone, Default)]
pub struct Gray { pub w: usize, pub h: usize, pub px: Vec<u8> }

#[derive(Clone, Copy, Default, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Adj {
    pub bright: f32, pub contrast: f32, pub color: f32, pub warmth: f32, pub tint: f32, pub shadows: f32, pub highlights: f32,
    pub detail: f32, pub vignette: f32, pub rescue: f32, pub haze: f32, pub blacks: f32, pub whites: f32, pub vibrance: f32, pub clarity: f32, pub sky: f32,
}
/// Extra changes for one part of the photo: the marked object, or everything around it.
#[derive(Clone, Copy, Default, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Zone { pub bright: f32, pub contrast: f32, pub color: f32, pub warmth: f32, pub detail: f32 }
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Crop { pub x: f32, pub y: f32, pub w: f32, pub h: f32 }
/// A brush stroke that repairs pixels. Points are 0..1 across the photo; width is a share of its long side.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Fix { pub kind: String, pub pts: Vec<[f32; 2]>, pub width: f32 }

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Edit {
    pub adj: Adj, pub obj: Zone, pub rest: Zone, pub look: String, pub amount: f32, pub curve: Vec<[f32; 2]>, pub mix: [[f32; 3]; 8],
    /// Change single colors only on the marked object.
    pub only: bool,
    /// How strongly the marked object is brought out of a background it blends into.
    pub out: f32,
    pub turns: i32, pub flip: bool, pub angle: f32, pub crop: Crop, pub fixes: Vec<Fix>,
}
impl Default for Edit {
    fn default() -> Self {
        Edit { adj: Adj::default(), obj: Zone::default(), rest: Zone::default(), look: "none".into(), amount: 100., curve: vec![[0., 0.], [1., 1.]], mix: [[0.; 3]; 8], only: false, out: 0.,
            turns: 0, flip: false, angle: 0., crop: Crop { x: 0., y: 0., w: 1., h: 1. }, fixes: vec![] }
    }
}

struct Look { sat: f32, con: f32, warm: f32, fade: f32, tone: f32, dark: V, light: V }
type V = [f32; 3];
fn look(id: &str) -> Option<Look> {
    let z = Look { sat: 0., con: 0., warm: 0., fade: 0., tone: 0., dark: [0.; 3], light: [1.; 3] };
    Some(match id {
        "vivid" => Look { sat: 0.38, con: 0.3, ..z },
        "golden" => Look { warm: 0.5, sat: 0.12, con: 0.12, ..z },
        "cool" => Look { warm: -0.42, con: 0.15, ..z },
        "soft" => Look { sat: -0.18, con: -0.2, fade: 0.55, warm: 0.12, ..z },
        "film" => Look { sat: -0.1, con: 0.25, fade: 0.5, tone: 0.22, dark: [0.05, 0.16, 0.2], light: [1., 0.93, 0.78], ..z },
        "bw" => Look { sat: -1., con: 0.25, ..z },
        "selenium" => Look { sat: -1., con: 0.35, tone: 1., dark: [0.09, 0.045, 0.1], light: [1., 0.965, 0.95], ..z },
        _ => return None,
    })
}

#[inline] fn lum(c: V) -> f32 { c[0] * 0.2126 + c[1] * 0.7152 + c[2] * 0.0722 }
#[inline] fn mix(a: f32, b: f32, t: f32) -> f32 { a + (b - a) * t }
#[inline] fn mix3(a: V, b: V, t: f32) -> V { [mix(a[0], b[0], t), mix(a[1], b[1], t), mix(a[2], b[2], t)] }
#[inline] fn map(c: V, f: impl Fn(f32) -> f32) -> V { [f(c[0]), f(c[1]), f(c[2])] }
#[inline] fn sat01(c: V) -> V { map(c, |v| v.clamp(0., 1.)) }
#[inline] fn step(a: f32, b: f32, x: f32) -> f32 { let t = ((x - a) / (b - a)).clamp(0., 1.); t * t * (3. - 2. * t) }
#[inline] fn con(c: V, k: f32) -> V {
    if k <= 0. { return map(c, |v| (v - 0.5) * (1. + k * 0.7) + 0.5); }
    map(c, |v| { let s = v * v * (3. - 2. * v); mix(v, mix(s, s * s * (3. - 2. * s), 0.5 * k), k) })
}
#[inline] fn warm(c: V, t: f32) -> V { [c[0] * (1. + 0.2 * t), c[1] * (1. + 0.02 * t), c[2] * (1. - 0.24 * t)] }
#[inline] fn gray(c: V, k: f32) -> V { let l = lum(c); mix3([l; 3], c, k) }
fn hsv(c: V) -> V {
    let (mx, mn) = (c[0].max(c[1]).max(c[2]), c[0].min(c[1]).min(c[2])); let d = mx - mn;
    let h = if d < 1e-6 { 0. } else if mx == c[0] { ((c[1] - c[2]) / d).rem_euclid(6.) } else if mx == c[1] { (c[2] - c[0]) / d + 2. } else { (c[0] - c[1]) / d + 4. };
    [h / 6., d / (mx + 1e-6), mx]
}
fn rgb(c: V) -> V {
    let f = |o: f32| { let p = (((c[0] + o).rem_euclid(1.)) * 6. - 3.).abs(); c[2] * mix(1., (p - 1.).clamp(0., 1.), c[1]) };
    [f(1.), f(2. / 3.), f(1. / 3.)]
}
/// centre, reach below, reach above (in turns of the colour wheel)
const HUES: [(f32, f32, f32); 8] = [(0., 0.111, 0.083), (0.083, 0.083, 0.084), (0.167, 0.084, 0.166), (0.333, 0.166, 0.167), (0.5, 0.167, 0.125), (0.625, 0.125, 0.139), (0.764, 0.139, 0.125), (0.889, 0.125, 0.111)];

pub fn curve_table(p: &[[f32; 2]]) -> Option<Vec<f32>> {
    let n = p.len();
    if n < 2 || (n == 2 && p[0] == [0., 0.] && p[1] == [1., 1.]) { return None; }
    let s: Vec<f32> = p.windows(2).map(|q| (q[1][1] - q[0][1]) / (q[1][0] - q[0][0]).max(1e-4)).collect();
    let m: Vec<f32> = (0..n).map(|i| if i == 0 { s[0] } else if i == n - 1 { s[n - 2] } else if s[i - 1] * s[i] <= 0. { 0. } else { 2. * s[i - 1] * s[i] / (s[i - 1] + s[i]) }).collect();
    Some((0..256).map(|i| {
        let x = i as f32 / 255.;
        if x <= p[0][0] { return p[0][1]; }
        if x >= p[n - 1][0] { return p[n - 1][1]; }
        let mut k = 0; while x > p[k + 1][0] { k += 1; }
        let h = p[k + 1][0] - p[k][0]; let t = (x - p[k][0]) / h; let a = 1. - t;
        ((1. + 2. * t) * a * a * p[k][1] + t * a * a * h * m[k] + t * t * (3. - 2. * t) * p[k + 1][1] - t * t * a * h * m[k + 1]).clamp(0., 1.)
    }).collect())
}

/// An edit with everything that does not change per pixel worked out ahead of time.
pub struct Shader { a: Adj, obj: Zone, rest: Zone, look: Option<Look>, amt: f32, lut: Option<Vec<f32>>, mix: [[f32; 3]; 8], use_mix: bool, only: bool, zones: bool, out: f32 }
impl Shader {
    pub fn new(e: &Edit, has_object: bool) -> Self {
        let q = |v: f32| v / 100.; let a = e.adj;
        let z = |z: &Zone| Zone { bright: q(z.bright), contrast: q(z.contrast), color: q(z.color), warmth: q(z.warmth), detail: q(z.detail) };
        Shader {
            a: Adj { bright: q(a.bright), contrast: q(a.contrast), color: q(a.color), warmth: q(a.warmth), tint: q(a.tint), shadows: q(a.shadows), highlights: q(a.highlights), detail: q(a.detail),
                vignette: q(a.vignette), rescue: q(a.rescue), haze: q(a.haze), blacks: q(a.blacks), whites: q(a.whites), vibrance: q(a.vibrance), clarity: q(a.clarity), sky: q(a.sky) },
            obj: z(&e.obj), rest: z(&e.rest), look: look(&e.look), amt: q(e.amount), lut: curve_table(&e.curve),
            mix: e.mix.map(|m| m.map(|v| v / 100.)), use_mix: e.mix.iter().flatten().any(|v| *v != 0.), only: e.only && has_object, zones: has_object, out: if has_object { q(e.out) } else { 0. },
        }
    }
    fn zone(&self, m: f32) -> Zone {
        if !self.zones { return Zone::default(); }
        let (o, r) = (&self.obj, &self.rest);
        Zone { bright: mix(r.bright, o.bright, m), contrast: mix(r.contrast, o.contrast, m), color: mix(r.color, o.color, m), warmth: mix(r.warmth, o.warmth, m), detail: mix(r.detail, o.detail, m) }
    }
    fn needs_near(&self) -> bool { self.a.detail != 0. || (self.zones && (self.obj.detail != 0. || self.rest.detail != 0.)) }
    /// c: colour, near: a tight blur of it, soft: wide-area brightness, m: object 0..1, sky: blank sky 0..1, down: how far down the sky, (ox, oy): place in the finished picture
    #[inline]
    pub fn shade(&self, mut c: V, near: V, soft: f32, m: f32, rim: f32, sky: f32, down: f32, ox: f32, oy: f32) -> V {
        let a = &self.a; let z = self.zone(m);
        let d = (a.detail + z.detail).clamp(-1., 1.5);
        if d > 0. { c = sat01([c[0] + (c[0] - near[0]) * d * 1.6, c[1] + (c[1] - near[1]) * d * 1.6, c[2] + (c[2] - near[2]) * d * 1.6]); } else if d < 0. { c = mix3(c, near, -d); }
        let hid = self.out * m; if hid > 0. { let k = 2. * hid * (lum(c) - soft).clamp(-0.2, 0.2); c = sat01(map(c, |v| v * (1. - 0.1 * hid) + k)); }
        if a.clarity != 0. { let l = lum(c); let k = 1. + a.clarity * 1.3 * (l - soft).clamp(-0.25, 0.25) * (1. - l * 0.5) / l.max(0.12); c = sat01(map(c, |v| v * k)); }
        if a.haze > 0. { c = map(c, |v| (v - a.haze * 0.5).max(0.) / (1. - a.haze * 0.5)); }
        if a.rescue > 0. { let g = 1. + 2.4 * a.rescue; let k = lum(c).max(0.001).powf(g - 1.); c = sat01(map(c, |v| mix(v * k, v.powf(g), 0.42))); }
        if a.blacks < 0. { let b = -a.blacks * 0.2; c = map(c, |v| (v - b) / (1. - b)); } else if a.blacks > 0. { let b = a.blacks * 0.16; c = map(c, |v| v + b * (1. - v)); }
        if a.whites > 0. { c = map(c, |v| v * (1. + a.whites * 0.3)); } else if a.whites < 0. { let k = 1. + a.whites * 0.25 * step(0.3, 1., lum(c)); c = map(c, |v| v * k); }
        c = sat01(c);
        let b = a.bright + z.bright;
        if b != 0. {
            let k = (b * 1.7).exp2();
            c = map(c, |v| { let l = v.powf(2.2) * k; let l = if b > 0. { mix(l, 1. - (-l * 1.6).exp(), step(0.6, 1.6, l)) } else { l }; l.clamp(0., 1.).powf(1. / 2.2) });
        }
        if a.shadows != 0. || a.highlights != 0. {
            let l = lum(c); let k = 1. + a.shadows * 0.8 * (1. - step(0., 0.55, l)); let h = step(0.45, 1., l);
            c = map(c, |v| v * k);
            c = if a.highlights < 0. { map(c, |v| v * (1. + a.highlights * 0.32 * h)) } else { map(c, |v| v + (1. - v) * a.highlights * 0.6 * h) };
        }
        let w = warm(c, a.warmth + z.warmth); c = sat01([w[0] * (1. + 0.06 * a.tint), w[1] * (1. - 0.1 * a.tint), w[2] * (1. + 0.06 * a.tint)]);
        c = con(con(c, a.contrast), z.contrast);
        c = sat01(gray(c, 1. + a.color)); if z.color != 0. { c = sat01(gray(c, 1. + z.color)); }
        if a.vibrance != 0. {
            let s = c[0].max(c[1]).max(c[2]) - c[0].min(c[1]).min(c[2]); let on = if a.vibrance > 0. { step(0., 0.06, s) } else { 1. };
            c = sat01(gray(c, 1. + a.vibrance * 1.2 * (1. - s) * on));
        }
        if self.use_mix {
            let mut h = hsv(c); let mut t = [0f32; 3];
            for (i, (at, lo, hi)) in HUES.iter().enumerate() {
                let d = (h[0] - at + 0.5).rem_euclid(1.) - 0.5; let w = if d < 0. { (1. + d / lo).max(0.) } else { (1. - d / hi).max(0.) };
                for k in 0..3 { t[k] += self.mix[i][k] * w; }
            }
            if self.only { t = t.map(|v| v * m); }
            let on = step(0.02, 0.15, h[1]);
            h[0] = (h[0] + t[0] * 0.09 * on).rem_euclid(1.); h[1] = (h[1] * (1. + t[1] * on)).clamp(0., 1.); h[2] = (h[2] * (1. + t[2] * 0.55 * on * h[1])).clamp(0., 1.);
            c = rgb(h);
        }
        if let Some(t) = &self.lut { c = map(c, |v| { let x = v.clamp(0., 1.) * 255.; let i = x as usize; mix(t[i], t[(i + 1).min(255)], x - i as f32) }); }
        if let Some(f) = &self.look {
            let mut g = sat01(warm(c, f.warm)); g = sat01(gray(g, 1. + f.sat)); g = sat01(con(g, f.con));
            let l = lum(g); g = mix3(g, mix3(f.dark, f.light, l), f.tone); g = map(g, |v| v * (1. - f.fade * 0.22) + f.fade * 0.14);
            c = mix3(c, g, self.amt);
        }
        if hid > 0. { let r = hid * (2. - 2. * rim).clamp(0., 1.); c = [c[0] * (1. - 0.5 * r), c[1] * (1. - 0.46 * r), c[2] * (1. - 0.4 * r)]; }
        let s = a.sky * sky * (1. - m);
        if s > 0. { let t = down.clamp(0., 1.); let b = [0.361 + 0.502 * t, 0.596 + 0.322 * t, 0.839 + 0.133 * t]; c = [c[0] * mix(1., b[0], s), c[1] * mix(1., b[1], s), c[2] * mix(1., b[2], s)]; }
        if a.vignette > 0. {
            let (x, y) = (ox * 2. - 1., oy * 2. - 1.); let r = (x * x + y * y).sqrt();
            let k = a.vignette * if r < 0.98 { 0.32 * ((r - 0.45) / 0.53).max(0.) } else { mix(0.32, 0.95, ((r - 0.98) / 0.44).min(1.)) };
            c = mix3(c, [0.031, 0.02, 0.035], k);
        }
        sat01(c)
    }
}

impl Rgba {
    #[inline] fn at(&self, x: usize, y: usize) -> [f32; 4] { let i = (y * self.w + x) * 4; [self.px[i] as f32, self.px[i + 1] as f32, self.px[i + 2] as f32, self.px[i + 3] as f32] }
    /// Smooth sample at 0..1 coordinates, the way a graphics card does it.
    #[inline] pub fn sample(&self, u: f32, v: f32) -> [f32; 4] {
        let x = (u * self.w as f32 - 0.5).clamp(0., (self.w - 1) as f32); let y = (v * self.h as f32 - 0.5).clamp(0., (self.h - 1) as f32);
        let (x0, y0) = (x as usize, y as usize); let (fx, fy) = (x - x0 as f32, y - y0 as f32);
        if fx < 1e-3 && fy < 1e-3 { return self.at(x0, y0).map(|v| v / 255.); }
        let (x1, y1) = ((x0 + 1).min(self.w - 1), (y0 + 1).min(self.h - 1));
        let (a, b, c, d) = (self.at(x0, y0), self.at(x1, y0), self.at(x0, y1), self.at(x1, y1));
        std::array::from_fn(|i| mix(mix(a[i], b[i], fx), mix(c[i], d[i], fx), fy) / 255.)
    }
}
impl Gray {
    #[inline] pub fn sample(&self, u: f32, v: f32) -> f32 {
        if self.px.is_empty() { return 0.; }
        let x = (u * self.w as f32 - 0.5).clamp(0., (self.w - 1) as f32); let y = (v * self.h as f32 - 0.5).clamp(0., (self.h - 1) as f32);
        let (x0, y0) = (x as usize, y as usize); let (x1, y1) = ((x0 + 1).min(self.w - 1), (y0 + 1).min(self.h - 1)); let (fx, fy) = (x - x0 as f32, y - y0 as f32);
        let g = |x: usize, y: usize| self.px[y * self.w + x] as f32;
        mix(mix(g(x0, y0), g(x1, y0), fx), mix(g(x0, y1), g(x1, y1), fx), fy) / 255.
    }
}

/// Small helper pictures the shader needs: blank sky, how far down it reaches, and wide-area brightness.
#[derive(Clone, Default)]
pub struct Guides { pub sky: Gray, pub bottom: f32, pub soft: Gray }

pub struct Place { m: [f64; 6], pub w: usize, pub h: usize }
/// Turn, tilt, mirror and crop. The matrix takes finished-picture pixels back to photo pixels.
pub fn place(e: &Edit, w: usize, h: usize) -> Place {
    let (wf, hf) = (w as f64, h as f64); let side = e.turns.rem_euclid(2) == 1; let (rw, rh) = if side { (hf, wf) } else { (wf, hf) };
    let a = (e.angle as f64).to_radians(); let s = a.abs().cos() + a.abs().sin() * (rw / rh).max(rh / rw);
    let t = (e.turns as f64 * 90.).to_radians() + a; let (sin, cos) = t.sin_cos(); let fx = if e.flip { -1. } else { 1. };
    let (cx, cy) = (e.crop.x as f64 * rw - rw / 2., e.crop.y as f64 * rh - rh / 2.);
    // photo = S^-1 R^-1 (out + crop - middle) + photo middle
    let m = [cos / (s * fx), sin / (s * fx), (cos * cx + sin * cy) / (s * fx) + wf / 2., -sin / s, cos / s, (-sin * cx + cos * cy) / s + hf / 2.];
    Place { m, w: ((e.crop.w as f64 * rw).round() as usize).max(1), h: ((e.crop.h as f64 * rh).round() as usize).max(1) }
}

/// `object` is the mark and a wide blur of it, which tells how close to its edge a pixel is.
pub fn render(src: &Rgba, e: &Edit, g: &Guides, object: Option<(&Gray, &Gray)>) -> Rgba {
    let p = place(e, src.w, src.h); let sh = Shader::new(e, object.is_some());
    let (iw, ih) = (1. / src.w as f64, 1. / src.h as f64); let near = sh.needs_near(); let clear = sh.a.clarity != 0. || sh.out > 0.; let sky = sh.a.sky > 0. && !g.sky.px.is_empty();
    let r = (src.w.max(src.h) as f32 / 2000.).max(1.); let (rx, ry) = (r * iw as f32, r * ih as f32);
    let mut out = vec![0u8; p.w * p.h * 4];
    out.par_chunks_mut(p.w * 4).enumerate().for_each(|(y, row)| {
        let oy = y as f64 + 0.5;
        for (x, o) in row.chunks_exact_mut(4).enumerate() {
            let ox = x as f64 + 0.5;
            let u = ((p.m[0] * ox + p.m[1] * oy + p.m[2]) * iw) as f32; let v = ((p.m[3] * ox + p.m[4] * oy + p.m[5]) * ih) as f32;
            let t = src.sample(u, v); let c = [t[0], t[1], t[2]];
            let n = if near {
                let mut a = [0f32; 3];
                for (dx, dy, k) in [(1., 0., 1.), (-1., 0., 1.), (0., 1., 1.), (0., -1., 1.), (1., 1., 0.7), (-1., -1., 0.7), (1., -1., 0.7), (-1., 1., 0.7)] { let q = src.sample(u + dx * rx, v + dy * ry); for i in 0..3 { a[i] += q[i] * k; } }
                map(a, |v| v / 6.8)
            } else { c };
            let q = sh.shade(c, n, if clear { g.soft.sample(u, v) } else { 0. }, object.map_or(0., |m| m.0.sample(u, v)), if sh.out > 0. { object.map_or(1., |m| m.1.sample(u, v)) } else { 1. }, if sky { g.sky.sample(u, v) } else { 0. }, v / g.bottom.max(0.01), (ox / p.w as f64) as f32, (oy / p.h as f64) as f32);
            for i in 0..3 { o[i] = (q[i] * 255. + 0.5) as u8; }
            o[3] = (t[3] * 255. + 0.5) as u8;
        }
    });
    Rgba { w: p.w, h: p.h, px: out }
}

/* ---------- looking at a photo ---------- */
pub fn shrink(src: &Rgba, long: usize) -> Rgba {
    let k = (long as f32 / src.w.max(src.h) as f32).min(1.); let (w, h) = (((src.w as f32 * k) as usize).max(1), ((src.h as f32 * k) as usize).max(1));
    let mut px = vec![0u8; w * h * 4];
    px.par_chunks_mut(w * 4).enumerate().for_each(|(y, row)| {
        let (y0, y1) = (y * src.h / h, ((y + 1) * src.h / h).max(y * src.h / h + 1));
        for (x, o) in row.chunks_exact_mut(4).enumerate() {
            let (x0, x1) = (x * src.w / w, ((x + 1) * src.w / w).max(x * src.w / w + 1)); let mut s = [0u32; 4];
            for yy in y0..y1 { for q in src.px[(yy * src.w + x0) * 4..(yy * src.w + x1) * 4].chunks_exact(4) { for i in 0..4 { s[i] += q[i] as u32; } } }
            let n = ((x1 - x0) * (y1 - y0)) as u32; for i in 0..4 { o[i] = (s[i] / n) as u8; }
        }
    });
    Rgba { w, h, px }
}
pub fn box_blur(w: usize, h: usize, px: &mut Vec<f32>, r: usize, times: usize) {
    for _ in 0..times {
        for (n, m, a, b) in [(h, w, w, 1), (w, h, 1, w)] {
            for i in 0..n {
                let line: Vec<f32> = (0..m).map(|j| px[i * a + j * b]).collect(); let at = |j: isize| line[j.clamp(0, m as isize - 1) as usize];
                let mut s: f32 = (-(r as isize)..=r as isize).map(at).sum(); let k = 1. / (2 * r + 1) as f32;
                for j in 0..m as isize { px[i * a + j as usize * b] = s * k; s += at(j + r as isize + 1) - at(j - r as isize); }
            }
        }
    }
}
/// Blank sky is found by spreading down from the top edge through pure white only.
pub fn guides(small: &Rgba) -> Guides {
    let t = shrink(small, 320); let mut l: Vec<f32> = t.px.chunks_exact(4).map(|p| lum([p[0] as f32, p[1] as f32, p[2] as f32])).collect();
    box_blur(t.w, t.h, &mut l, 3, 2);
    let soft = Gray { w: t.w, h: t.h, px: l.iter().map(|v| v.round() as u8).collect() };
    let (w, h) = (small.w, small.h); let white = |i: usize| small.px[i * 4..i * 4 + 3].iter().all(|v| *v >= 243);
    let mut on = vec![0u8; w * h]; let mut todo: Vec<usize> = (0..w).filter(|i| white(*i)).collect(); for i in &todo { on[*i] = 255; }
    let (mut n, mut low) = (0, 0);
    while let Some(i) = todo.pop() {
        n += 1; low = low.max(i); let x = i % w;
        for j in [(x > 0).then(|| i - 1), (x + 1 < w).then_some(i + 1), i.checked_sub(w), (i + w < w * h).then_some(i + w)].into_iter().flatten() { if on[j] == 0 && white(j) { on[j] = 255; todo.push(j); } }
    }
    if n < w * h / 25 { return Guides { soft, bottom: 1., ..Default::default() }; }
    let mut f: Vec<f32> = on.iter().map(|v| *v as f32).collect(); box_blur(w, h, &mut f, 1, 2);
    Guides { soft, bottom: ((low / w) as f32 / h as f32).max(0.01), sky: Gray { w, h, px: f.iter().map(|v| v.round() as u8).collect() } }
}

#[derive(Clone, Debug, Serialize)]
pub struct Measure { pub white: f32, pub washed: bool, #[serde(skip)] all: Vec<f32>, #[serde(skip)] left: Vec<f32>, #[serde(skip)] sat: f32, #[serde(skip)] cast: f32 }
pub fn measure(small: &Rgba) -> Measure {
    let t = shrink(small, 200); let (mut all, mut left, mut sat, mut r, mut b) = (vec![], vec![], 0f32, 0f32, 0f32);
    for p in t.px.chunks_exact(4) {
        let c = [p[0] as f32, p[1] as f32, p[2] as f32]; let l = lum(c) / 255.; let lo = c[0].min(c[1]).min(c[2]); all.push(l);
        if lo < 250. { left.push(l); sat += c[0].max(c[1]).max(c[2]) - lo; r += c[0]; b += c[2]; }
    }
    all.sort_by(f32::total_cmp); left.sort_by(f32::total_cmp);
    let mut m = Measure { white: 1. - left.len() as f32 / all.len() as f32, washed: false, sat: sat / left.len().max(1) as f32, cast: (b - r) / (r + b + 1.), all, left };
    m.washed = m.all(0.5) > 0.8 || (m.white > 0.25 && m.all(0.1) > 0.3); m
}
impl Measure {
    fn pick(l: &[f32], q: f32) -> f32 { if l.is_empty() { 1. } else { l[(q * (l.len() - 1) as f32) as usize] } }
    fn all(&self, q: f32) -> f32 { Self::pick(&self.all, q) }
    fn left(&self, q: f32) -> f32 { Self::pick(&self.left, q) }
}
pub fn auto_adjust(m: &Measure) -> Adj {
    let mut a = Adj { detail: 15., ..Default::default() };
    if m.washed {
        let blank = m.white > 0.25; let haze = ((m.left(0.01) - 0.05) / 0.6).clamp(0., if blank { 0.62 } else { 0.5 });
        let clear = |v: f32| ((v - haze * 0.5) / (1. - haze * 0.5)).clamp(0.02, 0.985);
        let bend = (0.6f32.ln() / clear(m.left(0.5)).ln()).max(0.77f32.ln() / clear(m.left(0.85)).ln()).clamp(1.15, 2.7);
        a.haze = haze * 100.; a.rescue = (bend - 1.) / 2.4 * 100.; a.vibrance = if blank { 22. } else { 12. }; a.shadows = if blank { 12. } else { 45. }; a.clarity = 15.;
        // Full strength turned the navy on Ryanair planes black, so hold back when the sky still has color.
        if !blank { a.haze *= 0.76; a.rescue *= 0.62; }
    } else {
        let spread = (m.all(0.99) - m.all(0.01)).max(0.1);
        a.bright = ((0.47 / m.all(0.5).max(0.04)).log2() * 75.).clamp(-35., 60.); a.contrast = ((0.95 / spread - 1.) * 70.).clamp(6., 55.); a.vibrance = ((55. - m.sat) * 0.7).clamp(6., 30.);
        a.shadows = ((0.12 - m.all(0.1)) * 160.).clamp(0., 25.); a.highlights = if m.all(0.9) > 0.88 { -25. } else { 0. }; a.warmth = m.cast.clamp(-0.25, 0.25) * 60.;
    }
    for v in [&mut a.haze, &mut a.rescue, &mut a.bright, &mut a.contrast, &mut a.vibrance, &mut a.shadows, &mut a.warmth] { *v = v.round(); }
    a
}

/* ---------- auto style: try many versions, score each one, keep the best ---------- */
#[derive(Clone, Debug, Serialize)]
pub struct Style { pub id: String, pub name: String, pub group: &'static str, pub adj: Adj, pub look: String, pub amount: f32, pub curve: Vec<[f32; 2]>, pub mix: [[f32; 3]; 8], pub score: f32 }
impl Style { pub fn edit(&self) -> Edit { Edit { adj: self.adj, look: self.look.clone(), amount: self.amount, curve: self.curve.clone(), mix: self.mix, ..Default::default() } } }

/// Higher is better: balanced brightness, a full range of tones, lively but believable colour, little lost to pure black or white.
fn score(p: &Rgba, blank: f32, wants: f32, colour: f32) -> f32 {
    let n = (p.w * p.h) as f32; let (mut hist, mut s, mut ss, mut hot, mut dark) = ([0f32; 32], 0f32, 0f32, 0f32, 0f32); let (mut rg, mut yb, mut rg2, mut yb2, mut neon) = (0f32, 0f32, 0f32, 0f32, 0f32); let mut seen = 0f32;
    for q in p.px.chunks_exact(4) {
        let c = [q[0] as f32 / 255., q[1] as f32 / 255., q[2] as f32 / 255.]; let l = lum(c);
        if l > 0.985 { hot += 1.; continue; }
        seen += 1.; s += l; ss += l * l; hist[((l * 32.) as usize).min(31)] += 1.; if l < 0.02 { dark += 1.; }
        let (a, b) = (c[0] - c[1], (c[0] + c[1]) / 2. - c[2]); rg += a; yb += b; rg2 += a * a; yb2 += b * b;
        if c[0].max(c[1]).max(c[2]) - c[0].min(c[1]).min(c[2]) > 0.72 { neon += 1.; }
    }
    let k = seen.max(1.); let (mean, var) = (s / k, (ss / k - (s / k).powi(2)).max(0.)); let sd = var.sqrt();
    let entropy: f32 = hist.iter().filter(|v| **v > 0.).map(|v| { let q = v / k; -q * q.log2() }).sum::<f32>() / 5.;
    let life = ((rg2 / k - (rg / k).powi(2)).max(0.) + (yb2 / k - (yb / k).powi(2)).max(0.)).sqrt() + 0.3 * ((rg / k).powi(2) + (yb / k).powi(2)).sqrt();
    let near = |v: f32, at: f32, w: f32| (-((v - at) / w).powi(2)).exp();
    near(mean, wants, 0.2) * 1.2 + near(sd, 0.23, 0.1) + entropy * 1.1 + near(life, colour, 0.12) * 0.9 - (hot / n - blank).max(0.) * 3. - dark / n * 2.5 - neon / k * 2.
}
pub fn auto_style(small: &Rgba) -> Vec<Style> {
    let tiny = shrink(small, 110); let g = guides(&tiny); let m = measure(small); let base = auto_adjust(&m); let sky = if g.sky.px.is_empty() { 0. } else { 55. };
    let b = Adj { sky, ..base };
    let recipes: [(&'static str, Adj, &str, f32, f32, f32, f32); 7] = [
        ("Natural", b, "none", 100., 0.5, 0.2, 0.1),
        ("Punchy", Adj { contrast: b.contrast + 15., vibrance: b.vibrance + 14., clarity: b.clarity + 15., ..b }, "vivid", 25., 0.48, 0.27, 0.12),
        ("Warm glow", Adj { highlights: b.highlights - 10., vignette: 12., ..b }, "golden", 55., 0.5, 0.22, 0.05),
        ("Crisp", Adj { clarity: b.clarity + 18., detail: 30., ..b }, "cool", 35., 0.5, 0.2, 0.04),
        ("Moody", Adj { bright: b.bright - 12., contrast: b.contrast + 12., vignette: 35., ..b }, "film", 35., 0.38, 0.17, -0.35),
        ("Film", Adj { vignette: 10., ..b }, "film", 85., 0.47, 0.16, -0.3),
        ("Black & white", Adj { contrast: b.contrast + 10., clarity: b.clarity + 15., sky: 0., ..b }, "bw", 100., 0.46, 0.0, -0.7),
    ];
    let mut out: Vec<Style> = recipes.into_par_iter().map(|(name, start, look, amount, wants, colour, prior)| {
        let judge = |a: &Adj| score(&render(&tiny, &Edit { adj: *a, look: look.into(), amount, ..Default::default() }, &g, None), if start.sky > 0. { 0. } else { m.white }, wants, colour);
        let (mut best, mut top) = (start, judge(&start));
        for size in [14f32, 7., 4.] {
            for _ in 0..2 {
                let mut moved = false;
                for k in 0..6 {
                    for dir in [size, -size] {
                        let mut a = best;
                        let (v, from, room) = match k { 0 => (&mut a.bright, start.bright, 30.), 1 => (&mut a.contrast, start.contrast, 24.), 2 => (&mut a.vibrance, start.vibrance, 24.), 3 => (&mut a.shadows, start.shadows, 30.), 4 => (&mut a.highlights, start.highlights, 35.), _ => (&mut a.warmth, start.warmth, 10.) };
                        *v = (*v + dir).clamp(from - room, from + room).clamp(-100., 100.).round();
                        let s = judge(&a) - 0.0012 * ((a.bright - start.bright).abs() + (a.contrast - start.contrast).abs() + (a.warmth - start.warmth).abs());
                        if s > top + 1e-4 { top = s; best = a; moved = true; break; }
                    }
                }
                if !moved { break; }
            }
        }
        Style { id: format!("auto-{}", slug(name)), name: name.into(), group: "Auto", adj: best, look: look.into(), amount, curve: vec![[0., 0.], [1., 1.]], mix: [[0.; 3]; 8], score: top + prior }
    }).collect();
    out.sort_by(|a, b| b.score.total_cmp(&a.score)); out
}

/* ---------- the style library: every mood in every finish ---------- */
fn slug(s: &str) -> String { s.to_lowercase().chars().map(|c| if c.is_alphanumeric() { c } else { '-' }).collect() }
struct Mood { name: &'static str, warmth: f32, tint: f32, color: f32, vibrance: f32, bright: f32, look: &'static str, amount: f32, sky: f32, mix: &'static [(usize, [f32; 3])] }
const M: Mood = Mood { name: "", warmth: 0., tint: 0., color: 0., vibrance: 0., bright: 0., look: "none", amount: 100., sky: 55., mix: &[] };
// mix: which color (0 red, orange, yellow, green, teal, blue, purple, 7 pink), then its shift, strength and brightness
const MOODS: [Mood; 24] = [
    Mood { name: "True", ..M },
    Mood { name: "Cobalt", warmth: -8., vibrance: 10., sky: 60., mix: &[(4, [35., 20., -10.]), (5, [10., 45., -25.])], ..M },
    Mood { name: "Jet", warmth: -14., color: -8., vibrance: 14., look: "cool", amount: 25., sky: 75., mix: &[(5, [0., 35., 0.])], ..M },
    Mood { name: "Ocean", warmth: -12., tint: -14., vibrance: 14., sky: 65., mix: &[(4, [0., 40., 0.]), (5, [-45., 25., 5.])], ..M },
    Mood { name: "Arctic", warmth: -34., color: -18., bright: 6., look: "cool", amount: 60., sky: 50., ..M },
    Mood { name: "Midnight", warmth: -28., bright: -24., vibrance: 8., look: "cool", amount: 70., sky: 90., mix: &[(5, [12., 25., -35.])], ..M },
    Mood { name: "Storm", warmth: -10., color: -38., bright: -10., sky: 35., mix: &[(5, [0., -20., -20.])], ..M },
    Mood { name: "Golden", warmth: 20., vibrance: 8., look: "golden", amount: 70., sky: 25., ..M },
    Mood { name: "Sunset", warmth: 30., tint: 22., vibrance: 16., look: "golden", amount: 50., sky: 15., mix: &[(1, [-25., 30., 0.]), (2, [-35., 20., 0.])], ..M },
    Mood { name: "Desert", warmth: 34., tint: 4., color: -14., look: "soft", amount: 40., sky: 20., mix: &[(3, [-45., -20., 0.])], ..M },
    Mood { name: "Autumn", warmth: 16., vibrance: 10., sky: 35., mix: &[(2, [-50., 20., 0.]), (3, [-90., 10., -10.])], ..M },
    Mood { name: "Forest", warmth: 4., tint: -18., sky: 40., mix: &[(3, [25., 35., -25.]), (2, [40., 0., -10.])], ..M },
    Mood { name: "Mint", warmth: -12., tint: -26., color: -14., bright: 6., look: "soft", amount: 40., sky: 45., mix: &[(3, [40., 10., 15.])], ..M },
    Mood { name: "Lavender", warmth: -10., tint: 42., color: -8., look: "soft", amount: 35., sky: 45., mix: &[(5, [40., 10., 5.])], ..M },
    Mood { name: "Rose", warmth: 14., tint: 38., color: -6., bright: 4., look: "soft", amount: 30., sky: 25., ..M },
    Mood { name: "Cherry", warmth: 6., tint: 16., sky: 45., mix: &[(0, [0., 60., 0.]), (7, [20., 45., 0.]), (3, [0., -35., 0.])], ..M },
    Mood { name: "Teal and orange", warmth: 8., vibrance: 12., sky: 55., mix: &[(0, [30., 15., 0.]), (1, [0., 40., 5.]), (3, [55., -25., -10.]), (5, [-55., 30., -5.])], ..M },
    Mood { name: "Vivid", vibrance: 26., color: 10., look: "vivid", amount: 70., sky: 80., ..M },
    Mood { name: "Pastel", color: -26., bright: 12., look: "soft", amount: 85., sky: 40., ..M },
    Mood { name: "Vintage", warmth: 24., color: -22., look: "film", amount: 60., sky: 25., ..M },
    Mood { name: "Film", look: "film", amount: 100., sky: 45., ..M },
    Mood { name: "Silver", color: -68., sky: 15., ..M },
    Mood { name: "Mono", look: "bw", sky: 0., ..M },
    Mood { name: "Selenium", look: "selenium", sky: 0., ..M },
];
#[derive(Clone, Copy)]
struct Finish { name: &'static str, bright: f32, contrast: f32, shadows: f32, highlights: f32, blacks: f32, clarity: f32, detail: f32, vibrance: f32, vignette: f32, curve: &'static [[f32; 2]] }
const LINE: &[[f32; 2]] = &[[0., 0.], [1., 1.]];
const F: Finish = Finish { name: "", bright: 0., contrast: 0., shadows: 0., highlights: 0., blacks: 0., clarity: 0., detail: 0., vibrance: 0., vignette: 0., curve: LINE };
const FINISHES: [Finish; 12] = [
    Finish { name: "Clean", ..F },
    Finish { name: "Crisp", clarity: 34., detail: 30., contrast: 8., ..F },
    Finish { name: "Bold", contrast: 30., vibrance: 16., clarity: 8., ..F },
    Finish { name: "Soft", contrast: -22., clarity: -40., detail: -25., highlights: -10., ..F },
    Finish { name: "Airy", bright: 18., shadows: 28., contrast: -12., ..F },
    Finish { name: "Deep", bright: -18., contrast: 16., vibrance: 8., ..F },
    Finish { name: "Matte", blacks: 55., contrast: -6., highlights: -20., ..F },
    Finish { name: "Drama", contrast: 28., clarity: 45., highlights: -35., vignette: 24., ..F },
    Finish { name: "Spotlight", vignette: 60., bright: 4., ..F },
    Finish { name: "Faded", curve: &[[0., 0.14], [0.5, 0.52], [1., 0.9]], vibrance: -12., ..F },
    Finish { name: "Pop", curve: &[[0., 0.], [0.25, 0.16], [0.75, 0.85], [1., 1.]], detail: 12., ..F },
    Finish { name: "Dusk", bright: -34., shadows: 24., vignette: 34., ..F },
];
/// Every style, worked out for this photo. The best automatic one is first, then the favorite-photo style, then the rest by score.
pub fn styles(small: &Rgba) -> Vec<Style> {
    let mut auto = auto_style(small); let tiny = shrink(small, 96); let g = guides(&tiny); let m = measure(small); let base = auto_adjust(&m); let blank = !g.sky.px.is_empty();
    let lim = |v: f32| v.clamp(-100., 100.).round();
    let mut list: Vec<Style> = MOODS.par_iter().flat_map_iter(|o| { let (tiny, g) = (&tiny, &g); FINISHES.iter().map(move |f| {
        let adj = Adj { bright: lim(base.bright + o.bright + f.bright), contrast: lim(base.contrast + f.contrast), color: o.color, warmth: lim(base.warmth + o.warmth), tint: o.tint, shadows: lim(base.shadows + f.shadows), highlights: lim(base.highlights + f.highlights),
            detail: lim(base.detail + f.detail), vignette: f.vignette, blacks: f.blacks, vibrance: lim(base.vibrance + o.vibrance + f.vibrance), clarity: lim(base.clarity + f.clarity), sky: if blank { o.sky } else { 0. }, ..base };
        let mut mix = [[0.; 3]; 8]; for (k, v) in o.mix { mix[*k] = *v; }
        let name = format!("{} {}", o.name, f.name); let mut s = Style { id: slug(&name), name, group: o.name, adj, look: o.look.into(), amount: o.amount, curve: f.curve.to_vec(), mix, score: 0. };
        let wants = 0.5 + (o.bright + f.bright) / 250.; // Stronger styles can win, but they have to earn it.
        let strong = (o.warmth.abs() + o.tint.abs() + o.color.abs() + o.bright.abs() * 1.5 + f.bright.abs() * 1.5 + f.vignette * 0.6 + f.blacks * 0.4) / 110.;
        s.score = score(&render(tiny, &s.edit(), g, None), 0., wants, 0.2) - strong - if o.sky == 0. { 0.7 } else { 0. }; s
    }) }).collect();
    // Mix it up: each time a mood or finish has been shown, its next one waits a little longer.
    let mut out = vec![auto.remove(0), favorite(&tiny, &g, &base, m.washed, blank)]; list.extend(planes(&base, m.washed, blank)); let mut seen = std::collections::HashMap::<String, f32>::new(); list.extend(auto);
    while !list.is_empty() {
        let worth = |s: &Style| s.score - 0.3 * seen.get(s.group).unwrap_or(&0.) - 0.15 * seen.get(s.name.rsplit(' ').next().unwrap()).unwrap_or(&0.);
        let k = (0..list.len()).max_by(|a, b| worth(&list[*a]).total_cmp(&worth(&list[*b]))).unwrap(); let s = list.swap_remove(k);
        *seen.entry(s.group.into()).or_default() += 1.; *seen.entry(s.name.rsplit(' ').next().unwrap().into()).or_default() += 1.; out.push(s);
    }
    out
}
/// One style per kind of paint. Ryanair was tuned on real photos; the others follow the same idea with their own colors.
fn planes(b: &Adj, washed: bool, blank: bool) -> Vec<Style> {
    // color: 0 red, orange, yellow, green, teal, blue, purple, 7 pink
    let kinds: [(&str, &str, &[(usize, [f32; 3])], Adj); 10] = [
        ("ryanair", "Ryanair", &[(2, [-10., 70., 0.]), (5, [-20., 18., 0.]), (6, [-60., 0., 0.])], Adj { tint: 6., ..Default::default() }),
        ("aer-lingus", "Aer Lingus", &[(3, [4., 35., 4.]), (4, [14., 32., -4.]), (5, [0., 14., 0.])], Adj::default()),
        ("british-airways", "British Airways", &[(0, [0., 45., 0.]), (5, [-8., 28., -22.]), (6, [-50., 0., -10.])], Adj::default()),
        ("easyjet", "easyJet", &[(0, [20., 20., 0.]), (1, [-10., 60., 4.])], Adj::default()),
        ("emirates", "Emirates", &[(0, [0., 50., -4.]), (2, [-20., 25., 0.]), (3, [10., 35., -14.])], Adj { warmth: 4., ..Default::default() }),
        ("lufthansa", "Lufthansa", &[(2, [-8., 40., 0.]), (5, [-6., 22., -30.]), (6, [-50., 0., -20.])], Adj::default()),
        ("klm", "KLM", &[(4, [22., 35., 4.]), (5, [-26., 38., 10.])], Adj::default()),
        ("red-tail", "Red tail", &[(0, [0., 60., 0.]), (1, [-20., 15., 0.]), (7, [45., 35., 0.])], Adj::default()),
        ("white-plane", "White plane", &[(6, [0., -70., 0.]), (7, [0., -50., 0.])], Adj { warmth: 5., clarity: 22., highlights: -14., ..Default::default() }),
        ("dark-plane", "Dark plane", &[(5, [0., 10., 12.])], Adj { shadows: 30., blacks: 12., clarity: 16., ..Default::default() }),
    ];
    let lim = |v: f32| v.clamp(-100., 100.).round();
    kinds.into_iter().map(|(id, name, list, d)| {
        let mut mix = [[0.; 3]; 8]; for (k, v) in list { mix[*k] = *v; }
        let start = if washed { Adj { haze: b.haze * if blank { 0.9 } else { 0.84 }, rescue: b.rescue * if blank { 1. } else { 0.6 }, highlights: if blank { 0. } else { -25. }, shadows: 40., clarity: 14., vibrance: 14., sky: if blank { 45. } else { 0. }, ..*b } } else { Adj { clarity: b.clarity + 10., ..*b } };
        let adj = Adj { haze: lim(start.haze), rescue: lim(start.rescue), detail: 18., warmth: lim(start.warmth + d.warmth), tint: d.tint, shadows: lim(start.shadows + d.shadows), highlights: lim(start.highlights + d.highlights), blacks: d.blacks, clarity: lim(start.clarity + d.clarity), ..start };
        Style { id: format!("plane-{id}"), name: name.into(), group: "Planes", adj, look: "none".into(), amount: 100., curve: LINE.to_vec(), mix, score: 3.4 }
    }).collect()
}
/// Measured from the user's favorite photo (an Aer Lingus landing) and its original with examples/fit.rs.
/// The darkening is eased off until grass and shadows in this photo keep their detail.
fn favorite(tiny: &Rgba, g: &Guides, b: &Adj, washed: bool, blank: bool) -> Style {
    let lim = |v: f32| v.clamp(-100., 100.).round(); let mut mix = [[0.; 3]; 8]; mix[3] = [0., 24., 0.]; mix[4] = [6., -21., 18.];
    let make = |k: f32| { let rescue = if washed { lim(b.rescue + 24. * k) } else { 0. }; let haze = if washed { lim(b.haze + 27. * k) } else { 0. };
        let adj = Adj { bright: lim(b.bright - 24. * k), contrast: lim(b.contrast + 24. * k), color: lim(10. + 14. * k), warmth: lim(b.warmth - 24. * k), shadows: lim(b.shadows + 72. * k.max(0.5)), highlights: lim(24. * k), detail: 12., rescue, haze, blacks: lim(-32. * k), clarity: 3., vibrance: lim(b.vibrance - 6.), sky: if blank { 26. } else { 0. }, ..*b };
        Style { id: "shamrock-blue".into(), name: "Shamrock Blue".into(), group: "Yours", adj, look: "soft".into(), amount: 74., curve: LINE.to_vec(), mix, score: 0. } };
    // "Soft" lifts black to a dark grey, so look for flat areas a little above that.
    let lost = |s: &Style| { let r = render(tiny, &s.edit(), g, None); r.px.chunks_exact(4).filter(|p| p[0].max(p[1]).max(p[2]) < 36).count() as f32 / (r.w * r.h) as f32 };
    let floor = lost(&make(0.)); let mut k = if washed { 1. } else { 0.4 };
    while k > 0.3 && lost(&make(k)) > floor + 0.05 { k -= 0.1; }
    make(k)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn hundreds_of_different_styles() {
        let (w, h) = (240, 160); let px = (0..w * h).flat_map(|i| { let (x, y) = (i % w, i / w); [(x * 255 / w) as u8, (y * 255 / h) as u8, ((x + y) * 5 % 200 + 30) as u8, 255] }).collect(); let p = Rgba { w, h, px };
        let s = styles(&p); assert!(s.len() >= 290, "{}", s.len()); let ids: std::collections::HashSet<_> = s.iter().map(|s| &s.id).collect(); assert_eq!(ids.len(), s.len());
        let t = shrink(&p, 60); let g = guides(&t); let r: Vec<Rgba> = s.iter().map(|s| render(&t, &s.edit(), &g, None)).collect(); let mut low = (f32::MAX, 0, 0);
        for i in 0..r.len() { for j in 0..i { let d = r[i].px.iter().zip(&r[j].px).map(|(a, b)| a.abs_diff(*b) as f32).sum::<f32>() / r[i].px.len() as f32; if d < low.0 { low = (d, i, j); } } }
        println!("closest pair: {} and {}, {:.2} apart", s[low.1].name, s[low.2].name, low.0); assert!(low.0 > 0.5);
    }
}

/* ---------- object outline: pull a rough outline onto nearby edges ---------- */
pub fn snap(small: &Rgba, pts: &[[f32; 2]]) -> Vec<[f32; 2]> {
    if pts.len() < 3 { return pts.to_vec(); }
    let (wf, hf) = (small.w as f32, small.h as f32); let p: Vec<[f32; 2]> = pts.iter().map(|q| [q[0] * wf, q[1] * hf]).collect(); let n = p.len();
    let dist = |a: [f32; 2], b: [f32; 2]| ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt();
    let total: f32 = (0..n).map(|i| dist(p[i], p[(i + 1) % n])).sum(); let count = ((total / 5.) as usize).clamp(24, 700); let gap = total / count as f32;
    let (mut ring, mut i, mut used) = (vec![], 0, 0f32);
    for k in 0..count { let want = k as f32 * gap; while i < n && used + dist(p[i], p[(i + 1) % n]) < want { used += dist(p[i], p[(i + 1) % n]); i += 1; } if i >= n { break; } let (a, b) = (p[i], p[(i + 1) % n]); let t = (want - used) / dist(a, b).max(1e-3); ring.push([mix(a[0], b[0], t), mix(a[1], b[1], t)]); }
    let c = ring.len(); if c < 8 { return pts.to_vec(); }
    let reach = (small.w.max(small.h) as f32 * 0.013).clamp(5., 26.) as i32; let r = (2 * reach + 1) as usize;
    let look = |x: f32, y: f32| { let q = small.sample(x / wf, y / hf); [q[0], q[1], q[2]] };
    let normal: Vec<[f32; 2]> = (0..c).map(|i| { let (a, b) = (ring[(i + c - 2) % c], ring[(i + 2) % c]); let d = dist(a, b).max(1e-3); [-(b[1] - a[1]) / d, (b[0] - a[0]) / d] }).collect();
    // How little sense it makes to put the outline here: strong edges are cheap, faint ones (blending into the sky) change nothing.
    let cost: Vec<Vec<f32>> = (0..c).map(|i| (0..r).map(|k| {
        let o = k as f32 - reach as f32; let (x, y) = (ring[i][0] + normal[i][0] * o, ring[i][1] + normal[i][1] * o); let (a, b) = (look(x - normal[i][0] * 1.5, y - normal[i][1] * 1.5), look(x + normal[i][0] * 1.5, y + normal[i][1] * 1.5));
        let e = (0..3).map(|j| (a[j] - b[j]).abs()).fold(0., f32::max); -(e - 0.03).clamp(0., 0.3) * 10. + o.abs() * 0.035
    }).collect()).collect();
    let turn = c * 2; let mut sum = cost[0].clone(); let mut from: Vec<Vec<usize>> = vec![vec![0; r]];
    for t in 1..turn {
        let (mut next, mut back) = (vec![0f32; r], vec![0usize; r]);
        for k in 0..r { let (mut b, mut w) = (f32::MAX, k); for j in k.saturating_sub(2)..=(k + 2).min(r - 1) { let v = sum[j] + (j as f32 - k as f32).abs() * 0.12; if v < b { b = v; w = j; } } next[k] = b + cost[t % c][k]; back[k] = w; }
        sum = next; from.push(back);
    }
    let mut k = (0..r).min_by(|a, b| sum[*a].total_cmp(&sum[*b])).unwrap(); let mut off = vec![0f32; c];
    for t in (1..turn).rev() { if t >= c / 2 && t < c / 2 + c { off[t % c] = k as f32 - reach as f32; } k = from[t][k]; }
    (0..c).map(|i| { let o = (off[(i + c - 1) % c] + off[i] * 2. + off[(i + 1) % c]) / 4.; [((ring[i][0] + normal[i][0] * o) / wf).clamp(0., 1.), ((ring[i][1] + normal[i][1] * o) / hf).clamp(0., 1.)] }).collect()
}

/* ---------- fixes: remove a spot, or blur ---------- */
/// Where each dab borrows its clean pixels from, so the full-size photo matches the preview.
pub enum Plan { Spots { r: f32, dabs: Vec<([f32; 2], [f32; 2])> }, Blur { pts: Vec<[f32; 2]>, width: f32 } }

pub fn apply_fixes(img: &mut Rgba, fixes: &[Fix]) -> Vec<Plan> {
    fixes.iter().map(|f| {
        let long = img.w.max(img.h) as f32; let (w, h) = (img.w as f32, img.h as f32);
        if f.kind == "blur" { let p = Plan::Blur { pts: f.pts.clone(), width: f.width }; carry_out(img, &p); return p; }
        let r = (f.width * long / 2.).max(2.); let px: Vec<[f32; 2]> = f.pts.iter().map(|p| [p[0] * w, p[1] * h]).collect();
        let mut spots = vec![px[0]]; for p in &px { let q = spots[spots.len() - 1]; if (p[0] - q[0]).hypot(p[1] - q[1]) > r * 0.6 { spots.push(*p); } }
        let mut dabs = vec![];
        for s in spots.into_iter().take(150) { if let Some(from) = find_clean(img, s, r, &px) { heal(img, s, from, r); dabs.push(([s[0] / w, s[1] / h], [from[0] / w, from[1] / h])); } }
        Plan::Spots { r: f.width / 2., dabs }
    }).collect()
}
pub fn carry_out(img: &mut Rgba, plan: &Plan) {
    let long = img.w.max(img.h) as f32; let (w, h) = (img.w as f32, img.h as f32);
    match plan {
        Plan::Spots { r, dabs } => for (to, from) in dabs { heal(img, [to[0] * w, to[1] * h], [from[0] * w, from[1] * h], (r * long).max(2.)); },
        Plan::Blur { pts, width } => blur(img, &pts.iter().map(|p| [p[0] * w, p[1] * h]).collect::<Vec<_>>(), (width * long).max(3.)),
    }
}
fn ring(r: f32) -> Vec<(i32, i32)> { (0..40).flat_map(|i| [1.04f32, 1.22].map(|q| { let a = i as f32 / 40. * std::f32::consts::TAU; ((a.cos() * r * q).round() as i32, (a.sin() * r * q).round() as i32) })).collect() }
fn px3(img: &Rgba, x: i32, y: i32) -> Option<V> { if x < 0 || y < 0 || x >= img.w as i32 || y >= img.h as i32 { return None; } let q = img.at(x as usize, y as usize); Some([q[0], q[1], q[2]]) }
fn find_clean(img: &Rgba, at: [f32; 2], r: f32, touched: &[[f32; 2]]) -> Option<[f32; 2]> {
    let (bx, by) = (at[0].round() as i32, at[1].round() as i32); let ring = ring(r); let (mut low, mut best) = (f32::MAX, None);
    for dist in [2.3f32, 2.9, 3.6, 4.6] { for i in 0..20 {
        let a = i as f32 / 20. * std::f32::consts::TAU; let (sx, sy) = (bx + (a.cos() * r * dist).round() as i32, by + (a.sin() * r * dist).round() as i32); let k = r as i32;
        if sx - k < 0 || sy - k < 0 || sx + k >= img.w as i32 || sy + k >= img.h as i32 || touched.iter().any(|p| (p[0] - sx as f32).hypot(p[1] - sy as f32) < r * 1.9) { continue; }
        let (mut c, mut n) = (0f32, 0f32);
        for (x, y) in &ring { if let (Some(p), Some(q)) = (px3(img, bx + x, by + y), px3(img, sx + x, sy + y)) { c += (0..3).map(|j| (p[j] - q[j]).powi(2)).sum::<f32>(); n += 1.; } }
        if n < ring.len() as f32 * 0.4 { continue; }
        // Prefer calm patches, so a borrowed patch does not bring its own spot along.
        let (mut m, mut s, mut t) = (0f32, 0f32, 0f32); for v in -4..=4 { for u in -4..=4 { if let Some(q) = px3(img, sx + (u as f32 * 0.2 * r) as i32, sy + (v as f32 * 0.2 * r) as i32) { m += q[1]; s += q[1] * q[1]; t += 1.; } } }
        let total = c / n + (s / t - (m / t).powi(2)) * 0.8 + dist * 40.; if total < low { low = total; best = Some([sx as f32, sy as f32]); }
    } }
    best
}
fn heal(img: &mut Rgba, at: [f32; 2], from: [f32; 2], r: f32) {
    let (bx, by, sx, sy) = (at[0].round() as i32, at[1].round() as i32, from[0].round() as i32, from[1].round() as i32);
    let diff: Vec<(f32, f32, V)> = ring(r).iter().filter_map(|(x, y)| { let (p, q) = (px3(img, bx + x, by + y)?, px3(img, sx + x, sy + y)?); Some((*x as f32, *y as f32, [p[0] - q[0], p[1] - q[1], p[2] - q[2]])) }).collect();
    if diff.is_empty() { return; }
    const G: usize = 16; let mut grid = vec![[0f32; 3]; (G + 1) * (G + 1)];
    for j in 0..=G { for i in 0..=G { let (x, y) = ((i as f32 / G as f32 * 2. - 1.) * r, (j as f32 / G as f32 * 2. - 1.) * r); let (mut sw, mut s) = (0f32, [0f32; 3]);
        for (dx, dy, d) in &diff { let v = 1. / ((dx - x).powi(2) + (dy - y).powi(2) + 1.); sw += v; for k in 0..3 { s[k] += d[k] * v; } } grid[j * (G + 1) + i] = s.map(|v| v / sw); } }
    let k = r.ceil() as i32; let mut done = vec![];
    for y in -k..=k { for x in -k..=k {
        let d = (x as f32).hypot(y as f32); if d > r { continue; } let (Some(p), Some(q)) = (px3(img, bx + x, by + y), px3(img, sx + x, sy + y)) else { continue };
        let t = ((r - d) / (r * 0.18)).min(1.); let (gx, gy) = (((x as f32 / r + 1.) / 2. * G as f32).clamp(0., G as f32 - 0.001), ((y as f32 / r + 1.) / 2. * G as f32).clamp(0., G as f32 - 0.001)); let (ix, iy) = (gx as usize, gy as usize); let (u, v) = (gx - ix as f32, gy - iy as f32); let o = iy * (G + 1) + ix;
        let add = mix3(mix3(grid[o], grid[o + 1], u), mix3(grid[o + G + 1], grid[o + G + 2], u), v);
        done.push((((by + y) as usize * img.w + (bx + x) as usize) * 4, [0, 1, 2].map(|c| mix(p[c], q[c] + add[c], t).clamp(0., 255.).round() as u8)));
    } }
    for (i, c) in done { img.px[i..i + 3].copy_from_slice(&c); }
}
fn blur(img: &mut Rgba, pts: &[[f32; 2]], width: f32) {
    let r = (width / 5.).max(3.); let pad = width / 2. + r * 2.5; let lim = |v: f32, m: usize| v.clamp(0., m as f32) as usize; let of = |k: usize, f: fn(f32, f32) -> f32, s: f32| pts.iter().map(|p| p[k]).fold(s, f);
    let (x0, y0, x1, y1) = (lim(of(0, f32::min, f32::MAX) - pad, img.w), lim(of(1, f32::min, f32::MAX) - pad, img.h), lim(of(0, f32::max, f32::MIN) + pad + 1., img.w), lim(of(1, f32::max, f32::MIN) + pad + 1., img.h));
    let (w, h) = (x1 - x0, y1 - y0); if w < 2 || h < 2 { return; }
    let mut ch: Vec<Vec<f32>> = (0..3).map(|c| (0..w * h).map(|i| img.px[((y0 + i / w) * img.w + x0 + i % w) * 4 + c] as f32).collect()).collect();
    ch.par_iter_mut().for_each(|c| box_blur(w, h, c, (r * 0.95).round().max(1.) as usize, 3));
    let iw = img.w;
    img.px.par_chunks_mut(iw * 4).skip(y0).take(h).enumerate().for_each(|(y, row)| for x in 0..w {
        let (px, py) = ((x0 + x) as f32 + 0.5, (y0 + y) as f32 + 0.5);
        let d = if pts.len() == 1 { (px - pts[0][0]).hypot(py - pts[0][1]) } else { pts.windows(2).map(|s| { let (vx, vy) = (s[1][0] - s[0][0], s[1][1] - s[0][1]); let t = (((px - s[0][0]) * vx + (py - s[0][1]) * vy) / (vx * vx + vy * vy).max(1e-6)).clamp(0., 1.); (px - s[0][0] - vx * t).hypot(py - s[0][1] - vy * t) }).fold(f32::MAX, f32::min) };
        let t = ((width / 2. - d) / (width * 0.08).max(1.)).clamp(0., 1.);
        if t > 0. { for c in 0..3 { let o = &mut row[(x0 + x) * 4 + c]; *o = mix(*o as f32, ch[c][y * w + x], t).round() as u8; } }
    });
}
