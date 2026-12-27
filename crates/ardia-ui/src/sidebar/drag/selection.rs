use ardia_state::TabId;
use std::collections::HashSet;

use super::{DRAGS, DragState, split_row_id, with_window};

pub(crate) fn selected_in_order(order: &[TabId], selection: &[TabId]) -> Vec<TabId> {
    let selected: HashSet<_> = selection.iter().collect();
    order
        .iter()
        .filter(|t| selected.contains(t))
        .cloned()
        .collect()
}

pub(crate) fn note_strip_drag(window: &str, tab: &TabId, moving: Vec<TabId>) {
    with_window(window, |s| {
        s.phase = DragState::Strip {
            tab: tab.clone(),
            moving,
        };
    });
}

pub(crate) fn page_drag(window: &str) -> Option<TabId> {
    DRAGS.with_borrow(|drags| match &drags.get(window)?.phase {
        DragState::Active(drag) => Some(drag.tab.clone()),
        DragState::Strip { tab, .. } => Some(tab.clone()),
        _ => None,
    })
}

pub(crate) fn clear_strip_drag(window: &str) {
    DRAGS.with_borrow_mut(|drags| {
        if let Some(s) = drags.get_mut(window)
            && matches!(s.phase, DragState::Strip { .. })
        {
            s.phase = DragState::Idle;
        }
    });
}

fn with_carried<R>(window: &str, tab: &TabId, read: impl FnOnce(&[TabId]) -> R) -> R {
    DRAGS.with_borrow(|drags| match drags.get(window).map(|s| &s.phase) {
        Some(DragState::Strip { tab: from, moving }) if from == tab && !moving.is_empty() => {
            read(moving)
        }
        Some(DragState::Active(drag))
            if !drag.moving.is_empty()
                && (split_row_id(tab).is_some() || drag.moving.contains(tab)) =>
        {
            read(&drag.moving)
        }
        _ => read(std::slice::from_ref(tab)),
    })
}

pub(crate) fn carries_multiple(window: &str, tab: &TabId) -> bool {
    with_carried(window, tab, |tabs| tabs.len() > 1)
}

pub fn carried_tabs(window: &str, tab: &TabId) -> Vec<TabId> {
    with_carried(window, tab, <[TabId]>::to_vec)
}
