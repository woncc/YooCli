//! The manager snapshots saved SSH rows only. Revalidate the selection before
//! dispatch so a second window cannot silently change a destructive operation.
use super::*;

fn select(rows: &ModelRc<SessionInfo>, index: i32, anchor: i32, additive: bool, range: bool) -> i32 {
    let Some(item) = rows.row_data(index as usize) else { return anchor };
    let extend = range && anchor >= 0 && (anchor as usize) < rows.row_count();
    for i in 0..rows.row_count() {
        let Some(mut row) = rows.row_data(i) else { continue };
        let checked = if extend {
            (anchor.min(index)..=anchor.max(index)).contains(&(i as i32)) || (additive && row.checked)
        } else if additive {
            if i == index as usize { !item.checked } else { row.checked }
        } else {
            i == index as usize
        };
        if row.checked != checked {
            row.checked = checked;
            rows.set_row_data(i, row);
        }
    }
    if extend { anchor } else { index }
}

pub(super) fn wire(
    window: &AppWindow,
    store: Rc<RefCell<ConfigStore>>,
    registry: Rc<WindowRegistry<slint::Weak<AppWindow>>>,
    sessions: Rc<VecModel<SessionInfo>>,
) {
    let quick = store.clone();
    window.on_is_home(|id| id.is_empty() || id == "welcome" || id.starts_with("picker-"));
    let weak = window.as_weak();
    window.on_quick_rows(move |query, recent| {
        let mut rows = styled_session_rows(&quick.borrow(), &query);
        rows.retain(|r| !r.id.is_empty());
        if recent {
            let Some(w) = weak.upgrade() else { return ModelRc::default() };
            let by_id: HashMap<_, _> = rows.into_iter().map(|r| (r.id.to_string(), r)).collect();
            rows = w.get_recent_sessions().iter().filter_map(|item| {
                let mut row = by_id.get(item.id.as_str())?.clone();
                row.event_id = item.event_id;
                row.event_time = item.timestamp;
                Some(row)
            }).collect();
        }
        ModelRc::new(VecModel::from(rows))
    });
    window.on_quick_select(|rows, index, anchor, additive, range| {
        select(&rows, index, anchor, additive, range)
    });
    let weak = window.as_weak();
    window.on_quick_open(move |pane, rows, index| {
        let Some(w) = weak.upgrade() else { return };
        // Snapshot before the first connection replaces the picker component.
        let ids: Vec<_> = rows.iter().enumerate()
            .filter(|(i, r)| if index < 0 { r.checked } else { *i == index as usize })
            .map(|(_, r)| r.id).collect();
        w.invoke_pane_focus(pane);
        for id in ids { w.invoke_select_session(id, true); }
    });

    let weak = window.as_weak();
    let source = store.clone();
    window.on_quick_delete(move |rows| {
        if rows.iter().any(|r| !r.event_id.is_empty()) { return; }
        let Some(w) = weak.upgrade() else { return };
        let targets: Vec<_> = rows.iter().filter(|r| r.checked && !r.builtin).collect();
        if targets.is_empty() { return; }
        w.set_manager_count(targets.len() as i32);
        w.set_manager_rows(ModelRc::new(VecModel::from(targets)));
        w.set_manager_message(SharedString::new());
        w.set_home_delete(true);
        w.set_manager_confirm(true);
        w.set_manager_open(true);
    });
    let weak = window.as_weak();
    window.on_manage_ssh(move |group, deleting| {
        let Some(w) = weak.upgrade() else { return };
        let mut rows = styled_session_rows(&source.borrow(), "");
        rows.retain(|r| r.ssh && !r.builtin && !r.id.starts_with("system:")
            && !r.id.starts_with(agents::AGENT_ID_PREFIX)
            && (group.is_empty() || group_in_subtree(&r.group, &group)));
        for row in &mut rows { row.checked = !group.is_empty(); }
        w.set_manager_count(if group.is_empty() { 0 } else { rows.len() as i32 });
        w.set_home_delete(false);
        w.set_manager_anchor(-1);
        w.set_manager_confirm(deleting && !rows.is_empty());
        w.set_manager_message(SharedString::new());
        w.set_manager_group(group);
        w.set_manager_rows(ModelRc::from(Rc::new(VecModel::from(rows))));
        w.set_manager_open(true);
    });

    let weak = window.as_weak();
    window.on_manager_select(move |index, additive, range| {
        let Some(w) = weak.upgrade() else { return };
        if w.get_manager_confirm() { return; }
        let rows = w.get_manager_rows();
        // Native mouse events can carry modifiers without a preceding
        // keyboard event (for example from macOS accessibility tools).
        #[cfg(target_os = "macos")]
        let (additive, range) = {
            use objc2_app_kit::{NSApplication, NSEventModifierFlags as Flags, NSEventType};
            let flags = objc2::MainThreadMarker::new()
                .and_then(|mtm| NSApplication::sharedApplication(mtm).currentEvent())
                .filter(|event| event.r#type() == NSEventType::LeftMouseDown)
                .map(|event| event.modifierFlags())
                .unwrap_or_else(Flags::empty);
            (
                additive || flags.intersects(Flags::Control | Flags::Command),
                range || flags.contains(Flags::Shift),
            )
        };
        let anchor = select(&rows, index, w.get_manager_anchor(), additive, range);
        w.set_manager_anchor(anchor);
        w.set_manager_count(rows.iter().filter(|r| r.checked).count() as i32);
        w.set_manager_message(SharedString::new());
    });

    let weak = window.as_weak();
    window.on_manager_apply(move |delete| {
        let Some(w) = weak.upgrade() else { return };
        if !w.get_manager_open() || w.get_manager_confirm() != delete { return; }
        let targets: Vec<_> = w.get_manager_rows().iter().filter(|r| r.checked).collect();
        if targets.is_empty() { return; }
        let valid: Vec<_> = {
            let s = store.borrow();
            targets.iter().filter(|r| s.get(&r.id).is_some_and(|item| {
                !r.builtin && (item.kind == SessionKind::Ssh) == r.ssh
                    && (r.ssh || (delete && w.get_home_delete()))
                    && item.host == r.host.as_str()
                    && item.port as i32 == r.port && item.name == r.name.as_str()
                    && item.login_user() == r.user.as_str()
                    && (if item.group.is_empty() { "default" } else { &item.group }) == r.group.as_str()
            })).map(|r| r.id.to_string()).collect()
        };
        if delete {
            if valid.len() != targets.len() {
                w.set_manager_message(t("清单已变更，未删除。请关闭后重新选择。", "List changed. Nothing deleted. Reopen and select again.").into());
                return;
            }
            let result = if w.get_home_delete() {
                store.borrow_mut().remove_saved_batch(&valid)
            } else {
                store.borrow_mut().remove_ssh_batch(&valid)
            };
            if result.is_err() {
                w.set_manager_message(t("保存失败，未删除任何连接", "Save failed. Nothing deleted.").into());
                return;
            }
            sync_sessions_for_window(&weak, &store.borrow(), &sessions);
            registry.broadcast_config_changed();
            w.set_manager_open(false);
            w.set_ssh_import_hint(format!("{} {}", t("已删除", "Deleted"), valid.len()).into());
        } else {
            w.set_manager_open(false);
            let before = w.get_tabs().row_count();
            for id in valid { w.invoke_connect_session(id.into()); }
            let started = w.get_tabs().row_count().saturating_sub(before);
            w.set_ssh_import_hint(format!("{} {started}/{}", t("已发起连接", "Started"), targets.len()).into());
        }
    });
}

#[test]
fn ssh_selection_preserves_anchor_and_toggles_individual_rows() {
    let rows: ModelRc<SessionInfo> =
        ModelRc::from(Rc::new(VecModel::from(vec![SessionInfo::default(); 5])));
    let checked = || rows.iter().map(|r| r.checked).collect::<Vec<_>>();
    let anchor = select(&rows, 0, -1, false, false);
    let anchor = select(&rows, 4, anchor, true, false);
    assert_eq!(checked(), [true, false, false, false, true]);
    assert_eq!(select(&rows, 2, anchor, false, true), 4);
    assert_eq!(checked(), [false, false, true, true, true]);
    select(&rows, 3, anchor, true, false);
    assert_eq!(checked(), [false, false, true, false, true]);
}
