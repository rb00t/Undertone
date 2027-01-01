//! Finds the main colors of a picture with deterministic k-means in Oklab.
use crate::color::{hue_delta, Oklch, Rgb};

const CLUSTERS: usize = 14;
const ROUNDS: usize = 16;
const MAX_SAMPLES: usize = 20_000;
/// Below this chroma a color reads as gray.
const GRAY_CHROMA: f64 = 0.028;

/// One group of similar pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Swatch {
    pub color: Oklch,
    /// Share of the picture, 0 to 1.
    pub share: f64,
}

/// What palette making needs to know about a wallpaper.
#[derive(Clone, Debug, PartialEq)]
pub struct WallpaperColors {
    pub swatches: Vec<Swatch>,
    /// Hue that tints backgrounds.
    pub base_hue: f64,
    /// The color most typical of the picture's colorful parts.
    pub typical: Oklch,
    /// The most striking color.
    pub striking: Oklch,
    /// True when the picture has no real color.
    pub gray: bool,
}

/// Returns `None` for an empty picture.
pub fn analyze(pixels: &[Rgb]) -> Option<WallpaperColors> {
    if pixels.is_empty() {
        return None;
    }
    let step = pixels.len().div_ceil(MAX_SAMPLES);
    // One pixel from each stretch, at a scrambled place: any regular step can line up with the
    // picture's width and miss whole columns. The scramble is always the same, and so is the result.
    let place = |i: usize| ((i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 32) as usize;
    let points: Vec<[f64; 3]> =
        pixels.chunks(step).enumerate().map(|(i, c)| c[place(i) % c.len()].oklab()).collect();
    let swatches = cluster(&points);

    let colorful = |s: &&Swatch| s.color.c >= GRAY_CHROMA && s.share >= 0.004;
    let best = |score: &dyn Fn(&Swatch) -> f64| {
        swatches.iter().filter(colorful).max_by(|a, b| score(a).total_cmp(&score(b))).map(|s| s.color)
    };
    // Very dark or very light colors make poor accents even when they are colorful.
    let usable = |s: &Swatch| 1.0 - (s.color.l - 0.62).abs().min(0.6);
    let typical = best(&|s| s.share.powf(0.5) * s.color.c * usable(s));
    let striking = best(&|s| s.share.powf(0.15) * s.color.c.powf(1.5) * usable(s));
    let base = best(&|s| s.share * s.color.c.min(0.08));

    let gray = typical.is_none();
    let fallback = Oklch::new(0.6, 0.01, 255.0);
    let typical = typical.unwrap_or(fallback);
    Some(WallpaperColors {
        base_hue: base.map_or(typical.h, |c| c.h),
        typical,
        striking: striking.unwrap_or(typical),
        gray,
        swatches,
    })
}

impl WallpaperColors {
    /// The picture's clearly different colors, the one palettes start from first.
    pub fn choices(&self) -> Vec<Oklch> {
        let mut out: Vec<Oklch> = if self.gray { Vec::new() } else { vec![self.typical] };
        let score = |s: &Swatch| s.share.powf(0.3) * s.color.c;
        let mut rest: Vec<&Swatch> =
            self.swatches.iter().filter(|s| s.color.c >= 0.04 && s.share >= 0.004).collect();
        rest.sort_by(|a, b| score(b).total_cmp(&score(a)));
        for s in rest {
            if out.len() < 5 && out.iter().all(|o| hue_delta(o.h, s.color.h).abs() >= 30.0) {
                out.push(s.color);
            }
        }
        out
    }

    /// The same picture, with palettes built on this color of it.
    pub fn based_on(&self, color: Oklch) -> WallpaperColors {
        WallpaperColors { typical: color, striking: color, base_hue: color.h, gray: false, ..self.clone() }
    }

    /// Pulls a fixed hue towards the wallpaper's nearest colorful hue, by at most `limit` degrees.
    pub(crate) fn lean(&self, hue: f64, limit: f64) -> f64 {
        self.swatches
            .iter()
            .filter(|s| s.color.c >= GRAY_CHROMA && s.share >= 0.01)
            .map(|s| hue_delta(hue, s.color.h))
            .filter(|d| d.abs() <= 40.0)
            .min_by(|a, b| a.abs().total_cmp(&b.abs()))
            .map_or(hue, |d| hue + d.clamp(-limit, limit))
    }
}

fn dist(a: &[f64; 3], b: &[f64; 3]) -> f64 {
    // Hue and chroma matter more than lightness when naming a picture's colors.
    0.5 * (a[0] - b[0]).powi(2) + 2.0 * ((a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2))
}

fn mean(points: &[[f64; 3]]) -> [f64; 3] {
    let n = points.len() as f64;
    let sum = points.iter().fold([0.0; 3], |s, p| [s[0] + p[0], s[1] + p[1], s[2] + p[2]]);
    sum.map(|v| v / n)
}

fn cluster(points: &[[f64; 3]]) -> Vec<Swatch> {
    // Start from the average, then repeatedly add the point farthest from every center.
    // No randomness, so the same picture always gives the same result.
    let mut centers = vec![mean(points)];
    let mut nearest = vec![f64::MAX; points.len()];
    while centers.len() < CLUSTERS {
        let last = centers[centers.len() - 1];
        let mut far = (0, 0.0);
        for (i, p) in points.iter().enumerate() {
            nearest[i] = nearest[i].min(dist(p, &last));
            if nearest[i] > far.1 {
                far = (i, nearest[i]);
            }
        }
        if far.1 < 0.0004 {
            break;
        }
        centers.push(points[far.0]);
    }
    let mut counts = vec![0usize; centers.len()];
    for _ in 0..ROUNDS {
        let mut sums = vec![[0.0; 3]; centers.len()];
        counts = vec![0; centers.len()];
        for p in points {
            let k = (0..centers.len())
                .min_by(|&a, &b| dist(p, &centers[a]).total_cmp(&dist(p, &centers[b])))
                .unwrap_or(0);
            counts[k] += 1;
            for i in 0..3 {
                sums[k][i] += p[i];
            }
        }
        for (k, c) in centers.iter_mut().enumerate() {
            if counts[k] > 0 {
                *c = sums[k].map(|v| v / counts[k] as f64);
            }
        }
    }
    let mut out: Vec<Swatch> = centers
        .iter()
        .zip(&counts)
        .filter(|(_, &n)| n > 0)
        .map(|(c, &n)| Swatch { color: Oklch::from_lab(*c), share: n as f64 / points.len() as f64 })
        .collect();
    out.sort_by(|a, b| b.share.total_cmp(&a.share));
    out
}
