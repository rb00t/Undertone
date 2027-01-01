//! Builds complete, readable palettes from a wallpaper's colors.
use crate::color::{contrast, Oklch, Rgb};
use crate::extract::WallpaperColors;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Style {
    Faithful,
    Muted,
    Vivid,
    Mono,
    Contrast,
}

impl Style {
    pub const ALL: [Style; 5] = [Style::Faithful, Style::Muted, Style::Vivid, Style::Mono, Style::Contrast];

    pub fn name(self) -> &'static str {
        match self {
            Style::Faithful => "Faithful",
            Style::Muted => "Muted",
            Style::Vivid => "Vivid",
            Style::Mono => "Mono",
            Style::Contrast => "Contrast",
        }
    }

    /// What to expect from it, in a few words.
    pub fn about(self) -> &'static str {
        match self {
            Style::Faithful => "True to the picture",
            Style::Muted => "Soft and calm",
            Style::Vivid => "Bright and strong",
            Style::Mono => "Shades of one color",
            Style::Contrast => "Easiest to read",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Look {
    Light,
    Dark,
}

/// Every color an app theme may need.
#[derive(Clone, Debug, PartialEq)]
pub struct Palette {
    pub style: Style,
    pub look: Look,
    pub background: Rgb,
    pub surface: Rgb,
    pub border: Rgb,
    pub text: Rgb,
    pub muted: Rgb,
    pub accent: Rgb,
    /// Readable on top of `accent`.
    pub on_accent: Rgb,
    /// Background of selected text; `text` stays readable on it.
    pub selection: Rgb,
    pub error: Rgb,
    pub warning: Rgb,
    pub success: Rgb,
    pub info: Rgb,
    /// The accent at a lightness that suits a folder icon.
    pub folder: Rgb,
    /// The 16 terminal colors in the usual order.
    pub ansi: [Rgb; 16],
}

struct Recipe {
    neutral_chroma: f64,
    accent: Oklch,
    ansi_chroma: f64,
    text_contrast: f64,
}

fn recipe(w: &WallpaperColors, style: Style) -> Recipe {
    let (typical, striking) = (w.typical, w.striking);
    let with = |c: Oklch, lo: f64, hi: f64| Oklch::new(c.l, c.c.clamp(lo, hi), c.h);
    let mut r = match style {
        Style::Faithful => Recipe {
            neutral_chroma: 0.020,
            accent: with(typical, 0.08, 0.15),
            ansi_chroma: 0.110,
            text_contrast: 4.5,
        },
        Style::Muted => Recipe {
            neutral_chroma: 0.012,
            accent: with(typical, 0.045, 0.07),
            ansi_chroma: 0.065,
            text_contrast: 4.5,
        },
        Style::Vivid => Recipe {
            neutral_chroma: 0.032,
            accent: with(striking, 0.16, 0.22),
            ansi_chroma: 0.160,
            text_contrast: 4.5,
        },
        Style::Mono => Recipe {
            // Its backgrounds carry the color too, which sets it apart from Muted.
            neutral_chroma: 0.045,
            accent: Oklch::new(typical.l, 0.10, w.base_hue),
            ansi_chroma: 0.045,
            text_contrast: 4.5,
        },
        Style::Contrast => Recipe {
            neutral_chroma: 0.006,
            accent: with(striking, 0.11, 0.17),
            ansi_chroma: 0.140,
            text_contrast: 7.0,
        },
    };
    if w.gray {
        // Don't invent a strong color the wallpaper doesn't have.
        r.neutral_chroma = 0.004;
        r.accent.c = if style == Style::Vivid { 0.028 } else { 0.02 };
        r.ansi_chroma *= 0.75;
    }
    r
}

/// Moves lightness away from the background until the contrast is reached.
fn readable(mut color: Oklch, on: &[Rgb], ratio: f64, look: Look) -> Rgb {
    let step = if look == Look::Dark { 0.01 } else { -0.01 };
    loop {
        let rgb = color.rgb();
        if on.iter().all(|&b| contrast(rgb, b) >= ratio) || !(0.0..=1.0).contains(&color.l) {
            return rgb;
        }
        color.l += step;
    }
}

pub fn generate(w: &WallpaperColors, style: Style, look: Look) -> Palette {
    let r = recipe(w, style);
    let dark = look == Look::Dark;
    let pick = |d: f64, l: f64| if dark { d } else { l };
    let neutral = |l: f64, k: f64| Oklch::new(l, r.neutral_chroma * k, w.base_hue);
    let strong = style == Style::Contrast;

    let background =
        neutral(if strong { pick(0.13, 0.995) } else { pick(0.195, 0.975) }, pick(1.0, 0.45)).rgb();
    let surface = neutral(if strong { pick(0.19, 0.960) } else { pick(0.245, 0.945) }, pick(1.1, 0.6)).rgb();
    let border = neutral(if strong { pick(0.45, 0.70) } else { pick(0.36, 0.86) }, 1.2).rgb();
    let selection = Oklch::new(pick(0.36, 0.87), r.accent.c.min(0.06), r.accent.h).rgb();
    let on = [background, surface];
    let text =
        readable(neutral(pick(0.91, 0.27), 0.7), &[background, surface, selection], r.text_contrast, look);
    let muted = readable(neutral(pick(0.68, 0.50), 1.2), &on, if strong { 7.0 } else { 4.5 }, look);

    let accent_ratio = r.text_contrast;
    let accent = readable(Oklch { l: pick(0.74, 0.54), ..r.accent }, &on, accent_ratio, look);
    let (white, black) = (Rgb(255, 255, 255), Rgb(0, 0, 0));
    let on_accent = if contrast(accent, white) >= 4.5 {
        white
    } else if contrast(accent, background) >= 4.5 {
        background
    } else {
        black
    };

    // red, green, yellow, blue, magenta, cyan
    let hues = [25.0, 145.0, 88.0, 255.0, 335.0, 200.0].map(|h| w.lean(h, 12.0));
    let hue_color = |i: usize, bright: bool| {
        let lift = if bright { pick(0.07, -0.06) } else { 0.0 };
        // Yellow only looks yellow when it is light.
        let l = pick(if i == 2 { 0.80 } else { 0.72 }, if i == 2 { 0.56 } else { 0.52 }) + lift;
        // Errors, warnings and successes must stay recognizable even in Mono.
        // Blue needs a little too, or it can't be told from cyan.
        let least = [0.08, 0.08, 0.08, 0.07, 0.0, 0.0][i];
        let c = r.ansi_chroma.max(least);
        let out = readable(Oklch::new(l, c, hues[i]), &on, r.text_contrast, look);
        // In Contrast's light look both would stop at the same 7:1 lightness.
        if bright && !dark && strong {
            let normal = readable(Oklch::new(l - lift, c, hues[i]), &on, r.text_contrast, look).oklch();
            return Oklch { l: normal.l - 0.07, ..normal }.rgb();
        }
        out
    };
    let c = |i| hue_color(i, false);
    let b = |i| hue_color(i, true);
    // Programs write in these too, so on a light background they have to be gray to be seen.
    let ansi_white = |d, l, less| readable(neutral(pick(d, l), 0.7), &on, r.text_contrast - less, look);
    let ansi = [
        neutral(pick(0.30, 0.30), 1.2).rgb(),
        c(0),
        c(1),
        c(2),
        c(3),
        c(4),
        c(5),
        ansi_white(0.82, 0.60, 1.0),
        muted,
        b(0),
        b(1),
        b(2),
        b(3),
        b(4),
        b(5),
        ansi_white(0.96, 0.66, 1.5),
    ];
    Palette {
        style,
        look,
        background,
        surface,
        border,
        text,
        muted,
        accent,
        on_accent,
        selection,
        error: c(0),
        success: c(1),
        warning: c(2),
        info: c(3),
        folder: Oklch { l: 0.68, ..r.accent }.rgb(),
        ansi,
    }
}
