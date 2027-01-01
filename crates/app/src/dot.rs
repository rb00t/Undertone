//! One color of the picture, to build the palettes on. A real radio button, like the chips.
use crate::paint::*;
use crate::radio::make_radio;
use objc2::rc::Retained;
use objc2::{define_class, msg_send, DefinedClass, MainThreadMarker, MainThreadOnly};
use objc2_app_kit::*;
use objc2_foundation::*;
use std::cell::Cell;
use undertone_palette::Rgb;

define_class!(
    #[unsafe(super(NSButton, NSControl, NSView, NSResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "UndertoneDot"]
    #[ivars = Cell<Option<(Rgb, Rgb)>>]
    pub struct Dot;

    impl Dot {
        #[unsafe(method(focusRingMaskBounds))]
        fn focus_bounds(&self) -> NSRect {
            self.bounds()
        }

        #[unsafe(method(drawFocusRingMask))]
        fn focus_mask(&self) {
            NSBezierPath::bezierPathWithOvalInRect(self.bounds()).fill();
        }

        #[unsafe(method(drawRect:))]
        fn draw_rect(&self, _: NSRect) {
            let Some((own, ring)) = self.ivars().get() else { return };
            let b = self.bounds();
            let inset = |by: f64| rect(by, by, b.size.width - by * 2.0, b.size.height - by * 2.0);
            color(own).setFill();
            NSBezierPath::bezierPathWithOvalInRect(inset(4.0)).fill();
            if self.state() == NSControlStateValueOn {
                color(ring).setStroke();
                let path = NSBezierPath::bezierPathWithOvalInRect(inset(1.0));
                path.setLineWidth(2.0);
                path.stroke();
            }
        }
    }
);

impl Dot {
    pub fn new(mtm: MainThreadMarker) -> Retained<Dot> {
        let this = Dot::alloc(mtm).set_ivars(Cell::new(None));
        let this: Retained<Dot> =
            unsafe { msg_send![super(this), initWithFrame: rect(0.0, 0.0, 24.0, 24.0)] };
        make_radio(&this, mtm);
        this
    }

    pub fn show(&self, own: Rgb, ring: Rgb) {
        self.ivars().set(Some((own, ring)));
        let view: &NSView = self;
        view.setNeedsDisplay(true);
    }
}
