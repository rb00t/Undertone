//! Draws the app icon. `scripts/icon.sh` turns it into Undertone.icns.
use objc2::AnyThread;
use objc2_app_kit::*;
use objc2_foundation::*;
use undertone_palette::{Oklch, Rgb};

fn rect(x: f64, y: f64, w: f64, h: f64) -> NSRect {
    NSRect::new(NSPoint::new(x, y), NSSize::new(w, h))
}

fn set(c: Rgb) {
    let [r, g, b] = c.unit();
    NSColor::colorWithSRGBRed_green_blue_alpha(r, g, b, 1.0).set();
}

fn rounded(r: NSRect, radius: f64) -> objc2::rc::Retained<NSBezierPath> {
    NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(r, radius, radius)
}

fn main() {
    let rep = unsafe {
        NSBitmapImageRep::initWithBitmapDataPlanes_pixelsWide_pixelsHigh_bitsPerSample_samplesPerPixel_hasAlpha_isPlanar_colorSpaceName_bytesPerRow_bitsPerPixel(
            NSBitmapImageRep::alloc(), std::ptr::null_mut(), 1024, 1024, 8, 4, true, false, NSDeviceRGBColorSpace, 0, 0,
        )
    }
    .expect("a bitmap");
    let context = NSGraphicsContext::graphicsContextWithBitmapImageRep(&rep).expect("a context");
    NSGraphicsContext::setCurrentContext(Some(&context));

    // Apple's icon grid: an 824 point tile on a 1024 point canvas.
    rounded(rect(100.0, 100.0, 824.0, 824.0), 186.0).addClip();
    for y in 0..824 {
        let t = f64::from(y) / 824.0;
        set(Oklch::new(0.80 - 0.46 * t, 0.10 + 0.02 * t, 55.0 - 115.0 * t).rgb());
        NSBezierPath::fillRect(rect(100.0, 100.0 + f64::from(y), 824.0, 1.5));
    }
    // Paint chips opening like a fan deck, hinged at the bottom.
    let hinge = (512.0, 235.0);
    for (i, (l, c, h)) in
        [(0.48, 0.11, 280.0), (0.58, 0.13, 335.0), (0.68, 0.15, 25.0), (0.78, 0.13, 62.0), (0.90, 0.08, 90.0)]
            .into_iter()
            .enumerate()
    {
        NSGraphicsContext::saveGraphicsState_class();
        let turn = NSAffineTransform::transform();
        turn.translateXBy_yBy(hinge.0, hinge.1);
        turn.rotateByDegrees(48.0 - 24.0 * i as f64);
        turn.concat();
        let shadow = NSShadow::new();
        shadow.setShadowColor(Some(&NSColor::colorWithSRGBRed_green_blue_alpha(0.05, 0.02, 0.12, 0.40)));
        shadow.setShadowBlurRadius(26.0);
        shadow.set();
        let chip = rect(-84.0, -60.0, 168.0, 590.0);
        set(Rgb(250, 247, 242));
        rounded(chip, 30.0).fill();
        NSGraphicsContext::restoreGraphicsState_class();
        NSGraphicsContext::saveGraphicsState_class();
        turn.concat();
        rounded(chip, 30.0).addClip();
        set(Oklch::new(l, c, h).rgb());
        NSBezierPath::fillRect(rect(-84.0, 70.0, 168.0, 470.0));
        NSGraphicsContext::restoreGraphicsState_class();
    }
    context.flushGraphics();
    let png =
        unsafe { rep.representationUsingType_properties(NSBitmapImageFileType::PNG, &NSDictionary::new()) };
    let out = std::env::args().nth(1).expect("an output file");
    std::fs::write(out, png.expect("a PNG").to_vec()).expect("the file is written");
}
