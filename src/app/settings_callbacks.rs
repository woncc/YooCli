//! Settings-page callbacks: appearance, interface, terminal and layout preferences.

use super::*;

fn ui_size(size: i32) -> i32 {
    if size == 0 { 13 } else { size.clamp(11, 16) }
}

pub(super) fn sync_ui_fonts(w: &AppWindow, config: &crate::config::ConfigFile) {
    use slint::Model;
    // Resolve on this machine without overwriting unavailable saved families.
    let choice = |model: ModelRc<SharedString>, name: &str| {
        model.iter().skip(1).find(|s| s.as_str() == name).unwrap_or_default()
    };
    let ui = choice(w.get_ui_fonts(), &config.ui_font_family);
    let data = choice(w.get_data_fonts(), &config.data_font_family);
    w.set_ui_font_family(if ui.is_empty() { w.get_system_ui_font() } else { ui.clone() });
    w.set_ui_choice(ui);
    w.set_data_choice(data);
    w.set_ui_base_size(ui_size(config.ui_font_size));
}

fn terminal_metrics(layout: &crate::config::TerminalLayout) -> TerminalMetrics {
    let edge = |v: Option<i32>| v.map_or(-1, |n| n.clamp(0, 48));
    TerminalMetrics {
        asian_family: layout.asian_family.clone().into(),
        asian_size: if layout.asian_size == 0 { 0 } else { layout.asian_size.clamp(8, 32) },
        asian_weight: match layout.asian_weight { 400 | 700 => layout.asian_weight, _ => 0 },
        tracking: layout.tracking.clamp(-1, 6),
        left: edge(layout.left),
        right: edge(layout.right),
        top: edge(layout.top),
        bottom: edge(layout.bottom),
    }
}

fn saved_metrics(m: TerminalMetrics) -> crate::config::TerminalLayout {
    let edge = |n: i32| (n >= 0).then_some(n);
    crate::config::TerminalLayout {
        asian_family: m.asian_family.to_string(),
        asian_size: m.asian_size,
        asian_weight: m.asian_weight,
        tracking: m.tracking,
        left: edge(m.left),
        right: edge(m.right),
        top: edge(m.top),
        bottom: edge(m.bottom),
    }
}

/// Apply saved language, theme, fonts, wallpaper and command-bar seeds to a new window.
pub(super) fn apply_saved_appearance(ctx: &WinCtx) {
    let WinCtx {
        store,
        bufs,
        window,
        ..
    } = ctx;
    // Apply the saved UI language.  The Rust-side flag drives `i18n::t(...)`;
    // `apply_to_slint` selects the bundled `.po` for the static `@tr(...)` text
    // (must run after the first component exists, which it now does).
    crate::i18n::set_language(store.borrow().language());
    crate::i18n::apply_to_slint();
    window.set_lang_en(crate::i18n::is_en());

    // Apply the saved (or system-detected) theme.
    // "dark" / "light" → use that directly; "system" or unset → ask the OS;
    // OS unknown → fall back to dark.
    {
        let is_dark = theme_pref_is_dark(&store.borrow());
        window.set_dark_mode(is_dark);
        // Keep the settings page's three-way choice (#646) on the stored value.
        window.set_theme_pref(store.borrow().theme_pref().into());
    }
    // On macOS, app shortcuts use Cmd (⌘) so physical Ctrl stays free for the
    // shell (#158); on Windows/Linux they stay Ctrl-based.
    window.set_is_mac(cfg!(target_os = "macos"));
    window.set_is_windows(cfg!(windows));

    // Apply the saved terminal font (Interface settings). An empty family keeps
    // the built-in default; the size always applies (defaults to 13).
    {
        let s = store.borrow();
        window.set_term_font_size(s.font_size() as f32);
        window.set_terminal_line_spacing(s.terminal_line_spacing());
        window.set_term_font_bold(s.terminal_bold());
        window.set_blink_enabled(!s.cache.steady_cursor);
        window.set_term_cursor_style(s.terminal_cursor_style().into());
        if let Some(color) = parse_hex_color(s.terminal_cursor_color()) {
            window.set_term_cursor_color_hex(s.terminal_cursor_color().into());
            window.set_term_cursor_color(color);
        }
        window.set_output_highlight_enabled(s.output_highlight_enabled());
        window.set_json_format_output(s.json_format_output());
        window.set_session_log_enabled(s.session_log_enabled());
        window.set_session_log_dir(s.session_log_dir().to_string_lossy().to_string().into());
        window.set_session_log_dir_custom(!s.session_log_dir_setting().is_empty());
        window.set_output_highlight_preset(s.output_highlight_preset().into());
        window.set_output_highlight_rules(output_highlight_rule_model(&s));
        window.set_ui_scale(s.ui_scale() as f32 / 100.0); // global UI zoom (#100)
        window.set_panel_font(s.panel_font() as f32 / 100.0); // settings-panel font scale
        window.set_renderer_mode(s.renderer_mode().into());
        window.set_small_text_contrast(s.cache.small_text_contrast);
        use i_slint_backend_winit::WinitWindowAccessor;
        window.set_active_renderer(window.window().active_renderer_name().unwrap_or_default().into());
        window.set_mcp_enabled(s.mcp_enabled());
        window.set_mcp_use_saved_credentials(s.mcp_use_saved_credentials());
        window.set_mcp_allow_commands(s.mcp_allow_commands());
        window.set_mcp_allow_file_transfers(s.mcp_allow_file_transfers());
        window.set_mcp_allow_sudo(s.mcp_allow_sudo());
        window.set_mcp_audit_enabled(s.mcp_audit_enabled());
        // Settings › MCP: client config with this executable's real path.
        let (command, args) = crate::mcp::client_launch();
        window.set_mcp_config_json(crate::mcp::client_config_json(&command, &args).into());
    }

    {
        let store = store.clone();
        window.on_set_mcp_permissions(move |enabled, credentials, commands, files, sudo, audit| {
            let mut settings = store.borrow_mut();
            settings.set_mcp_enabled(enabled);
            settings.set_mcp_use_saved_credentials(credentials);
            settings.set_mcp_allow_commands(commands);
            settings.set_mcp_allow_file_transfers(files);
            settings.set_mcp_allow_sudo(sudo);
            settings.set_mcp_audit_enabled(audit);
            let _ = settings.save();
        });
    }

    // Colour theme preset + immersive switch (Wallpaper & theme).
    super::color_theme::apply_color_theme(window, &store.borrow());
    // Terminal colour schemes (dark + light pair), before any terminal renders.
    super::terminal_scheme::apply_terminal_schemes(window, &store.borrow());
    // Apply the saved immersive wallpaper (overrides dark/light when set; a
    // missing custom file falls back to the plain theme).
    {
        let id = store.borrow().wallpaper().to_string();
        // Restoring a saved wallpaper must not override the user's persisted
        // light/dark preference. Built-in wallpapers only suggest their paired
        // theme when the user actively selects them (#theme-persistence).
        apply_wallpaper(&window, &store.borrow(), &bufs, &id, false);
    }
    // Editable inputs (e.g. the SFTP path bar) need a CJK-capable font: the
    // embedded mono font has no Chinese glyphs and native TextInput doesn't
    // glyph-fallback like Text does, so typed Chinese would render as tofu (#54).
    //
    // We must NOT hard-code one system font name: on macOS 26 (Tahoe) fontdb
    // failed to register "PingFang SC", so the UI default font resolved to nothing
    // and *all* text vanished (#129) — icons survived only because they use an
    // embedded font. Instead probe what fontdb actually loaded and pick the first
    // resolvable CJK family, falling back to the embedded "Meatshell Mono" so the
    // window is never fully blank even when the system font DB is unreadable.
    let lists = installed_font_lists(window.window());
    window.set_system_ui_font(resolve_ui_font_family(&lists));
    let FontLists { mono, mut asian, mut ui, .. } = lists;
    let saved = store.borrow().font_family().to_owned();
    let active = if saved.is_empty() || saved == crate::terminal::BUNDLED_TERM_FONT {
        crate::terminal::BUNDLED_TERM_FONT
    } else if let Some(name) = mono.iter().skip(1).find(|n| n.eq_ignore_ascii_case(&saved)) {
        name.as_str()
    } else {
        // Do not overwrite a saved choice from another computer.
        tracing::warn!(family = %saved, "Terminal family unavailable; using YooCli Mono");
        crate::terminal::BUNDLED_TERM_FONT
    };
    window.set_term_font_family(active.into());
    refresh_glyph_fallback(active, window, bufs);
    ui.insert(0, t("系统推荐", "System default").into());
    let mut data = mono.clone();
    data.insert(0, t("跟随界面", "Match interface").into());
    window.set_ui_fonts(ModelRc::from(Rc::new(VecModel::from(ui))));
    window.set_data_fonts(ModelRc::from(Rc::new(VecModel::from(data))));
    sync_ui_fonts(window, &store.borrow().cache);
    let metrics = terminal_metrics(&store.borrow().cache.terminal_layout);
    // Retain a saved selection across machines, but render with the automatic
    // family when the requested face isn't installed here.
    if !metrics.asian_family.is_empty() && !asian.contains(&metrics.asian_family) {
        window.set_missing_asian_font(metrics.asian_family.clone());
        asian.push(metrics.asian_family.clone());
    }
    asian.insert(0, t("自动", "Auto").into());
    window.set_term_fonts(ModelRc::from(Rc::new(VecModel::from(mono))));
    window.set_asian_fonts(ModelRc::from(Rc::new(VecModel::from(asian))));
    window.set_terminal_metrics(metrics);

    // Command bar (#55): seed quick commands + history from the config. Groups
    // start collapsed by default (#55).
    window.set_quick_commands(quick_cmd_model(
        &store.borrow(),
        &all_quick_group_names(&store.borrow()),
    ));
    window.set_command_history(history_model(&store.borrow()));
    set_history_view(&window, &store.borrow(), "", false); // #101, #419
}

/// Interface toggles: SFTP follows cd, command bar, download prompt, paste and zen settings.
pub(super) fn wire_interface_toggles(
    ctx: &WinCtx,
    sftp_follow_cd: &Arc<std::sync::atomic::AtomicBool>,
) {
    let WinCtx {
        store,
        registry,
        window,
        ..
    } = ctx;
    window.set_local_panel(store.borrow().local_panel());
    {
        let store = store.clone();
        let core = Rc::downgrade(&ctx.core);
        window.on_set_local_panel(move |value| {
            let Some(core) = core.upgrade() else { return };
            let mut s = store.borrow_mut();
            s.set_local_panel(value);
            let _ = s.save();
            drop(s);
            for state in core.window_states.borrow().values() {
                state.main_win.set_local_panel(value);
                state.main_win.invoke_refresh_sidebar();
            }
        });
    }
    window.set_local_latency(store.borrow().local_latency());
    {
        let store = store.clone();
        let core = Rc::downgrade(&ctx.core);
        window.on_set_local_latency(move |value| {
            let Some(core) = core.upgrade() else { return };
            let mut s = store.borrow_mut();
            s.set_local_latency(value);
            let _ = s.save();
            drop(s);
            for state in core.window_states.borrow().values() {
                state.main_win.set_local_latency(value);
                state.main_win.invoke_refresh_sidebar();
            }
        });
    }
    const SECTIONS: [&str; 7] = ["sidebar", "stats", "remote", "latency", "process", "disk", "local"];
    let flags = |hidden: &[String]| ModelRc::new(VecModel::from(
        SECTIONS.map(|section| hidden.iter().any(|s| s == section)).to_vec()
    ));
    window.set_monitor_hidden(flags(&store.borrow().cache.hidden_monitor_sections));
    {
        let store = store.clone();
        let core = Rc::downgrade(&ctx.core);
        window.on_toggle_monitor_section(move |index, hidden| {
            let Some(core) = core.upgrade() else { return };
            let Some(&key) = SECTIONS.get(index as usize) else { return };
            let mut s = store.borrow_mut();
            let list = &mut s.cache.hidden_monitor_sections;
            list.retain(|s| s != key);
            if hidden { list.push(key.into()); }
            let model = flags(list);
            let _ = s.save();
            drop(s);
            for state in core.window_states.borrow().values() {
                let win = &state.main_win;
                win.set_monitor_hidden(model.clone());
                win.invoke_dock_layout_changed();
                win.invoke_refresh_sidebar();
            }
        });
    }
    window.set_hide_shell_latency(store.borrow().hide_shell_latency());
    {
        let store = store.clone();
        let core = Rc::downgrade(&ctx.core);
        window.on_set_hide_shell_latency(move |value| {
            let Some(core) = core.upgrade() else { return };
            let mut s = store.borrow_mut();
            s.set_hide_shell_latency(value);
            let _ = s.save();
            drop(s);
            for state in core.window_states.borrow().values() {
                state.main_win.set_hide_shell_latency(value);
                state.main_win.invoke_refresh_sidebar();
            }
        });
    }
    window.set_recent_limit(store.borrow().recent_limit() as i32);
    window.set_history_lines(store.borrow().history_lines() as i32);
    {
        let store = store.clone();
        let registry = ctx.registry.clone();
        window.on_set_recent_limit(move |value| {
            let mut s = store.borrow_mut();
            s.cache.recent_limit = value as usize;
            let _ = s.save();
            drop(s);
            registry.for_each(|weak| {
                if let Some(w) = weak.upgrade() {
                    w.set_recent_limit(store.borrow().recent_limit() as i32);
                    super::recents::publish(&w, &store.borrow());
                }
            });
        });
    }
    {
        let store = store.clone();
        let core = Rc::downgrade(&ctx.core);
        window.on_set_history_lines(move |value| {
            let Some(core) = core.upgrade() else { return };
            let mut s = store.borrow_mut();
            let limit = value.clamp(1, 100_000) as usize;
            s.cache.history_lines = limit;
            let _ = s.save();
            drop(s);
            for state in core.window_states.borrow().values() {
                state.main_win.set_history_lines(limit as i32);
                let buffers: Vec<_> = state.bufs.lock().unwrap().iter()
                    .map(|(id, h)| (id.clone(), h.clone())).collect();
                for (id, h) in buffers {
                    h.lock().unwrap().set_history_limit(limit);
                    rebuild_tab_display(&state.main_win, &state.bufs, &id);
                }
            }
        });
    }
    window.set_alt_history(store.borrow().alt_history());
    {
        let store = store.clone();
        let core = Rc::downgrade(&ctx.core);
        window.on_set_alt_history(move |value| {
            let Some(core) = core.upgrade() else { return };
            let mut s = store.borrow_mut();
            s.set_alt_history(value);
            let _ = s.save();
            drop(s);
            for state in core.window_states.borrow().values() {
                let buffers: Vec<_> = state.bufs.lock().unwrap().iter()
                    .map(|(id, h)| (id.clone(), h.clone())).collect();
                for (id, h) in buffers {
                    let mut b = h.lock().unwrap();
                    b.alt_history_enabled = value;
                    if b.parser.screen().alternate_screen() {
                        b.sel_anchor = None;
                        b.sel_focus = None;
                        b.sel_ranges.clear();
                        b.alt_lines.clear();
                        b.prev.clear();
                        b.view_offset = 0;
                        b.scroll_accum = 0.0;
                        drop(b);
                        rebuild_tab_display(&state.main_win, &state.bufs, &id);
                    }
                }
                state.main_win.set_alt_history(value);
                state.main_win.invoke_refresh_sidebar();
            }
        });
    }
    window.set_keep_ssh_history(store.borrow().keep_ssh_history());
    {
        let store = store.clone();
        let core = Rc::downgrade(&ctx.core);
        window.on_set_keep_ssh_history(move |keep| {
            let Some(core) = core.upgrade() else { return };
            let mut s = store.borrow_mut();
            s.set_keep_ssh_history(keep);
            let _ = s.save();
            for state in core.window_states.borrow().values() {
                state.main_win.set_keep_ssh_history(keep);
            }
        });
    }
    window.set_sftp_enabled(store.borrow().sftp_enabled());
    window.set_sftp_follow_cd(store.borrow().sftp_follow_cd());
    sftp_follow_cd.store(window.get_sftp_enabled() && window.get_sftp_follow_cd(), std::sync::atomic::Ordering::Relaxed);
    {
        let store = store.clone();
        let core = Rc::downgrade(&ctx.core);
        window.on_set_sftp_enabled(move |enabled| {
            let Some(core) = core.upgrade() else { return };
            {
                let mut s = store.borrow_mut();
                if s.sftp_enabled() == enabled { return; }
                s.set_sftp_enabled(enabled);
                let _ = s.save();
            }
            for state in core.window_states.borrow().values() {
                state.main_win.set_sftp_enabled(enabled);
                state.follow_cd.store(enabled && store.borrow().sftp_follow_cd(), std::sync::atomic::Ordering::Relaxed);
                state.main_win.invoke_dock_layout_changed();
            }
            let routes = core.tab_routes.lock().unwrap().clone();
            for (id, route) in routes {
                let rt = route.lock().unwrap().clone();
                if !enabled {
                    stop_tab_sftp(&rt, &id);
                    if let Some(win) = rt.window.upgrade() {
                        set_terminal_row(&win, &id, |t| {
                            if t.sftp_available { clear_remote_files(t); }
                        });
                    }
                    continue;
                }
                let session = rt.statuses.lock().unwrap().get(&id)
                    .filter(|st| st.state == 1)
                    .and_then(|st| store.borrow().get(&st.session_id).cloned())
                    .filter(should_start_sftp);
                if let Some(session) = session {
                    if let Some(win) = rt.window.upgrade() {
                        let collapsed = store.borrow().collapse_sftp_default();
                        win.invoke_set_pane_sftp_collapsed(id.clone().into(), collapsed);
                    }
                    if let Ok(jump) = resolve_jump(&store, &session) {
                        start_tab_sftp(&core.runtime, route, &id, session, jump);
                    }
                }
            }
        });
    }
    {
        let store = store.clone();
        let core = Rc::downgrade(&ctx.core);
        window.on_set_sftp_follow_cd(move |follow| {
            let Some(core) = core.upgrade() else { return };
            let mut s = store.borrow_mut();
            s.set_sftp_follow_cd(follow);
            let _ = s.save();
            for state in core.window_states.borrow().values() {
                state.main_win.set_sftp_follow_cd(follow);
                state.follow_cd.store(follow && s.sftp_enabled(), std::sync::atomic::Ordering::Relaxed);
                state.sftp_last_cwd.lock().unwrap().clear();
            }
        });
    }

    // Settings → SFTP: dock the editor in the main window (#494). Applies to
    // the next file opened; an editor that is already open stays where it is.
    window.set_editor_embedded(store.borrow().editor_embedded());
    {
        let store = store.clone();
        let registry = registry.clone();
        window.on_set_editor_embedded(move |embedded| {
            let mut s = store.borrow_mut();
            s.set_editor_embedded(embedded);
            let _ = s.save();
            drop(s);
            registry.broadcast_config_changed();
        });
    }

    // Settings → SFTP → External editor (#553): the program "Edit with
    // external editor" starts; empty = the OS default app.
    sync_external_editor(&window, &store.borrow());
    {
        let store = store.clone();
        let registry = registry.clone();
        window.on_set_external_editor(move |program, args| {
            let mut s = store.borrow_mut();
            s.set_external_editor(&program, &args);
            let _ = s.save();
            drop(s);
            registry.broadcast_config_changed();
        });
    }
    {
        let weak = window.as_weak();
        let store = store.clone();
        let registry = registry.clone();
        window.on_pick_external_editor(move || {
            let mut dialog = super::DialogOwner::of_weak(&weak).file();
            if cfg!(windows) {
                dialog = dialog.add_filter("Programs", &["exe", "cmd", "bat", "com"]);
            }
            let Some(file) = dialog.pick_file() else {
                return;
            };
            let Some(w) = weak.upgrade() else {
                return;
            };
            let program = file.to_string_lossy().to_string();
            w.set_external_editor(program.clone().into());
            let mut s = store.borrow_mut();
            s.set_external_editor(&program, &w.get_external_editor_args());
            let _ = s.save();
            drop(s);
            registry.broadcast_config_changed();
        });
    }

    // Toolbar toggle: hide/show the quick-command bar (persisted globally).
    window.set_cmd_bar_hidden(store.borrow().cmd_bar_hidden());
    {
        let store = store.clone();
        let registry = registry.clone();
        window.on_set_cmd_bar_hidden(move |hidden| {
            let mut s = store.borrow_mut();
            s.set_cmd_bar_hidden(hidden);
            let _ = s.save();
            drop(s);
            registry.broadcast_config_changed();
        });
    }

    // Interface setting: always ask where to save on download (#87). Read live
    // by the download handler from the window property, so just set + persist.
    window.set_download_always_ask(store.borrow().download_always_ask());
    window.set_download_resume(store.borrow().download_resume());
    window.set_paste_confirm_enabled(store.borrow().paste_confirm_enabled());
    window.set_right_click_copy(store.borrow().right_click_copy());
    window.set_osc52_clipboard(store.borrow().osc52_clipboard_enabled());
    OSC52_CLIPBOARD_ENABLED.store(
        store.borrow().osc52_clipboard_enabled(),
        std::sync::atomic::Ordering::Relaxed,
    );
    {
        let store = store.clone();
        let registry = registry.clone();
        window.on_set_osc52_clipboard(move |enabled| {
            OSC52_CLIPBOARD_ENABLED.store(enabled, std::sync::atomic::Ordering::Relaxed);
            let mut store = store.borrow_mut();
            store.set_osc52_clipboard_enabled(enabled);
            let _ = store.save();
            drop(store);
            registry.broadcast_config_changed();
        });
    }
    {
        let store = store.clone();
        let registry = registry.clone();
        window.on_set_right_click_copy(move |enabled| {
            let mut store = store.borrow_mut();
            store.set_right_click_copy(enabled);
            let _ = store.save();
            drop(store);
            registry.broadcast_config_changed();
        });
    }
    window.set_extra_paste_shortcuts_enabled(store.borrow().extra_paste_shortcuts_enabled());
    window.set_prompt_hint_enabled(store.borrow().prompt_hint_enabled());
    {
        let store = store.clone();
        let registry = registry.clone();
        let weak = window.as_weak();
        window.on_set_prompt_hint_enabled(move |enabled| {
            let mut store = store.borrow_mut();
            store.set_prompt_hint_enabled(enabled);
            let _ = store.save();
            drop(store);
            if !enabled {
                if let Some(w) = weak.upgrade() {
                    super::terminal_ui::clear_all_hints(&w);
                }
            }
            registry.broadcast_config_changed();
        });
    }
    window.set_zen_mode(store.borrow().zen_mode());
    window.set_hide_focus_status(store.borrow().cache.hide_focus_status);
    {
        let store = store.clone();
        window.on_set_hide_focus_status(move |hide| {
            let mut s = store.borrow_mut();
            s.cache.hide_focus_status = hide;
            let _ = s.save();
        });
    }
    window.set_hide_normal_status(store.borrow().cache.hide_normal_status);
    {
        let store = store.clone();
        window.on_set_hide_normal_status(move |hide| {
            let mut s = store.borrow_mut();
            s.cache.hide_normal_status = hide;
            let _ = s.save();
        });
    }
    window.set_hide_connection_line(store.borrow().cache.hide_connection_line);
    {
        let store = store.clone();
        window.on_set_hide_connection_line(move |hide| {
            let mut s = store.borrow_mut();
            s.cache.hide_connection_line = hide;
            let _ = s.save();
        });
    }
    {
        let store = store.clone();
        window.on_set_download_always_ask(move |ask| {
            let mut s = store.borrow_mut();
            s.set_download_always_ask(ask);
            let _ = s.save();
        });
    }
    {
        let store = store.clone();
        window.on_set_download_resume(move |enabled| {
            let mut s = store.borrow_mut();
            s.set_download_resume(enabled);
            let _ = s.save();
        });
    }
}

/// Show the saved SSH keepalive setting (#515) in a window's settings page.
pub(super) fn sync_ssh_keepalive(window: &AppWindow, store: &ConfigStore) {
    window.set_ssh_keepalive_enabled(store.ssh_keepalive_enabled());
    window.set_ssh_keepalive_interval(store.ssh_keepalive_interval() as i32);
    window.set_ssh_keepalive_max(store.ssh_keepalive_max() as i32);
}

/// Show the saved external editor (#553) in Settings → SFTP.
pub(super) fn sync_external_editor(window: &AppWindow, store: &ConfigStore) {
    let (program, args) = store.external_editor();
    window.set_external_editor(program.into());
    window.set_external_editor_args(args.into());
}

/// Session logging settings (#265).
pub(super) fn wire_session_log_settings(ctx: &WinCtx) {
    let WinCtx {
        store,
        bufs,
        window,
        ..
    } = ctx;
    // --- Session logging (#265) -------------------------------------------
    {
        let store = store.clone();
        let bufs = bufs.clone();
        window.on_set_session_log_enabled(move |enabled| {
            let dir = {
                let mut s = store.borrow_mut();
                s.set_session_log_enabled(enabled);
                let _ = s.save();
                s.session_log_dir()
            };
            // Apply to tabs that are already open, not only to new ones.
            let handles: Vec<TermBufferHandle> = bufs.lock().unwrap().values().cloned().collect();
            for handle in handles {
                apply_session_log_to_buffer(&mut handle.lock().unwrap(), enabled, &dir);
            }
        });
    }
    {
        let store = store.clone();
        let weak = window.as_weak();
        window.on_pick_session_log_dir(move || {
            let start = store.borrow().session_log_dir();
            let Some(folder) = DialogOwner::of_weak(&weak)
                .file()
                .set_directory(&start)
                .pick_folder()
            else {
                return;
            };
            let effective = {
                let mut s = store.borrow_mut();
                s.set_session_log_dir(folder.to_string_lossy().to_string());
                let _ = s.save();
                s.session_log_dir()
            };
            if let Some(w) = weak.upgrade() {
                w.set_session_log_dir(effective.to_string_lossy().to_string().into());
                w.set_session_log_dir_custom(true);
            }
        });
    }
    {
        let store = store.clone();
        let weak = window.as_weak();
        window.on_reset_session_log_dir(move || {
            let effective = {
                let mut s = store.borrow_mut();
                s.set_session_log_dir(String::new());
                let _ = s.save();
                s.session_log_dir()
            };
            if let Some(w) = weak.upgrade() {
                w.set_session_log_dir(effective.to_string_lossy().to_string().into());
                w.set_session_log_dir_custom(false);
            }
        });
    }
    {
        let store = store.clone();
        window.on_open_session_log_dir(move || {
            let dir = store.borrow().session_log_dir();
            if std::fs::create_dir_all(&dir).is_err() {
                return;
            }
            #[cfg(windows)]
            let _ = std::process::Command::new("explorer").arg(&dir).spawn();
            #[cfg(target_os = "macos")]
            let _ = std::process::Command::new("open").arg(&dir).spawn();
            #[cfg(all(not(windows), not(target_os = "macos")))]
            let _ = std::process::Command::new("xdg-open").arg(&dir).spawn();
        });
    }
    {
        let store = store.clone();
        window.on_set_paste_confirm_enabled(move |enabled| {
            let mut s = store.borrow_mut();
            s.set_paste_confirm_enabled(enabled);
            let _ = s.save();
        });
    }
    {
        let store = store.clone();
        window.on_set_extra_paste_shortcuts_enabled(move |enabled| {
            let mut s = store.borrow_mut();
            s.set_extra_paste_shortcuts_enabled(enabled);
            let _ = s.save();
        });
    }
    // SSH keepalive (Settings › Connection, #515). The store pushes the value
    // into the SSH layer; connections opened from now on use it.
    sync_ssh_keepalive(window, &store.borrow());
    {
        let store = store.clone();
        let registry = ctx.registry.clone();
        let weak = window.as_weak();
        window.on_set_ssh_keepalive(move |enabled, interval, max| {
            {
                let mut s = store.borrow_mut();
                s.set_ssh_keepalive(enabled, interval.max(0) as u32, max.max(0) as u32);
                let _ = s.save();
                // Show the clamped values the store kept.
                if let Some(w) = weak.upgrade() {
                    sync_ssh_keepalive(&w, &s);
                }
            }
            registry.broadcast_config_changed();
        });
    }
    {
        let store = store.clone();
        window.on_set_zen_mode(move |enabled| {
            let mut s = store.borrow_mut();
            s.set_zen_mode(enabled);
            let _ = s.save();
        });
    }
}

/// Sidebar / welcome / SFTP layout preferences, update check, renderer and sync-upload settings.
pub(super) fn wire_layout_prefs(ctx: &WinCtx) {
    let WinCtx {
        store,
        window,
        proc_win,
        sys_win,
        editor_win,
        pending_window_size_restore,
        ..
    } = ctx;
    // checkboxes, apply the collapsed state once at startup, and persist toggles.
    {
        let s = store.borrow();
        let collapse_sidebar = s.collapse_sidebar_default();
        let collapse_sftp = s.collapse_sftp_default();
        let sidebar_dock = s.sidebar_dock();
        let welcome_as_sidebar = s.welcome_as_sidebar();
        let quick_commands_as_sidebar = s.quick_commands_as_sidebar();
        let quick_panel_open = quick_commands_as_sidebar && s.quick_panel_open();
        let quick_panel_collapsed = s.quick_panel_collapsed();
        let quick_panel_dock = s.quick_panel_dock();
        let welcome_sidebar_dock = s.welcome_sidebar_dock();
        let mut sidebar_collapsed = s.sidebar_collapsed().unwrap_or(collapse_sidebar);
        let mut welcome_collapsed = s.welcome_collapsed().unwrap_or(false);
        if welcome_as_sidebar
            && sidebar_dock == welcome_sidebar_dock
            && !sidebar_collapsed
            && !welcome_collapsed
        {
            sidebar_collapsed = true;
        }
        if quick_panel_open && !quick_panel_collapsed {
            if sidebar_dock == quick_panel_dock {
                sidebar_collapsed = true;
            }
            if welcome_as_sidebar && welcome_sidebar_dock == quick_panel_dock {
                welcome_collapsed = true;
            }
        }
        window.set_collapse_sidebar_default(collapse_sidebar);
        window.set_collapse_sftp_default(collapse_sftp);
        window.set_auto_collapse_home(s.auto_collapse_home());
        // Restore the persisted panel docking layout (#dock).
        window.set_sidebar_width(s.sidebar_width());
        window.set_sidebar_height(s.sidebar_height());
        window.set_sidebar_dock(sidebar_dock.into());
        window.set_sftp_panel_width(s.sftp_panel_width());
        window.set_sftp_panel_height(s.sftp_panel_height());
        window.set_sftp_tree_width(s.sftp_tree_width());
        // Split view state (#532): open/closed, last local folder, divider share.
        window.set_sftp_split_enabled(s.sftp_split_enabled());
        window.set_sftp_local_split(s.sftp_local_split());
        window.set_sftp_last_local_dir(s.sftp_local_dir().into());
        // Local list options (#532 follow-up).
        window.set_sftp_local_show_hidden(s.sftp_local_show_hidden());
        window.set_sftp_local_sort_key(s.sftp_local_sort_key().into());
        window.set_sftp_local_sort_dir(s.sftp_local_sort_dir());
        let places = s.local_places();
        window.set_local_bookmarks(super::sftp_places::string_model(&places.bookmarks));
        window.set_local_recent(super::sftp_places::string_model(&places.recent));
        let columns = s.sftp_visible_columns();
        window.set_sftp_show_type(columns.iter().any(|column| column == "type"));
        window.set_sftp_show_size(columns.iter().any(|column| column == "size"));
        window.set_sftp_show_modified(columns.iter().any(|column| column == "modified"));
        window.set_sftp_show_permissions(columns.iter().any(|column| column == "permissions"));
        window.set_sftp_show_owner(columns.iter().any(|column| column == "owner"));
        window.set_sftp_show_group(columns.iter().any(|column| column == "group"));
        window.set_sftp_dock(s.sftp_dock().into());
        window.set_quick_commands_as_sidebar(quick_commands_as_sidebar);
        window.set_quick_panel_open(quick_panel_open);
        window.set_quick_panel_collapsed(quick_panel_collapsed);
        window.set_quick_panel_width(s.quick_panel_width());
        window.set_quick_panel_height(s.quick_panel_height());
        window.set_quick_panel_dock(quick_panel_dock.into());
        window.set_welcome_as_sidebar(welcome_as_sidebar);
        window.set_welcome_sidebar_width(s.welcome_sidebar_width());
        window.set_welcome_sidebar_dock(welcome_sidebar_dock.into());
        window.set_welcome_collapsed(welcome_collapsed);
        window.set_sidebar_collapsed(sidebar_collapsed);
        window.set_wallpaper_overlay(s.wallpaper_overlay());
        window.set_close_to_tray(s.close_to_tray());
        window.set_confirm_active_exit(s.confirm_active_exit());
        window.set_reuse_session_tab(!s.cache.always_new_session_tab);
        window.set_confirm_busy_tab(s.cache.confirm_busy_tab);
        window.set_tab_alerts(!s.cache.disable_tab_alerts);
        window.set_ctrl_d_cleanup(s.cache.ctrl_d_cleanup);
        window.set_sync_reconnect(s.cache.sync_reconnect);
        window.set_hide_sync_warning(s.cache.hide_sync_warning);
        window.set_scrollbar_scale(s.cache.scrollbar_scale.unwrap_or(1).min(3).into());
        window.set_home_recents(s.cache.home_recents);
        window.set_quick_density(s.cache.quick_density.min(2) as i32);
        window.set_tab_density(s.cache.tab_density.min(2).into());
        window.set_panel_density(s.panel_density());
        window.set_panel_border(s.panel_border());
        window.set_flat_panels(s.flat_panels());
        window.set_opaque_popups(s.opaque_popups());
        window.set_update_check_enabled(s.update_check_enabled()); // #184
        if collapse_sftp {
            window.set_sftp_collapsed(true);
            window.set_sftp_saved_height(s.sftp_panel_height());
        }
        // Capture the user's preferred size. The first native Resized event
        // drives restoration below; this is deterministic and avoids guessing
        // how long Slint/window-manager initialization takes (#278).
        let (ww, wh) = s.window_size();
        window.set_remember_window(s.remember_window());
        let preferred = (s.remember_window() && ww > 0.0 && wh > 0.0).then_some((ww, wh));
        pending_window_size_restore.set(preferred);
    }
    {
        let store = store.clone();
        window.on_set_collapse_sidebar_default(move |v| {
            let mut s = store.borrow_mut();
            s.set_collapse_sidebar_default(v);
            let _ = s.save();
        });
    }
    {
        let store = store.clone();
        window.on_set_quick_commands_as_sidebar(move |v| {
            let mut s = store.borrow_mut();
            s.set_quick_commands_as_sidebar(v);
            let _ = s.save();
        });
    }
    {
        // Toggle the startup new-version check (#184). Takes effect next launch
        // for the check itself; the banner just won't appear once it's off.
        let store = store.clone();
        window.on_set_update_check_enabled(move |v| {
            let mut s = store.borrow_mut();
            s.set_update_check_enabled(v);
            let _ = s.save();
        });
    }
    {
        let store = store.clone();
        let registry = ctx.registry.clone();
        window.on_set_small_text_contrast(move |enabled| {
            let mut settings = store.borrow_mut();
            settings.cache.small_text_contrast = enabled;
            let _ = settings.save();
            drop(settings);
            registry.for_each(|weak| {
                if let Some(w) = weak.upgrade() {
                    w.set_small_text_contrast(enabled);
                }
            });
        });
    }
    {
        // Renderer selection is consumed before the first native window exists,
        // so persist it now and apply it on the next launch (#280).
        let store = store.clone();
        window.on_set_renderer_mode(move |mode: SharedString| {
            let mut s = store.borrow_mut();
            s.set_renderer_mode(mode.to_string());
            let _ = s.save();
        });
    }
    {
        let store = store.clone();
        window.on_persist_sidebar_width(move |w| {
            let mut s = store.borrow_mut();
            s.set_sidebar_width(w);
            let _ = s.save();
        });
    }
    {
        let store = store.clone();
        window.on_set_sidebar_collapsed(move |v| {
            let mut s = store.borrow_mut();
            s.set_sidebar_collapsed(v);
            let _ = s.save();
        });
    }
    {
        let store = store.clone();
        window.on_persist_welcome_sidebar_width(move |w| {
            let mut s = store.borrow_mut();
            s.set_welcome_sidebar_width(w);
            let _ = s.save();
        });
    }
    {
        let store = store.clone();
        window.on_persist_welcome_sidebar_dock(move |dock| {
            let mut s = store.borrow_mut();
            s.set_welcome_sidebar_dock(dock.to_string());
            let _ = s.save();
        });
    }
    {
        let store = store.clone();
        window.on_set_welcome_collapsed(move |v| {
            let mut s = store.borrow_mut();
            s.set_welcome_collapsed(v);
            let _ = s.save();
        });
    }
    {
        let weak = window.as_weak();
        let store = store.clone();
        let (proc, sys, editor) = (proc_win.as_weak(), sys_win.as_weak(), editor_win.as_weak());
        window.on_persist_wallpaper_overlay(move |v| {
            {
                let mut s = store.borrow_mut();
                s.set_wallpaper_overlay(v);
                let _ = s.save();
            }
            // The main window already has the new value through its two-way
            // binding; mirror it into the detached windows so every page and
            // window follows the one transparency setting.
            if let Some(w) = weak.upgrade() {
                if let Some(p) = proc.upgrade() {
                    super::resource_ui::sync_proc_theme(&w, &p);
                }
                if let Some(s) = sys.upgrade() {
                    super::resource_ui::sync_system_info_theme(&w, &s);
                }
                if let Some(e) = editor.upgrade() {
                    super::resource_ui::sync_editor_theme(&w, &e);
                }
            }
        });
    }
    {
        let store = store.clone();
        let registry = ctx.registry.clone();
        window.on_change_blink(move |blink| {
            {
                let mut s = store.borrow_mut();
                s.cache.steady_cursor = !blink;
                if let Err(error) = s.save() {
                    tracing::warn!("Could not persist cursor blinking: {error}");
                }
            }
            registry.for_each(|weak| {
                if let Some(w) = weak.upgrade() { w.set_blink_enabled(blink); }
            });
        });
    }
    {
        let store = store.clone();
        let registry = ctx.registry.clone();
        window.on_set_tab_alerts(move |value| {
            let mut s = store.borrow_mut();
            s.cache.disable_tab_alerts = !value;
            if let Err(e) = s.save() { tracing::warn!("tab_alerts: {e}"); }
            drop(s);
            registry.for_each(|weak| {
                if let Some(w) = weak.upgrade() { w.set_tab_alerts(value); if !value { super::session_event::clear_blue(&w); } }
            });
        });
    }
    {
        let store = store.clone();
        let registry = ctx.registry.clone();
        window.on_set_ctrl_d_cleanup(move |value| {
            let mut s = store.borrow_mut();
            s.cache.ctrl_d_cleanup = value;
            if let Err(e) = s.save() { tracing::warn!("ctrl_d_cleanup: {e}"); }
            drop(s);
            registry.for_each(|weak| {
                if let Some(w) = weak.upgrade() { w.set_ctrl_d_cleanup(value); }
            });
        });
    }
    {
        let store = store.clone();
        let registry = ctx.registry.clone();
        window.on_set_sync_reconnect(move |value| {
            let mut s = store.borrow_mut();
            s.cache.sync_reconnect = value;
            if let Err(e) = s.save() { tracing::warn!("sync_reconnect: {e}"); }
            drop(s);
            registry.for_each(|weak| {
                if let Some(w) = weak.upgrade() { w.set_sync_reconnect(value); }
            });
        });
    }
    {
        let store = store.clone();
        let registry = ctx.registry.clone();
        window.on_set_hide_sync_warning(move |hide| {
            {
                let mut s = store.borrow_mut();
                s.cache.hide_sync_warning = hide;
                if let Err(e) = s.save() { tracing::warn!("sync warning: {e}"); }
            }
            registry.for_each(|weak| {
                if let Some(w) = weak.upgrade() { w.set_hide_sync_warning(hide); }
            });
        });
    }
    {
        let store = store.clone();
        let registry = ctx.registry.clone();
        window.on_set_scrollbar_scale(move |value| {
            let scale = value.clamp(0, 3);
            {
                let mut s = store.borrow_mut();
                s.cache.scrollbar_scale = Some(scale as u8);
                if let Err(e) = s.save() { tracing::warn!("scrollbar width: {e}"); }
            }
            registry.for_each(|weak| {
                if let Some(w) = weak.upgrade() { w.set_scrollbar_scale(scale); }
            });
        });
    }
    {
        let store = store.clone();
        let registry = ctx.registry.clone();
        window.on_change_home(move |recent, value| {
            let density = value.clamp(0, 2);
            {
                let mut s = store.borrow_mut();
                s.cache.home_recents = recent;
                s.cache.quick_density = density as u8;
                if let Err(error) = s.save() {
                    tracing::warn!("Could not persist home settings: {error}");
                }
            }
            registry.for_each(|weak| {
                if let Some(w) = weak.upgrade() {
                    w.set_home_recents(recent);
                    w.set_quick_density(density);
                }
            });
        });
    }
    {
        let store = store.clone();
        let registry = ctx.registry.clone();
        window.on_set_tab_density(move |value| {
            let density = value.clamp(0, 2);
            {
                let mut s = store.borrow_mut();
                s.cache.tab_density = density as u8;
                if let Err(error) = s.save() {
                    tracing::warn!("Could not persist tab height: {error}");
                }
            }
            registry.for_each(|weak| {
                if let Some(w) = weak.upgrade() {
                    w.set_tab_density(density);
                    w.invoke_dock_layout_changed();
                }
            });
        });
    }
    {
        let store = store.clone();
        let registry = ctx.registry.clone();
        window.on_set_panel_geometry(move |density, border| {
            {
                let mut s = store.borrow_mut();
                s.set_panel_geometry(density, border);
                if let Err(error) = s.save() {
                    tracing::warn!("Could not persist panel geometry: {error}");
                }
            }
            registry.for_each(|weak| {
                if let Some(w) = weak.upgrade() {
                    w.set_panel_density(density);
                    w.set_panel_border(border);
                    w.invoke_dock_layout_changed();
                }
            });
        });
    }
    {
        let store = store.clone();
        let registry = ctx.registry.clone();
        window.on_set_tab_options(move |reuse, confirm| {
            {
                let mut s = store.borrow_mut();
                s.cache.always_new_session_tab = !reuse;
                s.cache.confirm_busy_tab = confirm;
                if let Err(error) = s.save() {
                    tracing::warn!("Could not persist tab options: {error}");
                }
            }
            registry.for_each(|weak| {
                if let Some(w) = weak.upgrade() {
                    w.set_reuse_session_tab(reuse);
                    w.set_confirm_busy_tab(confirm);
                }
            });
        });
    }
    {
        let store = store.clone();
        let registry = ctx.registry.clone();
        window.on_set_exit_options(move |tray, confirm| {
            {
                let mut s = store.borrow_mut();
                s.set_exit_options(tray, confirm);
                if let Err(error) = s.save() {
                    tracing::warn!("Could not persist exit options: {error}");
                }
            }
            registry.for_each(|weak| {
                if let Some(w) = weak.upgrade() {
                    w.set_close_to_tray(tray);
                    w.set_confirm_active_exit(confirm);
                }
            });
        });
    }
    {
        let weak = window.as_weak();
        let store = store.clone();
        window.on_set_flat_panels(move |flat: bool| {
            {
                let mut s = store.borrow_mut();
                s.set_flat_panels(flat);
                let _ = s.save();
            }
            if let Some(w) = weak.upgrade() {
                w.set_flat_panels(flat);
                // The central card's insets are computed in Rust; recompute them
                // for the new gap (the panels themselves re-layout in Slint).
                w.invoke_dock_layout_changed();
            }
        });
    }
    {
        let weak = window.as_weak();
        let store = store.clone();
        let (proc, sys, editor) = (proc_win.as_weak(), sys_win.as_weak(), editor_win.as_weak());
        window.on_persist_opaque_popups(move |on| {
            {
                let mut s = store.borrow_mut();
                s.set_opaque_popups(on);
                let _ = s.save();
            }
            if let Some(w) = weak.upgrade() {
                w.set_opaque_popups(on);
                if let Some(p) = proc.upgrade() {
                    p.set_opaque_popups(on);
                }
                if let Some(s) = sys.upgrade() {
                    s.set_opaque_popups(on);
                }
                if let Some(e) = editor.upgrade() {
                    e.set_opaque_popups(on);
                }
            }
        });
    }
    {
        let store = store.clone();
        window.on_set_collapse_sftp_default(move |v| {
            let mut s = store.borrow_mut();
            s.set_collapse_sftp_default(v);
            let _ = s.save();
        });
    }

    {
        let store = store.clone();
        window.on_set_remember_window(move |enabled| {
            let mut s = store.borrow_mut();
            s.set_remember_window(enabled);
            if let Err(e) = s.save() {
                tracing::warn!("failed to save window preference: {e}");
            }
        });
    }
    {
        let store = store.clone();
        window.on_set_auto_collapse_home(move |v| {
            let mut s = store.borrow_mut();
            s.set_auto_collapse_home(v);
            let _ = s.save();
        });
    }

    // Session-sync upload setting (#sync). Persisted; only has effect while the
    // session-sync toggle is on. Read live from the window in the upload handler.
    window.set_sync_upload_enabled(store.borrow().sync_upload());
    {
        let store = store.clone();
        window.on_set_sync_upload_enabled(move |v| {
            let mut s = store.borrow_mut();
            s.set_sync_upload(v);
            let _ = s.save();
        });
    }
}

/// Terminal appearance settings: cursor, fonts, spacing and output highlighting.
pub(super) fn wire_terminal_settings(ctx: &WinCtx) {
    let WinCtx {
        store,
        registry,
        bufs,
        window,
        ..
    } = ctx;
    {
        let weak = window.as_weak();
        let store = store.clone();
        window.on_set_term_cursor_color(move |value: SharedString| {
            let Some(color) = parse_hex_color(value.as_str()) else {
                return false;
            };
            {
                let mut s = store.borrow_mut();
                if !s.set_terminal_cursor_color(value.as_str()) {
                    return false;
                }
                let _ = s.save();
            }
            if let Some(w) = weak.upgrade() {
                w.set_term_cursor_color(color);
            }
            true
        });
    }
    {
        let weak = window.as_weak();
        let store = store.clone();
        let bufs = bufs.clone();
        window.on_add_output_highlight_rule(
            move |pattern: SharedString,
                  is_regex,
                  case_sensitive,
                  whole_line,
                  color: SharedString| {
                let pattern = pattern.trim().to_string();
                let validation = validate_output_highlight_rule(&pattern, is_regex, case_sensitive);
                let Some(w) = weak.upgrade() else {
                    return false;
                };
                if let Err(message) = validation {
                    w.set_output_highlight_rule_status(message.into());
                    return false;
                }
                if store.borrow().output_highlight_rules().len() >= 128 {
                    w.set_output_highlight_rule_status(
                        t("自定义规则最多 128 条", "Custom rules are limited to 128").into(),
                    );
                    return false;
                }
                {
                    let mut s = store.borrow_mut();
                    s.add_output_highlight_rule(OutputHighlightRule {
                        pattern,
                        regex: is_regex,
                        case_sensitive,
                        whole_line,
                        color: color.to_string(),
                        enabled: true,
                    });
                    let _ = s.save();
                    w.set_output_highlight_rules(output_highlight_rule_model(&s));
                    apply_custom_output_rules(&w, &bufs, s.output_highlight_rules());
                }
                w.set_output_highlight_rule_status("".into());
                true
            },
        );
    }
    {
        let weak = window.as_weak();
        let store = store.clone();
        let bufs = bufs.clone();
        window.on_remove_output_highlight_rule(move |index| {
            let Some(w) = weak.upgrade() else { return };
            let mut s = store.borrow_mut();
            s.remove_output_highlight_rule(index.max(0) as usize);
            let _ = s.save();
            w.set_output_highlight_rules(output_highlight_rule_model(&s));
            apply_custom_output_rules(&w, &bufs, s.output_highlight_rules());
            w.set_output_highlight_rule_status("".into());
        });
    }
    {
        let weak = window.as_weak();
        let store = store.clone();
        let bufs = bufs.clone();
        window.on_set_output_highlight_rule_enabled(move |index, enabled| {
            let Some(w) = weak.upgrade() else { return };
            let mut s = store.borrow_mut();
            s.set_output_highlight_rule_enabled(index.max(0) as usize, enabled);
            let _ = s.save();
            w.set_output_highlight_rules(output_highlight_rule_model(&s));
            apply_custom_output_rules(&w, &bufs, s.output_highlight_rules());
        });
    }
    // Interface settings: apply + persist the terminal font family / size.
    {
        let weak = window.as_weak();
        let store = store.clone();
        let bufs = bufs.clone();
        let registry = registry.clone();
        window.on_set_term_font(move |family: SharedString| {
            {
                let mut s = store.borrow_mut();
                s.set_font_family(family.to_string());
                let _ = s.save();
            }
            if let Some(w) = weak.upgrade() {
                // The new font covers a different glyph set (#461).
                refresh_glyph_fallback(family.as_str(), &w, &bufs);
            }
            registry.for_each(|weak| {
                if let Some(w) = weak.upgrade() {
                    w.set_term_font_family(family.clone());
                }
            });
        });
    }
    // Output highlighting: persist the switch/preset and immediately rebuild
    // every open terminal, including scrollback captured before the change.
    {
        let weak = window.as_weak();
        let store = store.clone();
        let bufs = bufs.clone();
        window.on_set_output_highlight(move |enabled, preset: SharedString| {
            let preset = preset.to_string();
            {
                let mut s = store.borrow_mut();
                s.set_output_highlight_enabled(enabled);
                s.set_output_highlight_preset(preset.clone());
                let _ = s.save();
            }
            if let Some(w) = weak.upgrade() {
                apply_output_highlight(&w, &bufs, enabled, &preset);
            }
        });
    }
    {
        let store = store.clone();
        let bufs = bufs.clone();
        window.on_set_json_format_output(move |enabled| {
            {
                let mut settings = store.borrow_mut();
                settings.set_json_format_output(enabled);
                let _ = settings.save();
            }
            for buffer in bufs.lock().unwrap().values() {
                buffer.lock().unwrap().json_format_output = enabled;
            }
        });
    }
    {
        let weak = window.as_weak();
        let store = store.clone();
        let registry = registry.clone();
        window.on_set_term_font_size(move |size: i32| {
            {
                let mut s = store.borrow_mut();
                s.set_font_size(size as u32);
                let _ = s.save();
            }
            if let Some(w) = weak.upgrade() {
                w.set_term_font_size(size as f32);
            }
            registry.broadcast_config_changed();
        });
    }
    {
        let store = store.clone();
        window.on_persist_sftp_tree_width(move |width| {
            let mut s = store.borrow_mut();
            s.set_sftp_tree_width(width);
            let _ = s.save();
        });
    }
    {
        let store = store.clone();
        let weak = window.as_weak();
        window.on_toggle_sftp_column(move |column: SharedString| {
            let columns = {
                let mut s = store.borrow_mut();
                let mut columns = s.sftp_visible_columns();
                if column != "name" {
                    if let Some(index) = columns.iter().position(|value| value == column.as_str()) {
                        columns.remove(index);
                    } else {
                        columns.push(column.to_string());
                    }
                    s.set_sftp_visible_columns(columns);
                }
                let _ = s.save();
                s.sftp_visible_columns()
            };
            if let Some(w) = weak.upgrade() {
                w.set_sftp_show_type(columns.iter().any(|value| value == "type"));
                w.set_sftp_show_size(columns.iter().any(|value| value == "size"));
                w.set_sftp_show_modified(columns.iter().any(|value| value == "modified"));
                w.set_sftp_show_permissions(columns.iter().any(|value| value == "permissions"));
                w.set_sftp_show_owner(columns.iter().any(|value| value == "owner"));
                w.set_sftp_show_group(columns.iter().any(|value| value == "group"));
            }
        });
    }
    {
        let weak = window.as_weak();
        let store = store.clone();
        let registry = registry.clone();
        window.on_save_terminal_metrics(move || {
            let Some(w) = weak.upgrade() else { return };
            let metrics = w.get_terminal_metrics();
            {
                let mut s = store.borrow_mut();
                s.cache.terminal_layout = saved_metrics(metrics.clone());
                let _ = s.save();
            }
            // Keep the whole layout together so editing a second window
            // cannot overwrite earlier changes with stale edge values.
            registry.for_each(|weak| {
                if let Some(other) = weak.upgrade() {
                    other.set_terminal_metrics(metrics.clone());
                }
            });
        });
    }
    {
        let registry = registry.clone();
        let store = store.clone();
        window.on_set_terminal_line_spacing(move |spacing: f32| {
            let normalized = {
                let mut s = store.borrow_mut();
                s.set_terminal_line_spacing(spacing);
                let normalized = s.terminal_line_spacing();
                let _ = s.save();
                normalized
            };
            registry.for_each(|weak| {
                if let Some(w) = weak.upgrade() {
                    w.set_terminal_line_spacing(normalized);
                }
            });
        });
    }
    {
        let registry = registry.clone();
        let store = store.clone();
        window.on_set_term_font_bold(move |bold: bool| {
            {
                let mut s = store.borrow_mut();
                s.set_terminal_bold(bold);
                let _ = s.save();
            }
            registry.for_each(|weak| {
                if let Some(w) = weak.upgrade() {
                    w.set_term_font_bold(bold);
                }
            });
        });
    }
    {
        let weak = window.as_weak();
        let store = store.clone();
        window.on_set_term_cursor_style(move |style: SharedString| {
            let normalized = {
                let mut s = store.borrow_mut();
                s.set_terminal_cursor_style(style.to_string());
                let normalized = s.terminal_cursor_style().to_string();
                let _ = s.save();
                normalized
            };
            if let Some(w) = weak.upgrade() {
                w.set_term_cursor_style(normalized.into());
            }
        });
    }
}

/// Global UI scale (#100), panel font and wallpaper selection.
pub(super) fn wire_ui_scale_and_wallpaper(ctx: &WinCtx) {
    let WinCtx {
        store,
        registry,
        bufs,
        window,
        proc_win,
        editor_win,
        ..
    } = ctx;
    {
        let store = store.clone();
        let registry = registry.clone();
        let weak = window.as_weak();
        let detached = (proc_win.as_weak(), ctx.sys_win.as_weak(), editor_win.as_weak());
        let prefs = store.clone();
        window.on_refresh_ui_type(move || {
            if let Some(w) = weak.upgrade() {
                sync_ui_fonts(&w, &prefs.borrow().cache);
                super::color_theme::sync_detached(&w, &detached.0, &detached.1, &detached.2);
            }
        });
        window.on_set_ui_type(move |field, family, size| {
            {
                let mut s = store.borrow_mut();
                match field.as_str() {
                    "ui" => s.cache.ui_font_family = family.to_string(),
                    "data" => s.cache.data_font_family = family.to_string(),
                    "size" => s.cache.ui_font_size = ui_size(size),
                    "reset" => {
                        s.cache.ui_font_family.clear();
                        s.cache.data_font_family.clear();
                        s.cache.ui_font_size = 0;
                    }
                    _ => return,
                }
                let _ = s.save();
            }
            // Avoid rebuilding sessions and reapplying terminal settings on each step.
            registry.for_each(|weak| {
                if let Some(w) = weak.upgrade() {
                    w.invoke_refresh_ui_type();
                }
            });
        });
    }
    // Global UI scale (#100): persist the percent and apply it live.
    {
        let registry = registry.clone();
        let store = store.clone();
        window.on_set_ui_scale(move |percent: i32| {
            let clamped = (percent.max(0) as u32).clamp(80, 200);
            {
                let mut s = store.borrow_mut();
                s.set_ui_scale(clamped);
                let _ = s.save();
            }
            registry.for_each(|weak| {
                if let Some(w) = weak.upgrade() {
                    w.set_ui_scale(clamped as f32 / 100.0);
                    w.invoke_refresh_ui_type();
                }
            });
        });
    }
    {
        let registry = registry.clone();
        let store = store.clone();
        window.on_set_panel_font(move |percent: i32| {
            let clamped = (percent.max(0) as u32).clamp(80, 160);
            {
                let mut s = store.borrow_mut();
                s.set_panel_font(clamped);
                let _ = s.save();
            }
            registry.for_each(|weak| {
                if let Some(w) = weak.upgrade() {
                    w.set_panel_font(clamped as f32 / 100.0);
                }
            });
        });
    }

    // Wallpaper: pick a built-in / none, or open the file dialog for a custom one.
    {
        let weak = window.as_weak();
        let store = store.clone();
        let bufs_wp = bufs.clone();
        let proc_weak = proc_win.as_weak();
        let registry = registry.clone();
        window.on_set_wallpaper(move |id: SharedString| {
            let id = id.to_string();
            let mut selected_builtin_theme = None;
            if let Some(w) = weak.upgrade() {
                apply_wallpaper(&w, &store.borrow(), &bufs_wp, &id, true);
                // With immersive colours off, the wallpaper did not touch
                // light/dark, so there is no new preference to persist.
                if crate::wallpaper::is_builtin(&id) && store.borrow().immersive_colors() {
                    selected_builtin_theme = Some(w.get_dark_mode());
                }
                // Keep an already-open process window in sync with the change.
                if let Some(p) = proc_weak.upgrade() {
                    sync_proc_theme(&w, &p);
                }
            }
            {
                let mut s = store.borrow_mut();
                s.set_wallpaper(id);
                // Choosing a built-in wallpaper applies its recommended palette once;
                // persist that result so it too survives the next launch. A later
                // manual theme toggle will overwrite this preference as expected.
                if let Some(dark) = selected_builtin_theme {
                    s.set_theme_pref(if dark { "dark" } else { "light" }.to_string());
                }
                let _ = s.save();
            }
            // Only the theme flip needs cross-window propagation; the wallpaper
            // image itself is not synced to other windows (YAGNI).
            if selected_builtin_theme.is_some() {
                registry.broadcast_config_changed();
            }
        });
    }
    {
        let weak = window.as_weak();
        let store = store.clone();
        let bufs_wp = bufs.clone();
        let proc_weak = proc_win.as_weak();
        window.on_pick_wallpaper_file(move || {
            let picked = DialogOwner::of_weak(&weak)
                .file()
                .set_title("选择壁纸 / Choose wallpaper")
                .add_filter("Images", &["png", "jpg", "jpeg", "webp", "bmp"])
                .pick_file();
            if let Some(path) = picked {
                let id = path.to_string_lossy().to_string();
                if let Some(w) = weak.upgrade() {
                    apply_wallpaper(&w, &store.borrow(), &bufs_wp, &id, false);
                    if let Some(p) = proc_weak.upgrade() {
                        sync_proc_theme(&w, &p);
                    }
                }
                let mut s = store.borrow_mut();
                s.set_wallpaper(id);
                let _ = s.save();
            }
        });
    }
}

#[cfg(test)]
mod layout_tests {
    use super::{saved_metrics, terminal_metrics};
    use crate::config::ConfigFile;

    #[test]
    fn ui_fonts_are_independent_of_terminal_and_zoom() {
        let mut config: ConfigFile = serde_json::from_str("{}").unwrap();
        assert_eq!(super::ui_size(config.ui_font_size), 13);
        assert_eq!((super::ui_size(-1), super::ui_size(50)), (11, 16));
        config.ui_font_family = "Example".into();
        config.ui_font_size = 15;
        config.data_font_family = "YooCli Mono".into();
        let loaded: ConfigFile = serde_json::from_str(&serde_json::to_string(&config).unwrap()).unwrap();
        assert_eq!(loaded.ui_font_family, "Example");
        assert_eq!(loaded.data_font_family, "YooCli Mono");
        assert_eq!(super::ui_size(loaded.ui_font_size), 15);
        assert_eq!(loaded.font_family, config.font_family);
        assert_eq!(loaded.font_size, config.font_size);
        assert_eq!(loaded.panel_font, config.panel_font);
        assert_eq!(loaded.ui_scale, config.ui_scale);
    }

    #[test]
    fn terminal_layout_preserves_explicit_zero_and_auto_across_reload() {
        let mut config: ConfigFile = serde_json::from_str("{}").unwrap();
        let mut metrics = terminal_metrics(&config.terminal_layout);
        assert_eq!((metrics.left, metrics.right, metrics.top, metrics.bottom), (-1, -1, -1, -1));
        assert_eq!((metrics.asian_size, metrics.asian_weight, metrics.tracking), (0, 0, 0));
        metrics.asian_family = "Test CJK".into();
        metrics.asian_size = 14;
        metrics.asian_weight = 700;
        metrics.left = 0;
        metrics.top = 12;
        metrics.tracking = -1;
        config.terminal_layout = saved_metrics(metrics.clone());
        let raw = serde_json::to_string(&config).unwrap();
        let loaded: ConfigFile = serde_json::from_str(&raw).unwrap();
        assert_eq!(terminal_metrics(&loaded.terminal_layout), metrics);
        let mut invalid = loaded.terminal_layout;
        invalid.tracking = -42;
        invalid.top = Some(900);
        invalid.asian_size = 500;
        let normalized = terminal_metrics(&invalid);
        assert_eq!((normalized.tracking, normalized.top, normalized.asian_size), (-1, 48, 32));
    }
}
