//! Finds things in a photo: the main object by itself, or whatever a rough brush stroke is on.
//! Both learn the colors inside and outside, then look for the cheapest outline between them (a graph cut).
use crate::engine::{shrink, Gray, Rgba};
use rayon::prelude::*;
use std::collections::VecDeque;
type V = [f32; 3];
#[derive(Clone, Copy)]
struct Area { x: usize, y: usize, w: usize, h: usize }

/* ---------- colors spread out, so white paint and a white sky can be told apart ---------- */
struct Spread([[f32; 256]; 3]);
impl Spread {
    fn of(p: &Rgba, most: f32) -> Self {
        let mut t = [[0f32; 256]; 3]; let n = (p.w * p.h) as f32;
        for (k, t) in t.iter_mut().enumerate() { let mut h = [0f32; 256]; for q in p.px.chunks_exact(4) { h[q[k] as usize] += 1.; } // A single step in brightness can only be stretched so far, or a plain sky would grow edges of its own.
            let mut sum = 0.; for i in 0..256 { let step = 0.55 / 255. + (h[i] / n * 0.45).min(most); t[i] = sum + step / 2.; sum += step; } }
        Spread(t)
    }
    #[inline] fn get(&self, p: &[u8]) -> V { let (r, g, b) = (self.0[0][p[0] as usize], self.0[1][p[1] as usize], self.0[2][p[2] as usize]); [(r + g + b) / 3., (r - b) * 0.7, (2. * g - r - b) * 0.4] }
    fn all(&self, p: &Rgba) -> Vec<V> { p.px.par_chunks_exact(4).map(|q| self.get(q)).collect() }
}
#[inline] fn gap(a: &V, b: &V) -> f32 { (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2) }

/// The colors of one side: a few soft clusters.
struct Colors(Vec<(f32, V, V)>);
impl Colors {
    fn learn(all: &[V], k: usize) -> Self {
        let step = (all.len() / 4000).max(1); let s: Vec<V> = all.iter().step_by(step).copied().collect(); if s.is_empty() { return Colors(vec![]); }
        let mut mid = vec![s[s.len() / 2]]; while mid.len() < k { let far = s.iter().map(|p| (mid.iter().map(|m| gap(p, m)).fold(f32::MAX, f32::min), p)).max_by(|a, b| a.0.total_cmp(&b.0)).unwrap(); if far.0 < 1e-4 { break; } mid.push(*far.1); }
        let mut own = vec![0; s.len()];
        for _ in 0..8 {
            for (o, p) in own.iter_mut().zip(&s) { *o = (0..mid.len()).min_by(|a, b| gap(p, &mid[*a]).total_cmp(&gap(p, &mid[*b]))).unwrap(); }
            let mut sum = vec![([0f32; 3], 0f32); mid.len()]; for (o, p) in own.iter().zip(&s) { for j in 0..3 { sum[*o].0[j] += p[j]; } sum[*o].1 += 1.; }
            for (m, (t, n)) in mid.iter_mut().zip(&sum) { if *n > 0. { *m = t.map(|v| v / n); } }
        }
        Colors(mid.iter().enumerate().filter_map(|(i, m)| {
            let (mut v, mut n) = ([0f32; 3], 0f32); for (o, p) in own.iter().zip(&s) { if *o == i { n += 1.; for j in 0..3 { v[j] += (p[j] - m[j]).powi(2); } } }
            (n > 0.).then(|| (n / s.len() as f32, *m, v.map(|x| x / n + 3e-4)))
        }).collect())
    }
    /// How badly a color fits: 0 is a perfect match.
    #[inline] fn miss(&self, p: &V) -> f32 {
        let s: f32 = self.0.iter().map(|(w, m, v)| w / (v[0] * v[1] * v[2]).sqrt() * (-0.5 * (0..3).map(|j| (p[j] - m[j]).powi(2) / v[j]).sum::<f32>()).exp()).sum(); -(s + 1e-6).ln()
    }
}

/* ---------- graph cut (Boykov and Kolmogorov) on a grid ---------- */
const NONE: u8 = 255; const ROOT: u8 = 254; const LOST: u8 = 253;
struct Net { step: [isize; 8], cap: Vec<[i32; 8]>, own: Vec<i32>, up: Vec<u8>, sink: Vec<bool>, seen: Vec<u32>, deep: Vec<u32>, queue: VecDeque<u32>, wait: Vec<bool>, lost: VecDeque<u32> }
impl Net {
    fn new(w: usize, h: usize) -> Self { let (s, n) = ((w + 2) as isize, (w + 2) * (h + 2)); Net { step: [1, -1, s, -s, s + 1, -s - 1, 1 - s, s - 1], cap: vec![[0; 8]; n], own: vec![0; n], up: vec![NONE; n], sink: vec![false; n], seen: vec![0; n], deep: vec![0; n], queue: VecDeque::new(), wait: vec![false; n], lost: VecDeque::new() } }
    #[inline] fn to(&self, i: usize, d: usize) -> usize { (i as isize + self.step[d]) as usize }
    fn wake(&mut self, i: usize) { if !self.wait[i] { self.wait[i] = true; self.queue.push_back(i as u32); } }
    fn run(&mut self) {
        for i in 0..self.own.len() { if self.own[i] != 0 { self.sink[i] = self.own[i] < 0; self.up[i] = ROOT; self.deep[i] = 1; self.wake(i); } }
        let mut time = 0u32; let mut now: Option<usize> = None;
        loop {
            let i = match now.filter(|i| self.up[*i] != NONE) { Some(i) => i, None => loop { match self.queue.pop_front() { None => return, Some(i) => { let i = i as usize; self.wait[i] = false; if self.up[i] != NONE { break i; } } } } };
            let mut meet = None;
            for d in 0..8 {
                let j = self.to(i, d); if (if self.sink[i] { self.cap[j][d ^ 1] } else { self.cap[i][d] }) == 0 { continue; }
                if self.up[j] == NONE { self.sink[j] = self.sink[i]; self.up[j] = (d ^ 1) as u8; self.seen[j] = self.seen[i]; self.deep[j] = self.deep[i] + 1; self.wake(j); }
                else if self.sink[j] != self.sink[i] { meet = Some(if self.sink[i] { (j, d ^ 1) } else { (i, d) }); break; }
                else if self.seen[j] <= self.seen[i] && self.deep[j] > self.deep[i] { self.up[j] = (d ^ 1) as u8; self.seen[j] = self.seen[i]; self.deep[j] = self.deep[i] + 1; }
            }
            time += 1;
            let Some((a, d)) = meet else { now = None; continue }; now = Some(i); self.push(a, d);
            while let Some(i) = self.lost.pop_front() { self.adopt(i as usize, time); }
        }
    }
    fn push(&mut self, a: usize, d: usize) {
        let b = self.to(a, d); let mut most = self.cap[a][d];
        let mut i = a; while self.up[i] != ROOT { let p = self.up[i] as usize; let n = self.to(i, p); most = most.min(self.cap[n][p ^ 1]); i = n; } most = most.min(self.own[i]);
        let mut i = b; while self.up[i] != ROOT { let p = self.up[i] as usize; most = most.min(self.cap[i][p]); i = self.to(i, p); } most = most.min(-self.own[i]);
        self.cap[a][d] -= most; self.cap[b][d ^ 1] += most;
        let mut i = a; while self.up[i] != ROOT { let p = self.up[i] as usize; let n = self.to(i, p); self.cap[i][p] += most; self.cap[n][p ^ 1] -= most; if self.cap[n][p ^ 1] == 0 { self.up[i] = LOST; self.lost.push_front(i as u32); } i = n; }
        self.own[i] -= most; if self.own[i] == 0 { self.up[i] = LOST; self.lost.push_front(i as u32); }
        let mut i = b; while self.up[i] != ROOT { let p = self.up[i] as usize; let n = self.to(i, p); self.cap[n][p ^ 1] += most; self.cap[i][p] -= most; if self.cap[i][p] == 0 { self.up[i] = LOST; self.lost.push_front(i as u32); } i = n; }
        self.own[i] += most; if self.own[i] == 0 { self.up[i] = LOST; self.lost.push_front(i as u32); }
    }
    fn adopt(&mut self, i: usize, time: u32) {
        let side = self.sink[i]; let (mut best, mut near) = (NONE, u32::MAX);
        for d in 0..8 {
            let j0 = self.to(i, d); if (if side { self.cap[i][d] } else { self.cap[j0][d ^ 1] }) == 0 || self.up[j0] == NONE || self.sink[j0] != side { continue; }
            let (mut j, mut deep) = (j0, 0u32);
            let ok = loop { if self.seen[j] == time { deep += self.deep[j]; break true; } deep += 1; match self.up[j] { ROOT => { self.seen[j] = time; self.deep[j] = 1; break true; } LOST | NONE => break false, p => j = self.to(j, p as usize) } };
            if !ok { continue; } if deep < near { near = deep; best = d as u8; }
            let mut j = j0; while self.seen[j] != time { self.seen[j] = time; self.deep[j] = deep; deep -= 1; j = self.to(j, self.up[j] as usize); }
        }
        if best != NONE { self.up[i] = best; self.seen[i] = time; self.deep[i] = near + 1; return; }
        self.up[i] = NONE;
        for d in 0..8 { let j = self.to(i, d); if self.up[j] == NONE || self.sink[j] != side { continue; } if (if side { self.cap[i][d] } else { self.cap[j][d ^ 1] }) > 0 { self.wake(j); } if self.up[j] == (d ^ 1) as u8 { self.up[j] = LOST; self.lost.push_back(j as u32); } }
    }
}

const OUT: u8 = 0; const MAYBE_OUT: u8 = 1; const MAYBE_IN: u8 = 2; const IN: u8 = 3;
/// Splits a picture in two, starting from a guess for each pixel.
fn cut(f: &[V], w: usize, h: usize, guess: &[u8], lean: &(dyn Fn(usize) -> f32 + Sync), rounds: usize) -> Vec<bool> {
    let mut inside: Vec<bool> = guess.iter().map(|g| *g >= MAYBE_IN).collect(); let dirs = [(1isize, 0isize), (0, 1), (1, 1), (1, -1)]; let ids = [0usize, 2, 4, 6];
    let edges = |x: usize, y: usize| dirs.iter().zip(ids).filter_map(move |((dx, dy), d)| { let (a, b) = (x as isize + dx, y as isize + dy); (a < w as isize && b >= 0 && b < h as isize).then(|| (b as usize * w + a as usize, d)) });
    let (mut sum, mut n) = (0f64, 0f64); for y in 0..h { for x in 0..w { for (j, _) in edges(x, y) { sum += gap(&f[y * w + x], &f[j]) as f64; n += 1.; } } } let beta = 1. / (2. * sum / n.max(1.)).max(1e-6) as f32;
    for _ in 0..rounds {
        let pick = |want: bool| -> Vec<V> { f.iter().zip(&inside).filter(|(_, i)| **i == want).map(|(p, _)| *p).collect() }; let (a, b) = (pick(true), pick(false)); if a.len() < 8 || b.len() < 8 { break; }
        let (a, b) = (Colors::learn(&a, 5), Colors::learn(&b, 5)); let fit: Vec<f32> = f.par_iter().map(|p| b.miss(p) - a.miss(p)).collect();
        let mut net = Net::new(w, h); let at = |i: usize| (i / w + 1) * (w + 2) + i % w + 1;
        for i in 0..w * h {
            net.own[at(i)] = match guess[i] { OUT => -1_000_000, IN => 1_000_000, _ => ((fit[i].clamp(-9., 9.) + lean(i)) * 16.) as i32 };
            for (j, d) in edges(i % w, i / w) { let c = ((46. * (-beta * gap(&f[i], &f[j])).exp() + 1.5) * if d >= 4 { 0.707 } else { 1. } * 16.) as i32; net.cap[at(i)][d] = c; net.cap[at(j)][d ^ 1] = c; }
        }
        net.run(); let next: Vec<bool> = (0..w * h).map(|i| { let i = at(i); net.up[i] != NONE && !net.sink[i] }).collect();
        let same = next == inside; inside = next; if same { break; }
    }
    inside
}

/* ---------- small helpers ---------- */
/// Joined-up areas where `on` equals `want`: a number for each pixel (0 is none) and the size of each.
fn islands(on: &[bool], want: bool, w: usize, h: usize) -> (Vec<u32>, Vec<usize>) {
    let (mut id, mut size, mut stack) = (vec![0u32; w * h], vec![0usize], vec![]);
    for s in 0..w * h { if on[s] != want || id[s] != 0 { continue; } let k = size.len() as u32; size.push(0); id[s] = k; stack.push(s);
        while let Some(i) = stack.pop() { size[k as usize] += 1; let (x, y) = (i % w, i / w); let mut go = |j: usize| if on[j] == want && id[j] == 0 { id[j] = k; stack.push(j); }; if x > 0 { go(i - 1); } if x + 1 < w { go(i + 1); } if y > 0 { go(i - w); } if y + 1 < h { go(i + w); } } }
    (id, size)
}
fn fill_holes(on: &mut [bool], w: usize, h: usize, most: usize) {
    let (id, size) = islands(on, false, w, h); let mut open = vec![false; size.len()];
    for x in 0..w { open[id[x] as usize] = true; open[id[(h - 1) * w + x] as usize] = true; } for y in 0..h { open[id[y * w] as usize] = true; open[id[y * w + w - 1] as usize] = true; }
    for i in 0..w * h { let k = id[i] as usize; if k > 0 && !open[k] && size[k] <= most { on[i] = true; } }
}
fn grow(on: &[bool], w: usize, h: usize, r: usize, want: bool) -> Vec<bool> {
    let line = |src: &[bool], n: usize, m: usize, step: usize, next: usize| { let mut out = src.to_vec(); for k in 0..m { for i in 0..n { if (i.saturating_sub(r)..=(i + r).min(n - 1)).any(|j| src[k * next + j * step] == want) { out[k * next + i * step] = want; } } } out };
    let a = line(on, w, h, 1, w); line(&a, h, w, w, 1)
}
fn cropped(p: &Rgba, a: Area) -> Rgba { let mut px = Vec::with_capacity(a.w * a.h * 4); for y in a.y..a.y + a.h { let i = (y * p.w + a.x) * 4; px.extend_from_slice(&p.px[i..i + a.w * 4]); } Rgba { w: a.w, h: a.h, px } }
/// Puts a small answer back onto the photo, letting the photo's own edges decide where each pixel belongs.
fn place(full: &Rgba, a: Area, big: &Rgba, tone: &Spread, f: &[V], on: &[bool], w: usize, h: usize) -> Gray {
    let mut out = Gray { w: full.w, h: full.h, px: vec![0; full.w * full.h] }; let (kx, ky) = (w as f32 / a.w as f32, h as f32 / a.h as f32);
    out.px.par_chunks_mut(full.w).enumerate().skip(a.y).take(a.h).for_each(|(y, row)| { let y = y - a.y; let v = (y as f32 + 0.5) * ky - 0.5; for x in 0..a.w {
        let u = (x as f32 + 0.5) * kx - 0.5; let (cx, cy) = (u.round() as isize, v.round() as isize); let (mut yes, mut all) = (0, 0);
        for j in cy - 1..=cy + 1 { for i in cx - 1..=cx + 1 { if i >= 0 && j >= 0 && (i as usize) < w && (j as usize) < h { all += 1; yes += on[j as usize * w + i as usize] as i32; } } }
        row[a.x + x] = if yes == 0 { 0 } else if yes == all { 255 } else {
            let c = tone.get(&big.px[(y * a.w + x) * 4..]); let (mut s, mut t) = (0f32, 1e-9f32);
            for j in cy - 2..=cy + 2 { for i in cx - 2..=cx + 2 { if i >= 0 && j >= 0 && (i as usize) < w && (j as usize) < h { let k = j as usize * w + i as usize; let q = (-((i as f32 - u).powi(2) + (j as f32 - v).powi(2)) / 1.6 - gap(&c, &f[k]) / 0.006).exp(); t += q; if on[k] { s += q; } } } }
            let m = ((s / t - 0.25) / 0.5).clamp(0., 1.); (m * m * (3. - 2. * m) * 255.) as u8
        };
    } });
    out
}

/// How much of an edge you have to cross to get to each pixel from the starting ones. A sky that slowly fades costs nothing; only a real edge does.
fn edge_cost(f: &[V], w: usize, h: usize, start: impl Fn(usize) -> bool) -> Vec<f32> {
    let step = |i: usize, j: usize| gap(&f[i], &f[j]).sqrt(); let mut all: Vec<f32> = (0..w * h).filter(|i| i % w + 1 < w).map(|i| step(i, i + 1)).collect(); all.sort_by(f32::total_cmp); let calm = (all[all.len() / 2] * 2.).clamp(0.009, 0.03);
    let mut far = vec![1e6f32; w * h]; let mut todo = std::collections::BinaryHeap::new(); for i in 0..w * h { if start(i) { far[i] = 0.; todo.push((std::cmp::Reverse(0u32), i)); } }
    while let Some((std::cmp::Reverse(d), i)) = todo.pop() { if d as f32 / 1e6 > far[i] + 2e-6 { continue; } let (x, y) = (i % w, i / w);
        let mut go = |j: usize| { let n = far[i] + (step(i, j) - calm).max(0.); if n < far[j] - 1e-6 { far[j] = n; todo.push((std::cmp::Reverse((n * 1e6) as u32), j)); } }; if x > 0 { go(i - 1); } if x + 1 < w { go(i + 1); } if y > 0 { go(i - w); } if y + 1 < h { go(i + w); } }
    far
}

/* ---------- find the main thing ---------- */
/// Places that look like a thing, best first: areas you can't reach from the edge of the photo without crossing a change in color.
fn blobs(p: &Rgba, most: f32) -> Vec<(f32, Area, Vec<bool>)> {
    let (w, h) = (p.w, p.h); let f = Spread::of(p, most).all(p); let mut far = edge_cost(&f, w, h, |i| { let (x, y) = (i % w, i / w); x == 0 || y == 0 || x == w - 1 || y == h - 1 });
    for v in &mut far { *v /= *v + 0.15; }
    let mut list: Vec<(f32, Area, Vec<bool>)> = vec![];
    for cutoff in [0.03, 0.06, 0.1, 0.2, 0.4, 0.6] {
        let on: Vec<bool> = far.iter().map(|v| *v > cutoff).collect(); let r = (w.max(h) / 200).max(1); let on = grow(&grow(&on, w, h, r, true), w, h, r, false); let (id, size) = islands(&on, true, w, h);
        for k in 1..size.len() {
            let share = size[k] as f32 / (w * h) as f32; if !(0.0012..0.6).contains(&share) { continue; }
            let (mut x0, mut y0, mut x1, mut y1, mut sx, mut sy, mut sum, mut rim) = (w, h, 0, 0, 0f32, 0f32, 0f32, 0f32); let mine: Vec<bool> = id.iter().map(|v| *v == k as u32).collect();
            for i in 0..w * h { if mine[i] { let (x, y) = (i % w, i / w); x0 = x0.min(x); x1 = x1.max(x); y0 = y0.min(y); y1 = y1.max(y); sx += x as f32; sy += y as f32; sum += far[i]; if x < 3 || y < 3 || x + 3 >= w || y + 3 >= h { rim += 1.; } } }
            let n = size[k] as f32; let (cx, cy) = (sx / n / w as f32 - 0.5, sy / n / h as f32 - 0.5); let middle = (-(cx * cx + cy * cy) / 0.09).exp();
            list.push(((sum / n) * share.powf(0.3) * (0.15 + middle) * (1. - (rim / n.sqrt() * 0.6).min(0.85)) * if x1 - x0 > w * 85 / 100 { 0.25 } else { 1. }, Area { x: x0, y: y0, w: x1 - x0 + 1, h: y1 - y0 + 1 }, mine));
        }
    }
    list
}
fn things(p: &Rgba) -> Vec<(Area, Vec<bool>)> {
    let w = p.w; let (mut list, keen) = rayon::join(|| blobs(p, 0.014), || blobs(p, 0.06));
    list.sort_by(|a, b| b.0.total_cmp(&a.0)); let count = |on: &[bool]| on.iter().filter(|v| **v).count();
    // The strongest part gives a thing away. Fainter parts joined to it, like white paint on a white sky, belong to it too.
    let mut by_size: Vec<(usize, Area, &Vec<bool>, usize)> = list.iter().map(|v| (v, 21)).chain(keen.iter().map(|v| (v, 15))).map(|((_, b, o), k)| (count(o), *b, o, k)).collect(); by_size.sort_by_key(|v| v.0); let sides = |a: &Area| a.x < 2 || a.x + a.w + 2 > w;
    let whole = |a: Area, on: Vec<bool>| { let mut best = (count(&on), a, on);
        for (m, b, o, tall) in &by_size { let (n, c) = (best.0, best.1);
            let fits = *m > n && *m < n * 16 && b.w < w * 93 / 100 && (sides(&c) || !sides(b)) && (b.h * 10 <= c.h.max(c.w * 35 / 100) * tall || (*tall > 15 && b.h <= c.h * 5 / 2 && b.w <= c.w * 3 / 2));
            if fits && best.2.iter().zip(*o).filter(|(x, y)| **x && **y).count() * 10 > n * 8 { best = (*m, *b, (*o).clone()); } } (best.1, best.2) };
    let mut out: Vec<(Area, Vec<bool>)> = vec![]; let best = list.first().map_or(0., |l| l.0);
    for (s, a, on) in list.iter().cloned() { if s < best * 0.12 || out.len() == 5 { break; } let (a, on) = whole(a, on); let n = on.iter().filter(|v| **v).count();
        if out.iter().all(|(_, o)| { let both = o.iter().zip(&on).filter(|(a, b)| **a && **b).count(); let m = o.iter().filter(|v| **v).count(); (both as f32) < 0.5 * n.min(m) as f32 }) { out.push((a, on)); } }
    out
}
/// Marks the main thing in the photo. `turn` 0 is the best guess, 1 the next one, and so on. Also says how many there are.
pub fn find(photo: &Rgba, turn: usize) -> Option<(Gray, usize)> {
    let small = shrink(photo, 320); let list = things(&small); let (b, seed) = list.get(turn % list.len().max(1))?; let k = photo.w as f32 / small.w as f32;
    let (mx, my) = ((b.w as f32 * 0.14).max(6.), (b.h as f32 * 0.22).max(6.)); let x = ((b.x as f32 - mx) * k).max(0.) as usize; let y = ((b.y as f32 - my) * k).max(0.) as usize;
    let a = Area { x, y, w: (((b.x + b.w) as f32 + mx) * k).min(photo.w as f32) as usize - x, h: (((b.y + b.h) as f32 + my) * k).min(photo.h as f32) as usize - y };
    let big = cropped(photo, a); let s = shrink(&big, 440); let tone = Spread::of(&s, 0.06); let f = tone.all(&s); let (w, h) = (s.w, s.h);
    let start: Vec<bool> = (0..w * h).map(|i| { let u = ((a.x as f32 + (i % w) as f32 / w as f32 * a.w as f32) / k) as usize; let v = ((a.y as f32 + (i / w) as f32 / h as f32 * a.h as f32) / k) as usize; seed[v.min(small.h - 1) * small.w + u.min(small.w - 1)] }).collect();
    let near = grow(&start, w, h, w.max(h) / 14, true); let guess: Vec<u8> = (0..w * h).map(|i| if start[i] { MAYBE_IN } else if near[i] { MAYBE_OUT } else { OUT }).collect();
    let mut on = cut(&f, w, h, &guess, &|i| if guess[i] == MAYBE_IN { 1. } else { -1. }, 4); if !on.iter().any(|v| *v) { on = start.clone(); }
    let (id, size) = islands(&on, true, w, h); let mut hit = vec![0usize; size.len()]; for i in 0..w * h { if start[i] { hit[id[i] as usize] += 1; } } hit[0] = 0; let most = *hit.iter().max().unwrap();
    on.iter_mut().zip(&id).for_each(|(o, i)| { let k = *i as usize; *o = k > 0 && hit[k] * 25 >= most && hit[k] * 3 >= size[k]; }); let n = on.iter().filter(|v| **v).count(); fill_holes(&mut on, w, h, n / 60);
    Some((place(photo, a, &big, &tone, &f, &on, w, h), list.len()))
}

/* ---------- hidden parts ---------- */
/// The photo in very strong contrast, worked out separately for each area, so a white plane shows up in a white sky.
pub fn reveal(p: &Rgba) -> Rgba {
    const N: usize = 1024; let (w, h) = (p.w, p.h); let (tx, ty) = (w.div_ceil(w.max(h).div_ceil(9)).max(1), h.div_ceil(w.max(h).div_ceil(9)).max(1)); let (tw, th) = (w as f32 / tx as f32, h as f32 / ty as f32);
    let parts: Vec<Vec<u8>> = (0..3usize).into_par_iter().map(|k| {
        let mut f: Vec<f32> = p.px.chunks_exact(4).map(|q| q[k] as f32).collect(); crate::engine::box_blur(w, h, &mut f, 1, 2); // takes the grain off and leaves in-between shades
        let bin = |v: f32| ((v / 255. * (N - 1) as f32 + 0.5) as usize).min(N - 1);
        let maps: Vec<Vec<f32>> = (0..tx * ty).map(|t| { let (x0, y0) = ((t % tx) as f32 * tw, (t / tx) as f32 * th); let mut hist = vec![0f32; N]; let mut n = 0.;
            for y in y0 as usize..((y0 + th) as usize).min(h) { for x in x0 as usize..((x0 + tw) as usize).min(w) { hist[bin(f[y * w + x])] += 1.; n += 1.; } }
            // Every shade that is really there gets its own share, however close together they are. The small floor keeps a plain sky from turning into stripes.
            let floor = n * 0.02 / N as f32; let share: Vec<f32> = hist.iter().map(|v| v.min(n * 0.02) + floor).collect(); let all: f32 = share.iter().sum(); let mut sum = 0.; share.iter().map(|s| { sum += s; (sum - s / 2.) / all }).collect() }).collect();
        (0..w * h).map(|i| { let (x, y) = ((((i % w) as f32 + 0.5) / tw - 0.5).clamp(0., (tx - 1) as f32), (((i / w) as f32 + 0.5) / th - 0.5).clamp(0., (ty - 1) as f32)); let (x0, y0) = (x as usize, y as usize); let (x1, y1) = ((x0 + 1).min(tx - 1), (y0 + 1).min(ty - 1)); let (a, b, v) = (x - x0 as f32, y - y0 as f32, bin(f[i]));
            let at = |x: usize, y: usize| maps[y * tx + x][v]; (((at(x0, y0) * (1. - a) + at(x1, y0) * a) * (1. - b) + (at(x0, y1) * (1. - a) + at(x1, y1) * a) * b) * 255.) as u8 }).collect()
    }).collect();
    let mut out = Rgba { w, h, px: vec![255; w * h * 4] }; for (i, o) in out.px.chunks_exact_mut(4).enumerate() { for k in 0..3 { o[k] = parts[k][i]; } } out
}

/// The same picture with calmer colors, for looking at.
pub fn calm(p: &Rgba) -> Vec<u8> { p.px.chunks_exact(4).flat_map(|q| { let l = (q[0] as f32 + q[1] as f32 + q[2] as f32) / 3.; [0, 1, 2, 3].map(|k| if k == 3 { 255 } else { (l + (q[k] as f32 - l) * 0.25) as u8 }) }).collect() }

/* ---------- smart brush ---------- */
/// Marks what the stroke is on, up to its edges. It reaches a little past the brush, so big things take a few strokes.
pub fn brush(photo: &Rgba, pts: &[[f32; 2]], width: f32) -> Option<Gray> {
    let long = photo.w.max(photo.h) as f32; let r = (width * long / 2.).max(3.); let reach = r * 2.6 + long * 0.012; let p: Vec<[f32; 2]> = pts.iter().map(|q| [q[0] * photo.w as f32, q[1] * photo.h as f32]).collect(); if p.is_empty() { return None; }
    let ends = |k: usize, n: usize| { let lo = p.iter().map(|q| q[k]).fold(f32::MAX, f32::min) - reach - 3.; let hi = p.iter().map(|q| q[k]).fold(f32::MIN, f32::max) + reach + 3.; (lo.clamp(0., n as f32) as usize, hi.clamp(0., n as f32) as usize) };
    let ((x0, x1), (y0, y1)) = (ends(0, photo.w), ends(1, photo.h)); if x1 < x0 + 8 || y1 < y0 + 8 { return None; }
    let a = Area { x: x0, y: y0, w: x1 - x0, h: y1 - y0 }; let big = cropped(photo, a); let s = shrink(&big, 420); let tone = Spread::of(&s, 0.06); let f = tone.all(&s); let (w, h) = (s.w, s.h); let k = w as f32 / a.w as f32;
    // how far every pixel is from the stroke
    let q: Vec<[f32; 2]> = p.iter().map(|q| [(q[0] - x0 as f32) * k, (q[1] - y0 as f32) * k]).collect(); let mut line = vec![q[0]]; for v in &q { let l = line[line.len() - 1]; if (v[0] - l[0]).hypot(v[1] - l[1]) > 1.5 { line.push(*v); } } if line.len() == 1 { line.push([line[0][0] + 0.01, line[0][1]]); }
    let mut away = vec![f32::MAX; w * h]; let lim = reach * k + 1.;
    for e in line.windows(2) { let (u, v) = (e[0], e[1]); let d = [v[0] - u[0], v[1] - u[1]]; let dd = (d[0] * d[0] + d[1] * d[1]).max(1e-6);
        for y in (u[1].min(v[1]) - lim).max(0.) as usize..((u[1].max(v[1]) + lim).max(0.) as usize).min(h) { for x in (u[0].min(v[0]) - lim).max(0.) as usize..((u[0].max(v[0]) + lim).max(0.) as usize).min(w) { let (px, py) = (x as f32 - u[0], y as f32 - u[1]); let t = ((px * d[0] + py * d[1]) / dd).clamp(0., 1.); let z = (px - d[0] * t).hypot(py - d[1] * t); let c = &mut away[y * w + x]; if z < *c { *c = z; } } } }
    let (core, brush, far) = ((r * k * 0.3).max(1.), r * k, reach * k); let seed: Vec<V> = f.iter().zip(&away).filter(|(_, d)| **d <= core).map(|(p, _)| *p).collect(); if seed.is_empty() { return None; } let mine = Colors::learn(&seed, 4);
    let like = |p: &V| mine.0.iter().map(|(_, m, v)| (0..3).map(|j| (p[j] - m[j]).powi(2) / (v[j] + 1e-4)).sum::<f32>()).fold(f32::MAX, f32::min) < 7.;
    // Close to the stroke it is keen, further out it needs better proof.
    let (from_in, from_out) = rayon::join(|| edge_cost(&f, w, h, |i| away[i] <= core), || edge_cost(&f, w, h, |i| away[i] > far));
    let lean = |i: usize| ((from_out[i] - from_in[i]) * 60.).clamp(-7., 4.) + if away[i] <= brush { 1. - away[i] / brush } else { -3.5 * (away[i] - brush) / (far - brush) };
    let guess: Vec<u8> = f.iter().zip(&away).map(|(p, d)| if *d <= core { IN } else if *d > far { OUT } else if like(p) { MAYBE_IN } else { MAYBE_OUT }).collect();
    // Outside the brush's reach nothing gets marked, but it may still be the same thing, so it must not teach the "outside" colors.
    let teach: Vec<bool> = guess.iter().zip(&f).map(|(g, p)| *g < MAYBE_IN && !like(p)).collect(); let other = teach.iter().filter(|v| **v).count();
    let mut on: Vec<bool> = if other * 50 < w * h { away.iter().map(|d| *d <= brush).collect() } else {
        let mut g2 = guess.clone(); for i in 0..w * h { if guess[i] == OUT && like(&f[i]) { g2[i] = MAYBE_IN; } } let mut c = cut(&f, w, h, &g2, &lean, 3); for i in 0..w * h { if away[i] > far { c[i] = false; } } c };
    let (id, size) = islands(&on, true, w, h); let mut touch = vec![false; size.len()]; for i in 0..w * h { if away[i] <= core { touch[id[i] as usize] = true; } } touch[0] = false; on.iter_mut().zip(&id).for_each(|(o, i)| *o = touch[*i as usize]);
    let n = on.iter().filter(|v| **v).count(); fill_holes(&mut on, w, h, n / 12); Some(place(photo, a, &big, &tone, &f, &on, w, h))
}

/// Packs a mark for the window: a value, then how many pixels in a row have it (2 bytes).
pub fn pack(m: &Gray) -> Vec<u8> { let (mut out, mut i) = (vec![], 0); while i < m.px.len() { let v = m.px[i]; let mut n = 1; while n < 65535 && i + n < m.px.len() && m.px[i + n] == v { n += 1; } out.push(v); out.extend((n as u16).to_le_bytes()); i += n; } out }

#[cfg(test)]
mod tests {
    use super::*;
    /// A pale plane on a pale sky, with grass along the bottom.
    fn scene() -> (Rgba, Vec<bool>) {
        let (w, h) = (900, 600); let (mut p, mut truth) = (Rgba { w, h, px: vec![255; w * h * 4] }, vec![false; w * h]);
        for y in 0..h { for x in 0..w { let (u, v) = (x as f32 - 430., y as f32 - 280.); let body = (u / 230.).powi(2) + (v / 38.).powi(2) < 1.; let tail = u > 130. && u < 215. && v < 0. && v > -110. && u - 130. > -v * 0.5; let n = (((x as u32).wrapping_mul(73856093) ^ (y as u32).wrapping_mul(19349663)).wrapping_mul(2654435761) >> 29 == 0) as i32; // about the grain measured in real skies
            let c: [i32; 3] = if tail { [30, 70, 165] } else if body { if v > 12. { [30, 60, 150] } else { [252, 252, 252] } } else if y > 520 { [90 + n * 9, 120 + n * 9, 60] } else { [226, 238 + n, 247] };
            truth[y * w + x] = body || tail; for k in 0..3 { p.px[(y * w + x) * 4 + k] = (c[k] + n).clamp(0, 255) as u8; } } }
        (p, truth)
    }
    fn overlap(m: &Gray, t: &[bool]) -> f32 { let (mut a, mut b) = (0., 0.); for (m, t) in m.px.iter().zip(t) { let m = *m > 127; if m && *t { a += 1.; } if m || *t { b += 1.; } } a / b }
    #[test] fn finds_the_plane() { let (p, t) = scene(); let (m, n) = find(&p, 0).unwrap(); let o = overlap(&m, &t); println!("overlap {o:.3}, {n} things"); assert!(o > 0.95); }
    #[test] fn hidden_parts_show_up() { // two shades off white, on plain white
        let (w, h) = (900, 600); let mut p = Rgba { w, h, px: vec![255; w * h * 4] }; for y in 250..350 { for x in 300..600 { for k in 0..3 { p.px[(y * w + x) * 4 + k] = 253; } } }
        let r = reveal(&p); let at = |x: usize, y: usize| r.px[(y * w + x) * 4] as i32; println!("{} {}", at(450, 300), at(450, 200)); assert!(at(450, 200) - at(450, 300) > 60);
        let m = brush(&r, &[[0.4, 0.5], [0.6, 0.5]], 0.05).unwrap(); assert!(m.px[300 * w + 450] == 255 && m.px[200 * w + 450] == 0); }
    #[test] fn nothing_to_find() { assert!(find(&Rgba { w: 300, h: 200, px: vec![180; 240000] }, 0).is_none()); }
    #[test] fn brush_stops_at_edges() {
        let (p, t) = scene(); let m = brush(&p, &[[0.28, 0.45], [0.4, 0.45], [0.6, 0.45]], 0.05).unwrap(); let out = m.px.iter().zip(&t).filter(|(m, t)| **m > 127 && !**t).count(); let on = m.px.iter().filter(|m| **m > 127).count(); println!("marked {on}, spilled {out}"); assert!(on > 6000 && out * 50 < on);
        assert!(brush(&p, &[[0.5, 0.1]], 0.05).is_some()); assert!(brush(&p, &[[0.999, 0.999]], 0.01).is_some()); assert!(brush(&p, &[], 0.05).is_none());
    }
    #[test] fn packing_keeps_every_pixel() { let (p, _) = scene(); let m = find(&p, 0).unwrap().0; let b = pack(&m); println!("{} KB", b.len() / 1000); let mut o = vec![]; for r in b.chunks(3) { o.extend(std::iter::repeat_n(r[0], u16::from_le_bytes([r[1], r[2]]) as usize)); } assert!(o == m.px); }
}
