use ardia_state::TabId;
use ardia_state::model::{Orientation, TabPin};
use ardia_state::settings::SettingsPatch;
use gpui::{Modifiers, TestAppContext};

use super::support::{Browser, SteppedClock, tab_selector, top_strip, window_of};
use crate::sidebar::row_look;

fn highlighted(browser: &Browser, cx: &mut TestAppContext, part: &str, tab: &TabId) -> bool {
    let bounds = browser.drawn(cx, tab_selector(part, tab));
    browser.update(cx, |view, window, _| {
        let at = bounds.center().scale(window.scale_factor());
        let fill = row_look::tokens_for(view.look()).multi_selected;
        window.painted_quads().iter().any(|quad| {
            quad.background.as_solid() == Some(fill)
                && quad.bounds.contains(&at)
                && quad.content_mask.bounds.contains(&at)
        })
    })
}

#[gpui::test]
fn shift_click_paints_the_inclusive_range_in_both_directions_in_minimalism(
    cx: &mut TestAppContext,
) {
    let _clock = SteppedClock::start();
    let browser = top_strip(cx);
    browser.patch(cx, SettingsPatch::new().set("minimalismMode", true));
    let tabs =
        ["a", "b", "c", "d", "e"].map(|s| browser.new_tab(cx, &format!("https://{s}.test/")));
    let chip = |i: usize| tab_selector("strip-tab", &tabs[i]);
    browser.settle_strip(cx);
    browser.click(cx, chip(2));
    browser.settle_strip(cx);
    let check = |cx: &mut TestAppContext, expected: &[usize]| {
        browser.settle_strip(cx);
        let selection = window_of(&browser, &browser.state()).chrome.selection;
        assert_eq!(
            selection,
            expected
                .iter()
                .map(|&i| tabs[i].clone())
                .collect::<Vec<_>>()
        );
        for (i, tab) in tabs.iter().enumerate() {
            assert_eq!(
                highlighted(&browser, cx, "strip-tab", tab),
                expected.contains(&i),
                "tab {i} in {expected:?}"
            );
        }
    };
    check(cx, &[]);
    browser.click_with(cx, chip(4), Modifiers::shift());
    check(cx, &[2, 3, 4]);
    browser.click_with(cx, chip(0), Modifiers::shift());
    check(cx, &[2, 1, 0]);
    browser.click_with(cx, chip(1), Modifiers::shift());
    check(cx, &[2, 1]);
    let primary = crate::keybindings::primary_modifiers();
    browser.click_with(cx, chip(4), primary);
    check(cx, &[2, 1, 4]);
    browser.click_with(cx, chip(1), primary);
    check(cx, &[2, 4]);
    assert_eq!(browser.active(), tabs[2]);
    browser.click(cx, chip(4));
    check(cx, &[]);
    assert_eq!(browser.active(), tabs[4]);
}

#[gpui::test]
fn a_selection_marks_the_pinned_tab_and_only_the_selected_side_of_a_split(cx: &mut TestAppContext) {
    let _clock = SteppedClock::start();
    let browser = top_strip(cx);
    let pinned = browser.new_tab(cx, "https://pinned.test/");
    browser.set_pin(cx, &pinned, Some(TabPin::Tile { folder: None }));
    let left = browser.new_tab(cx, "https://left.test/");
    let right = browser.new_tab(cx, "https://right.test/");
    browser.split_tabs(
        cx,
        vec![left.clone(), right.clone()],
        Orientation::Horizontal,
    );
    browser.activate_tab(cx, &left);
    browser.settle_split_motion(cx);
    browser.select_tabs(cx, vec![pinned.clone(), left.clone()]);
    browser.settle_strip(cx);
    assert!(highlighted(&browser, cx, "strip-pin", &pinned));
    assert!(highlighted(&browser, cx, "strip-split-title", &left));
    assert!(!highlighted(&browser, cx, "strip-split-title", &right));
}
