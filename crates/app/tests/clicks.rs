//! Clicks all over the custom buttons, the way a mouse does. AppKit only works on the main thread,
//! so this runs without the usual test harness.
#![allow(dead_code)]
#[path = "../src/button.rs"]
mod button;
#[path = "../src/chip.rs"]
mod chip;
#[path = "../src/dot.rs"]
mod dot;
#[path = "../src/paint.rs"]
mod paint;
#[path = "../src/radio.rs"]
mod radio;

use objc2::{MainThreadMarker, MainThreadOnly};
use objc2_app_kit::*;
use objc2_foundation::{NSDate, NSDefaultRunLoopMode, NSPoint, NSString};
use paint::rect;
use std::time::{Duration, Instant};
use undertone_palette::*;

fn event(kind: NSEventType, at: NSPoint, window: &NSWindow) -> objc2::rc::Retained<NSEvent> {
    NSEvent::mouseEventWithType_location_modifierFlags_timestamp_windowNumber_context_eventNumber_clickCount_pressure(
        kind, at, NSEventModifierFlags::empty(), 0.0, window.windowNumber(), None, 0, 1, 1.0,
    )
    .unwrap()
}

/// Presses and releases the mouse at `at`, in the window's coordinates, and says if it chose `button`.
fn click(window: &NSWindow, button: &NSButton, at: NSPoint) -> bool {
    let app = NSApplication::sharedApplication(window.mtm());
    button.setState(NSControlStateValueOff);
    app.postEvent_atStart(&event(NSEventType::LeftMouseDown, at, window), false);
    app.postEvent_atStart(&event(NSEventType::LeftMouseUp, at, window), false);
    // macOS can finish a click a little after the event itself.
    let start = Instant::now();
    while button.state() != NSControlStateValueOn && start.elapsed() < Duration::from_millis(250) {
        let soon = NSDate::dateWithTimeIntervalSinceNow(0.01);
        let mode = unsafe { NSDefaultRunLoopMode };
        if let Some(next) =
            app.nextEventMatchingMask_untilDate_inMode_dequeue(NSEventMask::Any, Some(&soon), mode, true)
        {
            app.sendEvent(&next);
        }
    }
    button.state() == NSControlStateValueOn
}

/// The places, in tenths of the button's size, where a click doesn't choose it.
fn dead_places(window: &NSWindow, view: &NSButton) -> Vec<(u32, u32)> {
    let size = view.frame().size;
    let mut dead = Vec::new();
    for x in 1..10 {
        for y in 1..10 {
            let inside = NSPoint::new(size.width * f64::from(x) / 10.0, size.height * f64::from(y) / 10.0);
            if !click(window, view, view.convertPoint_toView(inside, None)) {
                dead.push((x, y));
            }
        }
    }
    dead
}

fn main() {
    // A click that is never released would wait forever.
    std::thread::spawn(|| {
        std::thread::sleep(Duration::from_secs(90));
        eprintln!("a click never ended");
        std::process::exit(1);
    });
    let mtm = MainThreadMarker::new().expect("tests start on the main thread");
    let app = NSApplication::sharedApplication(mtm);
    app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
    app.finishLaunching();
    let window = unsafe {
        NSWindow::initWithContentRect_styleMask_backing_defer(
            NSWindow::alloc(mtm),
            rect(0.0, 0.0, 400.0, 300.0),
            NSWindowStyleMask::Titled | NSWindowStyleMask::FullSizeContentView,
            NSBackingStoreType::Buffered,
            false,
        )
    };
    unsafe { window.setReleasedWhenClosed(false) };
    let root = window.contentView().unwrap();
    let palette = generate(&analyze(&[Rgb(30, 90, 200)]).unwrap(), Style::Faithful, Look::Dark);

    let chip = chip::Chip::new(mtm);
    chip.show(palette.clone(), palette);
    chip.setFrame(rect(20.0, 20.0, 150.0, 148.0));
    root.addSubview(&chip);
    let dot = dot::Dot::new(mtm);
    dot.show(Rgb(200, 40, 40), Rgb(255, 255, 255));
    dot.setTitle(&NSString::from_str("Main color blue"));
    dot.setFrame(rect(200.0, 20.0, 24.0, 24.0));
    root.addSubview(&dot);

    // An ordinary button shows that the clicks themselves work.
    let push = NSButton::new(mtm);
    push.setButtonType(NSButtonType::PushOnPushOff);
    push.setFrame(rect(240.0, 20.0, 100.0, 100.0));
    root.addSubview(&push);
    window.orderFrontRegardless();

    let mut failed = false;
    for (name, button) in [("ordinary button", &*push), ("palette chip", &chip), ("main color dot", &dot)] {
        let dead = dead_places(&window, button);
        println!("{name}: {} of 81 places ignore clicks", dead.len());
        failed |= !dead.is_empty();
    }
    assert!(!failed);
}
