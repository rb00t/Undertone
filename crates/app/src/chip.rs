//! A palette shown as a paint chip. It is a real radio button, so keyboard and VoiceOver work.
use crate::paint::*;
use crate::radio::make_radio;
use objc2::rc::Retained;
use objc2::{define_class, msg_send, DefinedClass, MainThreadMarker, MainThreadOnly};
use objc2_app_kit::*;
use objc2_foundation::*;
use std::cell::RefCell;
use undertone_palette::Palette;

#[derive(Default)]
pub struct Ivars {
    palette: RefCell<Option<Palette>>,
    /// The palette the window wears, for the ring around the chosen chip.
    window: RefCell<Option<Palette>>,
}

define_class!(
    #[unsafe(super(NSButton, NSControl, NSView, NSResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "UndertoneChip"]
    #[ivars = Ivars]
    pub struct Chip;

    impl Chip {
        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> bool {
            true
        }

        #[unsafe(method(acceptsFirstMouse:))]
        fn accepts_first_mouse(&self, _: Option<&NSEvent>) -> bool {
            true
        }

        #[unsafe(method(focusRingMaskBounds))]
        fn focus_bounds(&self) -> NSRect {
            self.card()
        }

        #[unsafe(method(drawFocusRingMask))]
        fn focus_mask(&self) {
            rounded(self.card(), 9.0).fill();
        }

        #[unsafe(method(drawRect:))]
        fn draw_rect(&self, _: NSRect) {
            if let (Some(p), Some(w)) = (&*self.ivars().palette.borrow(), &*self.ivars().window.borrow()) {
                self.draw(p, w);
            }
        }
    }
);

impl Chip {
    pub fn new(mtm: MainThreadMarker) -> Retained<Chip> {
        let this = Chip::alloc(mtm).set_ivars(Ivars::default());
        let this: Retained<Chip> =
            unsafe { msg_send![super(this), initWithFrame: rect(0.0, 0.0, 10.0, 10.0)] };
        make_radio(&this, mtm);
        this
    }

    pub fn show(&self, palette: Palette, window: Palette) {
        self.setTitle(&NSString::from_str(palette.style.name()));
        *self.ivars().palette.borrow_mut() = Some(palette);
        *self.ivars().window.borrow_mut() = Some(window);
        let view: &NSView = self;
        view.setNeedsDisplay(true);
    }

    fn card(&self) -> NSRect {
        let b = self.bounds();
        rect(5.0, 5.0, b.size.width - 10.0, b.size.height - 10.0)
    }

    fn draw(&self, p: &Palette, window: &Palette) {
        let c = self.card();
        let (x, y, w, h) = (c.origin.x, c.origin.y, c.size.width, c.size.height);
        NSGraphicsContext::saveGraphicsState_class();
        rounded(c, 9.0).addClip();
        fill(c, p.background);
        let label = 34.0;
        let paint = h - label;
        fill(rect(x, y, w, paint * 0.62), p.accent);
        let step = w / 6.0;
        for i in 0..6 {
            // One extra point hides seams between neighbors.
            fill(
                rect(x + step * i as f64, y + paint * 0.62, step + 1.0, paint * 0.38),
                p.ansi[[1, 3, 2, 6, 4, 5][i]],
            );
        }
        text(p.style.name(), x + 12.0, y + paint + 9.0, &font(12.5, 0.23), p.text);
        NSGraphicsContext::restoreGraphicsState_class();
        if self.state() == NSControlStateValueOn {
            let ring = rounded(rect(x - 3.5, y - 3.5, w + 7.0, h + 7.0), 12.0);
            ring.setLineWidth(2.5);
            color(window.accent).setStroke();
            ring.stroke();
        } else {
            let edge = rounded(rect(x + 0.5, y + 0.5, w - 1.0, h - 1.0), 8.5);
            color(window.border).setStroke();
            edge.stroke();
        }
    }
}
