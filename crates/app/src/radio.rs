//! macOS lets a radio button be clicked only on its circle and title. The chips and dots draw
//! something bigger, so for them every point inside counts.
use objc2::rc::Retained;
use objc2::{define_class, msg_send, MainThreadMarker, MainThreadOnly};
use objc2_app_kit::*;
use objc2_foundation::*;

define_class!(
    #[unsafe(super(NSButtonCell, NSActionCell, NSCell, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "UndertoneRadioCell"]
    pub struct RadioCell;

    impl RadioCell {
        #[unsafe(method(hitTestForEvent:inRect:ofView:))]
        fn hit_test(&self, _: &NSEvent, _: NSRect, _: &NSView) -> NSCellHitResult {
            NSCellHitResult::ContentArea | NSCellHitResult::TrackableArea
        }
    }
);

/// Makes `button` a radio button that can be clicked anywhere.
pub fn make_radio(button: &NSButton, mtm: MainThreadMarker) {
    let cell: Retained<RadioCell> = unsafe { msg_send![RadioCell::alloc(mtm), init] };
    button.setCell(Some(&cell));
    button.setButtonType(NSButtonType::Radio);
}
