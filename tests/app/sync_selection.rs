use super::*;
use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};

struct Backend(Rc<MinimalSoftwareWindow>);
impl slint::platform::Platform for Backend {
    fn create_window_adapter(
        &self,
    ) -> Result<Rc<dyn slint::platform::WindowAdapter>, slint::PlatformError> {
        Ok(self.0.clone())
    }
}

fn with_window(run: impl FnOnce(AppWindow, Rc<MinimalSoftwareWindow>) + Send + 'static) {
    std::thread::Builder::new()
        .stack_size(16 << 20)
        .spawn(move || {
            let adapter = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
            slint::platform::set_platform(Box::new(Backend(adapter.clone()))).unwrap();
            run(AppWindow::new().unwrap(), adapter);
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn paste_and_completion_follow_validated_live_channels() {
    with_window(|w, _| {
        let rt = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();
        let sessions = Rc::new(RefCell::new(HashMap::new()));
        let statuses = TabStatuses::default();
        let buffers = TermBuffers::default();
        let mut receivers = Vec::new();
        let mut terms = Vec::new();
        for id in ["a", "b", "hidden", "dead"] {
            let (commands, rx) = tokio::sync::mpsc::unbounded_channel();
            receivers.push(rx);
            sessions.borrow_mut().insert(
                id.to_owned(),
                SessionHandle {
                    tab_id: id.into(),
                    commands,
                    join: rt.spawn(async {}),
                },
            );
            statuses.lock().unwrap().insert(
                id.to_owned(),
                TabStatus {
                    state: if id == "dead" { 2 } else { 1 },
                    is_ssh: true,
                    ..Default::default()
                },
            );
            let mut buf =
                crate::app::selection_tests::make_buf(3, 20, &["prev"], &["one", "two", "$ ec"], 1);
            if id == "b" {
                buf.ingest(b"\x1b[?2004h");
            }
            buffers
                .lock()
                .unwrap()
                .insert(id.into(), Arc::new(Mutex::new(buf)));
            terms.push(TerminalState {
                id: id.into(),
                hint_row: 1,
                ..Default::default()
            });
        }
        w.set_terminals(ModelRc::new(VecModel::from(terms)));
        workspace::wire(&w, &sessions, &statuses, &buffers);
        w.set_active_tab_id("a".into());
        let panes = |ids: &[&str]| {
            w.set_panes(ModelRc::new(VecModel::from(
                ids.iter()
                    .map(|id| PaneInfo {
                        active_id: (*id).into(),
                        ..Default::default()
                    })
                    .collect::<Vec<_>>(),
            )))
        };
        let route = || collect_paste_targets(&w, &sessions.borrow(), &statuses, "a").unwrap();
        panes(&["a"]);
        assert_eq!(route().targets.len(), 1);
        w.set_sync_all_tabs(true);
        w.invoke_set_sync_input(true);
        let all = route();
        assert_eq!(all.targets.len(), 3);
        let review = Rc::new(PasteReview::default());
        wire_paste_review(
            &w,
            review.clone(),
            sessions.clone(),
            statuses.clone(),
            buffers.clone(),
        );
        review.open(&w, "a".into(), route(), "first\nsecond".into());
        assert_eq!(w.get_paste_confirm_count(), 3);
        w.invoke_paste_confirmed("a".into());
        w.invoke_paste_confirmed("a".into()); // one-shot

        for (i, rx) in receivers.iter_mut().enumerate() {
            if i < 3 {
                let expected = encode_pasted_text("first\nsecond", i == 1);
                assert!(matches!(rx.try_recv(), Ok(SessionCommand::RawInput(v)) if v == expected));
            }
            assert!(rx.try_recv().is_err());
        }
        let peer = term_buf(&buffers, "b").unwrap();
        assert_eq!(peer.lock().unwrap().view_offset, 0);
        assert!(peer.lock().unwrap().interactive_echo_until > std::time::Instant::now());
        review.open(&w, "a".into(), route(), "do\nnot send".into());
        panes(&["a", "b"]);
        w.set_sync_all_tabs(false);
        w.invoke_paste_confirmed("a".into());
        assert!(w.get_paste_targets_changed());
        assert!(receivers.iter_mut().all(|rx| rx.try_recv().is_err()));
        let visible = route();
        assert!(!all.matches(&visible));
        assert_eq!(visible.targets.len(), 2);
        peer.lock().unwrap().ingest(b"\x1b[?2004l");
        assert!(visible.matches(&route()));
        visible.send(&buffers, "safe");
        send_completion(&w, &sessions.borrow(), &buffers, "a".into(), "ec", "ho");
        for (i, rx) in receivers.iter_mut().enumerate() {
            if i < 2 {
                for bytes in [b"safe".as_slice(), b"ho"] {
                    assert!(matches!(rx.try_recv(), Ok(SessionCommand::RawInput(v)) if v == bytes));
                }
                assert_eq!(w.get_terminals().row_data(i).unwrap().hint_row, -1);
            }
            assert!(rx.try_recv().is_err());
        }
        w.set_sync_all_tabs(true);
        w.invoke_exclude_sync("hidden".into());
        assert_eq!(route().targets.len(), 2);
        assert!(!all.matches(&route()));
        let reviewed = route();
        review.open(&w, "a".into(), route(), "cancel\nme".into());
        let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
        sessions.borrow_mut().get_mut("b").unwrap().commands = tx;
        assert!(!reviewed.matches(&route()), "reconnected channel");
        w.invoke_paste_confirmed("a".into());
        assert!(w.get_paste_targets_changed());
        review.open(&w, "a".into(), route(), "do not\nsend".into());
        w.invoke_paste_confirm_cancelled();
        w.invoke_paste_confirmed("a".into());
        assert!(receivers.iter_mut().all(|rx| rx.try_recv().is_err()));
        w.invoke_set_sync_input(false);
        assert!(!reviewed.matches(&route()));
        assert!(collect_paste_targets(&w, &sessions.borrow(), &statuses, "dead").is_none());
    });
}

#[test]
fn triple_click_release_preserves_line_and_copies_once() {
    with_window(|w, _| {
        let buffers = TermBuffers::default();
        let copies = Rc::new(RefCell::new(Vec::new()));
        let out = copies.clone();
        wire_selection(&w, &buffers, move |text| out.borrow_mut().push(text));
        for (id, shift) in [("local", false), ("ssh", false), ("mouse", true)] {
            let mut b = crate::app::selection_tests::make_buf(4, 22, &[], &["hello world", "1"], 0);
            b.render();
            let buf = Arc::new(Mutex::new(b));
            buffers.lock().unwrap().insert(id.into(), buf.clone());
            let click = |row| {
                w.invoke_term_select_start(id.into(), row, 1, false, shift);
                w.invoke_term_select_end(id.into());
            };
            click(0);
            assert!(copies.borrow().is_empty());
            click(0);
            w.invoke_term_select_word(id.into(), 0, 1);
            assert_eq!(copies.take(), ["hello"]);
            w.invoke_term_select_start(id.into(), 0, 1, false, shift);
            w.invoke_term_select_update(id.into(), 0, 2);
            w.invoke_term_select_end(id.into());
            assert_eq!(copies.take(), ["hello world"]);
            assert_eq!(buf.lock().unwrap().extract_selection_text(), "hello world");
            w.invoke_term_select_clear(id.into());
            assert!(buf.lock().unwrap().sel_anchor.is_none());
            click(1);
            click(1);
            click(1);
            assert_eq!(copies.take(), ["1"]);
            assert!(buf.lock().unwrap().selection_has_extent());
            w.invoke_term_select_clear(id.into());
        }
    });
}

#[test]
fn terminal_actions_reach_the_focused_pane_with_or_without_splits() {
    use slint::platform::WindowEvent;
    with_window(|w, adapter| {
        w.set_dock_central_w(1120.);
        w.set_dock_central_h(602.);
        w.set_central_inset_top(0.);
        w.set_central_inset_left(0.);
        w.set_central_inset_right(0.);
        w.set_central_inset_bottom(0.);
        w.set_zen_mode(true);
        w.set_terminals(ModelRc::new(VecModel::from(
            ["a", "b", "hidden"]
                .map(|id| TerminalState {
                    id: id.into(),
                    ..Default::default()
                })
                .to_vec(),
        )));
        let actions = Rc::new(RefCell::new(Vec::<String>::new()));
        macro_rules! record {
            ($callback:ident, || $result:expr) => {{
                let log = actions.clone();
                w.$callback(move || log.borrow_mut().push($result));
            }};
            ($callback:ident, |$($arg:ident),*| $result:expr) => {{
                let log = actions.clone();
                w.$callback(move |$($arg),*| log.borrow_mut().push($result));
            }};
        }
        record!(on_pane_new_tab, |pane| format!("new/{pane}"));
        record!(on_pane_tab_closed, |pane, id| format!("close/{pane}/{id}"));
        record!(on_cycle_tab, |rev| format!("cycle/{rev}"));
        record!(on_new_window_clicked, || "window".into());
        record!(on_toggle_zen_key, || "zen".into());
        record!(on_toggle_term_fullscreen, || "full".into());
        record!(on_copy_terminal_text, |id| format!("copy/{id}"));
        record!(on_paste_from_clipboard, |id| format!("paste/{id}"));
        record!(on_zoom_term_font, |id, dir, all| format!(
            "zoom/{id}/{dir}/{all}"
        ));
        record!(on_send_key, |id, key, ctrl, _alt, _shift| format!(
            "pty/{id}/{key}/{ctrl}"
        ));
        w.show().unwrap();
        adapter.set_size(slint::PhysicalSize::new(1120, 640));
        for (split, active, pane) in [(false, "a", 0), (true, "b", 1), (true, "a", 0)] {
            w.set_panes(ModelRc::new(VecModel::from(
                ["a", "b"]
                    .iter()
                    .take(if split { 2 } else { 1 })
                    .enumerate()
                    .map(|(i, id)| PaneInfo {
                        id: i as i32,
                        active_id: (*id).into(),
                        x: i as f32 * 560.,
                        w: if split { 560. } else { 1120. },
                        h: 578.,
                        ..Default::default()
                    })
                    .collect::<Vec<_>>(),
            )));
            w.set_active_tab_id(active.into());
            let focus = || {
                w.invoke_refocus_terminal();
                let mut pixels = vec![slint::Rgb8Pixel::default(); 1120 * 640];
                for _ in 0..3 {
                    slint::platform::update_timers_and_animations();
                    adapter.request_redraw();
                    adapter.draw_if_needed(|r| {
                        r.render(&mut pixels, 1120);
                    });
                }
            };
            focus();
            for action in shortcuts::ACTIONS {
                let name = action.id;
                w.on_match_shortcut(
                    move |key, _, _, _, _, _| if key == "x" { name.into() } else { "".into() },
                );
                w.window()
                    .dispatch_event(WindowEvent::KeyPressed { text: "x".into() });
                w.window()
                    .dispatch_event(WindowEvent::KeyReleased { text: "x".into() });
                let expected = match name {
                    "new-tab" => format!("new/{pane}"),
                    "close-tab" => format!("close/{pane}/{active}"),
                    "next-tab" | "prev-tab" => format!("cycle/{}", name == "prev-tab"),
                    "new-window" => "window".into(),
                    "zen" => "zen".into(),
                    "fullscreen" => "full".into(),
                    "copy" | "paste" => format!("{name}/{active}"),
                    "interrupt" => format!("pty/{active}/c/true"),
                    "find" | "history-search" => {
                        assert!(actions.take().is_empty());
                        focus();
                        continue;
                    }
                    _ => format!(
                        "zoom/{active}/{}/{}",
                        if name.starts_with("zoom-in") {
                            1
                        } else if name.starts_with("zoom-out") {
                            -1
                        } else {
                            0
                        },
                        name.ends_with("-all")
                    ),
                };
                assert_eq!(
                    actions.take(),
                    [expected],
                    "{name} in {active}, split={split}"
                );
            }
        }
        w.hide().unwrap();
    });
}

#[test]
fn serial_menu_waits_for_close_and_retries_only_the_selected_port() {
    with_window(|w, _| {
        let rt = tokio::runtime::Builder::new_current_thread().build().unwrap();
        let sessions = Rc::new(RefCell::new(HashMap::new()));
        let statuses = TabStatuses::default();
        let (commands, mut rx) = tokio::sync::mpsc::unbounded_channel();
        sessions.borrow_mut().insert("port".into(), SessionHandle {
            tab_id: "port".into(),
            commands,
            join: rt.spawn(async {}),
        });
        statuses.lock().unwrap().insert("port".into(), TabStatus {
            is_serial: true, state: 1, ..Default::default()
        });
        let explicit = wire_connection_menu(&w, &sessions, &statuses);
        let retries = Rc::new(std::cell::Cell::new(0));
        let seen = retries.clone();
        let flag = explicit.clone();
        w.on_send_key(move |id, key, ctrl, alt, shift| {
            assert_eq!(id, "port");
            assert_eq!(key, "\n");
            assert!(flag.get() && !ctrl && !alt && !shift);
            seen.set(seen.get() + 1);
        });
        assert_eq!(w.invoke_ssh_tab_state("port".into()), 1);
        w.invoke_ssh_tab_action("port".into(), 1);
        assert!(matches!(rx.try_recv(), Ok(SessionCommand::Close)));
        assert_eq!(w.invoke_ssh_tab_state("port".into()), 0);
        w.invoke_ssh_tab_action("port".into(), 1);
        w.invoke_ssh_tab_action("port".into(), 2);
        assert!(rx.try_recv().is_err());
        assert_eq!(retries.get(), 0);
        {
            let mut states = statuses.lock().unwrap();
            let st = states.get_mut("port").unwrap();
            st.disconnecting = false;
            st.state = 2;
        }
        w.invoke_ssh_tab_action("port".into(), 2);
        assert_eq!(retries.get(), 1);
        assert!(!explicit.get());
    });
}
