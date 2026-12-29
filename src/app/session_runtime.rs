use super::*;

pub(super) fn latest_interrupt_epoch_in_batch(batch: &[SessionEvent], current: u64) -> u64 {
    batch
        .iter()
        .filter_map(|event| match event {
            SessionEvent::InterruptEpoch(epoch) => Some(*epoch),
            _ => None,
        })
        .max()
        .unwrap_or(current)
        .max(current)
}

/// Drain the final output before the first close on every transport. A
/// USB unplug or a local process exit can arrive in the same batch as its
/// last lines. Events after close belong to the old connection.
pub(super) fn take_closed_event(
    events: &mut Vec<SessionEvent>,
    mut ingest: impl FnMut(&[u8]),
) -> Option<SessionEvent> {
    let index = events.iter().position(|event| matches!(event, SessionEvent::Closed(_)))?;
    let closed = events.swap_remove(index);
    for event in events.drain(..).take(index) {
        if let SessionEvent::Output(chunk) = event {
            ingest(chunk.as_bytes());
        }
    }
    Some(closed)
}

pub(super) fn resolve_jump(store: &Rc<RefCell<ConfigStore>>, session: &Session) -> Result<Vec<Session>> {
    store.borrow().resolve_jump_chain(session)
}

pub(super) fn should_start_sftp(session: &Session) -> bool {
    // Shell-integration compatibility must not hide SFTP. Auto-login scripts
    // can require the shell hooks to be disabled while still using SFTP.
    session.kind == SessionKind::Ssh
}

/// Spawn the shell (+ SFTP) workers and their event-pump threads for an
/// already-registered tab. Used by the initial connect and by in-place
/// reconnect (#79); the tab/terminal/parser must already exist.
pub(super) fn start_session_in_tab(tab_id: &str, session: Session, ctx: &ConnectCtx) {
    let has_sftp = should_start_sftp(&session);
    let (initial_cols, initial_rows) = *ctx.last_term_size.lock().unwrap();
    // Resolve every ancestor on the UI thread before starting any worker.
    // Invalid chains must never silently fall back to a direct connection.
    let jump = match resolve_jump(&ctx.store, &session) {
        Ok(jump) => jump,
        Err(error) => {
            if let (Some(win), Some(editor)) = (ctx.weak.upgrade(), ctx.editor.upgrade()) {
                apply_session_event_to_window(
                    &win, &editor, ctx.window_id, tab_id,
                    SessionEvent::Closed(error.to_string()),
                    &ctx.bufs, &ctx.render_gates, &ctx.tab_statuses,
                    &ctx.local_snap, &ctx.local_net_hist,
                );
            }
            return;
        }
    };
    // Only the active tab feeds the (visible) process window, so only it pays
    // for the detailed sampler. The session also accepts a later runtime toggle.
    let process_detail = ctx
        .weak
        .upgrade()
        .map(|window| {
            window.get_process_window_open() && window.get_active_tab_id().as_str() == tab_id
        })
        .unwrap_or(false);
    let (handle, rx) = match session.kind {
        SessionKind::Ssh => spawn_session(
            ctx.runtime.handle(),
            tab_id.to_string(),
            session.clone(),
            jump.clone(),
            initial_cols,
            initial_rows,
            process_detail,
            ctx.sftp_follow_cd.clone(),
        ),
        SessionKind::Serial => crate::terminal::serial::spawn_serial_session(
            ctx.runtime.handle(),
            tab_id.to_string(),
            session.clone(),
        ),
        SessionKind::Telnet => crate::terminal::telnet::spawn_telnet_session(
            ctx.runtime.handle(),
            tab_id.to_string(),
            session.clone(),
            initial_cols,
            initial_rows,
        ),
        SessionKind::Local => crate::terminal::local::spawn_local_session(
            ctx.runtime.handle(),
            tab_id.to_string(),
            session.clone(),
            initial_cols,
            initial_rows,
        ),
        SessionKind::Rdp => {
            // RDP sessions are hosted by `rdp_tabs` (see `on_connect_session`),
            // which owns the system client process instead of a PTY, so this
            // arm is only a safety net for a saved session edited into another
            // kind.
            tracing::warn!("RDP session cannot be hosted in a terminal tab; not starting");
            return;
        }
    };
    let terminal_reply_tx = handle.commands.clone();
    // Sampling belongs to each SSH connection. Visibility gates painting only.
    ctx.handles.borrow_mut().insert(tab_id.to_string(), handle);

    // Delivery route for this tab. Both pump threads hold the Arc and
    // re-read it on every batch, so a later detach/merge only rewrites the
    // route — the pumps keep running and target the new window (#tab-detach).
    let route = Arc::new(Mutex::new(TabRoute {
        window: ctx.weak.clone(),
        editor: ctx.editor.clone(),
        window_id: ctx.window_id,
        bufs: ctx.bufs.clone(),
        gates: ctx.render_gates.clone(),
        statuses: ctx.tab_statuses.clone(),
        local_snap: ctx.local_snap.clone(),
        net_hist: ctx.local_net_hist.clone(),
        sftp_handles: ctx.sftp_handles.clone(),
        sftp_last_cwd: ctx.sftp_last_cwd.clone(),
        follow_cd: ctx.sftp_follow_cd.clone(),
    }));
    if let Ok(mut routes) = ctx.tab_routes.lock() {
        routes.insert(tab_id.to_string(), route.clone());
    }

    // Hand SFTP the resolved credentials only after the PTY is ready.
    let mut pending_sftp = has_sftp.then_some((session, jump));

    // --- Shell event pump (dedicated thread) ---
    {
        let route_pump = route.clone();
        let rt_pump = ctx.runtime.clone();
        let tab_id_pump = tab_id.to_string();
        std::thread::spawn(move || {
            let mut shell_rx = rx;
            let mut cwd_debounce: Option<tokio::task::JoinHandle<()>> = None;
            // Reusable scratch so a fast firehose doesn't reallocate every batch.
            let mut drained: Vec<SessionEvent> = Vec::new();
            // This survives drain batches, so a stream of small events cannot
            // evade the frame checkpoint merely because of thread timing.
            let mut ingested_since_checkpoint = 0usize;
            // Tracks the worker's latest `Ctrl+C` (`0x03`) fence observed in
            // FIFO order alongside `SessionEvent::Output`.
            let mut last_pulse: Option<std::time::Instant> = None;
            let mut current_interrupt_epoch = 0u64;
            loop {
                // Block for the first event, then sweep up everything else that's
                // already queued. A burst — e.g. `tail -f` on a busy log (#171) —
                // then collapses into ONE invoke_from_event_loop and (after merging
                // adjacent Output below) ONE vt100 ingest + render, instead of one
                // UI task per chunk flooding the event loop and freezing the app.
                match shell_rx.blocking_recv() {
                    None => break,
                    Some(first) => drained.push(first),
                }
                // Cap the sweep so an unending stream still yields to the renderer
                // between batches (keeps the UI live rather than starved).
                const DRAIN_CAP: usize = 2048;
                while drained.len() < DRAIN_CAP {
                    match shell_rx.try_recv() {
                        Ok(evt) => drained.push(evt),
                        Err(_) => break,
                    }
                }

                // Resolve the current delivery route once per batch: a tab that
                // was detached/merged mid-stream simply delivers this batch
                // to its new window (#tab-detach).
                let Ok(rt) = route_pump.lock().map(|g| g.clone()) else {
                    continue;
                };

                if let Some(closed) = take_closed_event(&mut drained, |bytes| {
                    let _ = ingest_terminal_output(&rt.bufs, &tab_id_pump, bytes);
                }) {
                    if let Some(task) = cwd_debounce.take() { task.abort(); }
                    let rt_evt = rt.clone();
                    let tid = tab_id_pump.clone();
                    let _ = slint::invoke_from_event_loop(move || {
                        if let (Some(win), Some(editor)) =
                            (rt_evt.window.upgrade(), rt_evt.editor.upgrade())
                        {
                            stop_tab_sftp(&rt_evt, &tid);
                            apply_session_event_to_window(
                                &win,
                                &editor,
                                rt_evt.window_id,
                                &tid,
                                closed,
                                &rt_evt.bufs,
                                &rt_evt.gates,
                                &rt_evt.statuses,
                                &rt_evt.local_snap,
                                &rt_evt.net_hist,
                            );
                        }
                    });
                    break;
                }

                // Run CwdChanged side-effects here (off the UI thread), drop the
                // swallowed ones, and concatenate runs of Output into a single chunk
                // so the UI parses + renders the whole burst once.
                let mut ui_batch: Vec<SessionEvent> = Vec::with_capacity(drained.len());
                for evt in drained.drain(..) {
                    match evt {
                        SessionEvent::CwdChanged(cwd) => {
                            if !rt.follow_cd.load(std::sync::atomic::Ordering::Relaxed) {
                                continue;
                            }
                            // Shared map (not a thread-local) so manual SFTP
                            // navigation can clear the entry — then the very next
                            // OSC 7, same directory or not, snaps the panel back to
                            // the shell's cwd. Unchanged repeats (every prompt
                            // re-emits OSC 7) are ignored (#59).
                            let changed = match rt.sftp_last_cwd.lock() {
                                Ok(mut m) => {
                                    m.insert(tab_id_pump.clone(), cwd.clone()).as_deref()
                                        != Some(cwd.as_str())
                                }
                                Err(_) => false,
                            };
                            if !changed {
                                continue;
                            }
                            if let Some(prev) = cwd_debounce.take() {
                                prev.abort();
                            }
                            let follow = rt.follow_cd.clone();
                            let current_cwd = rt.sftp_last_cwd.clone();
                            let cwd_spawn = cwd.clone();
                            let sftp_h = rt.sftp_handles.clone();
                            let tid = tab_id_pump.clone();
                            cwd_debounce = Some(rt_pump.spawn(async move {
                                tokio::time::sleep(std::time::Duration::from_millis(500)).await;
                                if !follow.load(std::sync::atomic::Ordering::Relaxed)
                                    || current_cwd.lock().unwrap().get(&tid) != Some(&cwd_spawn)
                                {
                                    return;
                                }
                                if let Ok(handles) = sftp_h.lock() {
                                    if let Some(h) = handles.get(&tid) {
                                        h.list_dir(cwd_spawn);
                                    }
                                }
                            }));
                            ui_batch.push(SessionEvent::CwdChanged(cwd));
                        }
                        SessionEvent::Output(chunk) => {
                            // Merge with the immediately preceding Output so the
                            // whole run is one vt100 ingest + one render. Only
                            // *adjacent* chunks merge, so byte order (and any
                            // interleaved event) is preserved exactly. Cap the
                            // merged size so one batch can't monopolize the UI
                            // thread for hundreds of ms (#209).
                            if let Some(SessionEvent::Output(prev)) = ui_batch.last_mut() {
                                if prev.len() + chunk.len() <= OUTPUT_MERGE_BYTE_CAP {
                                    prev.push_str(&chunk);
                                } else {
                                    ui_batch.push(SessionEvent::Output(chunk));
                                }
                            } else {
                                ui_batch.push(SessionEvent::Output(chunk));
                            }
                        }
                        other => ui_batch.push(other),
                    }
                }
                if ui_batch.is_empty() {
                    continue;
                }

                // Ingest terminal output on this pump thread (not the UI thread).
                // Keep each Output event atomic: TermBuffer detects full-screen
                // redraw sequences within one ingest call, so artificial byte
                // splits could corrupt scrollback when they bisect such a refresh.
                let mut remaining_output_bytes: usize = ui_batch
                    .iter()
                    .map(|event| match event {
                        SessionEvent::Output(chunk) => chunk.len(),
                        _ => 0,
                    })
                    .sum();
                let latest_batch_interrupt_epoch =
                    latest_interrupt_epoch_in_batch(&ui_batch, current_interrupt_epoch);
                let has_immediate_ui_events = ui_batch.iter().any(event_requires_immediate_ui);
                let pulse = remaining_output_bytes > 0 && last_pulse.is_none_or(|t| t.elapsed().as_millis() >= 850);
                if pulse { last_pulse = Some(std::time::Instant::now()); }
                let mut dirty_since_request = false;
                let mut ui_only: Vec<SessionEvent> = Vec::with_capacity(ui_batch.len());
                for evt in ui_batch {
                    match evt {
                        SessionEvent::InterruptEpoch(epoch) => {
                            current_interrupt_epoch = current_interrupt_epoch.max(epoch);
                        }
                        SessionEvent::Output(chunk) => {
                            let chunk_len = chunk.len();
                            let reply =
                                ingest_terminal_output(&rt.bufs, &tab_id_pump, chunk.as_bytes());
                            if !reply.is_empty()
                                && current_interrupt_epoch >= latest_batch_interrupt_epoch
                            {
                                let _ = terminal_reply_tx.send(SessionCommand::TerminalReply {
                                    bytes: reply,
                                    epoch: current_interrupt_epoch,
                                });
                            }
                            remaining_output_bytes =
                                remaining_output_bytes.saturating_sub(chunk_len);
                            dirty_since_request = true;

                            if record_ingested_chunk(chunk_len, &mut ingested_since_checkpoint) {
                                let ticket = request_tab_render(
                                    rt.window.clone(),
                                    &tab_id_pump,
                                    &rt.bufs,
                                    &rt.gates,
                                );
                                dirty_since_request = false;

                                // The event channel is intentionally unbounded
                                // today. Waiting while a large backlog exists would
                                // only move bytes from the terminal buffer into that
                                // channel and inflate memory, so catch up first and
                                // pace once the stream's tail is within reach.
                                if !has_immediate_ui_events
                                    && remaining_output_bytes <= PACED_LOCAL_BACKLOG_LIMIT
                                    && shell_rx.len() <= PACED_QUEUE_EVENT_LIMIT
                                {
                                    wait_for_ui_flush(ticket);
                                }
                            }
                        }
                        other => ui_only.push(other),
                    }
                }

                if dirty_since_request {
                    let _ =
                        request_tab_render(rt.window.clone(), &tab_id_pump, &rt.bufs, &rt.gates);
                }

                if ui_only.is_empty() && !pulse {
                    continue;
                }

                let bootstrap = if ui_only.iter().any(|e| matches!(e, SessionEvent::Connected)) {
                    pending_sftp.take().map(|args| (args, route_pump.clone(), rt_pump.clone()))
                } else { None };
                let rt_evt = rt.clone();
                let tid = tab_id_pump.clone();
                let _ = slint::invoke_from_event_loop(move || {
                    if let (Some(win), Some(editor)) =
                        (rt_evt.window.upgrade(), rt_evt.editor.upgrade())
                    {
                        if let Some(((session, jump), route, runtime)) = bootstrap {
                            if win.get_sftp_enabled() && term_buf(&rt_evt.bufs, &tid).is_some() {
                                start_tab_sftp(&runtime, route, &tid, session, jump);
                            }
                        }
                        for evt in ui_only {
                            apply_session_event_to_window(
                                &win,
                                &editor,
                                rt_evt.window_id,
                                &tid,
                                evt,
                                &rt_evt.bufs,
                                &rt_evt.gates,
                                &rt_evt.statuses,
                                &rt_evt.local_snap,
                                &rt_evt.net_hist,
                            );
                        }
                        if pulse { super::session_event::tab_notice(&win, &tid, 1); }
                    }
                });
            }
        });
    }

}

pub(super) fn stop_tab_sftp(route: &TabRoute, id: &str) {
    if let Some(h) = route.sftp_handles.lock().unwrap().remove(id) {
        h.close();
        h.join.abort();
    }
    route.sftp_last_cwd.lock().unwrap().remove(id);
}

pub(super) fn start_tab_sftp(
    runtime: &tokio::runtime::Runtime,
    route_sftp: Arc<Mutex<TabRoute>>,
    id: &str,
    session: Session,
    jump: Vec<Session>,
) {
    let (tx, mut sftp_rx) = tokio::sync::mpsc::unbounded_channel();
    let commands = {
        let route = route_sftp.lock().unwrap();
        let mut handles = route.sftp_handles.lock().unwrap();
        if handles.contains_key(id) { return; }
        let handle = spawn_sftp(runtime.handle(), session, jump, tx);
        let commands = handle.commands.clone();
        handles.insert(id.to_string(), handle);
        commands
    };
    let tab_id_sftp = id.to_string();
    std::thread::spawn(move || {
        let mut drained: Vec<SessionEvent> = Vec::new();
        loop {
            match sftp_rx.blocking_recv() {
                None => break,
                Some(first) => drained.push(first),
            }
            const SFTP_DRAIN_CAP: usize = 256;
            while drained.len() < SFTP_DRAIN_CAP {
                match sftp_rx.try_recv() {
                    Ok(evt) => drained.push(evt),
                    Err(_) => break,
                }
            }
            let ui_batch: Vec<SessionEvent> = drained.drain(..).collect();
            if ui_batch.is_empty() {
                continue;
            }
            let Ok(rt_s) = route_sftp.lock().map(|g| g.clone()) else {
                continue;
            };
            let tid = tab_id_sftp.clone();
            let source = commands.clone();
            let _ = slint::invoke_from_event_loop(move || {
                if let (Some(win), Some(editor)) =
                    (rt_s.window.upgrade(), rt_s.editor.upgrade())
                {
                    // Ignore queued responses from an earlier file connection.
                    if !rt_s.sftp_handles.lock().unwrap().get(&tid)
                        .is_some_and(|h| h.commands.same_channel(&source)) { return; }
                    for sftp_evt in ui_batch {
                        // The file transport uses the same SSH dialer as the PTY.
                        // Its handshake must not overwrite the shell status.
                        let sftp_evt = match sftp_evt {
                            // A failed listing must not suppress the next prompt's
                            // cwd notification as an already completed navigation.
                            SessionEvent::SftpError(msg) => {
                                rt_s.sftp_last_cwd.lock().unwrap().remove(&tid);
                                SessionEvent::SftpError(msg)
                            }
                            SessionEvent::Status(msg) => SessionEvent::SftpStatus(msg),
                            other => other,
                        };
                        apply_session_event_to_window(
                            &win,
                            &editor,
                            rt_s.window_id,
                            &tid,
                            sftp_evt,
                            &rt_s.bufs,
                            &rt_s.gates,
                            &rt_s.statuses,
                            &rt_s.local_snap,
                            &rt_s.net_hist,
                        );
                    }
                }
            });
        }
    });
}

#[cfg(test)]
mod tests {
    use super::should_start_sftp;
    use crate::config::{Session, SessionKind};

    #[test]
    fn shell_compatibility_keeps_sftp_available() {
        let mut session = Session::new_empty();
        session.kind = SessionKind::Ssh;
        assert!(should_start_sftp(&session));

        session.disable_shell_integration = true;
        assert!(should_start_sftp(&session));
    }

    #[test]
    fn non_ssh_sessions_never_start_sftp() {
        let mut session = Session::new_empty();
        session.kind = SessionKind::Telnet;
        assert!(!should_start_sftp(&session));
    }

    #[test]
    fn latest_interrupt_epoch_in_batch_detects_newer_fence() {
        use super::{SessionEvent, latest_interrupt_epoch_in_batch};

        let batch = vec![
            SessionEvent::Output("before\x1b[6n".into()),
            SessionEvent::InterruptEpoch(2),
            SessionEvent::Output("after\x1b[6n".into()),
        ];
        assert_eq!(latest_interrupt_epoch_in_batch(&batch, 1), 2);
        assert_eq!(latest_interrupt_epoch_in_batch(&batch, 3), 3);
    }
}
