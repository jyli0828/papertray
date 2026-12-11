// Content-aware fill (multi-scale PatchMatch): the same algorithm as umAlgoFactory() in js/inpaint.js, giving the
// same pixels for the same random numbers. Values are kept in f32 (the JavaScript's Float32Array) and computed in f64
// (JavaScript numbers); random numbers come from mulberry32(seed) where the JavaScript calls Math.random.
//
// Memory, for an area of N pixels (the JavaScript holds about 70 bytes per pixel at the full-size level):
// - the full-size level is read straight from the RGBA pixels, not copied to an f32 picture first;
// - what is kept per pixel of the padded picture is its colour (12 bytes), three flags and the index of its target;
//   the match, its distance and the vote sums are kept only for the target pixels (the marked area and a 3 px rim);
// - a coarser level is let go of as soon as the next finer one has been solved.

struct Rng(u32);
impl Rng {
    #[inline]
    fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x6D2B79F5);
        let mut t = self.0;
        t = (t ^ (t >> 15)).wrapping_mul(t | 1);
        t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(t | 61));
        ((t ^ (t >> 14)) as f64) / 4294967296.0
    }
}

/* Math.round */
#[inline]
fn js_round(x: f64) -> i64 { (x + 0.5).floor() as i64 }

/* Fills the hole by spreading the colours around it inwards, ring by ring (the coarsest level's start). */
fn diffuse_fill(img: &mut [f32], hole: &[u8], w: usize, h: usize) {
    let n = w * h;
    const R: i32 = 4;
    let mut known: Vec<u8> = hole.iter().map(|&v| (v == 0) as u8).collect();
    let mut offs: Vec<(i32, i32, f64)> = Vec::new();
    for dy in -R..=R { for dx in -R..=R { let d2 = dx * dx + dy * dy; if d2 != 0 && d2 <= R * R { offs.push((dx, dy, 1.0 / d2 as f64)); } } }
    let mut queued = vec![0u8; n];
    let mut layer: Vec<usize> = Vec::new();
    for i in 0..n {
        if hole[i] == 0 { continue; }
        let x = i % w; let y = i / w;
        if (x > 0 && known[i - 1] != 0) || (x < w - 1 && known[i + 1] != 0) || (y > 0 && known[i - w] != 0) || (y < h - 1 && known[i + w] != 0) {
            layer.push(i); queued[i] = 1;
        }
    }
    if layer.is_empty() {
        for i in 0..n { if hole[i] != 0 { img[i * 3] = 128.0; img[i * 3 + 1] = 128.0; img[i * 3 + 2] = 128.0; } }
        return;
    }
    while !layer.is_empty() {
        let mut vals = vec![0f32; layer.len() * 3];
        for (k, &i) in layer.iter().enumerate() {
            let x = (i % w) as i32; let y = (i / w) as i32;
            let (mut sw, mut s0, mut s1, mut s2) = (0f64, 0f64, 0f64, 0f64);
            for &(dx, dy, wt) in &offs {
                let nx = x + dx; let ny = y + dy;
                if nx < 0 || ny < 0 || nx >= w as i32 || ny >= h as i32 { continue; }
                let j = ny as usize * w + nx as usize; if known[j] == 0 { continue; }
                sw += wt; s0 += wt * img[j * 3] as f64; s1 += wt * img[j * 3 + 1] as f64; s2 += wt * img[j * 3 + 2] as f64;
            }
            if sw != 0.0 { vals[k * 3] = (s0 / sw) as f32; vals[k * 3 + 1] = (s1 / sw) as f32; vals[k * 3 + 2] = (s2 / sw) as f32; }
        }
        let mut next: Vec<usize> = Vec::new();
        for (k, &i) in layer.iter().enumerate() { img[i * 3] = vals[k * 3]; img[i * 3 + 1] = vals[k * 3 + 1]; img[i * 3 + 2] = vals[k * 3 + 2]; known[i] = 1; }
        for &i in &layer {
            let x = i % w; let y = i / w;
            let mut push = |j: usize| { if hole[j] != 0 && known[j] == 0 && queued[j] == 0 { queued[j] = 1; next.push(j); } };
            if x > 0 { push(i - 1); } if x < w - 1 { push(i + 1); } if y > 0 { push(i - w); } if y < h - 1 { push(i + w); }
        }
        layer = next;
    }
}

struct Level { img: Vec<f32>, hole: Vec<u8>, w: usize, h: usize }

/* Where one level's pixels are read from and its filled pixels written to: an f32 picture of its own (the coarser
   levels), or, at full size, the RGBA pixels themselves with the marked pixels taken from the coarser level until
   they are filled. */
enum Pixels<'a> {
    Own(&'a mut [f32]),
    Full { px: &'a mut [u8], coarse: &'a Level },
}
impl<'a> Pixels<'a> {
    #[inline]
    fn get(&self, i: usize, w: usize, hole: &[u8]) -> [f32; 3] {
        match self {
            Pixels::Own(img) => [img[i * 3], img[i * 3 + 1], img[i * 3 + 2]],
            Pixels::Full { px, coarse } => {
                if hole[i] != 0 {
                    let (x, y) = (i % w, i / w);
                    let ci = (coarse.h - 1).min(y >> 1) * coarse.w + (coarse.w - 1).min(x >> 1);
                    [coarse.img[ci * 3], coarse.img[ci * 3 + 1], coarse.img[ci * 3 + 2]]
                } else { [px[i * 4] as f32, px[i * 4 + 1] as f32, px[i * 4 + 2] as f32] }
            }
        }
    }
    #[inline]
    fn set(&mut self, i: usize, v: [f32; 3]) {
        match self {
            Pixels::Own(img) => { img[i * 3] = v[0]; img[i * 3 + 1] = v[1]; img[i * 3 + 2] = v[2]; }
            // as a Uint8ClampedArray stores a number: clamped, rounded half to even
            Pixels::Full { px, .. } => { for c in 0..3 { px[i * 4 + c] = (v[c] as f64).clamp(0.0, 255.0).round_ties_even() as u8; } }
        }
    }
}

const NONE: u32 = u32::MAX;
/* What a pixel of the padded picture is: an ordinary one, a marked one (being filled), or, at full size, a border copy
   of a marked one (it keeps the value the marked pixel had at the start, as in the JavaScript). */
const PLAIN: u8 = 0; const HOLE: u8 = 1; const EDGE: u8 = 2;

/* The padded picture of one level. A coarser level keeps every pixel as f32. At full size the pixels that are not
   marked are whole numbers (the photo's own), so they are kept as bytes: a quarter of the memory. The marked ones
   (by their target index) and the few border copies of marked ones are kept as f32. */
trait Pad {
    /* A pixel of a source patch: never marked, never a border copy. */
    fn src(&self, i: usize) -> [f64; 3];
    /* Any pixel. */
    fn any(&self, i: usize, kind: u8, tidx: &[u32]) -> [f64; 3];
    fn hole(&self, i: usize, ti: usize) -> [f32; 3];
    fn set_hole(&mut self, i: usize, ti: usize, v: [f32; 3]);
}
struct PadF32(Vec<f32>);
impl Pad for PadF32 {
    #[inline(always)]
    fn src(&self, i: usize) -> [f64; 3] { unsafe { let v = &self.0; [*v.get_unchecked(i * 3) as f64, *v.get_unchecked(i * 3 + 1) as f64, *v.get_unchecked(i * 3 + 2) as f64] } }
    #[inline(always)]
    fn any(&self, i: usize, _kind: u8, _tidx: &[u32]) -> [f64; 3] { self.src(i) }
    #[inline(always)]
    fn hole(&self, i: usize, _ti: usize) -> [f32; 3] { [self.0[i * 3], self.0[i * 3 + 1], self.0[i * 3 + 2]] }
    #[inline(always)]
    fn set_hole(&mut self, i: usize, _ti: usize, v: [f32; 3]) { self.0[i * 3] = v[0]; self.0[i * 3 + 1] = v[1]; self.0[i * 3 + 2] = v[2]; }
}
struct PadU8 { rgb: Vec<u8>, hv: Vec<f32>, edge: Vec<(u32, [f32; 3])> }
impl Pad for PadU8 {
    #[inline(always)]
    fn src(&self, i: usize) -> [f64; 3] { unsafe { let v = &self.rgb; [*v.get_unchecked(i * 3) as f64, *v.get_unchecked(i * 3 + 1) as f64, *v.get_unchecked(i * 3 + 2) as f64] } }
    #[inline(always)]
    fn any(&self, i: usize, kind: u8, tidx: &[u32]) -> [f64; 3] {
        match kind {
            PLAIN => self.src(i),
            HOLE => { let t = unsafe { *tidx.get_unchecked(i) } as usize * 3; unsafe { let v = &self.hv; [*v.get_unchecked(t) as f64, *v.get_unchecked(t + 1) as f64, *v.get_unchecked(t + 2) as f64] } }
            _ => { let k = self.edge.binary_search_by_key(&(i as u32), |e| e.0).unwrap(); let v = self.edge[k].1; [v[0] as f64, v[1] as f64, v[2] as f64] }
        }
    }
    #[inline(always)]
    fn hole(&self, _i: usize, ti: usize) -> [f32; 3] { [self.hv[ti * 3], self.hv[ti * 3 + 1], self.hv[ti * 3 + 2]] }
    #[inline(always)]
    fn set_hole(&mut self, _i: usize, ti: usize, v: [f32; 3]) { self.hv[ti * 3] = v[0]; self.hv[ti * 3 + 1] = v[1]; self.hv[ti * 3 + 2] = v[2]; }
}

/* One level of PatchMatch (solveLevel() in js/inpaint.js). nnf_init: the coarser level's matches (wc × hc), or None;
   r_max: how far from the best match the random search looks at most. Gives this level's matches for the next finer level (an empty list when want_nnf is false), or None when there is
   nothing to copy from or nothing to fill; the filled pixels are written to pix. */
#[allow(clippy::too_many_arguments)]
fn solve_level(pix: &mut Pixels, hole: &[u8], w: usize, h: usize, nnf_init: Option<&[i32]>, wc: usize, hc: usize, r_max: usize,
               em: usize, pm_iters: usize, rng: &mut Rng, want_nnf: bool) -> Option<Vec<i32>> {
    let r: usize = 3; let wp = w + 2 * r; let hp = h + 2 * r; let np = wp * hp; let w1 = w + 1;
    // Targets: every pixel whose 7×7 patch touches the hole. Sources: patches wholly outside it and inside the picture,
    // counted per row (the k-th source, in reading order, is found from the counts when a random one is needed).
    let mut kind = vec![PLAIN; np]; let mut src_ok = vec![0u8; np];
    let mut tidx = vec![NONE; np]; // padded pixel → its place in tgt
    let mut tgt: Vec<u32> = Vec::new();
    let mut row_start = vec![0u32; hp + 1]; // sources before padded row y
    {
        let mut ii = vec![0i32; (w + 1) * (h + 1)];
        for y in 0..h { let mut row = 0i32; for x in 0..w { row += hole[y * w + x] as i32; ii[(y + 1) * w1 + x + 1] = ii[y * w1 + x + 1] + row; } }
        for y in 0..h { for x in 0..w {
            let p = (y + r) * wp + x + r;
            if hole[y * w + x] != 0 { kind[p] = HOLE; }
            let x0 = x.saturating_sub(r); let x1 = (x + r).min(w - 1); let y0 = y.saturating_sub(r); let y1 = (y + r).min(h - 1);
            let s = ii[(y1 + 1) * w1 + x1 + 1] - ii[y0 * w1 + x1 + 1] - ii[(y1 + 1) * w1 + x0] + ii[y0 * w1 + x0];
            if s > 0 { tidx[p] = tgt.len() as u32; tgt.push(p as u32); }
            else if x >= r && x < w.saturating_sub(r) && y >= r && y < h.saturating_sub(r) { src_ok[p] = 1; row_start[y + r + 1] += 1; }
        } }
    }
    for y in 0..hp { row_start[y + 1] += row_start[y]; }
    let nsrc = row_start[hp] as usize;
    if nsrc == 0 || tgt.is_empty() { return None; }
    let nth_src = |k: usize| -> usize {
        let y = row_start.partition_point(|&s| s as usize <= k) - 1;
        let mut left = k - row_start[y] as usize;
        for x in 0..wp { let p = y * wp + x; if src_ok[p] != 0 { if left == 0 { return p; } left -= 1; } }
        unreachable!()
    };
    let n = tgt.len();
    // The picture with a 3 px border repeating its edge, so every patch can be read without bounds checks.
    let full = matches!(pix, Pixels::Full { .. });
    let fill_f32 = |out: &mut [f32]| {
        for y in 0..hp {
            let sy = (y as isize - r as isize).clamp(0, h as isize - 1) as usize;
            for x in 0..wp {
                let sx = (x as isize - r as isize).clamp(0, w as isize - 1) as usize;
                let v = pix.get(sy * w + sx, w, hole); let t = (y * wp + x) * 3;
                out[t] = v[0]; out[t + 1] = v[1]; out[t + 2] = v[2];
            }
        }
    };
    if !full {
        let mut v = vec![0f32; np * 3]; fill_f32(&mut v);
        return run_level(PadF32(v), pix, &kind, &src_ok, &tidx, &tgt, n, nth_src, nsrc, w, h, wp, hp, r, nnf_init, wc, hc, r_max, em, pm_iters, rng, want_nnf);
    }
    let mut rgb = vec![0u8; np * 3]; let mut hv = vec![0f32; n * 3]; let mut edge: Vec<(u32, [f32; 3])> = Vec::new();
    for y in 0..hp {
        let sy = (y as isize - r as isize).clamp(0, h as isize - 1) as usize;
        for x in 0..wp {
            let sx = (x as isize - r as isize).clamp(0, w as isize - 1) as usize; let si = sy * w + sx; let p = y * wp + x;
            if hole[si] != 0 {
                let v = pix.get(si, w, hole);
                if kind[p] == HOLE { let t = tidx[p] as usize * 3; hv[t] = v[0]; hv[t + 1] = v[1]; hv[t + 2] = v[2]; }
                else { kind[p] = EDGE; edge.push((p as u32, v)); }
            } else if let Pixels::Full { px, .. } = pix { let t = p * 3; rgb[t] = px[si * 4]; rgb[t + 1] = px[si * 4 + 1]; rgb[t + 2] = px[si * 4 + 2]; }
        }
    }
    run_level(PadU8 { rgb, hv, edge }, pix, &kind, &src_ok, &tidx, &tgt, n, nth_src, nsrc, w, h, wp, hp, r, nnf_init, wc, hc, r_max, em, pm_iters, rng, want_nnf)
}

#[allow(clippy::too_many_arguments)]
fn run_level<P: Pad>(mut pad: P, pix: &mut Pixels, kind: &[u8], src_ok: &[u8], tidx: &[u32], tgt: &[u32], n: usize,
                     nth_src: impl Fn(usize) -> usize, nsrc: usize, w: usize, h: usize, wp: usize, hp: usize, r: usize,
                     nnf_init: Option<&[i32]>, wc: usize, hc: usize, r_max: usize, em: usize, pm_iters: usize, rng: &mut Rng, want_nnf: bool) -> Option<Vec<i32>> {
    let np = wp * hp;
    let mut offs: Vec<isize> = Vec::with_capacity(49);
    let ri = r as isize;
    for dy in -ri..=ri { for dx in -ri..=ri { offs.push(dy * wp as isize + dx); } }
    let kk = offs.len();
    // p and q are at least 3 px inside the padded picture, so every pixel of both patches is in it; q's patch is a
    // source, with nothing marked in it
    let dist = |pad: &P, p: usize, q: usize, bound: f64| -> f64 {
        let mut s = 0f64;
        for &o in &offs[..kk] {
            let pa = (p as isize + o) as usize; let qb = (q as isize + o) as usize;
            let k = unsafe { *kind.get_unchecked(pa) };
            let a = pad.any(pa, k, tidx); let b = pad.src(qb);
            let d0 = a[0] - b[0]; let d1 = a[1] - b[1]; let d2 = a[2] - b[2];
            s += (if k == HOLE { 0.3 } else { 1.0 }) * (d0 * d0 + d1 * d1 + d2 * d2);
            if s >= bound { return s; }
        }
        s
    };
    let mut nnf = vec![0i32; n]; let mut nd = vec![0f32; n]; // per target, in tgt order
    for (ti, &p) in tgt.iter().enumerate() {
        let p = p as usize;
        let mut q: i64 = -1;
        if let Some(init) = nnf_init {
            let x = (p % wp) as i64 - r as i64; let y = (p / wp) as i64 - r as i64;
            let cy = ((hc as i64 - 1).min(y >> 1)) as usize; let cx = ((wc as i64 - 1).min(x >> 1)) as usize;
            let cq = init[cy * wc + cx] as i64;
            if cq >= 0 {
                let qx = (cq % wc as i64) * 2 + (x & 1); let qy = (cq / wc as i64) * 2 + (y & 1);
                if qx < w as i64 && qy < h as i64 { let qq = ((qy + r as i64) * wp as i64 + qx + r as i64) as usize; if src_ok[qq] != 0 { q = qq as i64; } }
            }
        }
        nnf[ti] = if q < 0 { nth_src((rng.next() * nsrc as f64) as usize) as i32 } else { q as i32 };
    }
    let max_r = w.max(h).min(r_max); let npi = np as i64;
    for _e in 0..em {
        for ti in 0..n { nd[ti] = dist(&pad, tgt[ti] as usize, nnf[ti] as usize, f64::INFINITY) as f32; }
        for it in 0..pm_iters {
            let fwd = it % 2 == 0; let st: i64 = if fwd { 1 } else { -1 };
            for k in 0..n {
                let ti = if fwd { k } else { n - 1 - k };
                let p = tgt[ti] as usize;
                let mut best = nnf[ti] as i64; let mut bd = nd[ti] as f64;
                // propagation: the neighbour's match, shifted back by one
                for step in [st, st * wp as i64] {
                    let nt = tidx[(p as i64 - step) as usize];
                    if nt != NONE {
                        let q = nnf[nt as usize] as i64 + step;
                        if q >= 0 && q < npi && src_ok[q as usize] != 0 && q != best { let d = dist(&pad, p, q as usize, bd); if d < bd { bd = d; best = q; } }
                    }
                }
                // random search around the best match, in windows halving in size
                let bx = best % wp as i64; let by = best / wp as i64;
                let mut rad = max_r as i64;
                while rad >= 1 {
                    let qx = bx + js_round((rng.next() * 2.0 - 1.0) * rad as f64); let qy = by + js_round((rng.next() * 2.0 - 1.0) * rad as f64);
                    if !(qx < 0 || qy < 0 || qx >= wp as i64 || qy >= hp as i64) {
                        let q = qy * wp as i64 + qx;
                        if src_ok[q as usize] != 0 && q != best { let d = dist(&pad, p, q as usize, bd); if d < bd { bd = d; best = q; } }
                    }
                    rad >>= 1;
                }
                nnf[ti] = best as i32; nd[ti] = bd as f32;
            }
        }
        // voting: each hole pixel becomes the weighted mean of what the patches covering it copy there
        let mut mean = 0f64; for ti in 0..n { mean += nd[ti] as f64; } mean = mean / n as f64 + 1.0;
        let mut acc = vec![0f32; n * 3]; let mut ws = vec![0f32; n]; // per target (every hole pixel is a target)
        for ti in 0..n {
            let p = tgt[ti] as isize;
            let wt = (-(nd[ti] as f64) / (2.0 * mean)).exp() + 1e-6; let q = nnf[ti] as isize;
            for &o in &offs[..kk] {
                let t = (p + o) as usize; if kind[t] != HOLE { continue; }
                let tw = tidx[t] as usize; let a = tw * 3; let b = pad.src((q + o) as usize);
                acc[a] = (acc[a] as f64 + wt * b[0]) as f32; acc[a + 1] = (acc[a + 1] as f64 + wt * b[1]) as f32;
                acc[a + 2] = (acc[a + 2] as f64 + wt * b[2]) as f32; ws[tw] = (ws[tw] as f64 + wt) as f32;
            }
        }
        for ti in 0..n {
            let p = tgt[ti] as usize;
            if kind[p] == HOLE && ws[ti] > 0.0 { let b = ti * 3; let wsp = ws[ti] as f64;
                pad.set_hole(p, ti, [(acc[b] as f64 / wsp) as f32, (acc[b + 1] as f64 / wsp) as f32, (acc[b + 2] as f64 / wsp) as f32]); }
        }
    }
    for (ti, &p) in tgt.iter().enumerate() {
        let p = p as usize; if kind[p] != HOLE { continue; }
        let (x, y) = (p % wp - r, p / wp - r);
        pix.set(y * w + x, pad.hole(p, ti));
    }
    if !want_nnf { return Some(Vec::new()); }
    let mut out = vec![-1i32; w * h];
    for (ti, &p) in tgt.iter().enumerate() { let p = p as usize; let q = nnf[ti] as usize; out[(p / wp - r) * w + (p % wp - r)] = ((q / wp - r) * w + (q % wp - r)) as i32; }
    Some(out)
}

/* Half the size: a pixel is the mean of the unmarked pixels of its 2×2 block, and marked when 2 or more of them are. */
fn halve(get: impl Fn(usize) -> [f32; 3], hole: &[u8], w: usize, h: usize) -> Level {
    let w2 = (w + 1) / 2; let h2 = (h + 1) / 2;
    let mut img2 = vec![0f32; w2 * h2 * 3]; let mut hole2 = vec![0u8; w2 * h2];
    for y2 in 0..h2 { for x2 in 0..w2 {
        let (mut s0, mut s1, mut s2, mut c, mut hh) = (0f64, 0f64, 0f64, 0u32, 0u32);
        for dy in 0..2 { for dx in 0..2 {
            let x = 2 * x2 + dx; let y = 2 * y2 + dy; if x >= w || y >= h { continue; }
            let i = y * w + x;
            if hole[i] != 0 { hh += 1; } else { let v = get(i); s0 += v[0] as f64; s1 += v[1] as f64; s2 += v[2] as f64; c += 1; }
        } }
        let j = y2 * w2 + x2; hole2[j] = (hh >= 2) as u8;
        if c != 0 { img2[j * 3] = (s0 / c as f64) as f32; img2[j * 3 + 1] = (s1 / c as f64) as f32; img2[j * 3 + 2] = (s2 / c as f64) as f32; }
    } }
    Level { img: img2, hole: hole2, w: w2, h: h2 }
}

fn fill_region_impl(px: &mut [u8], mask: &[u8], w: usize, h: usize, seed: u32) {
    let mut rng = Rng(seed);
    let rgb = |px: &[u8], i: usize| [px[i * 4] as f32, px[i * 4 + 1] as f32, px[i * 4 + 2] as f32];
    // the coarser levels (up to six), finest first; the full-size one is px itself
    let mut levels: Vec<Level> = Vec::new();
    loop {
        if levels.len() >= 6 { break; }
        let (lw, lh, lhole) = match levels.last() { Some(l) => (l.w, l.h, &l.hole[..]), None => (w, h, mask) };
        if lw.min(lh) < 48 { break; }
        if lhole.iter().map(|&v| v as u64).sum::<u64>() < 64 { break; }
        let next = match levels.last() { Some(l) => halve(|i| [l.img[i * 3], l.img[i * 3 + 1], l.img[i * 3 + 2]], &l.hole, l.w, l.h), None => halve(|i| rgb(px, i), mask, w, h) };
        levels.push(next);
    }
    if levels.is_empty() { // a small picture or hole: one level, filled like the coarsest one
        let mut img: Vec<f32> = (0..w * h).flat_map(|i| rgb(px, i)).collect();
        diffuse_fill(&mut img, mask, w, h);
        let mut pix = Pixels::Own(&mut img);
        solve_level(&mut pix, mask, w, h, None, 0, 0, usize::MAX, 8, 6, &mut rng, false);
        let mut out = Pixels::Full { px: &mut *px, coarse: &Level { img: Vec::new(), hole: Vec::new(), w: 1, h: 1 } };
        for i in 0..w * h { if mask[i] != 0 { out.set(i, [img[i * 3], img[i * 3 + 1], img[i * 3 + 2]]); } }
        return;
    }
    let mut c = levels.pop().unwrap();
    diffuse_fill(&mut c.img, &c.hole, c.w, c.h);
    let mut nnf = solve_level(&mut Pixels::Own(&mut c.img), &c.hole, c.w, c.h, None, 0, 0, usize::MAX, 8, 6, &mut rng, true);
    while let Some(mut f) = levels.pop() {
        for y in 0..f.h { for x in 0..f.w {
            let i = y * f.w + x; if f.hole[i] == 0 { continue; }
            let ci = (c.h - 1).min(y >> 1) * c.w + (c.w - 1).min(x >> 1);
            f.img[i * 3] = c.img[ci * 3]; f.img[i * 3 + 1] = c.img[ci * 3 + 1]; f.img[i * 3 + 2] = c.img[ci * 3 + 2];
        } }
        nnf = solve_level(&mut Pixels::Own(&mut f.img), &f.hole, f.w, f.h, nnf.as_deref(), c.w, c.h, usize::MAX, 5, 4, &mut rng, true);
        if nnf.is_none() { diffuse_fill(&mut f.img, &f.hole, f.w, f.h); }
        c = f; // the coarser one goes
    }
    // Full size: two rounds, searching at most 16 px from the match (see fillRegion() in js/inpaint.js).
    let done = solve_level(&mut Pixels::Full { px: &mut *px, coarse: &c }, mask, w, h, nnf.as_deref(), c.w, c.h, 16, 2, 2, &mut rng, false);
    if done.is_none() { // nothing to copy from: the marked pixels are the coarser level's, spread inwards
        let mut img: Vec<f32> = { let p = Pixels::Full { px: &mut *px, coarse: &c }; (0..w * h).flat_map(|i| p.get(i, w, mask)).collect() };
        diffuse_fill(&mut img, mask, w, h);
        let mut out = Pixels::Full { px: &mut *px, coarse: &c };
        for i in 0..w * h { if mask[i] != 0 { out.set(i, [img[i * 3], img[i * 3 + 1], img[i * 3 + 2]]); } }
    }
}

/* The page puts the pixels and the mask in this module's memory (alloc), calls fill_region, reads the pixels back. */
#[no_mangle]
pub extern "C" fn alloc(n: usize) -> *mut u8 {
    let mut v: Vec<u8> = Vec::with_capacity(n.max(1));
    let p = v.as_mut_ptr(); std::mem::forget(v); p
}
#[no_mangle]
pub unsafe extern "C" fn dealloc(p: *mut u8, n: usize) { drop(Vec::from_raw_parts(p, 0, n.max(1))); }
/* px: RGBA, w × h; mask: 1 for each pixel to fill. Only the marked pixels of px change. */
#[no_mangle]
pub unsafe extern "C" fn fill_region(px: *mut u8, mask: *const u8, w: u32, h: u32, seed: u32) {
    let (w, h) = (w as usize, h as usize);
    let px = std::slice::from_raw_parts_mut(px, w * h * 4);
    let mask = std::slice::from_raw_parts(mask, w * h);
    fill_region_impl(px, mask, w, h, seed);
}
