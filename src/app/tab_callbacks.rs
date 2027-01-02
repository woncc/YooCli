use super::*;

/// Unknown online shells are protected. Never query a remote host to
/// decide whether a close click should be destructive.
pub(super) fn needs_tab_warning(buffer: &TermBuffer) -> bool {
    let screen = buffer.parser.screen();
    if screen.alternate_screen() { return true; }
    if let Some(running) = buffer.command_running { return running; }
    let line = super::auth_prompt::cursor_line(screen);
    let line = line.trim_end();
    // A progress meter ending in a percentage is not a zsh prompt.
    if line.strip_suffix('%').is_some_and(|s| s.ends_with(|c: char| c.is_ascii_digit())) {
        return true;
    }
    let idle = matches!(line, "$" | "#" | "%")
        || super::prompt_hint::typed_after_prompt(line) == Some("")
        || (line.ends_with('>') && (line.starts_with("PS ") || line.as_bytes().get(1..3) == Some(b":\\")));
    !idle
}

fn cycle_target(
    mut windows: Vec<(u64, Vec<PaneInfo>)>,
    window: u64,
    active: SharedString,
    reverse: bool,
) -> Option<(u64, i32, SharedString)> {
    windows.sort_by_key(|(id, _)| *id);
    let mut order = Vec::new();
    for (id, mut panes) in windows {
        panes.sort_by(|a, b| a.y.total_cmp(&b.y).then(a.x.total_cmp(&b.x)));
        for pane in panes {
            order.extend(pane.tabs.iter().map(|tab| (id, pane.id, tab.id)));
        }
    }
    if order.len() < 2 { return None; }
    let current = order.iter().position(|(id, _, tab)| *id == window && *tab == active)?;
    let next = if reverse { current + order.len() - 1 } else { current + 1 };
    Some(order[next % order.len()].clone())
}

#[test]
fn cycle_crosses_visual_panes_and_registered_windows_both_ways() {
    let pane = |id, x, y, names: &[&str]| PaneInfo {
        id, x, y,
        tabs: ModelRc::new(VecModel::from(names.iter()
            .map(|name| TabInfo { id: (*name).into(), ..Default::default() })
            .collect::<Vec<_>>())),
        ..Default::default()
    };
    let windows = vec![
        (8, vec![pane(1, 0., 0., &["welcome"])]),
        (2, vec![pane(3, 0., 300., &["c"]), pane(2, 400., 0., &["b"]),
                 pane(1, 0., 0., &["welcome", "a"])]),
    ];
    let order = [(2, 1, "welcome"), (2, 1, "a"), (2, 2, "b"), (2, 3, "c"), (8, 1, "welcome")];
    for (i, &(id, _, tab)) in order.iter().enumerate() {
        for reverse in [false, true] {
            let (target, p, name) = order[(i + if reverse { 4 } else { 1 }) % order.len()];
            assert_eq!(cycle_target(windows.clone(), id, tab.into(), reverse), Some((target, p, name.into())));
        }
    }
}

pub(super) fn wire_tab_callbacks(
    window: &AppWindow,
    statuses: TabStatuses,
    window_id: u64,
    core: Rc<AppCore>,
    tabs_model: Rc<VecModel<TabInfo>>,
    terminals_model: Rc<VecModel<TerminalState>>,
    layout: Rc<RefCell<crate::layout::Layout>>,
    content_size: Rc<std::cell::Cell<(f32, f32)>>,
    panes_model: Rc<VecModel<PaneInfo>>,
    splitters_model: Rc<VecModel<SplitterInfo>>,
    handles: Rc<RefCell<HashMap<String, SessionHandle>>>,
    bufs: TermBuffers,
    render_gates: RenderGates,
    sftp_handles: SftpHandles,
    sftp_last_cwd: SftpLastCwd,
    tab_titles: Rc<RefCell<HashMap<String, String>>>,
    // RDP clients owned by this window's tabs (#558).
    rdp: Arc<Mutex<RdpHost>>,
) {
    let weak = window.as_weak();
    window.on_window_tabs(move || {
        let Some(w) = weak.upgrade() else { return ModelRc::default() };
        let mut panes: Vec<_> = w.get_panes().iter().collect();
        panes.sort_by(|a, b| a.y.total_cmp(&b.y).then(a.x.total_cmp(&b.x)));
        let tabs: Vec<_> = panes.iter().flat_map(|p| p.tabs.iter()).collect();
        ModelRc::new(VecModel::from(tabs))
    });
    let weak = window.as_weak();
    let tree = layout.clone();
    window.on_switch_window_tab(move |id| {
        let Some(w) = weak.upgrade() else { return };
        let owner = tree.borrow().leaf_of_tab(&id);
        if let Some(pane) = owner {
            w.invoke_pane_tab_selected(pane as i32, id);
            w.invoke_refocus_terminal();
        }
    });
    // Stable registration order across main windows, visual order inside each.
    {
        let core = Rc::downgrade(&core);
        window.on_cycle_tab(move |reverse| {
            let Some(core) = core.upgrade() else { return };
            let windows: Vec<_> = core.window_states.borrow().iter()
                .filter_map(|(&id, state)| {
                    let w = state.weak.upgrade()?;
                    if w.get_modal_open() || !w.window().is_visible() || w.window().is_minimized() {
                        return None;
                    }
                    Some((id, w))
                }).collect();
            let Some((_, active)) = windows.iter().find(|(id, _)| *id == window_id) else { return };
            let panes = windows.iter().map(|(id, w)| (*id, w.get_panes().iter().collect())).collect();
            let Some((id, pane, tab)) = cycle_target(panes, window_id, active.get_active_tab_id(), reverse)
                else { return };
            let Some((_, target)) = windows.iter().find(|(key, _)| *key == id) else { return };
            target.invoke_pane_tab_selected(pane, tab);
            if id != window_id {
                target.window().with_winit_window(|native| native.focus_window());
            }
            target.invoke_refocus_terminal();
        });
    }

    // Select a tab inside a pane: make it that pane's active tab and focus the
    // pane. refresh_panes propagates active-tab-id (→ sidebar refresh).
    {
        let weak = window.as_weak();
        let layout = layout.clone();
        let content_size = content_size.clone();
        let tabs_model = tabs_model.clone();
        let panes_model = panes_model.clone();
        let splitters_model = splitters_model.clone();
        let bufs_tab_sel = bufs.clone();
        window.on_pane_tab_selected(move |pane_id: i32, id: SharedString| {
            let id = id.to_string();
            {
                let mut lay = layout.borrow_mut();
                lay.focused = pane_id as u64;
                if let Some(l) = lay.leaf_mut(pane_id as u64) {
                    if l.tabs.iter().any(|t| t == &id) {
                        l.active = id.clone();
                    }
                }
            }
            if let Some(w) = weak.upgrade() {
                refresh_panes(
                    &w,
                    &layout.borrow(),
                    content_size.get(),
                    &tabs_model,
                    &panes_model,
                    &splitters_model,
                );
                // Tab just became visible — render any output ingested while it
                // was in the background (e.g. another session was unzipping).
                rebuild_tab_display(&w, &bufs_tab_sel, &id);
            }
        });
    }

    // Drag-to-reorder within a pane's strip (#408). The strip animates the drag on
    // its own and commits exactly once, here, on drop: the tab at `from` is
    // re-inserted at `to` (an index into the strip with `from` removed). Only the
    // pane's own tab order changes; content still shows by active id.
    {
        let weak = window.as_weak();
        let layout = layout.clone();
        let content_size = content_size.clone();
        let tabs_model = tabs_model.clone();
        let panes_model = panes_model.clone();
        let splitters_model = splitters_model.clone();
        window.on_pane_tab_move(move |pane_id: i32, from: i32, to: i32| {
            if from < 0 || to < 0 || from == to {
                return;
            }
            layout
                .borrow_mut()
                .move_tab_within(pane_id as u64, from as usize, to as usize);
            if let Some(w) = weak.upgrade() {
                w.set_drag_active(false);
                refresh_panes(
                    &w,
                    &layout.borrow(),
                    content_size.get(),
                    &tabs_model,
                    &panes_model,
                    &splitters_model,
                );
            }
        });
    }

    {
        let weak = window.as_weak();
        let bufs = bufs.clone();
        window.on_pane_tab_closed(move |_, id| {
            let Some(w) = weak.upgrade() else { return };
            if id == "welcome" || id.is_empty() || !w.get_pending_tab_close().is_empty() {
                return;
            }
            if w.get_confirm_busy_tab() {
                let online = statuses.lock().unwrap().get(id.as_str())
                    .is_some_and(|s| s.state == 1 && !s.disconnecting && !s.is_rdp);
                let transfer = w.get_transfers().iter()
                    .any(|x| x.tab_id == id && matches!(x.state, 0 | 3));
                #[cfg(unix)]
                let foreground = online && crate::terminal::local::foreground_job(&id);
                #[cfg(not(unix))]
                let foreground = false;
                if transfer || foreground || (online && term_buf(&bufs, &id)
                    .is_some_and(|buf| needs_tab_warning(&buf.lock().unwrap())))
                {
                    w.set_pending_tab_close(id);
                    return;
                }
            }
            w.invoke_finish_tab_close(id);
        });
    }

    // Close a tab: tear down its session / buffers, drop it from the models, then
    // remove it from the split tree (which re-homes the pane's active tab and
    // collapses the pane if it becomes empty).
    {
        let weak = window.as_weak();
        let layout = layout.clone();
        let content_size = content_size.clone();
        let tabs_model = tabs_model.clone();
        let terminals_model = terminals_model.clone();
        let handles = handles.clone();
        let bufs = bufs.clone();
        let render_gates = render_gates.clone();
        let sftp_handles = sftp_handles.clone();
        let sftp_last_cwd = sftp_last_cwd.clone();
        let panes_model = panes_model.clone();
        let splitters_model = splitters_model.clone();
        let tab_titles = tab_titles.clone();
        let tab_routes = core.tab_routes.clone();
        let rdp = rdp.clone();
        window.on_finish_tab_close(move |id: SharedString| {
            // The tab may have moved to another window while a dialog was open.
            if layout.borrow().leaf_of_tab(&id).is_none() { return; }
            let id = id.to_string();
            if id == "welcome" {
                return;
            }
            // Editor tab with unsaved edits (#494): ask first; "Discard and
            // close" clears the flag and comes back through here.
            if weak
                .upgrade()
                .is_some_and(|w| close_needs_confirm(&w, &id))
            {
                return;
            }

            if let Some(h) = crate::app::term_buf(&bufs, id.as_str()) {
                h.lock().unwrap().release_history_keep_screen();
            }

            tab_titles.borrow_mut().remove(&id);
            if let Some(handle) = handles.borrow_mut().remove(&id) {
                handle.close();
            }
            // RDP tabs (#558): closing the tab hangs the desktop client up, so
            // the session never outlives the tab that started it.
            super::rdp_tabs::forget(&rdp, &id);
            if let Some(w) = weak.upgrade() {
                super::rdp_tabs::remove_row(&w, &id);
            }
            if let Some(sftp) = sftp_handles.lock().unwrap().remove(&id) {
                sftp.close();
            }
            sftp_last_cwd.lock().unwrap().remove(&id);
            if let Some(gate) = render_gates.lock().unwrap().remove(&id) {
                gate.close();
            }
            prompt_hint::forget(&id);
            bufs.lock().unwrap().remove(&id);
            if let Ok(mut routes) = tab_routes.lock() {
                if let Some(route) = routes.remove(&id) {
                    route.lock().unwrap().statuses.lock().unwrap().remove(&id);
                }
            }

            // Remove from tabs + terminals models.
            let mut idx = None;
            for i in 0..tabs_model.row_count() {
                if tabs_model
                    .row_data(i)
                    .map(|r| r.id.as_str() == id)
                    .unwrap_or(false)
                {
                    idx = Some(i);
                    break;
                }
            }
            if let Some(i) = idx {
                tabs_model.remove(i);
            }
            let mut tidx = None;
            for i in 0..terminals_model.row_count() {
                if terminals_model
                    .row_data(i)
                    .map(|r| r.id.as_str() == id)
                    .unwrap_or(false)
                {
                    tidx = Some(i);
                    break;
                }
            }
            if let Some(i) = tidx {
                terminals_model.remove(i);
            }

            let owner = weak.upgrade().and_then(|w| {
                w.get_editor_docs().iter().find(|doc| doc.id.as_str() == id).map(|doc| doc.owner)
            });
            if let Some(owner) = owner {
                layout.borrow_mut().close_document(&id, &owner);
            } else {
                layout.borrow_mut().remove_tab(&id);
            }
            if let Some(w) = weak.upgrade() {
                // Drop a closed editor tab's document, or orphan the editor
                // tabs whose SFTP channel was this terminal's (#494).
                forget_tab(&w, &id);
                refresh_panes(
                    &w,
                    &layout.borrow(),
                    content_size.get(),
                    &tabs_model,
                    &panes_model,
                    &splitters_model,
                );
            }
        });
    }

    // A picker belongs to its pane and can be closed like any other tab.
    {
        let weak = window.as_weak();
        let layout = layout.clone();
        let content_size = content_size.clone();
        let tabs_model = tabs_model.clone();
        let panes_model = panes_model.clone();
        let splitters_model = splitters_model.clone();
        window.on_pane_new_tab(move |pane_id: i32| {
            let id = format!("picker-{}", uuid::Uuid::new_v4());
            let title = t("新建标签页", "New tab");
            tabs_model.push(TabInfo {
                id: id.clone().into(), kind: "picker".into(),
                title_len: tab_title_len(title), title: title.into(),
                ..Default::default()
            });
            {
                let mut lay = layout.borrow_mut();
                if pane_id > 0 { lay.focused = pane_id as u64; }
                lay.add_tab(id);
            }
            if let Some(w) = weak.upgrade() {
                refresh_panes(
                    &w,
                    &layout.borrow(),
                    content_size.get(),
                    &tabs_model,
                    &panes_model,
                    &splitters_model,
                );
            }
        });
    }

    // Click anywhere in a pane → focus it (drives which terminal the sidebar and
    // key routing follow). A single pane is always focused, so this is a no-op
    // until splits exist.
    {
        let weak = window.as_weak();
        let layout = layout.clone();
        let content_size = content_size.clone();
        let tabs_model = tabs_model.clone();
        let panes_model = panes_model.clone();
        let splitters_model = splitters_model.clone();
        window.on_pane_focus(move |pane_id: i32| {
            {
                let mut lay = layout.borrow_mut();
                if lay.leaf(pane_id as u64).is_some() {
                    lay.focused = pane_id as u64;
                }
            }
            if let Some(w) = weak.upgrade() {
                refresh_panes(
                    &w,
                    &layout.borrow(),
                    content_size.get(),
                    &tabs_model,
                    &panes_model,
                    &splitters_model,
                );
            }
        });
    }

    // Drag a splitter to re-balance the two panes it divides. `pos` is the new
    // boundary position in content coordinates along the split's axis; we look
    // the split's axis window up from a fresh flatten and convert it to a ratio.
    {
        let weak = window.as_weak();
        let layout = layout.clone();
        let content_size = content_size.clone();
        let tabs_model = tabs_model.clone();
        let panes_model = panes_model.clone();
        let splitters_model = splitters_model.clone();
        window.on_splitter_drag(move |split_id: i32, pos: f32, _vertical: bool| {
            {
                let mut lay = layout.borrow_mut();
                let (cw, ch) = content_size.get();
                let extent = {
                    let (_, splits) = lay.flatten(0.0, 0.0, cw.max(1.0), ch.max(1.0));
                    splits
                        .iter()
                        .find(|s| s.split_id == split_id as u64)
                        .map(|s| (s.axis_start, s.axis_len))
                };
                if let Some((start, len)) = extent {
                    lay.set_ratio(split_id as u64, start, len, pos);
                }
            }
            if let Some(w) = weak.upgrade() {
                refresh_panes(
                    &w,
                    &layout.borrow(),
                    content_size.get(),
                    &tabs_model,
                    &panes_model,
                    &splitters_model,
                );
            }
        });
    }

    // Focus mode presets reuse live sessions and preserve all other tabs.
    {
        let weak = window.as_weak();
        let layout = layout.clone();
        let content_size = content_size.clone();
        let tabs_model = tabs_model.clone();
        let panes_model = panes_model.clone();
        let splitters_model = splitters_model.clone();
        window.on_arrange_panes(move |mode| {
            let Some(w) = weak.upgrade() else { return };
            let count = match mode { 1 => 1, 2 | 3 => 2, 4 => 4, _ => return };
            let terms: Vec<_> = w.get_terminals().iter().map(|t| t.id).collect();
            let mut ids = Vec::new();
            for id in std::iter::once(w.get_active_tab_id())
                .chain(w.get_panes().iter().map(|p| p.active_id))
                .chain(terms.iter().cloned())
            {
                if terms.contains(&id) && !ids.contains(&id.to_string()) {
                    ids.push(id.to_string());
                    if ids.len() == count { break; }
                }
            }
            if ids.len() == count && layout.borrow_mut().arrange(&ids, mode == 3) {
                refresh_panes(&w, &layout.borrow(), content_size.get(), &tabs_model,
                    &panes_model, &splitters_model);
            }
        });
    }
    // Split a pane: peel `tab-id` out of pane `pane-id` into a new pane on the
    // given side ("left"/"right"/"up"/"down"). Needs >1 tab so the source pane
    // doesn't empty and immediately collapse back.
    {
        let weak = window.as_weak();
        let layout = layout.clone();
        let content_size = content_size.clone();
        let tabs_model = tabs_model.clone();
        let panes_model = panes_model.clone();
        let splitters_model = splitters_model.clone();
        window.on_pane_split(
            move |pane_id: i32, tab_id: SharedString, dir: SharedString| {
                let tab_id = tab_id.to_string();
                {
                    let mut lay = layout.borrow_mut();
                    let can = lay
                        .leaf(pane_id as u64)
                        .map(|l| l.tabs.len() > 1 && l.tabs.iter().any(|t| t == &tab_id))
                        .unwrap_or(false);
                    if !can {
                        return;
                    }
                    let (d, before) = match dir.as_str() {
                        "left" => (crate::layout::Dir::Horizontal, true),
                        "right" => (crate::layout::Dir::Horizontal, false),
                        "up" => (crate::layout::Dir::Vertical, true),
                        _ => (crate::layout::Dir::Vertical, false), // "down"
                    };
                    lay.split(pane_id as u64, d, &tab_id, before);
                }
                if let Some(w) = weak.upgrade() {
                    refresh_panes(
                        &w,
                        &layout.borrow(),
                        content_size.get(),
                        &tabs_model,
                        &panes_model,
                        &splitters_model,
                    );
                }
            },
        );
    }

    // Merge a split pane back into another pane. The source pane's tabs are
    // appended to the first remaining pane, then the emptied source collapses.
    {
        let weak = window.as_weak();
        let layout = layout.clone();
        let content_size = content_size.clone();
        let tabs_model = tabs_model.clone();
        let panes_model = panes_model.clone();
        let splitters_model = splitters_model.clone();
        window.on_pane_merge(move |pane_id: i32| {
            {
                let mut lay = layout.borrow_mut();
                lay.merge_leaf_into_other(pane_id as u64);
            }
            if let Some(w) = weak.upgrade() {
                refresh_panes(
                    &w,
                    &layout.borrow(),
                    content_size.get(),
                    &tabs_model,
                    &panes_model,
                    &splitters_model,
                );
            }
        });
    }

    // Where a tab dragged in from elsewhere would land in a pane's strip, as
    // reported by that strip while the cursor is over it (#408). `-1` means the
    // cursor left; the drop handler below reads whatever was reported last.
    let drop_index: Rc<std::cell::Cell<(i32, i32)>> = Rc::new(std::cell::Cell::new((-1, -1)));
    {
        let drop_index = drop_index.clone();
        window.on_pane_tab_drop_index(move |pane_id: i32, index: i32| {
            if index < 0 {
                // Only the strip that currently owns the offer may withdraw it:
                // strips report in an arbitrary order as the cursor crosses them.
                if drop_index.get().0 == pane_id {
                    drop_index.set((-1, -1));
                }
            } else {
                drop_index.set((pane_id, index));
            }
        });
    }

    // Drag-to-split: while a tab is dragged over the pane area, highlight the
    // drop zone the cursor is in (an edge band → split, the middle → move).
    {
        let weak = window.as_weak();
        let layout = layout.clone();
        let content_size = content_size.clone();
        let core = core.clone();
        window.on_tab_drag_move(
            move |tab_id: SharedString, x: f32, y: f32, over_own_strip: bool| {
                let tab_id = tab_id.to_string();
                // Cross-window detach/merge owns the feedback once the cursor
                // leaves the window (the torn-off window follows the pointer,
                // the window under the cursor lights up) (#tab-detach).
                if handle_global_tab_drag_move(&core, window_id, &tab_id, x, y) {
                    return;
                }
                if let Some(w) = weak.upgrade() {
                    // The source strip is already showing an insertion gap of its
                    // own; a pane drop-zone on top of it would just be noise.
                    if over_own_strip {
                        w.set_drag_active(false);
                        return;
                    }
                    match drag_target(w.get_tab_height(), &layout.borrow(), content_size.get(), x, y) {
                        Some((_, _, (hx, hy, hw, hh))) => {
                            w.set_drag_active(true);
                            w.set_drag_hl_x(hx);
                            w.set_drag_hl_y(hy);
                            w.set_drag_hl_w(hw);
                            w.set_drag_hl_h(hh);
                        }
                        None => w.set_drag_active(false),
                    }
                }
            },
        );
    }

    // The gesture ended without a drop (the pointer grab was cancelled, or an
    // in-strip drag landed back on its own slot): drop every highlight it raised.
    {
        let weak = window.as_weak();
        let core = core.clone();
        let drop_index = drop_index.clone();
        window.on_tab_drag_cancel(move || {
            drop_index.set((-1, -1));
            handle_global_tab_drag_cancel(&core);
            if let Some(w) = weak.upgrade() {
                w.set_drag_active(false);
            }
        });
    }

    // Drop: split the target pane toward the dropped-on edge (peeling the tab
    // into the new pane), or drop into another pane's tab group from the middle
    // / tab strip (IDEA-style merge by dragging onto the tab row).
    {
        let weak = window.as_weak();
        let layout = layout.clone();
        let content_size = content_size.clone();
        let tabs_model = tabs_model.clone();
        let panes_model = panes_model.clone();
        let splitters_model = splitters_model.clone();
        window.on_tab_drag_drop(move |tab_id: SharedString, x: f32, y: f32| {
            let tab_id = tab_id.to_string();
            let dropped_at = drop_index.replace((-1, -1));
            // A cross-window drag (torn-off window following the cursor) is
            // settled here: merged into the window under the pointer, or
            // kept where it is (#tab-detach).
            if handle_global_tab_drag_drop(&core, window_id, &tab_id, x, y) {
                return;
            }
            let Some(window) = weak.upgrade() else { return };
            let target = drag_target(window.get_tab_height(), &layout.borrow(), content_size.get(), x, y);
            if let Some((pane, zone, _)) = target {
                let mut lay = layout.borrow_mut();
                let src = lay.leaf_of_tab(&tab_id);
                match zone {
                    "left" => {
                        lay.split(pane, crate::layout::Dir::Horizontal, &tab_id, true);
                    }
                    "right" => {
                        lay.split(pane, crate::layout::Dir::Horizontal, &tab_id, false);
                    }
                    "up" => {
                        lay.split(pane, crate::layout::Dir::Vertical, &tab_id, true);
                    }
                    "down" => {
                        lay.split(pane, crate::layout::Dir::Vertical, &tab_id, false);
                    }
                    "tabstrip" => {
                        if src != Some(pane) {
                            // Land it where the strip said it would, not at the end.
                            match dropped_at {
                                (p, at) if p == pane as i32 && at >= 0 => {
                                    lay.move_tab_at(&tab_id, pane, at as usize)
                                }
                                _ => lay.move_tab(&tab_id, pane),
                            }
                        }
                    }
                    _ => {
                        if src != Some(pane) {
                            lay.move_tab(&tab_id, pane);
                        }
                    }
                }
            }
            if let Some(w) = weak.upgrade() {
                w.set_drag_active(false);
                refresh_panes(
                    &w,
                    &layout.borrow(),
                    content_size.get(),
                    &tabs_model,
                    &panes_model,
                    &splitters_model,
                );
            }
        });
    }
}

// ---------------------------------------------------------------------------
// SFTP callbacks
// ---------------------------------------------------------------------------
