use ardia_state::TabId;
use ardia_state::settings::SettingsPatch;
use ardia_state::windows::WindowKind;
use gpui::{Modifiers, MouseButton, MouseDownEvent, Pixels, Point, TestAppContext, point, px};

use super::support::{Browser, SteppedClock, order, release, tab_selector, top_strip, window_of};
use crate::sidebar::strip_drag;

fn chip(tab: &TabId) -> &'static str {
    tab_selector("strip-tab", tab)
}

fn drag(browser: &Browser, cx: &mut TestAppContext, tab: &TabId, to: Point<Pixels>) {
    browser.settle_strip(cx);
    let from = browser.drawn(cx, chip(tab)).center();
    let mut visual = browser.visual(cx);
    visual.simulate_mouse_down(from, MouseButton::Left, Modifiers::none());
    for at in [from + point(px(0.), px(12.)), to] {
        visual.simulate_mouse_move(at, MouseButton::Left, Modifiers::none());
        visual.run_until_parked();
    }
    release(&mut visual, to);
}

#[gpui::test]
fn dragging_a_reverse_shift_range_out_of_the_strip_keeps_both_windows_in_order(
    cx: &mut TestAppContext,
) {
    let _clock = SteppedClock::start();
    let b = top_strip(cx);
    b.patch(cx, SettingsPatch::new().set("minimalismMode", true));
    let first = b.active();
    let [a, middle, z, last] =
        ["a", "middle", "z", "last"].map(|s| b.new_tab(cx, &format!("https://{s}.test/")));
    b.settle_strip(cx);
    b.click(cx, chip(&z));
    b.click_with(cx, chip(&a), Modifiers::shift());
    let page = b.drawn(cx, "page");
    drag(&b, cx, &middle, page.center());
    let state = b.state();
    assert_eq!(state.windows.len(), 2);
    assert_eq!(order(&b), [first, last]);
    let dest = &state.tabs[&middle].window_id;
    assert_eq!(state.windows[dest].tab_ids, [a, middle, z]);
    assert!(window_of(&b, &state).chrome.selection.is_empty());
}

#[gpui::test]
fn dragging_a_disjoint_selection_onto_the_page_edge_never_splits_just_one_tab(
    cx: &mut TestAppContext,
) {
    let _clock = SteppedClock::start();
    let b = top_strip(cx);
    let a = b.active();
    let gap = b.new_tab(cx, "https://gap.test/");
    let z = b.new_tab(cx, "https://last.test/");
    b.settle_strip(cx);
    b.click_with(cx, chip(&a), crate::keybindings::primary_modifiers());
    let page = b.drawn(cx, "page");
    drag(&b, cx, &a, page.origin + point(px(20.), px(24.)));
    let state = b.state();
    assert_eq!(order(&b), [gap]);
    assert_eq!(state.windows[&state.tabs[&a].window_id].tab_ids, [a, z]);
    assert!(state.splits.is_empty());
}

#[gpui::test]
fn grabbing_the_tab_just_shift_clicked_can_be_a_second_press(cx: &mut TestAppContext) {
    let _clock = SteppedClock::start();
    let b = top_strip(cx);
    let kept = b.active();
    let a = b.new_tab(cx, "https://a.test/");
    let z = b.new_tab(cx, "https://z.test/");
    b.settle_strip(cx);
    b.click_with(cx, chip(&a), Modifiers::shift());
    b.settle_strip(cx);
    let from = b.drawn(cx, chip(&a)).center();
    let to = b.drawn(cx, "page").center();
    let mut visual = b.visual(cx);
    visual.simulate_event(MouseDownEvent {
        position: from,
        modifiers: Modifiers::none(),
        button: MouseButton::Left,
        click_count: 2,
        first_mouse: false,
    });
    visual.simulate_mouse_move(to, MouseButton::Left, Modifiers::none());
    release(&mut visual, to);
    let state = b.state();
    assert_eq!(order(&b), [kept]);
    assert_eq!(state.windows[&state.tabs[&a].window_id].tab_ids, [a, z]);
}

#[gpui::test]
fn escape_preserves_the_selection_and_a_new_drag_only_takes_its_own_tab(cx: &mut TestAppContext) {
    let _clock = SteppedClock::start();
    let b = top_strip(cx);
    let other = b.active();
    let a = b.new_tab(cx, "https://a.test/");
    let z = b.new_tab(cx, "https://z.test/");
    b.settle_strip(cx);
    b.click_with(cx, chip(&a), Modifiers::shift());
    b.settle_strip(cx);
    let from = b.drawn(cx, chip(&a)).center();
    let to = b.drawn(cx, "page").center();
    let mut visual = b.visual(cx);
    visual.simulate_mouse_down(from, MouseButton::Left, Modifiers::none());
    visual.simulate_mouse_move(to, MouseButton::Left, Modifiers::none());
    assert!(cx.update(|cx| cx.has_active_drag()));
    b.keys(cx, "escape");
    release(&mut visual, to);
    assert_eq!(b.state().windows.len(), 1);
    assert_eq!(
        window_of(&b, &b.state()).chrome.selection,
        [z.clone(), a.clone()]
    );
    drag(&b, cx, &other, to);
    assert_eq!(order(&b), [a, z]);
    assert_eq!(b.state().windows.len(), 2);
}

#[gpui::test]
fn dropping_the_whole_selection_into_another_window_closes_only_the_source(
    cx: &mut TestAppContext,
) {
    let _clock = SteppedClock::start();
    let b = top_strip(cx);
    let a = b.active();
    let middle = b.new_tab(cx, "https://middle.test/");
    let z = b.new_tab(cx, "https://last.test/");
    let target = b
        .host
        .open_window(WindowKind::Main, Some("https://kept.test/"))
        .unwrap();
    let kept = b.state().windows[&target].tab_ids[0].clone();
    b.settle_strip(cx);
    b.click_with(cx, chip(&a), Modifiers::shift());
    let source = strip_drag::with(|d| d.windows[&b.window]);
    strip_drag::note_bounds(
        &target,
        strip_drag::ScreenRect {
            x: source.x + source.w,
            ..source
        },
    );
    strip_drag::set_insert(&target, Some(0));
    drag(&b, cx, &middle, point(px(source.w + 40.), px(20.)));
    strip_drag::forget_window(&target);
    let state = b.state();
    assert!(!state.windows.contains_key(&b.window));
    assert_eq!(state.windows.len(), 1);
    assert_eq!(state.windows[&target].tab_ids, [a, middle, z, kept]);
    assert_eq!(state.focus_order.first(), Some(&target));
}

#[gpui::test]
fn every_multi_selection_and_grab_point_agrees_on_page_and_desktop_drops(cx: &mut TestAppContext) {
    let _clock = SteppedClock::start();
    for mask in 0u8..8 {
        for grab in 0..3 {
            if mask.count_ones() < 2 || mask & (1 << grab) == 0 {
                continue;
            }
            for outside in [false, true] {
                let b = top_strip(cx);
                b.new_tab(cx, "https://b.test/");
                b.new_tab(cx, "https://c.test/");
                let all = order(&b);
                let (moving, kept): (Vec<_>, Vec<_>) = (0..3).partition(|i| mask & (1 << i) != 0);
                let tabs =
                    |indices: &[usize]| indices.iter().map(|&i| all[i].clone()).collect::<Vec<_>>();
                let moving = tabs(&moving);
                b.select_tabs(cx, moving.iter().rev().cloned().collect());
                b.settle_strip(cx);
                let page = b.drawn(cx, "page");
                let to = if outside {
                    point(page.right() + px(400.), page.center().y)
                } else {
                    page.center()
                };
                drag(&b, cx, &all[grab], to);
                let state = b.state();
                assert_eq!(state.tabs.len(), all.len());
                if kept.is_empty() {
                    assert_eq!(state.windows.len(), 1);
                    assert_eq!(order(&b), all);
                } else {
                    assert_eq!(state.windows.len(), 2);
                    assert_eq!(order(&b), tabs(&kept));
                    assert_eq!(
                        state.windows[&state.tabs[&all[grab]].window_id].tab_ids,
                        moving
                    );
                }
                b.remove_window(cx);
            }
        }
    }
}
