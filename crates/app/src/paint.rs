//! Small drawing helpers shared by the custom views. All views are flipped: y grows downwards.
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::AnyThread;
use objc2_app_kit::*;
use objc2_foundation::*;
use undertone_palette::{Palette, Rgb};

pub fn color(c: Rgb) -> Retained<NSColor> {
    let [r, g, b] = c.unit();
    NSColor::colorWithSRGBRed_green_blue_alpha(r, g, b, 1.0)
}

pub fn rect(x: f64, y: f64, w: f64, h: f64) -> NSRect {
    NSRect::new(NSPoint::new(x, y), NSSize::new(w.max(0.0), h.max(0.0)))
}

pub fn rounded(r: NSRect, radius: f64) -> Retained<NSBezierPath> {
    NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(r, radius, radius)
}

pub fn fill(r: NSRect, c: Rgb) {
    color(c).setFill();
    NSBezierPath::fillRect(r);
}

pub fn font(size: f64, weight: f64) -> Retained<NSFont> {
    NSFont::systemFontOfSize_weight(size, weight)
}

pub fn mono(size: f64) -> Retained<NSFont> {
    NSFont::monospacedSystemFontOfSize_weight(size, 0.0)
}

fn attributes(font: &NSFont, c: Rgb) -> Retained<NSDictionary<NSString, AnyObject>> {
    let c = color(c);
    unsafe {
        NSDictionary::from_slices(
            &[NSFontAttributeName, NSForegroundColorAttributeName],
            &[font.as_ref() as &AnyObject, c.as_ref()],
        )
    }
}

/// Draws one line and returns its width.
pub fn text(s: &str, x: f64, y: f64, font: &NSFont, c: Rgb) -> f64 {
    let s = NSString::from_str(s);
    let look = attributes(font, c);
    unsafe {
        s.drawAtPoint_withAttributes(NSPoint::new(x, y), Some(&look));
        s.sizeWithAttributes(Some(&look)).width
    }
}

pub fn styled(s: &str, font: &NSFont, c: Rgb) -> Retained<NSAttributedString> {
    unsafe {
        NSAttributedString::initWithString_attributes(
            NSAttributedString::alloc(),
            &NSString::from_str(s),
            Some(&attributes(font, c)),
        )
    }
}

/// A palette partway between two others, for the color change animation.
pub fn blend(a: &Palette, b: &Palette, t: f64) -> Palette {
    let m = |x: Rgb, y: Rgb| x.mix(y, t);
    Palette {
        style: b.style,
        look: b.look,
        background: m(a.background, b.background),
        surface: m(a.surface, b.surface),
        border: m(a.border, b.border),
        text: m(a.text, b.text),
        muted: m(a.muted, b.muted),
        accent: m(a.accent, b.accent),
        on_accent: m(a.on_accent, b.on_accent),
        selection: m(a.selection, b.selection),
        error: m(a.error, b.error),
        warning: m(a.warning, b.warning),
        success: m(a.success, b.success),
        info: m(a.info, b.info),
        folder: m(a.folder, b.folder),
        ansi: std::array::from_fn(|i| m(a.ansi[i], b.ansi[i])),
    }
}
