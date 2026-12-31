//! Heights for the light up close, worked out of the shading of `relief.png`.
//!
//! The image is a shade and not a height: it says how much the ground rises from the north-west to
//! the south-east. Spread over many pixels it is a dark smear, and it cannot be lit from the
//! south-west as the cities and the trees are. Here we look for the smoothest heights whose rise
//! that way is the shade; the map's shader (`close.wgsl`) takes the slope from them.
//!
//! With `s` the shade and `L` the way from the north-west to the south-east, the heights `h` make
//! `(dh/dL - s)² + SMOOTH·|grad h|² + LEVEL·h²` least. It is solved from a coarse grid to a fine
//! one, a few passes on each.

use super::Relief;

/// How much a slope across the light, which the shade does not tell, is held back.
const SMOOTH: f32 = 0.6;
/// Holds the heights near zero, so that no slope runs on across a continent. Per cell of the
/// finest grid.
const LEVEL: f32 = 0.008;
/// Coarser grids under the finest, each with half the cells a side.
const GRIDS: usize = 4;
/// The shade, on average around a place, under which it is a plain with the noise of the image,
/// and from which it is all relief.
const PLAIN: [f32; 2] = [0.02, 0.08];

/// A grid over the whole map, as half-precision floats.
pub struct Grid {
    pub width: u32,
    pub height: u32,
    pub cells: Vec<u16>,
}

pub struct Heights {
    /// Two texels of the map a cell. The slope between cells is the one of the ground, as the
    /// shade has it: up to about 0.8.
    pub fine: Grid,
    /// The same heights spread around: what lies under them is a valley.
    pub broad: Grid,
}

#[derive(Clone)]
struct Plane {
    w: usize,
    h: usize,
    v: Vec<f32>,
}

impl Plane {
    fn new(w: usize, h: usize) -> Self {
        Self {
            w,
            h,
            v: vec![0.0; w * h],
        }
    }

    /// Half the cells a side, each the mean of four.
    fn halved(&self) -> Self {
        let mut out = Self::new(self.w.div_ceil(2), self.h.div_ceil(2));
        let (w, h) = (self.w, self.h);
        rows(&mut out, |y, row| {
            let (a, b) = (y * 2, (y * 2 + 1).min(h - 1));
            for (x, o) in row.iter_mut().enumerate() {
                let (l, r) = (x * 2, (x * 2 + 1).min(w - 1));
                let at = |y: usize, x: usize| self.v[y * w + x];
                *o = (at(a, l) + at(a, r) + at(b, l) + at(b, r)) / 4.0;
            }
        });
        out
    }

    /// The value between the cells, `x` and `y` in cells from the first one's corner.
    fn at(&self, x: f32, y: f32) -> f32 {
        let axis = |v: f32, n: usize| {
            let v = (v - 0.5).clamp(0.0, (n - 1) as f32);
            let i = v as usize;
            (i, (i + 1).min(n - 1), v - i as f32)
        };
        let ((l, r, fx), (t, b, fy)) = (axis(x, self.w), axis(y, self.h));
        let row = |y: usize| {
            let (a, b) = (self.v[y * self.w + l], self.v[y * self.w + r]);
            a + (b - a) * fx
        };
        let (a, b) = (row(t), row(b));
        a + (b - a) * fy
    }

    /// Each cell the mean of the nine around it.
    fn blurred(&self) -> Self {
        let mut out = Self::new(self.w, self.h);
        rows(&mut out, |y, row| {
            for (x, o) in row.iter_mut().enumerate() {
                let mut sum = 0.0;
                for dy in [-1i32, 0, 1] {
                    for dx in [-1i32, 0, 1] {
                        let y = (y as i32 + dy).clamp(0, self.h as i32 - 1) as usize;
                        let x = (x as i32 + dx).clamp(0, self.w as i32 - 1) as usize;
                        sum += self.v[y * self.w + x];
                    }
                }
                *o = sum / 9.0;
            }
        });
        out
    }

    fn grid(&self) -> Grid {
        Grid {
            width: self.w as u32,
            height: self.h as u32,
            cells: self.v.iter().map(|v| half(*v)).collect(),
        }
    }
}

/// Fills every row of `out`, shared among the processors.
fn rows(out: &mut Plane, fill: impl Fn(usize, &mut [f32]) + Sync) {
    let (w, h) = (out.w, out.h);
    let workers = std::thread::available_parallelism().map_or(1, |n| n.get().min(8));
    // A small grid is done before a thread starts.
    if w * h < 1 << 16 || workers == 1 {
        for (y, row) in out.v.chunks_mut(w).enumerate() {
            fill(y, row);
        }
        return;
    }
    let part = h.div_ceil(workers);
    std::thread::scope(|s| {
        for (i, rows) in out.v.chunks_mut(w * part).enumerate() {
            let fill = &fill;
            s.spawn(move || {
                for (y, row) in rows.chunks_mut(w).enumerate() {
                    fill(i * part + y, row);
                }
            });
        }
    });
}

/// One pass of the solver: every cell takes the value its neighbours and the shade ask for.
fn pass(h: &Plane, push: &Plane, level: f32) -> Plane {
    let side = 0.5 + SMOOTH;
    let whole = 4.0 * side + level;
    let mut out = Plane::new(h.w, h.h);
    rows(&mut out, |y, row| {
        let line = |y: usize| &h.v[y * h.w..(y + 1) * h.w];
        let (up, me, down) = (
            line(y.saturating_sub(1)),
            line(y),
            line((y + 1).min(h.h - 1)),
        );
        let push = &push.v[y * h.w..(y + 1) * h.w];
        for (x, o) in row.iter_mut().enumerate() {
            let (l, r) = (x.saturating_sub(1), (x + 1).min(h.w - 1));
            let near = side * (me[l] + me[r] + up[x] + down[x])
                + 0.25 * (down[r] + up[l] - up[r] - down[l]);
            let to = (near + push[x]) / whole;
            *o = me[x] + (to - me[x]) * 0.85;
        }
    });
    out
}

/// What the shade asks of each cell: minus its own change along the light.
fn push(shade: &Plane) -> Plane {
    let k = (1.0 + SMOOTH) * std::f32::consts::FRAC_1_SQRT_2 * 0.5;
    let (w, h) = (shade.w, shade.h);
    let mut out = Plane::new(w, h);
    rows(&mut out, |y, row| {
        let at = |y: usize, x: usize| shade.v[y * w + x];
        for (x, o) in row.iter_mut().enumerate() {
            let across = at(y, (x + 1).min(w - 1)) - at(y, x.saturating_sub(1));
            let down = at((y + 1).min(h - 1), x) - at(y.saturating_sub(1), x);
            *o = -k * (across + down);
        }
    });
    out
}

impl Heights {
    /// No relief at all.
    pub fn flat() -> Self {
        let grid = || Plane::new(1, 1).grid();
        Self {
            fine: grid(),
            broad: grid(),
        }
    }

    pub fn build(relief: &Relief) -> Self {
        let (w, h) = (relief.width as usize, relief.height as usize);
        if w < 64 || h < 64 {
            return Self::flat();
        }
        let mut shade = Plane::new(w.div_ceil(2), h.div_ceil(2));
        rows(&mut shade, |y, row| {
            let (a, b) = (y * 2 * w, (y * 2 + 1).min(h - 1) * w);
            for (x, o) in row.iter_mut().enumerate() {
                let (l, r) = (x * 2, (x * 2 + 1).min(w - 1));
                let sum: u32 = [a + l, a + r, b + l, b + r]
                    .into_iter()
                    .map(|i| u32::from(relief.pixels[i]))
                    .sum();
                *o = (sum as f32 / 4.0 - 128.0) / 127.0;
            }
        });
        // Where the image is only noise, no relief: the mean of the shade, spread around.
        let mut rough = shade.clone();
        for v in &mut rough.v {
            *v = v.abs();
        }
        let rough = rough.halved().halved().halved().blurred().blurred();

        let mut shades = vec![shade];
        for i in 0..GRIDS {
            shades.push(shades[i].halved());
        }
        let coarsest = &shades[GRIDS];
        let mut high = Plane::new(coarsest.w, coarsest.h);
        for (i, shade) in shades.iter().enumerate().rev() {
            if i < GRIDS {
                // Heights are in cells: the same slope makes twice as many on half the size.
                let mut finer = Plane::new(shade.w, shade.h);
                rows(&mut finer, |y, row| {
                    for (x, o) in row.iter_mut().enumerate() {
                        *o = 2.0 * high.at((x as f32 + 0.5) / 2.0, (y as f32 + 0.5) / 2.0);
                    }
                });
                high = finer;
            }
            let (push, level) = (push(shade), LEVEL * 4f32.powi(i as i32));
            for _ in 0..if i == 0 { 8 } else { 24 } {
                high = pass(&high, &push, level);
            }
        }
        let bare = high.clone();
        rows(&mut high, |y, row| {
            for (x, o) in row.iter_mut().enumerate() {
                let r = rough.at((x as f32 + 0.5) / 8.0, (y as f32 + 0.5) / 8.0);
                let k = ((r - PLAIN[0]) / (PLAIN[1] - PLAIN[0])).clamp(0.0, 1.0);
                *o = bare.v[y * bare.w + x] * k * k * (3.0 - 2.0 * k);
            }
        });
        Self {
            broad: high.halved().halved().blurred().grid(),
            fine: high.grid(),
        }
    }

    pub fn bytes(&self) -> usize {
        2 * (self.fine.cells.len() + self.broad.cells.len())
    }
}

/// A number under 65504 as a half-precision float; the tiniest go to zero.
fn half(v: f32) -> u16 {
    let bits = v.to_bits();
    let sign = (bits >> 16 & 0x8000) as u16;
    let exponent = (bits >> 23 & 0xFF) as i32 - 127 + 15;
    if exponent <= 0 {
        return sign;
    }
    // Rounded: a carry goes over to the exponent, as it should.
    let rest = ((bits & 0x7F_FFFF) + 0x1000) >> 13;
    sign | (((exponent as u32) << 10) + rest).min(0x7BFF) as u16
}

#[cfg(test)]
mod tests {
    use super::*;

    fn whole(v: u16) -> f32 {
        let m = f32::from(v & 0x3FF) / 1024.0;
        let e = i32::from(v >> 10 & 0x1F);
        let size = if e == 0 {
            0.0
        } else {
            (1.0 + m) * 2f32.powi(e - 15)
        };
        if v & 0x8000 == 0 { size } else { -size }
    }

    #[test]
    fn half_floats_keep_the_heights() {
        for v in [0.0, 1.0, -1.0, 0.333, -3.999, 0.01, 17.5] {
            assert!((whole(half(v)) - v).abs() <= v.abs() * 1e-3, "{v}");
        }
    }

    /// A round hill as the image shades it, bright to the north-west, comes back as a hill: its
    /// top over the ground around it, and as high on one side as on the other.
    #[test]
    fn a_shaded_hill_is_a_hill() {
        let n = 256usize;
        let mut pixels = vec![128u8; n * n];
        for (i, p) in pixels.iter_mut().enumerate() {
            let (x, y) = ((i % n) as f32 - 128.0, (i / n) as f32 - 128.0);
            // Going south-east it rises before the top and falls after it.
            let rise = -(x + y) * std::f32::consts::FRAC_1_SQRT_2 / 12.0;
            let shade = rise * (-(x * x + y * y) / (2.0 * 12.0 * 12.0)).exp();
            *p = (128.0 + shade * 100.0).round() as u8;
        }
        let made = Heights::build(&Relief {
            width: n as u32,
            height: n as u32,
            pixels,
        });
        let at = |x: usize, y: usize| whole(made.fine.cells[y * made.fine.width as usize + x]);
        let top = at(64, 64);
        assert!(top > 1.0, "{top}");
        for (x, y) in [(64, 40), (40, 64), (88, 64), (64, 88), (47, 47), (81, 81)] {
            assert!(at(x, y) < top * 0.5, "{x} {y}: {} of {top}", at(x, y));
        }
        let (west, east) = (at(56, 64), at(72, 64));
        assert!((west - east).abs() < top * 0.1, "{west} {east}");
        assert_eq!(at(4, 4), 0.0);
    }

    /// `cargo test -p bf-client --release --lib heights_cost -- --ignored --nocapture`
    #[test]
    #[ignore = "a measurement, not a check"]
    fn heights_cost() {
        let path =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/map/relief.png");
        let relief = Relief::load(&path).expect("relief.png");
        for _ in 0..3 {
            let t = std::time::Instant::now();
            let h = Heights::build(&relief);
            println!("heights: {:?}, {} bytes", t.elapsed(), h.bytes());
        }
    }
}
