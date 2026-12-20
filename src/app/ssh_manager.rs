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
    arrange: impl Fn(&AppWindow, &[String]) -> bool + 'static,
) {
    let weak = window.as_weak();
    let source = store.clone();
    window.on_manage_ssh(move |group, deleting| {
        let Some(w) = weak.upgrade() else { return };
        let mut rows = styled_session_rows(&source.borrow(), "");
        rows.retain(|r| r.ssh && !r.builtin && !r.id.starts_with("system:")
            && !r.id.starts_with(agents::AGENT_ID_PREFIX)
            && (group.is_empty() || group_in_subtree(&r.group, &group)));
        for row in &mut rows { row.checked = !group.is_empty(); }
        w.set_manager_count(if group.is_empty() { 0 } else { rows.len() as i32 });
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
    window.on_manager_apply(move |delete, tile| {
        let Some(w) = weak.upgrade() else { return };
        if !w.get_manager_open() || w.get_manager_confirm() != delete { return; }
        let targets: Vec<_> = w.get_manager_rows().iter().filter(|r| r.checked).collect();
        if targets.is_empty() { return; }
        let valid: Vec<_> = {
            let s = store.borrow();
            targets.iter().filter(|r| s.get(&r.id).is_some_and(|item| {
                item.kind == SessionKind::Ssh && item.host == r.host.as_str()
                    && item.port as i32 == r.port && item.name == r.name.as_str()
                    && item.login_user() == r.user.as_str()
                    && (if item.group.is_empty() { "default" } else { &item.group }) == r.group.as_str()
            })).map(|r| r.id.to_string()).collect()
        };
        if tile {
            if delete || !(2..=4).contains(&targets.len()) { return; }
            if valid.len() != targets.len() {
                w.set_manager_message(t("清单已变更，请关闭后重新选择。", "List changed. Reopen and select again.").into());
                return;
            }
            w.set_manager_open(false);
            w.invoke_set_sync_input(false);
            // connect-session appends a terminal synchronously before starting
            // the worker. A suppressed click or cancelled prompt adds none.
            let terms = w.get_terminals();
            let mut opened = Vec::new();
            for id in valid {
                let before = terms.row_count();
                w.invoke_connect_session(id.into());
                if terms.row_count() == before + 1 {
                    if let Some(term) = terms.row_data(before) {
                        opened.push(term.id.to_string());
                    }
                }
            }
            if opened.len() != targets.len() || !arrange(&w, &opened) {
                w.set_ssh_import_hint(format!("{} {}/{}", t("未分屏，已发起连接", "Split skipped, started"), opened.len(), targets.len()).into());
            }
        } else if delete {
            if valid.len() != targets.len() {
                w.set_manager_message(t("清单已变更，未删除。请关闭后重新选择。", "List changed. Nothing deleted. Reopen and select again.").into());
                return;
            }
            let result = store.borrow_mut().remove_ssh_batch(&valid);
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
