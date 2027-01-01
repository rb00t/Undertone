//! The main button, filled with the accent. The standard one loses its color when the window is
//! behind others, which would leave its label unreadable.
use crate::paint::*;
use objc2::rc::Retained;
use objc2::{define_class, msg_send, DefinedClass, MainThreadMarker, MainThreadOnly};
use objc2_app_kit::*;
use objc2_foundation::*;
use std::cell::RefCell;
use undertone_palette::Palette;

define_class!(
    #[unsafe(super(NSButton, NSControl, NSView, NSResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "UndertoneMainButton"]
    #[ivars = RefCell<Option<Palette>>]
    pub struct MainButton;

    impl MainButton {
        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> bool {
            true
        }

        #[unsafe(method(focusRingMaskBounds))]
        fn focus_bounds(&self) -> NSRect {
            self.bounds()
        }

        #[unsafe(method(drawFocusRingMask))]
        fn focus_mask(&self) {
            let b = self.bounds();
            rounded(b, b.size.height / 2.0).fill();
        }

        #[unsafe(method(drawRect:))]
        fn draw_rect(&self, _: NSRect) {
            let Some(p) = &*self.ivars().borrow() else { return };
            let b = self.bounds();
            let (back, front) = if !self.isEnabled() {
                (p.surface.mix(p.border, 0.5), p.muted)
            } else if self.isHighlighted() {
                (p.accent.mix(p.text, 0.15), p.on_accent)
            } else {
                (p.accent, p.on_accent)
            };
            color(back).setFill();
            rounded(b, b.size.height / 2.0).fill();
            let title = styled(&self.title().to_string(), &font(13.0, 0.3), front);
            let size = title.size();
            let at = NSPoint::new((b.size.width - size.width) / 2.0, (b.size.height - size.height) / 2.0);
            title.drawAtPoint(at);
        }
    }
);

impl MainButton {
    pub fn new(mtm: MainThreadMarker) -> Retained<MainButton> {
        let this = MainButton::alloc(mtm).set_ivars(RefCell::new(None));
        unsafe { msg_send![super(this), initWithFrame: rect(0.0, 0.0, 10.0, 10.0)] }
    }

    pub fn show(&self, title: &str, palette: Palette) {
        self.setTitle(&NSString::from_str(title));
        *self.ivars().borrow_mut() = Some(palette);
        let view: &NSView = self;
        view.setNeedsDisplay(true);
    }
}
