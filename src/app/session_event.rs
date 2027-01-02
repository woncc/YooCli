use super::*;

fn directory_summary(row: &TerminalState, english: bool) -> SharedString {
    let total = row.sftp_all_entries.row_count();
    let dirs = row.sftp_all_entries.iter().filter(|e| e.is_dir).count();
    let files = total - dirs;
    if english {
        format!("{total} items ({dirs} folders, {files} files)")
    } else {
        format!("共 {total} 项（{dirs} 文件夹, {files} 文件）")
    }.into()
}

pub(super) fn clear_remote_files(t: &mut TerminalState) {
    t.sftp_loading = false;
    t.sftp_busy = false;
    t.sftp_path = "".into();
    t.sftp_entries = Default::default();
    t.sftp_all_entries = Default::default();
    t.sftp_tree_nodes = Default::default();
    t.sftp_selected_count = 0;
    t.picker_open = false;
    t.picker_entries = Default::default();
    t.sftp_status = "".into();
}

pub(super) fn set_tab_state(win: &AppWindow, tab_id: &str, state: u8) {

    let mutator = |t: &mut TabInfo| {
        t.notice = 0;
        t.connected = state == 1;
        t.disconnected = state == 2;
    };
    mutate_tab(win, tab_id, mutator);
}

fn next_notice(current: i32, event: i32, active: bool, enabled: bool, connected: bool) -> i32 {
    match event {
        _ if active || event == 0 => 0,
        -1 => -1,
        _ if current < 0 => -1,
        _ if enabled && connected => current % 100000 + 1,
        _ => 0,
    }
}

fn foreground(focused: bool, active: &str, id: &str) -> bool {
    focused && active == id
}

pub(super) fn foreground_tab(win: &AppWindow, id: &str) -> bool {
    foreground(win.get_window_focused(), win.get_active_tab_id().as_str(), id)
}

#[test]
fn unfocused_selected_tab_keeps_notices_until_focus_returns() {
    let away = foreground(false, "a", "a");
    let blue = next_notice(0, 1, away, true, true);
    assert_eq!(blue, 1);
    assert_eq!(next_notice(blue, -1, away, false, false), -1);
    assert_eq!(next_notice(blue, 1, foreground(true, "a", "a"), true, true), 0);
    assert_eq!(next_notice(blue, 1, foreground(true, "a", "b"), true, true), 2);
}

pub(super) fn tab_notice(win: &AppWindow, id: &str, event: i32) {
    let active = foreground_tab(win, id);
    if event == 1 && (active || !win.get_tab_alerts()) { return; }
    mutate_tab(win, id, |t| {
        t.notice = next_notice(t.notice, event, active, win.get_tab_alerts(), t.connected);
    });
}

pub(super) fn clear_blue(win: &AppWindow) {
    for tab in win.get_tabs().iter().filter(|t| t.notice > 0) {
        tab_notice(win, tab.id.as_str(), 0);
    }
}

fn mutate_tab(win: &AppWindow, tab_id: &str, mutator: impl Fn(&mut TabInfo)) {
    let tabs_rc = win.get_tabs();
    // A new window may publish its active id before installing the model.
    let Some(tabs) = tabs_rc.as_any().downcast_ref::<VecModel<TabInfo>>() else { return };

    for i in 0..tabs.row_count() {
        if let Some(mut row) = tabs.row_data(i) {
            if row.id.as_str() == tab_id {
                mutator(&mut row);
                tabs.set_row_data(i, row);
                break;
            }
        }
    }
    // The per-pane tab strips (v0.5 split panes) render snapshots copied from
    // `tabs_model`, so they don't track this change on their own — propagate
    // it into each pane's tab sub-model too (e.g. so the connected dot turns
    // green without needing a tab switch).
    let panes = win.get_panes();
    if let Some(pm) = panes.as_any().downcast_ref::<VecModel<PaneInfo>>() {
        for pi in 0..pm.row_count() {
            let Some(pane) = pm.row_data(pi) else {
                continue;
            };
            let Some(tm) = pane.tabs.as_any().downcast_ref::<VecModel<TabInfo>>() else {
                continue;
            };
            for ti in 0..tm.row_count() {
                if let Some(mut row) = tm.row_data(ti) {
                    if row.id.as_str() == tab_id {
                        mutator(&mut row);
                        tm.set_row_data(ti, row);
                        break;
                    }
                }
            }
        }
    }

}

pub(super) fn apply_session_event_to_window(
    win: &AppWindow,
    editor: &EditorWindow,
    window_id: u64,
    tab_id: &str,
    event: SessionEvent,
    bufs: &TermBuffers,
    gates: &RenderGates,
    statuses: &TabStatuses,
    local: &LocalSnap,
    local_net_hist: &NetHist,
) {
    let detached_matches = |path: &str| {
        editor.get_editor_open()
            && editor.get_editor_tab_id().as_str() == tab_id
            && editor.get_editor_path().as_str() == path
    };
    let terminals_rc = win.get_terminals();
    // `ModelRc::as_any` lets us downcast to the concrete `VecModel<T>`.
    let terminals = terminals_rc
        .as_any()
        .downcast_ref::<VecModel<TerminalState>>()
        .expect("terminals model must be a VecModel");

    let update_terminal = |mutator: &dyn Fn(&mut TerminalState)| {
        for i in 0..terminals.row_count() {
            if let Some(mut row) = terminals.row_data(i) {
                if row.id.as_str() == tab_id {
                    mutator(&mut row);
                    terminals.set_row_data(i, row);
                    break;
                }
            }
        }
    };
    match event {
        SessionEvent::Status(status) => {
            update_terminal(&|t| t.status = status.clone().into());
        }
        SessionEvent::Output(chunk) => {
            // Synthetic Output (disconnect hint, editor error, …) — rare, already
            // on the UI thread. Live shell output is ingested on the pump thread.
            ingest_local_terminal_output(bufs, tab_id, chunk.as_bytes());
            request_tab_render_from_ui(win.as_weak(), tab_id, bufs, gates);
        }
        SessionEvent::InterruptEpoch(_) => {}
        SessionEvent::Connected => {
            if win.get_active_tab_id().as_str() == tab_id {
                collapse_home_after_connect(win);
            }
            set_tab_state(win, tab_id, 1);
            update_terminal(&|t| {
                t.disconnected_at = Default::default();
                t.status = crate::i18n::t("已连接", "Connected").into();
            });
            if let Some(st) = statuses.lock().unwrap().get_mut(tab_id) {
                // Keep the frozen sample if a reconnect attempt fails. Only a
                // successful handshake starts a fresh history for the new SSH link.
                if st.frozen_at.is_some() {
                    *st = TabStatus {
                        is_ssh: true, ssh_port: st.ssh_port,
                        term_type: std::mem::take(&mut st.term_type),
                        host: std::mem::take(&mut st.host),
                        user: std::mem::take(&mut st.user),
                        session_id: std::mem::take(&mut st.session_id),
                        selected_iface: std::mem::take(&mut st.selected_iface),
                        ..Default::default()
                    };
                }
                st.state = 1;
            }
            if win.get_sync_input() { win.invoke_validate_sync(tab_id.into()); }
            // State transitions must reach an unfocused window too. Only
            // periodic sampling updates depend on window visibility.
            if win.get_active_tab_id().as_str() == tab_id {
                refresh_sidebar(win, statuses, local, local_net_hist);
            }
        }
        SessionEvent::Closed(reason) => {
            let disconnected_at = chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
            let ssh = statuses.lock().unwrap().get(tab_id).is_some_and(|st| st.is_ssh);
            if let Some(h) = crate::app::term_buf(bufs, tab_id) {
                let mut b = h.lock().unwrap();
                if ssh {
                    b.finish_ssh_screen(win.get_keep_ssh_history());
                }
                if let Some(log) = b.session_log.as_mut() {
                    log.note(&format!("disconnected: {reason}"));
                }
            }
            // Print the hint into the terminal itself (FinalShell-style), via a
            // synthetic Output event so it reuses the normal render path (#79).
            apply_session_event_to_window(
                win,
                editor,
                window_id,
                tab_id,
                SessionEvent::Output(format!(
                    "\r\n\x1b[31m{}\x1b[0m\r\n",
                    if ssh {
                        format!("[{disconnected_at}] {}", t("连接已断开", "Disconnected"))
                    } else { crate::i18n::t(
                        "连接已断开,按 Enter 重新连接",
                        "Disconnected — press Enter to reconnect"
                    ).to_string() }
                )),
                bufs,
                gates,
                statuses,
                local,
                local_net_hist,
            );
            let unexpected = statuses.lock().unwrap().get(tab_id)
                .is_some_and(|st| st.state == 1 && !st.disconnecting && (st.is_local || st.is_ssh));
            set_tab_state(win, tab_id, 2);
            if unexpected { tab_notice(win, tab_id, -1); }
            update_terminal(&|t| {
                if ssh {
                    t.disconnected_at = disconnected_at.clone().into();
                    clear_remote_files(t);
                    t.tunnels = Default::default();
                    t.sftp_status = crate::i18n::t("SFTP 已断开", "SFTP disconnected").into();
                }
                t.status = format!("{} — {reason}", crate::i18n::t("已断开", "Disconnected")).into()
            });
            if let Some(st) = statuses.lock().unwrap().get_mut(tab_id) {
                st.state = 2;
                if st.is_ssh && (st.sampled || st.rtt_hist.len() > 0) {
                    st.frozen_at.get_or_insert_with(std::time::Instant::now);
                    st.disconnecting = false;
                } else if !st.is_local && !st.is_rdp {
                    *st = TabStatus {
                        state: 2,
                        is_ssh: st.is_ssh,
                        is_serial: st.is_serial,
                        is_local: st.is_local,
                        ssh_port: st.ssh_port,
                        term_type: std::mem::take(&mut st.term_type),
                        host: std::mem::take(&mut st.host),
                        session_id: std::mem::take(&mut st.session_id),
                        user: std::mem::take(&mut st.user),
                        selected_iface: std::mem::take(&mut st.selected_iface),
                        ..Default::default()
                    };
                }
            }
            if win.get_sync_input() { win.invoke_validate_sync(tab_id.into()); }
            if win.get_active_tab_id().as_str() == tab_id {
                refresh_sidebar(win, statuses, local, local_net_hist);
            }
        }
        SessionEvent::SshRtt { sampled_at, millis } => {
            if let Some(st) = statuses.lock().unwrap().get_mut(tab_id) {
                if st.is_ssh && st.state == 1 && !st.disconnecting {
                    st.rtt_hist.push(sampled_at, millis);
                }
            }
        }
        SessionEvent::ResourceStats {
            sampled_at,
            load_one,
            load_long,
            uptime_secs,
            cpu_percent,
            mem_used_kib,
            mem_total_kib,
            swap_used_kib,
            swap_total_kib,
            net,
            disks,
            current_user: _,
            procs: _,
            sys,
        } => {
            if let Some(st) = statuses.lock().unwrap().get_mut(tab_id) {
                if st.state != 1 || st.disconnecting { return; }
                // The slow, one-shot system probe also reads /proc. It must
                // never replace live rates or append a second empty sample.
                if let Some(sys) = sys {
                    st.sys = sys;
                } else {
                    st.sampled = true;
                    st.load_one = load_one;
                    st.load_long = load_long;
                    st.uptime_secs = uptime_secs;
                    st.cpu = cpu_percent;
                    st.mem_used_kib = mem_used_kib;
                    st.mem_total_kib = mem_total_kib;
                    st.swap_used_kib = swap_used_kib;
                    st.swap_total_kib = swap_total_kib;
                    st.net = net;
                    st.disks = disks;
                    let histories = std::sync::Arc::make_mut(&mut st.iface_histories);
                    for (name, rx, tx) in &st.net {
                        histories.entry(name.clone()).or_default()
                            .push_pair(sampled_at, *rx as f32, *tx as f32);
                    }
                    tracing::debug!(target: "hicli_monitor", tab_id, interfaces = histories.len(),
                        rtt = st.rtt_hist.len(), "sample");
                }
            }
            if win.get_active_tab_id().as_str() == tab_id
                && (sidebar_updates_visible(win) || win.get_system_info_window_open())
            {
                refresh_sidebar(win, statuses, local, local_net_hist);
            }
        }
        SessionEvent::ProcessStats {
            current_user,
            procs,
        } => {
            if let Some(st) = statuses.lock().unwrap().get_mut(tab_id) {
                if st.state == 2 || st.frozen_at.is_some() { return; }
                if !current_user.is_empty() {
                    st.user = current_user;
                }
                st.procs = procs;
            }
            if win.get_active_tab_id().as_str() == tab_id {
                refresh_process_model(win, statuses);
            }
        }
        SessionEvent::GpuStats { gpus } => {
            if let Some(st) = statuses.lock().unwrap().get_mut(tab_id) {
                if st.state == 2 || st.frozen_at.is_some() { return; }
                st.gpus = gpus;
            }
            if win.get_active_tab_id().as_str() == tab_id
                && (sidebar_updates_visible(win) || win.get_system_info_window_open())
            {
                refresh_sidebar(win, statuses, local, local_net_hist);
            }
        }
        SessionEvent::TunnelUpdate(rows) => {
            let items = rows
                .into_iter()
                .map(|r| TunnelInfo {
                    id: r.id.into(),
                    name: r.name.into(),
                    kind: r.kind.clone().into(),
                    bind: format!("{}:{}", r.bind_addr, r.bind_port).into(),
                    target: if r.kind == "dynamic" {
                        "SOCKS5".into()
                    } else if r.host.is_empty() || r.host_port == 0 {
                        "".into()
                    } else {
                        format!("{}:{}", r.host, r.host_port).into()
                    },
                    status: r.status.into(),
                    active: r.active,
                })
                .collect::<Vec<_>>();
            update_terminal(&|t| {
                t.tunnels = ModelRc::from(std::rc::Rc::new(VecModel::from(items.clone())));
            });
        }

        // --- SFTP events ---------------------------------------------------
        // A cwd report is only a request. Commit the path and listing together.
        SessionEvent::CwdChanged(_) => {}
        SessionEvent::SftpEntries { path, entries } => {
            let mut slint_entries: Vec<SftpEntry> = entries
                .iter()
                .map(|e| SftpEntry {
                    name: e.name.clone().into(),
                    full_path: e.full_path.clone().into(),
                    is_dir: e.is_dir,
                    size: if e.is_dir {
                        "".into()
                    } else {
                        format_size(e.size).into()
                    },
                    size_bytes: e.size as f32,
                    modified: format_mtime(e.modified).into(),
                    modified_ts: e.modified as f32,
                    mode: (e.mode & 0o7777) as i32,
                    file_type: match e.file_type.as_str() {
                        "directory" => crate::i18n::t("文件夹", "Folder"),
                        "symlink" => crate::i18n::t("符号链接", "Symbolic link"),
                        "socket" => crate::i18n::t("套接字", "Socket"),
                        "block-device" => crate::i18n::t("块设备", "Block device"),
                        "character-device" => crate::i18n::t("字符设备", "Character device"),
                        "fifo" => crate::i18n::t("管道", "FIFO"),
                        _ => crate::i18n::t("文件", "File"),
                    }
                    .into(),
                    permissions: crate::ssh::format_permissions(e.permissions_mode).into(),
                    permissions_mode: e.permissions_mode as i32,
                    // Unresolved owner/group stay blank instead of flashing the
                    // raw uid/gid numbers — names land on the follow-up paint.
                    owner: e.owner.clone().unwrap_or_default().into(),
                    group: e.group.clone().unwrap_or_default().into(),
                    selected: false,
                })
                .collect();
            let (sort_key, sort_dir, filter) = (0..terminals.row_count())
                .find_map(|i| {
                    let row = terminals.row_data(i)?;
                    (row.id.as_str() == tab_id).then(|| {
                        (
                            row.sftp_sort_key.to_string(),
                            row.sftp_sort_dir,
                            row.sftp_filter.to_string(),
                        )
                    })
                })
                .unwrap_or_default();
            sort_sftp_entries(&mut slint_entries, &sort_key, sort_dir);
            // Keep the full listing so the name filter can be edited without
            // another round trip to the server.
            let all_entries =
                ModelRc::from(std::rc::Rc::new(VecModel::from(slint_entries.clone())));
            let shown = filter_entries(&slint_entries, &filter);
            let model = ModelRc::from(std::rc::Rc::new(VecModel::from(shown)));
            update_terminal(&|t| {
                t.sftp_path = path.clone().into();
                t.sftp_all_entries = all_entries.clone();
                t.sftp_status = directory_summary(t, win.get_lang_en());
                t.sftp_entries = model.clone();
                t.sftp_loading = false;
                // Reset the multi-select counter (#sftp-entries-selection).
                // Every entry above is built with `selected: false`, so the
                // rebuilt list is visually unchecked — but `sftp_selected_count`
                // is a *separate* field on the tab row and is NOT derived from
                // the entries, so it silently kept its stale value (e.g. "2")
                // and the toolbar's count label plus the batch download/delete
                // buttons stayed on screen until the user ticked a checkbox to
                // force a recount.
                // Clearing it here — where the list is actually rebuilt — fixes
                // every path that reloads a directory at once: upload (both the
                // SFTP panel button and shell drag-and-drop end in a `list_dir`
                // + `SftpEntries` once the transfer finishes), download, delete,
                // rename, mkdir, navigate and manual refresh. Future reload
                // paths are covered automatically instead of needing another
                // per-callback patch like the earlier `on_sftp_refresh` fix.
                // NOTE: sorting is deliberately unaffected — it goes through
                // `sorted_sftp_entries_from_model` in sftp_callbacks.rs, which
                // re-sorts the existing rows and must preserve the selection.
                t.sftp_selected_count = 0;
            });
            // The folder really opened: record it in this session's recent
            // folders and update the bookmark star for the new path (#500).
            win.invoke_sftp_record_visit(tab_id.into(), path.clone().into());
        }
        SessionEvent::SftpDirPeek { path, names } => {
            // Path completion: only the popup changes; the panel stays put.
            update_terminal(&|t| apply_remote_peek(t, &path, &names));
        }
        SessionEvent::SftpPickerEntries { path, entries } => {
            // Command-bar path picker (#251): only the picker's own state
            // changes. A stale answer for a folder the user already left is
            // dropped rather than replacing the folder now on screen.
            let rows: Vec<SftpEntry> = entries
                .iter()
                .map(|e| SftpEntry {
                    name: e.name.clone().into(),
                    full_path: e.full_path.clone().into(),
                    is_dir: e.is_dir,
                    ..Default::default()
                })
                .collect();
            let model = ModelRc::from(std::rc::Rc::new(VecModel::from(rows)));
            update_terminal(&|t| {
                if t.picker_path.as_str() != path.as_str() {
                    return;
                }
                t.picker_entries = model.clone();
                t.picker_loading = false;
                t.picker_message = if model.row_count() == 0 {
                    crate::i18n::t("空文件夹", "Empty folder").into()
                } else {
                    "".into()
                };
            });
        }
        SessionEvent::SftpBusy(activity) => {
            update_terminal(&|row| {
                row.sftp_busy = activity.is_some();
                row.sftp_activity = activity.as_deref().unwrap_or_default().into();
                if activity.is_some() {
                    row.sftp_status = Default::default();
                    row.sftp_notice = Default::default();
                } else {
                    row.sftp_status = if row.sftp_notice.is_empty() {
                        directory_summary(row, win.get_lang_en())
                    } else {
                        row.sftp_notice.clone()
                    };
                    if !row.sftp_notice.is_empty() {
                        let (weak, id, notice) = (win.as_weak(), row.id.clone(), row.sftp_notice.clone());
                        slint::Timer::single_shot(std::time::Duration::from_secs(4), move || {
                            let Some(window) = weak.upgrade() else { return };
                            let rows = window.get_terminals();
                            for (i, mut tab) in rows.iter().enumerate() {
                                if tab.id == id && !tab.sftp_busy && tab.sftp_status == notice {
                                    tab.sftp_status = directory_summary(&tab, window.get_lang_en());
                                    rows.set_row_data(i, tab);
                                    break;
                                }
                            }
                        });
                    }
                }
            });
            win.window().request_redraw();
        }
        SessionEvent::SftpStopped => {
            let message: SharedString = t("已终止当前操作","Operation cancelled").into();
            update_terminal(&|row| {
                row.sftp_loading = false;
                row.sftp_notice = message.clone();
                row.sftp_status = message.clone();
            });
            let list = win.get_transfers();
            for i in 0..list.row_count() {
                if let Some(mut item) = list.row_data(i) {
                    if item.tab_id == tab_id && matches!(item.state,0|3) {
                        item.state = 4;
                        item.detail = message.clone();
                        list.set_row_data(i,item);
                    }
                }
            }
            win.set_has_active_transfers(list.iter().any(|item|matches!(item.state,0|3)));
        }
        SessionEvent::SftpStatus(msg) => {
            update_terminal(&|t| {
                t.sftp_status = if !t.sftp_loading && !msg.is_empty() && msg == t.sftp_path.as_str() {
                    directory_summary(t, win.get_lang_en())
                } else { msg.clone().into() };
            });
        }
        SessionEvent::SftpNotice(msg) => update_terminal(&|row| {
            row.sftp_notice = msg.clone().into();
            row.sftp_status = row.sftp_notice.clone();
        }),
        SessionEvent::SftpError(msg) => {
            // Show the reason and stop the spinner; leave the current listing in
            // place so a failed navigation doesn't blank the panel (#112).
            update_terminal(&|t| {
                t.sftp_notice = msg.clone().into();
                t.sftp_status = msg.clone().into();
                t.sftp_navigation_errors = t.sftp_navigation_errors.wrapping_add(1);
                t.sftp_loading = false;
            });
        }
        SessionEvent::SftpFileSaved { path, content } => {
            let content: SharedString = content.into();
            if detached_matches(&path) {
                editor.invoke_file_saved(content.clone());
            }
            for host in editor_tabs::editor_windows() {
                host.invoke_editor_doc_saved(tab_id.into(), path.clone().into(), content.clone());
            }
        }
        SessionEvent::SftpSaveFailed { path, message } => {
            update_terminal(&|t| t.sftp_status = message.clone().into());
            if detached_matches(&path) {
                editor.set_save_failed(true);
            }
            for host in editor_tabs::editor_windows() {
                host.invoke_editor_doc_save_failed(tab_id.into(), path.clone().into());
            }
        }
        SessionEvent::SftpFileText {
            path,
            name,
            content,
            edit,
            error,
        } => {
            if error.is_empty() {
                // Clear only this read's progress, preserving unrelated transfer messages.
                let opening = crate::sftp::opening_status(&name);
                update_terminal(&|row| {
                    if row.sftp_status.as_str() == opening { row.sftp_status = row.sftp_path.clone(); }
                });
                // Open the built-in viewer/editor (#70): as an editor tab in
                // this window or in the detached editor window, per
                // Settings → SFTP (#494).
                if win.get_editor_embedded() {
                    win.invoke_open_editor_tab(
                        tab_id.into(),
                        path.into(),
                        name.into(),
                        content.into(),
                        !edit,
                    );
                } else if editor.get_editor_open() && editor.get_editor_dirty() {
                    // A second read must never replace unsaved text in the single window.
                    update_terminal(&|row| {
                        row.sftp_status = crate::i18n::t(
                            "请先保存或关闭独立编辑器中的文件，再重新打开目标文件",
                            "Save or close the file in the editor window first, then try again",
                        ).into();
                    });
                } else {
                    open_document(editor, tab_id, path, name, content, edit);
                }
            } else {
                // Couldn't open as text. The SFTP status line alone is easy to
                // miss (looks like "nothing happened"), so also print the reason
                // into the terminal via a synthetic Output event (#70).
                apply_session_event_to_window(
                    win,
                    editor,
                    window_id,
                    tab_id,
                    SessionEvent::Output(format!(
                        "\r\n[YooCli] {} {}: {}\r\n",
                        crate::i18n::t("无法打开", "Cannot open"),
                        name,
                        error
                    )),
                    bufs,
                    gates,
                    statuses,
                    local,
                    local_net_hist,
                );
                update_terminal(&|t| { t.sftp_notice = error.clone().into(); t.sftp_status = error.clone().into(); });
            }
        }
        SessionEvent::SftpDownloadInstead { path } => {
            // Double-clicked file that isn't editable text (#493): run the
            // regular download, exactly as the Download menu entry would.
            win.invoke_sftp_download(tab_id.into(), path.into());
        }
        SessionEvent::LocalFilesChanged { path } => {
            // A download finished writing into a local folder. If the split
            // view's local pane is showing that folder, re-read it so the new
            // files appear without a manual refresh.
            let showing = (0..terminals.row_count()).any(|i| {
                terminals
                    .row_data(i)
                    .is_some_and(|row| {
                        row.id.as_str() == tab_id && same_dir(row.sftp_local_path.as_str(), &path)
                    })
            });
            if showing {
                load_dir(win, tab_id, std::path::PathBuf::from(&path));
            }
        }
        SessionEvent::SftpTreeUpdate(nodes) => {
            let slint_nodes: Vec<SftpTreeNode> = nodes
                .iter()
                .map(|n| SftpTreeNode {
                    path: n.path.clone().into(),
                    name: n.name.clone().into(),
                    depth: n.depth as i32,
                    expanded: n.expanded,
                    has_children: n.has_children,
                })
                .collect();
            let model = ModelRc::from(std::rc::Rc::new(VecModel::from(slint_nodes)));
            update_terminal(&|t| t.sftp_tree_nodes = model.clone());
        }
        SessionEvent::SftpTransfer {
            id,
            name,
            is_upload,
            transferred,
            total,
            state,
            msg,
            sampled_at,
        } => {
            let speeds = NEW_WINDOW_CORE.with(|slot| {
                slot.borrow().as_ref().and_then(|core| {
                    core.window_states
                        .borrow()
                        .get(&window_id)
                        .map(|state| state.transfer_speeds.clone())
                })
            });
            // O(1) id → row lookup; folder batches emit thousands of these
            // events, so a linear scan per event would be quadratic.
            let row_index = NEW_WINDOW_CORE.with(|slot| {
                slot.borrow().as_ref().and_then(|core| {
                    core.window_states
                        .borrow()
                        .get(&window_id)
                        .map(|state| state.transfer_row_index.clone())
                })
            });
            let speed = speeds
                .map(|speeds| speeds.observe(&id, transferred, state, sampled_at))
                .unwrap_or_default();
            let detail = match state {
                // On error, show the actual message when we have one.
                2 => {
                    if msg.is_empty() {
                        t("失败", "Failed").to_string()
                    } else {
                        msg
                    }
                }
                1 => t("已完成", "Done").to_string(),
                // Remote-side prep (e.g. tar packing) before bytes start flowing
                // (#100), or waiting for a free transfer slot ("Queued", #554).
                3 => {
                    if msg.is_empty() {
                        t("文件准备中", "Preparing...").to_string()
                    } else {
                        msg
                    }
                }
                // User-cancelled transfer (#100).
                4 => t("已取消", "Cancelled").to_string(),
                _ => {
                    if total > 0 {
                        format!("{}/{}", format_size(transferred), format_size(total))
                    } else {
                        format_size(transferred)
                    }
                }
            };
            let percent = if state == 1 {
                1.0
            } else if total > 0 {
                (transferred as f32 / total as f32).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let rec = TransferInfo {
                tab_id: tab_id.into(),
                id: id.clone().into(),
                name: name.into(),
                detail: detail.into(),
                speed,
                percent,
                state: state as i32,
                is_upload,
            };
            if let Some(model) = win
                .get_transfers()
                .as_any()
                .downcast_ref::<VecModel<TransferInfo>>()
            {
                // Trust the index only while it still points at this id.
                let located = row_index.as_ref().and_then(|m| {
                    let idx = *m.borrow().get(&id)?;
                    model
                        .row_data(idx)
                        .map(|r| r.id.as_str() == id.as_str())
                        .unwrap_or(false)
                        .then_some(idx)
                });
                match located {
                    Some(i) => model.set_row_data(i, rec),
                    None => {
                        // Newest at top: the new row takes index 0 and every
                        // existing row shifts down by one.
                        if let Some(m) = &row_index {
                            index_new_row(&mut m.borrow_mut(), &id);
                        }
                        model.insert(0, rec);
                    }
                }
                // Drive the breathing indicator on the Transfers toolbar button:
                // `true` while any row is active (0) or preparing (3); flips back
                // to `false` the moment the last transfer finishes (#breathing-light).
                let has_active = (0..model.row_count()).any(|i| {
                    model
                        .row_data(i)
                        .map(|r| r.state == 0 || r.state == 3)
                        .unwrap_or(false)
                });
                win.set_has_active_transfers(has_active);
            }
        }
        SessionEvent::HostKeyPrompt {
            host,
            port,
            key_type,
            fingerprint,
            changed,
            responder,
        } => {
            enqueue_hostkey_prompt(
                win,
                window_id,
                host,
                port,
                key_type,
                fingerprint,
                changed,
                responder,
            );
        }
        SessionEvent::CredentialPrompt {
            session_id,
            host,
            user,
            need_user,
            need_password,
            responder,
        } => {
            enqueue_cred_prompt(
                win,
                window_id,
                session_id,
                host,
                user,
                need_user,
                need_password,
                responder,
            );
        }
        SessionEvent::MfaPrompt {
            session_id,
            host,
            prompt,
            echo,
            responder,
        } => {
            enqueue_mfa_prompt(win, window_id, session_id, host, prompt, echo, responder);
        }
        SessionEvent::CommandRan(cmd) => {
            // A command typed directly in the terminal, captured via the shell
            // hook (#113). Record it in the same command-box history, reusing the
            // de-dup/move-to-end logic, and refresh the model.
            HISTORY_STORE.with(|s| {
                if let Some(store) = s.borrow().as_ref() {
                    {
                        let mut st = store.borrow_mut();
                        st.push_command_history(cmd);
                        let _ = st.save();
                    }
                    win.set_command_history(history_model(&store.borrow()));
                }
            });
        }
    }
}

thread_local! {
    /// The config store, made reachable from the Slint-thread event handler so
    /// terminal-captured commands (#113) can be appended to history. Set once at
    /// startup; only touched on the Slint event-loop thread.
    pub(super) static HISTORY_STORE: RefCell<Option<Rc<RefCell<ConfigStore>>>> = const { RefCell::new(None) };
}

// ---------------------------------------------------------------------------
// Host-key confirmation (#109-5)
// ---------------------------------------------------------------------------

thread_local! {
    /// Prompts awaiting a decision; the front one is shown. Lives on the Slint
    /// event-loop thread (all access is from there).
    pub(super) static HOSTKEY_QUEUE: RefCell<VecDeque<PendingHostKey>> = RefCell::new(VecDeque::new());
    /// host:port → decision, remembered for this run so a duplicate prompt
    /// (second connection to the same host) is answered without a new dialog.
    pub(super) static HOSTKEY_DECIDED: RefCell<HashMap<String, bool>> = RefCell::new(HashMap::new());
}

/// Record a new transfer row inserted at the top of the transfers model: the
/// new id takes index 0 and every existing index shifts down by one. Pure so
/// the index bookkeeping is testable without constructing Slint components.
fn index_new_row(index: &mut HashMap<String, usize>, id: &str) {
    for pos in index.values_mut() {
        *pos += 1;
    }
    index.insert(id.to_string(), 0);
}

#[cfg(test)]
mod transfer_row_index_tests {
    use super::*;

    #[test]
    fn new_rows_take_zero_and_shift_existing_indices() {
        let mut index = HashMap::new();
        index_new_row(&mut index, "a");
        index_new_row(&mut index, "b");
        index_new_row(&mut index, "c");
        assert_eq!(index.get("c"), Some(&0));
        assert_eq!(index.get("b"), Some(&1));
        assert_eq!(index.get("a"), Some(&2));
    }

    #[test]
    fn clearing_drops_every_index() {
        let mut index = HashMap::new();
        index_new_row(&mut index, "a");
        index_new_row(&mut index, "b");
        index.clear();
        assert!(index.is_empty());
    }
}

#[test]
fn background_notice_precedence_and_acknowledgement() {
    assert_eq!(next_notice(0, 1, false, true, true), 1);
    assert_eq!(next_notice(1, 1, false, true, true), 2);
    assert_eq!(next_notice(1, -1, false, false, false), -1);
    assert_eq!(next_notice(-1, 1, false, true, false), -1);
    assert_eq!(next_notice(-1, 0, true, true, false), 0);
    assert_eq!(next_notice(0, 1, false, false, true), 0);
}
