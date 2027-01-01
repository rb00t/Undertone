//! The short introduction shown on the first launch, and from the Help menu.
use crate::paint::*;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{sel, MainThreadMarker, MainThreadOnly};
use objc2_app_kit::*;
use objc2_foundation::*;
use undertone_palette::Palette;

const WIDTH: f64 = 460.0;
const STEPS: [(&str, &str, &str); 3] = [
    (
        "paintpalette",
        "Pick a palette",
        "The five cards at the bottom are made from your wallpaper. The preview shows how each one looks.",
    ),
    (
        "switch.2",
        "Choose what changes",
        "The list on the right shows your Mac's own colors and the apps Undertone found. Switch off anything you want left alone.",
    ),
    (
        "arrow.uturn.backward",
        "Apply, and change your mind anytime",
        "Nothing changes until you press Apply. Undo goes back a step. Restore Original Setup, in the Undertone menu, puts everything back as it was.",
    ),
];

/// Builds the sheet. Its button calls `closeWelcome:` on `target`.
pub fn sheet(p: &Palette, target: &AnyObject, mtm: MainThreadMarker) -> Retained<NSWindow> {
    let window = unsafe {
        NSWindow::initWithContentRect_styleMask_backing_defer(
            NSWindow::alloc(mtm),
            rect(0.0, 0.0, WIDTH, 392.0),
            NSWindowStyleMask::Titled,
            NSBackingStoreType::Buffered,
            false,
        )
    };
    unsafe { window.setReleasedWhenClosed(false) };
    window.setTitle(&NSString::from_str("Welcome to Undertone"));
    window.setBackgroundColor(Some(&color(p.surface)));
    let root = NSView::new(mtm);
    window.setContentView(Some(&root));
    let height = 392.0;
    let text = |s: &str, size: f64, weight: f64, c, x: f64, y: f64, w: f64| {
        let l = NSTextField::wrappingLabelWithString(&NSString::from_str(s), mtm);
        l.setSelectable(false);
        l.setFont(Some(&font(size, weight)));
        l.setTextColor(Some(&color(c)));
        let h = l.sizeThatFits(NSSize::new(w, 200.0)).height;
        l.setFrame(rect(x, height - y - h, w, h));
        root.addSubview(&l);
        h
    };
    text("Your Mac, in your wallpaper's colors", 20.0, 0.4, p.text, 32.0, 30.0, WIDTH - 64.0);
    let mut y = 78.0;
    for (symbol, title, body) in STEPS {
        let image =
            NSImage::imageWithSystemSymbolName_accessibilityDescription(&NSString::from_str(symbol), None);
        if let Some(image) = image {
            let view = NSImageView::imageViewWithImage(&image, mtm);
            view.setContentTintColor(Some(&color(p.accent)));
            view.setSymbolConfiguration(Some(
                &NSImageSymbolConfiguration::configurationWithPointSize_weight(20.0, 0.0),
            ));
            view.setFrame(rect(32.0, height - y - 32.0, 32.0, 32.0));
            root.addSubview(&view);
        }
        let h = text(title, 13.0, 0.4, p.text, 80.0, y, WIDTH - 112.0);
        let more = text(body, 13.0, 0.0, p.muted, 80.0, y + h + 2.0, WIDTH - 112.0);
        y += h + more + 20.0;
    }
    let ok = unsafe {
        NSButton::buttonWithTitle_target_action(
            &NSString::from_str("Get Started"),
            Some(target),
            Some(sel!(closeWelcome:)),
            mtm,
        )
    };
    ok.setControlSize(NSControlSize::Large);
    ok.setKeyEquivalent(&NSString::from_str("\r"));
    ok.setBezelColor(Some(&color(p.accent)));
    ok.setFrame(rect(WIDTH - 32.0 - 130.0, 24.0, 130.0, 32.0));
    root.addSubview(&ok);
    window
}
