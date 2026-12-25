use super::{
    MacWindowState,
    layout_writes::{self, Writer},
};
use gpui::{Pixels, Point, px};
use objc2::{
    DefinedClass as _, MainThreadMarker, MainThreadOnly, define_class, msg_send, rc::Retained, sel,
};
use objc2_app_kit::{
    NSAutoresizingMaskOptions, NSButton, NSEvent, NSTrackingArea, NSTrackingAreaOptions, NSView,
    NSWindow, NSWindowButton, NSWindowOrderingMode, NSWindowStyleMask,
};
use objc2_foundation::{NSPoint, NSRect, NSSize};
use std::cell::Cell;

define_class!(
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[name = "GPUIFullscreenLightsView"]
    #[ivars = Cell<bool>]
    struct LightsView;

    impl LightsView {
        #[unsafe(method(mouseEntered:))]
        fn mouse_entered(&self, _event: &NSEvent) {
            self.set_hovered(true);
        }

        #[unsafe(method(mouseExited:))]
        fn mouse_exited(&self, _event: &NSEvent) {
            self.set_hovered(false);
        }

        #[unsafe(method(_mouseInGroup:))]
        fn mouse_in_group(&self, _button: &NSButton) -> bool {
            self.ivars().get()
        }
    }
);

impl LightsView {
    fn new(mtm: MainThreadMarker, frame: NSRect) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(Cell::new(false));
        let this: Retained<Self> = unsafe { msg_send![super(this), initWithFrame: frame] };
        let hover = unsafe {
            NSTrackingArea::initWithRect_options_owner_userInfo(
                <NSTrackingArea as objc2::AnyThread>::alloc(),
                NSRect::ZERO,
                NSTrackingAreaOptions::MouseEnteredAndExited
                    | NSTrackingAreaOptions::ActiveAlways
                    | NSTrackingAreaOptions::InVisibleRect,
                Some(&this),
                None,
            )
        };
        this.addTrackingArea(&hover);
        this
    }

    fn set_hovered(&self, hovered: bool) {
        self.ivars().set(hovered);
        for button in self.subviews() {
            button.setNeedsDisplay(true);
        }
    }
}

pub(super) struct FullscreenLights {
    view: Retained<LightsView>,
    title_bar_window: Option<Retained<NSWindow>>,
}

impl FullscreenLights {
    fn new(window: &NSWindow) -> Option<Self> {
        let mtm = MainThreadMarker::new()?;
        let frame_view = unsafe { window.contentView()?.superview()? };
        let standard = MacWindowState::buttons_of(window)?;
        let first = standard.close.frame().origin.x;
        let style = window.styleMask() - NSWindowStyleMask::FullScreen;
        let view = LightsView::new(mtm, NSRect::ZERO);
        let mut size = NSSize::ZERO;
        for (kind, beside, action, enabled) in [
            (
                NSWindowButton::CloseButton,
                &standard.close,
                sel!(performClose:),
                true,
            ),
            (
                NSWindowButton::MiniaturizeButton,
                &standard.minimize,
                sel!(performMiniaturize:),
                false,
            ),
            (
                NSWindowButton::ZoomButton,
                &standard.zoom,
                sel!(toggleFullScreen:),
                true,
            ),
        ] {
            let button = NSWindow::standardWindowButton_forStyleMask(kind, style, mtm)?;
            button.setFrameOrigin(NSPoint::new(beside.frame().origin.x - first, 0.));
            unsafe {
                button.setTarget(Some(window));
                button.setAction(Some(action));
            }
            button.setEnabled(enabled);
            let frame = button.frame();
            size.width = size.width.max(frame.origin.x + frame.size.width);
            size.height = size.height.max(frame.size.height);
            view.addSubview(&button);
        }
        view.setFrameSize(size);
        view.setAutoresizingMask(
            NSAutoresizingMaskOptions::ViewMaxXMargin
                | if frame_view.isFlipped() {
                    NSAutoresizingMaskOptions::ViewMaxYMargin
                } else {
                    NSAutoresizingMaskOptions::ViewMinYMargin
                },
        );
        layout_writes::record_in_window(Writer::TrafficLights, window);
        frame_view.addSubview_positioned_relativeTo(&view, NSWindowOrderingMode::Above, None);
        Some(Self {
            view,
            title_bar_window: None,
        })
    }

    fn place(&self, window: &NSWindow, position: Point<Pixels>, alpha: f64) {
        let Some(frame_view) = (unsafe { self.view.superview() }) else {
            return;
        };
        let height = self.view.frame().size.height;
        let top = position.y.to_f64();
        let y = if frame_view.isFlipped() {
            top
        } else {
            frame_view.bounds().size.height - top - height
        };
        let origin = NSPoint::new(position.x.to_f64(), y);
        if super::finite_point(origin) && self.view.frame().origin != origin {
            layout_writes::record_in_window(Writer::TrafficLights, window);
            self.view.setFrameOrigin(origin);
        }
        self.fade(alpha);
    }

    pub(super) fn fade(&self, alpha: f64) {
        if self.view.alphaValue() != alpha {
            self.view.setAlphaValue(alpha);
        }
    }

    fn cover_title_bar(&mut self, window: &NSWindow) {
        let title_bar_window = window
            .standardWindowButton(NSWindowButton::CloseButton)
            .and_then(|close| close.window())
            .filter(|owner| !std::ptr::eq(&**owner, window));
        if self.title_bar_window != title_bar_window {
            self.uncover_title_bar();
            self.title_bar_window = title_bar_window;
        }
        if let Some(title_bar) = &self.title_bar_window {
            title_bar.setAlphaValue(0.);
            title_bar.setIgnoresMouseEvents(true);
        }
    }

    fn uncover_title_bar(&mut self) {
        if let Some(title_bar) = self.title_bar_window.take() {
            title_bar.setAlphaValue(1.);
            title_bar.setIgnoresMouseEvents(false);
        }
    }
}

impl Drop for FullscreenLights {
    fn drop(&mut self) {
        self.uncover_title_bar();
        self.view.removeFromSuperview();
    }
}

impl MacWindowState {
    pub(super) fn sync_fullscreen_lights(&mut self) {
        let position = self.traffic_light_position.filter(|position| {
            self.integrates_fullscreen_lights
                && self.uses_fullscreen_backdrop()
                && position.x >= px(0.)
        });
        let had = self.fullscreen_lights.is_some();
        let mut lights = self.fullscreen_lights.take();
        if let Some(position) = position {
            let window = self.native_window();
            if lights.is_none() {
                lights = FullscreenLights::new(window);
            }
            if let Some(lights) = &mut lights {
                lights.place(window, position, self.traffic_light_alpha);
                lights.cover_title_bar(window);
            }
        } else {
            drop(lights.take());
        }
        self.fullscreen_lights = lights;
        if had || self.fullscreen_lights.is_some() {
            self.update_native_titlebar_visibility();
        }
    }
}
