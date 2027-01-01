//! The wallpaper with sample windows on it, drawn in the chosen palette.
use crate::paint::*;
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2::{define_class, msg_send, AnyThread, DefinedClass, MainThreadMarker, MainThreadOnly};
use objc2_app_kit::*;
use objc2_foundation::*;
use std::cell::RefCell;
use undertone_macos::wallpaper::Picture;
use undertone_palette::{Palette, Rgb};

#[derive(Default)]
pub struct Ivars {
    palette: RefCell<Option<Palette>>,
    image: RefCell<Option<Retained<NSImage>>>,
}

define_class!(
    #[unsafe(super(NSView, NSResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "UndertoneStage"]
    #[ivars = Ivars]
    pub struct Stage;

    impl Stage {
        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> bool {
            true
        }

        #[unsafe(method(mouseDownCanMoveWindow))]
        fn moves_window(&self) -> bool {
            true
        }

        #[unsafe(method(draggingEntered:))]
        fn drag_entered(&self, drag: &ProtocolObject<dyn NSDraggingInfo>) -> NSDragOperation {
            if dropped(drag).is_some() {
                NSDragOperation::Copy
            } else {
                NSDragOperation::None
            }
        }

        /// A picture dropped here is treated like one opened with Undertone.
        #[unsafe(method(performDragOperation:))]
        fn perform_drag(&self, drag: &ProtocolObject<dyn NSDraggingInfo>) -> bool {
            let ns = NSApplication::sharedApplication(self.mtm());
            let (Some(url), Some(app)) = (dropped(drag), ns.delegate()) else { return false.into() };
            app.application_openURLs(&ns, &NSArray::from_retained_slice(&[url]));
            true
        }

        #[unsafe(method(drawRect:))]
        fn draw_rect(&self, _: NSRect) {
            if let Some(p) = &*self.ivars().palette.borrow() {
                self.draw(p);
            }
        }
    }
);

/// The picture file being dragged.
fn dropped(drag: &ProtocolObject<dyn NSDraggingInfo>) -> Option<Retained<NSURL>> {
    let url = NSURL::URLFromPasteboard(&drag.draggingPasteboard())?;
    let path = url.path()?.to_string();
    let kind = std::path::Path::new(&path).extension()?.to_string_lossy().to_lowercase();
    const KINDS: [&str; 10] = ["png", "jpg", "jpeg", "heic", "heif", "tif", "tiff", "gif", "bmp", "webp"];
    KINDS.contains(&kind.as_str()).then_some(url)
}

impl Stage {
    pub fn new(mtm: MainThreadMarker) -> Retained<Stage> {
        let this = Stage::alloc(mtm).set_ivars(Ivars::default());
        let this: Retained<Stage> =
            unsafe { msg_send![super(this), initWithFrame: rect(0.0, 0.0, 10.0, 10.0)] };
        this.setClipsToBounds(true);
        this.registerForDraggedTypes(&NSArray::from_slice(&[unsafe { NSPasteboardTypeFileURL }]));
        this
    }

    pub fn show(&self, palette: Palette) {
        *self.ivars().palette.borrow_mut() = Some(palette);
        self.setNeedsDisplay(true);
    }

    pub fn set_picture(&self, picture: Option<&Picture>) {
        *self.ivars().image.borrow_mut() = picture.and_then(image);
        self.setNeedsDisplay(true);
    }

    fn draw(&self, p: &Palette) {
        let b = self.bounds();
        let (w, h) = (b.size.width, b.size.height);
        fill(b, p.surface);
        let image = self.ivars().image.borrow();
        let Some(image) = &*image else { return };
        let size = image.size();
        let scale = (w / size.width).max(h / size.height);
        let (iw, ih) = (size.width * scale, size.height * scale);
        unsafe {
            image.drawInRect_fromRect_operation_fraction_respectFlipped_hints(
                rect((w - iw) / 2.0, (h - ih) / 2.0, iw, ih),
                NSRect::ZERO,
                NSCompositingOperation::Copy,
                1.0,
                true,
                None,
            );
        }
        // The samples keep one size and stay centered as a group.
        let k = ((w - 72.0) / 640.0).min((h - 96.0) / 372.0).clamp(0.5, 1.35);
        let (gw, gh) = (640.0 * k, 372.0 * k);
        let shift = NSAffineTransform::transform();
        shift.translateXBy_yBy((w - gw) / 2.0, (h - gh) / 2.0 + 12.0);
        shift.scaleBy(k);
        NSGraphicsContext::saveGraphicsState_class();
        shift.concat();
        finder(p, 0.0, 0.0, 420.0, 262.0);
        terminal(p, 236.0, 164.0, 404.0, 216.0);
        NSGraphicsContext::restoreGraphicsState_class();
    }
}

fn image(p: &Picture) -> Option<Retained<NSImage>> {
    unsafe {
        let rep = NSBitmapImageRep::initWithBitmapDataPlanes_pixelsWide_pixelsHigh_bitsPerSample_samplesPerPixel_hasAlpha_isPlanar_colorSpaceName_bytesPerRow_bitsPerPixel(
            NSBitmapImageRep::alloc(),
            std::ptr::null_mut(),
            p.width as isize,
            p.height as isize,
            8,
            3,
            false,
            false,
            NSDeviceRGBColorSpace,
            (p.width * 4) as isize,
            32,
        )?;
        let data = rep.bitmapData();
        if data.is_null() {
            return None;
        }
        std::ptr::copy_nonoverlapping(p.rgbx.as_ptr(), data, p.width * p.height * 4);
        let rep = rep.bitmapImageRepByRetaggingWithColorSpace(&NSColorSpace::sRGBColorSpace())?;
        let image = NSImage::initWithSize(NSImage::alloc(), NSSize::new(p.width as f64, p.height as f64));
        image.addRepresentation(&rep);
        Some(image)
    }
}

/// A window shape with a shadow. Everything drawn by `inside` is clipped to it.
fn window(p: &Palette, r: NSRect, back: Rgb, inside: impl FnOnce()) {
    NSGraphicsContext::saveGraphicsState_class();
    let shadow = NSShadow::new();
    shadow.setShadowColor(Some(&NSColor::colorWithSRGBRed_green_blue_alpha(0.0, 0.0, 0.0, 0.45)));
    shadow.setShadowBlurRadius(26.0);
    shadow.setShadowOffset(NSSize::new(0.0, -10.0));
    shadow.set();
    color(back).setFill();
    rounded(r, 11.0).fill();
    NSGraphicsContext::restoreGraphicsState_class();
    NSGraphicsContext::saveGraphicsState_class();
    rounded(r, 11.0).addClip();
    inside();
    NSGraphicsContext::restoreGraphicsState_class();
    color(p.border).setStroke();
    rounded(r, 11.0).stroke();
}

fn lights(p: &Palette, x: f64, y: f64) {
    for (i, c) in [p.error, p.warning, p.success].into_iter().enumerate() {
        color(c).setFill();
        NSBezierPath::bezierPathWithOvalInRect(rect(x + i as f64 * 17.0, y, 10.0, 10.0)).fill();
    }
}

fn folder(p: &Palette, x: f64, y: f64, name: &str) {
    let base = p.folder;
    color(base.mix(Rgb(0, 0, 0), 0.18)).setFill();
    rounded(rect(x, y, 30.0, 16.0), 5.0).fill();
    rounded(rect(x, y + 6.0, 66.0, 44.0), 6.0).fill();
    color(base).setFill();
    rounded(rect(x, y + 13.0, 66.0, 39.0), 6.0).fill();
    let f = font(10.5, 0.0);
    let look = styled(name, &f, p.text);
    let width = look.size().width;
    text(name, x + 33.0 - width / 2.0, y + 58.0, &f, p.text);
}

fn finder(p: &Palette, x: f64, y: f64, w: f64, h: f64) {
    window(p, rect(x, y, w, h), p.background, || {
        let side = 118.0;
        fill(rect(x, y, side, h), p.surface);
        fill(rect(x + side, y, 1.0, h), p.border);
        lights(p, x + 14.0, y + 14.0);
        color(p.selection).setFill();
        rounded(rect(x + 8.0, y + 62.0, side - 16.0, 22.0), 6.0).fill();
        for (i, name) in ["Recents", "Home", "Desktop", "Downloads", "Shared"].into_iter().enumerate() {
            let row = y + 42.0 + i as f64 * 24.0;
            color(p.accent).setFill();
            rounded(rect(x + 16.0, row + 3.0, 9.0, 9.0), 3.0).fill();
            text(name, x + 32.0, row, &font(11.0, 0.0), p.text);
        }
        text("Home", x + side + 18.0, y + 12.0, &font(13.0, 0.3), p.text);
        for (i, name) in
            ["Documents", "Pictures", "Music", "Projects", "Movies", "Archive"].into_iter().enumerate()
        {
            let (col, row) = ((i % 3) as f64, (i / 3) as f64);
            folder(p, x + side + 24.0 + col * 94.0, y + 48.0 + row * 98.0, name);
        }
    });
}

fn terminal(p: &Palette, x: f64, y: f64, w: f64, h: f64) {
    window(p, rect(x, y, w, h), p.background, || {
        fill(rect(x, y, w, 36.0), p.surface);
        lights(p, x + 14.0, y + 13.0);
        let f = mono(11.5);
        let [_, red, green, yellow, blue, magenta, cyan, ..] = p.ansi;
        let lines: [&[(&str, Rgb)]; 7] = [
            &[("~/projects ", blue), ("git status", p.text)],
            &[("On branch ", p.text), ("spring", magenta)],
            &[("  new file:  ", green), ("palette.rs", green)],
            &[("  modified:  ", yellow), ("window.rs", yellow)],
            &[("  deleted:   ", red), ("old-theme.css", red)],
            &[("~/projects ", blue), ("cargo test", p.text)],
            &[("test result: ", p.text), ("ok", green), (" 32 passed ", p.text), ("in 4.1s", cyan)],
        ];
        let mut row = y + 48.0;
        for line in lines {
            let mut at = x + 16.0;
            for (s, c) in line {
                at += text(s, at, row, &f, *c);
            }
            row += 20.0;
        }
        fill(rect(x + 16.0, row + 1.0, 7.0, 14.0), p.accent);
    });
}
