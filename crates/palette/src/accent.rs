//! The accent colors macOS offers.
use crate::color::{hue_delta, Rgb};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Accent {
    Graphite,
    Red,
    Orange,
    Yellow,
    Green,
    Blue,
    Purple,
    Pink,
}

impl Accent {
    pub const COLORS: [(Accent, Rgb); 7] = [
        (Accent::Red, Rgb(0xff, 0x52, 0x57)),
        (Accent::Orange, Rgb(0xf7, 0x82, 0x1b)),
        (Accent::Yellow, Rgb(0xff, 0xc6, 0x00)),
        (Accent::Green, Rgb(0x62, 0xba, 0x46)),
        (Accent::Blue, Rgb(0x00, 0x7a, 0xff)),
        (Accent::Purple, Rgb(0xa5, 0x50, 0xa7)),
        (Accent::Pink, Rgb(0xf7, 0x4f, 0x9e)),
    ];

    /// The number macOS stores for this accent.
    pub fn code(self) -> i64 {
        match self {
            Accent::Graphite => -1,
            Accent::Red => 0,
            Accent::Orange => 1,
            Accent::Yellow => 2,
            Accent::Green => 3,
            Accent::Blue => 4,
            Accent::Purple => 5,
            Accent::Pink => 6,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Accent::Graphite => "Graphite",
            Accent::Red => "Red",
            Accent::Orange => "Orange",
            Accent::Yellow => "Yellow",
            Accent::Green => "Green",
            Accent::Blue => "Blue",
            Accent::Purple => "Purple",
            Accent::Pink => "Pink",
        }
    }
}

/// The macOS accent whose hue is closest, or Graphite for a grayish color.
pub fn nearest_accent(color: Rgb) -> Accent {
    let c = color.oklch();
    if c.c < 0.035 {
        return Accent::Graphite;
    }
    Accent::COLORS
        .into_iter()
        .min_by(|a, b| {
            let d = |x: &(Accent, Rgb)| hue_delta(c.h, x.1.oklch().h).abs();
            d(a).total_cmp(&d(b))
        })
        .map_or(Accent::Graphite, |(accent, _)| accent)
}
