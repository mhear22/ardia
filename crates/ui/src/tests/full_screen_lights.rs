use gpui::TestAppContext;
use state::model::TabLayout;
use state::shortcuts::Platform;

use super::support::{Browser, DrawnPlatform, SteppedClock, tab_selector, top_strip};
use crate::window::layout::ChromeLayout;

fn toggle_full_screen(browser: &Browser, cx: &mut TestAppContext) {
    browser.update(cx, |_, window, _| window.toggle_fullscreen());
    cx.run_until_parked();
    browser.redraw(cx);
}

fn layout(browser: &Browser, cx: &mut TestAppContext) -> ChromeLayout {
    browser
        .view(cx, |view| view.chrome_layout())
        .expect("the window is laid out")
}

#[gpui::test]
fn top_tabs_and_their_window_buttons_stay_put_in_full_screen(cx: &mut TestAppContext) {
    let _platform = DrawnPlatform::on(cx, Platform::Mac);
    let _clock = SteppedClock::start();
    let browser = top_strip(cx);
    let tab = browser.new_tab(cx, "https://one.test/");
    browser.settle_strip(cx);
    let place = |cx: &mut TestAppContext| {
        let shown = layout(&browser, cx);
        (
            browser.drawn(cx, tab_selector("strip-tab", &tab)),
            shown.lights,
            shown.strip,
            shown.card.y,
        )
    };
    let windowed = place(cx);
    assert!(windowed.1.is_some());
    assert!(!layout(&browser, cx).window_frame.full_screen);

    toggle_full_screen(&browser, cx);
    assert!(layout(&browser, cx).window_frame.full_screen);
    assert_eq!(place(cx), windowed);
    assert!(layout(&browser, cx).keeps_lights_in_full_screen());

    toggle_full_screen(&browser, cx);
    assert_eq!(place(cx), windowed);
}

#[gpui::test]
fn sidebars_leave_full_screen_to_the_system_title_bar(cx: &mut TestAppContext) {
    let _platform = DrawnPlatform::on(cx, Platform::Mac);
    let browser = top_strip(cx);
    toggle_full_screen(&browser, cx);
    assert!(layout(&browser, cx).keeps_lights_in_full_screen());
    browser.set_tab_layout(cx, TabLayout::Sidebar);
    browser.redraw(cx);
    let sidebar = layout(&browser, cx);
    assert_eq!(sidebar.lights, None);
    assert!(!sidebar.keeps_lights_in_full_screen());
}

#[gpui::test]
fn only_the_mac_keeps_window_buttons_in_a_full_screen_strip(cx: &mut TestAppContext) {
    for platform in [Platform::Linux, Platform::Windows] {
        let _platform = DrawnPlatform::on(cx, platform);
        let browser = top_strip(cx);
        toggle_full_screen(&browser, cx);
        assert_eq!(layout(&browser, cx).lights, None, "{platform:?}");
    }
}
