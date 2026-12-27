use ardia_state::TabId;
use ardia_state::tabs::Tab;
use gpui::{App, ClickEvent, MouseDownEvent, Window};

use super::note_switch_press;
use crate::msg::Msg;
use crate::sidebar::{motion_clock, strip_counts, tab_row};
use crate::window::chrome::Chrome;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum TabPress {
    Immediate,
    OnRelease,
    Selected,
}

impl TabPress {
    pub(super) fn new(c: &Chrome, tab: &TabId) -> Self {
        if tab_row::holds_selection(c, tab) {
            Self::Selected
        } else if crate::window::active_switch::picks_on_release(c, tab) {
            Self::OnRelease
        } else {
            Self::Immediate
        }
    }

    pub(super) fn defers(self, event: &MouseDownEvent, clicks: usize) -> bool {
        match self {
            Self::Immediate => false,
            Self::OnRelease => tab_row::plain_press(event, clicks),
            Self::Selected => !event.modifiers.modified(),
        }
    }

    pub(super) fn pick(
        self,
        c: &Chrome,
        tab: &Tab,
    ) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
        let emit = c.emit.clone();
        let id = tab.id.clone();
        let pick_window = c.window.id.clone();
        let target = crate::click_chain::tab_target(tab);
        move |event, window, cx| {
            if let ClickEvent::Mouse(click) = event {
                let clicks = crate::click_chain::click(&target, event, window);
                if !self.defers(&click.down, clicks) {
                    return;
                }
                note_switch_press(pick_window.as_str(), &id, click.up.position);
                strip_counts::note_pick(&pick_window, motion_clock::now());
            }
            emit.send(
                Msg::PickTab {
                    tab: id.clone(),
                    toggle: false,
                    range: false,
                },
                window,
                cx,
            );
        }
    }
}
