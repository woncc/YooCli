//! Native settings surface. The owner keeps its live buffers, registered shortcuts,
//! file pickers and persistence callbacks. The auxiliary Slint window is never
//! registered as a terminal workspace or included in tab cycling.
use super::*;

type SyncField = Box<dyn Fn(&AppWindow, &AppWindow)>;

struct Settings {
    view: AppWindow,
    _updates: slint::Timer,
}

// A change in a two-way field (e.g. shortcut recording or an unsaved form)
// belongs to the editor until the owner's callback consumes it. Changes arriving
// from asynchronous pickers, update checks and config listeners go the other way.
fn field<T: Clone + PartialEq + 'static>(
    owner: &AppWindow,
    view: &AppWindow,
    editable: bool,
    get: fn(&AppWindow) -> T,
    set: fn(&AppWindow, T),
) -> SyncField {
    let value = get(owner);
    set(view, value.clone());
    let last = RefCell::new(value);
    Box::new(move |owner, view| {
        let current = get(view);
        if editable && current != *last.borrow() {
            set(owner, current.clone());
            last.replace(current);
        } else {
            let value = get(owner);
            if current != value {
                set(view, value.clone());
            }
            last.replace(value);
        }
    })
}

fn bindings(main: &AppWindow, child: &AppWindow) -> Vec<SyncField> {
    let mut fields = Vec::new();
    macro_rules! bind {
        ($edit:literal; $($read:ident => $write:ident,)*) => {
            $(fields.push(field(main, child, $edit, AppWindow::$read, AppWindow::$write));)*
        }
    }
    bind! { false;
        get_active_renderer => set_active_renderer,
        get_agent_directory => set_agent_directory,
        get_agent_folder_records => set_agent_folder_records,
        get_alt_history => set_alt_history,
        get_app_version => set_app_version,
        get_asian_fonts => set_asian_fonts,
        get_builtin_agents => set_builtin_agents,
        get_builtin_shells => set_builtin_shells,
        get_close_to_tray => set_close_to_tray,
        get_color_theme => set_color_theme,
        get_color_themes => set_color_themes,
        get_confirm_active_exit => set_confirm_active_exit,
        get_confirm_busy_tab => set_confirm_busy_tab,
        get_credentials => set_credentials,
        get_ctrl_d_cleanup => set_ctrl_d_cleanup,
        get_tab_alerts => set_tab_alerts,
        get_current_wallpaper => set_current_wallpaper,
        get_custom_agents => set_custom_agents,
        get_custom_shells => set_custom_shells,
        get_custom_wallpaper_name => set_custom_wallpaper_name,
        get_dark_mode => set_dark_mode,
        get_data_fonts => set_data_fonts,
        get_blink_enabled => set_blink_enabled,
        get_home_recents => set_home_recents,
        get_term_colors_dark => set_term_colors_dark,
        get_term_colors_light => set_term_colors_light,
        get_data_choice => set_data_choice,
        get_flat_panels => set_flat_panels,
        get_hide_shell_latency => set_hide_shell_latency,
        get_hide_sync_warning => set_hide_sync_warning,
        get_history_lines => set_history_lines,
        get_immersive_colors => set_immersive_colors,
        get_is_mac => set_is_mac,
        get_is_windows => set_is_windows,
        get_keep_ssh_history => set_keep_ssh_history,
        get_lang_en => set_lang_en,
        get_launchers_scanning => set_launchers_scanning,
        get_local_latency => set_local_latency,
        get_local_panel => set_local_panel,
        get_mcp_config_json => set_mcp_config_json,
        get_missing_asian_font => set_missing_asian_font,
        get_monitor_hidden => set_monitor_hidden,
        get_output_highlight_rules => set_output_highlight_rules,
        get_panel_border => set_panel_border,
        get_panel_density => set_panel_density,
        get_panel_font => set_panel_font,
        get_quick_density => set_quick_density,
        get_recent_limit => set_recent_limit,
        get_reuse_session_tab => set_reuse_session_tab,
        get_scrollbar_scale => set_scrollbar_scale,
        get_session_log_dir => set_session_log_dir,
        get_session_log_dir_custom => set_session_log_dir_custom,
        get_sftp_enabled => set_sftp_enabled,
        get_shortcut_bindings => set_shortcut_bindings,
        get_shortcut_status_error => set_shortcut_status_error,
        get_skin => set_skin,
        get_sync_reconnect => set_sync_reconnect,
        get_system_ui_font => set_system_ui_font,
        get_tab_density => set_tab_density,
        get_term_cursor_color => set_term_cursor_color,
        get_term_font_bold => set_term_font_bold,
        get_term_font_family => set_term_font_family,
        get_term_font_size => set_term_font_size,
        get_term_fonts => set_term_fonts,
        get_term_scheme_dark_id => set_term_scheme_dark_id,
        get_term_scheme_dark_name => set_term_scheme_dark_name,
        get_term_scheme_light_id => set_term_scheme_light_id,
        get_term_scheme_light_name => set_term_scheme_light_name,
        get_term_scheme_preview => set_term_scheme_preview,
        get_term_scheme_query => set_term_scheme_query,
        get_term_scheme_slot_dark => set_term_scheme_slot_dark,
        get_term_scheme_status => set_term_scheme_status,
        get_term_schemes => set_term_schemes,
        get_theme_palette_dark => set_theme_palette_dark,
        get_theme_palette_light => set_theme_palette_light,
        get_theme_pref => set_theme_pref,
        get_ui_base_size => set_ui_base_size,
        get_ui_choice => set_ui_choice,
        get_ui_font_family => set_ui_font_family,
        get_ui_fonts => set_ui_fonts,
        get_ui_scale => set_ui_scale,
        get_update_busy => set_update_busy,
        get_update_china_tz => set_update_china_tz,
        get_update_error => set_update_error,
        get_update_install_supported => set_update_install_supported,
        get_update_proxy_mode => set_update_proxy_mode,
        get_update_proxy_address => set_update_proxy_address,
        get_update_proxy_message => set_update_proxy_message,
        get_update_mirror_auto => set_update_mirror_auto,
        get_update_mirror_error => set_update_mirror_error,
        get_update_mirrors => set_update_mirrors,
        get_update_mirrors_testing => set_update_mirrors_testing,
        get_update_ready => set_update_ready,
        get_update_status => set_update_status,
        get_update_version => set_update_version,
        get_update_via_terminal => set_update_via_terminal,
        get_wallpaper_active => set_wallpaper_active,
        get_wallpaper_blurred => set_wallpaper_blurred,
        get_wallpaper_frost => set_wallpaper_frost,
        get_wallpaper_img => set_wallpaper_img,
        get_wp_accent => set_wp_accent,
        get_wp_tint => set_wp_tint,
        get_wsl_profiles => set_wsl_profiles,
    }
    bind! { true;
        get_agent_edit_builtin => set_agent_edit_builtin,
        get_agent_edit_id => set_agent_edit_id,
        get_agent_new_command => set_agent_new_command,
        get_agent_new_directory => set_agent_new_directory,
        get_agent_new_name => set_agent_new_name,
        get_auto_collapse_home => set_auto_collapse_home,
        get_backup_busy => set_backup_busy,
        get_backup_connections => set_backup_connections,
        get_backup_credentials => set_backup_credentials,
        get_backup_inventory => set_backup_inventory,
        get_backup_passphrase => set_backup_passphrase,
        get_backup_passphrase2 => set_backup_passphrase2,
        get_backup_prefs => set_backup_prefs,
        get_backup_quick => set_backup_quick,
        get_backup_secrets => set_backup_secrets,
        get_backup_status => set_backup_status,
        get_collapse_sftp_default => set_collapse_sftp_default,
        get_collapse_sidebar_default => set_collapse_sidebar_default,
        get_color_theme_custom => set_color_theme_custom,
        get_cred_edit_id => set_cred_edit_id,
        get_cred_new_auth => set_cred_new_auth,
        get_cred_new_key_path => set_cred_new_key_path,
        get_cred_new_name => set_cred_new_name,
        get_cred_new_password => set_cred_new_password,
        get_cred_new_user => set_cred_new_user,
        get_cred_status => set_cred_status,
        get_download_always_ask => set_download_always_ask,
        get_download_resume => set_download_resume,
        get_editor_embedded => set_editor_embedded,
        get_external_editor => set_external_editor,
        get_external_editor_args => set_external_editor_args,
        get_extra_paste_shortcuts_enabled => set_extra_paste_shortcuts_enabled,
        get_hide_focus_status => set_hide_focus_status,
        get_hide_normal_status => set_hide_normal_status,
        get_hide_connection_line => set_hide_connection_line,
        get_json_format_output => set_json_format_output,
        get_mcp_allow_commands => set_mcp_allow_commands,
        get_mcp_allow_file_transfers => set_mcp_allow_file_transfers,
        get_mcp_allow_sudo => set_mcp_allow_sudo,
        get_mcp_audit_enabled => set_mcp_audit_enabled,
        get_mcp_enabled => set_mcp_enabled,
        get_mcp_use_saved_credentials => set_mcp_use_saved_credentials,
        get_opaque_popups => set_opaque_popups,
        get_osc52_clipboard => set_osc52_clipboard,
        get_output_highlight_enabled => set_output_highlight_enabled,
        get_output_highlight_preset => set_output_highlight_preset,
        get_output_highlight_rule_status => set_output_highlight_rule_status,
        get_paste_confirm_enabled => set_paste_confirm_enabled,
        get_prompt_hint_enabled => set_prompt_hint_enabled,
        get_quick_commands_as_sidebar => set_quick_commands_as_sidebar,
        get_remember_window => set_remember_window,
        get_renderer_mode => set_renderer_mode,
        get_restore_conflicts => set_restore_conflicts,
        get_restore_loaded => set_restore_loaded,
        get_restore_locked => set_restore_locked,
        get_restore_overwrite => set_restore_overwrite,
        get_restore_passphrase => set_restore_passphrase,
        get_restore_preview => set_restore_preview,
        get_right_click_copy => set_right_click_copy,
        get_session_log_enabled => set_session_log_enabled,
        get_sftp_follow_cd => set_sftp_follow_cd,
        get_shell_edit_builtin => set_shell_edit_builtin,
        get_shell_edit_id => set_shell_edit_id,
        get_shell_new_args => set_shell_new_args,
        get_shell_new_directory => set_shell_new_directory,
        get_shell_new_name => set_shell_new_name,
        get_shell_new_program => set_shell_new_program,
        get_shortcut_recording => set_shortcut_recording,
        get_shortcut_status => set_shortcut_status,
        get_small_text_contrast => set_small_text_contrast,
        get_ssh_keepalive_enabled => set_ssh_keepalive_enabled,
        get_ssh_keepalive_interval => set_ssh_keepalive_interval,
        get_ssh_keepalive_max => set_ssh_keepalive_max,
        get_sync_upload_enabled => set_sync_upload_enabled,
        get_term_cursor_color_hex => set_term_cursor_color_hex,
        get_term_cursor_style => set_term_cursor_style,
        get_terminal_line_spacing => set_terminal_line_spacing,
        get_terminal_metrics => set_terminal_metrics,
        get_update_check_enabled => set_update_check_enabled,
        get_wallpaper_overlay => set_wallpaper_overlay,
        get_webdav_accept_invalid_certs => set_webdav_accept_invalid_certs,
        get_webdav_enabled => set_webdav_enabled,
        get_webdav_password => set_webdav_password,
        get_webdav_remote_path => set_webdav_remote_path,
        get_webdav_status => set_webdav_status,
        get_webdav_url => set_webdav_url,
        get_webdav_username => set_webdav_username,
        get_welcome_as_sidebar => set_welcome_as_sidebar,
        get_wsl_new_directory => set_wsl_new_directory,
        get_zen_mode => set_zen_mode,
    }
    fields
}

// Broadcast only persisted preferences. Never copy transient credentials,
// backup passphrases, search results or per-window interaction state to peers.
fn share_preferences(main: &AppWindow, registry: &WindowRegistry<slint::Weak<AppWindow>>) {
    registry.for_each(|weak| {
        let Some(other) = weak.upgrade() else { return };
        if std::ptr::eq(main.window(), other.window()) {
            return;
        }
        macro_rules! copy {
            ($($read:ident => $write:ident,)*) => {
                $(if other.$read() != main.$read() { other.$write(main.$read()); })*
            }
        }
        copy! {
        get_auto_collapse_home => set_auto_collapse_home,
        get_close_to_tray => set_close_to_tray,
        get_collapse_sftp_default => set_collapse_sftp_default,
        get_collapse_sidebar_default => set_collapse_sidebar_default,
        get_confirm_active_exit => set_confirm_active_exit,
        get_confirm_busy_tab => set_confirm_busy_tab,
        get_ctrl_d_cleanup => set_ctrl_d_cleanup,
        get_tab_alerts => set_tab_alerts,
        get_editor_embedded => set_editor_embedded,
        get_extra_paste_shortcuts_enabled => set_extra_paste_shortcuts_enabled,
        get_flat_panels => set_flat_panels,
        get_hide_focus_status => set_hide_focus_status,
        get_hide_normal_status => set_hide_normal_status,
        get_hide_connection_line => set_hide_connection_line,
        get_hide_shell_latency => set_hide_shell_latency,
        get_hide_sync_warning => set_hide_sync_warning,
        get_json_format_output => set_json_format_output,
        get_keep_ssh_history => set_keep_ssh_history,
        get_local_latency => set_local_latency,
        get_local_panel => set_local_panel,
        get_opaque_popups => set_opaque_popups,
        get_osc52_clipboard => set_osc52_clipboard,
        get_output_highlight_enabled => set_output_highlight_enabled,
        get_output_highlight_preset => set_output_highlight_preset,
        get_panel_border => set_panel_border,
        get_panel_density => set_panel_density,
        get_panel_font => set_panel_font,
        get_paste_confirm_enabled => set_paste_confirm_enabled,
        get_quick_commands_as_sidebar => set_quick_commands_as_sidebar,
        get_recent_limit => set_recent_limit,
        get_remember_window => set_remember_window,
        get_reuse_session_tab => set_reuse_session_tab,
        get_right_click_copy => set_right_click_copy,
        get_scrollbar_scale => set_scrollbar_scale,
        get_session_log_enabled => set_session_log_enabled,
        get_sftp_follow_cd => set_sftp_follow_cd,
        get_sync_reconnect => set_sync_reconnect,
        get_tab_density => set_tab_density,
        get_term_cursor_color => set_term_cursor_color,
        get_term_cursor_color_hex => set_term_cursor_color_hex,
        get_term_cursor_style => set_term_cursor_style,
        get_term_font_bold => set_term_font_bold,
        get_term_font_family => set_term_font_family,
        get_terminal_line_spacing => set_terminal_line_spacing,
        get_terminal_metrics => set_terminal_metrics,
        get_ui_scale => set_ui_scale,
        }
        other.invoke_refresh_sidebar();
    });
}

fn create(
    owner: &AppWindow,
    page: SharedString,
    registry: Rc<WindowRegistry<slint::Weak<AppWindow>>>,
) -> Result<Settings> {
    let child = AppWindow::new()?;
    child.set_settings_host(true);
    child.set_custom_titlebar(!cfg!(target_os = "macos"));
    child.set_interface_start_page(page);
    let fields = bindings(owner, &child);
    let refresh = Rc::new(move |main: &AppWindow, child: &AppWindow| {
        for link in &fields {
            link(main, child);
        }
    });
    // Forward each action once to the real workspace. In particular, do not
    // re-register launchers, WebDAV services or terminal/session handlers here.
    macro_rules! forward {
        ($($on:ident => $invoke:ident($($arg:ident),*),)*) => {
            $({
                let weak = owner.as_weak();
                let host = child.as_weak();
                let sync = refresh.clone();
                let registry = registry.clone();
                child.$on(move |$($arg),*| {
                    let (Some(main), Some(view)) = (weak.upgrade(), host.upgrade()) else {
                        return Default::default();
                    };
                    sync(&main, &view);
                    let result = main.$invoke($($arg),*);
                    sync(&main, &view);
                    if stringify!($invoke).starts_with("invoke_set_") || stringify!($invoke).starts_with("invoke_save_")
                        || stringify!($invoke).starts_with("invoke_persist_") {
                        share_preferences(&main, &registry);
                    }
                    result
                });
            })*
        }
    }
    forward! {
        on_add_custom_agent => invoke_add_custom_agent(p0, p1, p2),
        on_add_custom_shell => invoke_add_custom_shell(p0, p1, p2, p3),
        on_add_output_highlight_rule => invoke_add_output_highlight_rule(p0, p1, p2, p3, p4),
        on_add_update_mirror => invoke_add_update_mirror(p0),
        on_add_wsl_profile => invoke_add_wsl_profile(p0, p1, p2),
        on_save_backup_selection => invoke_save_backup_selection(),
        on_backup_export_file => invoke_backup_export_file(),
        on_backup_export_webdav => invoke_backup_export_webdav(),
        on_backup_page_opened => invoke_backup_page_opened(),
        on_cancel_credential_edit => invoke_cancel_credential_edit(),
        on_change_blink => invoke_change_blink(p0),
        on_change_home => invoke_change_home(p0, p1),
        on_check_for_updates => invoke_check_for_updates(),
        on_clear_agent_default_directory => invoke_clear_agent_default_directory(),
        on_clear_agent_folder_records => invoke_clear_agent_folder_records(p0),
        on_copy_text => invoke_copy_text(p0),
        on_edit_credential => invoke_edit_credential(p0),
        on_edit_launcher => invoke_edit_launcher(p0),
        on_import_term_scheme => invoke_import_term_scheme(p0),
        on_open_repo => invoke_open_repo(),
        on_open_session_log_dir => invoke_open_session_log_dir(),
        on_open_update_url => invoke_open_update_url(),
        on_persist_opaque_popups => invoke_persist_opaque_popups(p0),
        on_persist_wallpaper_overlay => invoke_persist_wallpaper_overlay(p0),
        on_pick_agent_default_directory => invoke_pick_agent_default_directory(),
        on_pick_agent_directory => invoke_pick_agent_directory(),
        on_pick_credential_key => invoke_pick_credential_key(),
        on_pick_external_editor => invoke_pick_external_editor(),
        on_pick_session_log_dir => invoke_pick_session_log_dir(),
        on_pick_shell_directory => invoke_pick_shell_directory(),
        on_pick_shell_program => invoke_pick_shell_program(),
        on_pick_wallpaper_file => invoke_pick_wallpaper_file(),
        on_pick_wsl_directory => invoke_pick_wsl_directory(),
        on_remove_agent_folder_record => invoke_remove_agent_folder_record(p0, p1),
        on_remove_credential => invoke_remove_credential(p0),
        on_remove_custom_agent => invoke_remove_custom_agent(p0),
        on_remove_custom_shell => invoke_remove_custom_shell(p0),
        on_remove_output_highlight_rule => invoke_remove_output_highlight_rule(p0),
        on_remove_term_scheme => invoke_remove_term_scheme(p0),
        on_remove_update_mirror => invoke_remove_update_mirror(p0),
        on_remove_wsl_profile => invoke_remove_wsl_profile(p0),
        on_reset_launchers => invoke_reset_launchers(p0),
        on_reset_session_log_dir => invoke_reset_session_log_dir(),
        on_reset_update_mirrors => invoke_reset_update_mirrors(),
        on_restore_apply => invoke_restore_apply(p0),
        on_restore_cancel => invoke_restore_cancel(),
        on_restore_from_webdav => invoke_restore_from_webdav(),
        on_restore_open_file => invoke_restore_open_file(),
        on_restore_unlock => invoke_restore_unlock(),
        on_save_credential => invoke_save_credential(p0, p1, p2, p3, p4, p5),
        on_save_terminal_metrics => invoke_save_terminal_metrics(),
        on_save_webdav_settings => invoke_save_webdav_settings(p0, p1, p2, p3, p4, p5),
        on_search_settings => invoke_search_settings(p0, p1),
        on_select_update_mirror => invoke_select_update_mirror(p0),
        on_set_alt_history => invoke_set_alt_history(p0),
        on_set_auto_collapse_home => invoke_set_auto_collapse_home(p0),
        on_set_collapse_sftp_default => invoke_set_collapse_sftp_default(p0),
        on_set_collapse_sidebar_default => invoke_set_collapse_sidebar_default(p0),
        on_set_color_theme => invoke_set_color_theme(p0),
        on_set_color_theme_custom => invoke_set_color_theme_custom(p0),
        on_set_ctrl_d_cleanup => invoke_set_ctrl_d_cleanup(p0),
        on_set_tab_alerts => invoke_set_tab_alerts(p0),
        on_set_download_always_ask => invoke_set_download_always_ask(p0),
        on_set_download_resume => invoke_set_download_resume(p0),
        on_set_editor_embedded => invoke_set_editor_embedded(p0),
        on_set_exit_options => invoke_set_exit_options(p0, p1),
        on_set_external_editor => invoke_set_external_editor(p0, p1),
        on_set_extra_paste_shortcuts_enabled => invoke_set_extra_paste_shortcuts_enabled(p0),
        on_set_flat_panels => invoke_set_flat_panels(p0),
        on_set_hide_focus_status => invoke_set_hide_focus_status(p0),
        on_set_hide_normal_status => invoke_set_hide_normal_status(p0),
        on_set_hide_connection_line => invoke_set_hide_connection_line(p0),
        on_set_hide_shell_latency => invoke_set_hide_shell_latency(p0),
        on_set_hide_sync_warning => invoke_set_hide_sync_warning(p0),
        on_set_history_lines => invoke_set_history_lines(p0),
        on_set_immersive_colors => invoke_set_immersive_colors(p0),
        on_set_json_format_output => invoke_set_json_format_output(p0),
        on_set_keep_ssh_history => invoke_set_keep_ssh_history(p0),
        on_set_language => invoke_set_language(p0),
        on_set_launcher_hidden => invoke_set_launcher_hidden(p0, p1),
        on_set_local_latency => invoke_set_local_latency(p0),
        on_set_local_panel => invoke_set_local_panel(p0),
        on_set_mcp_permissions => invoke_set_mcp_permissions(p0, p1, p2, p3, p4, p5),
        on_set_osc52_clipboard => invoke_set_osc52_clipboard(p0),
        on_set_output_highlight => invoke_set_output_highlight(p0, p1),
        on_set_output_highlight_rule_enabled => invoke_set_output_highlight_rule_enabled(p0, p1),
        on_set_panel_font => invoke_set_panel_font(p0),
        on_set_panel_geometry => invoke_set_panel_geometry(p0, p1),
        on_set_paste_confirm_enabled => invoke_set_paste_confirm_enabled(p0),
        on_set_prompt_hint_enabled => invoke_set_prompt_hint_enabled(p0),
        on_set_quick_commands_as_sidebar => invoke_set_quick_commands_as_sidebar(p0),
        on_set_recent_limit => invoke_set_recent_limit(p0),
        on_set_remember_window => invoke_set_remember_window(p0),
        on_set_renderer_mode => invoke_set_renderer_mode(p0),
        on_set_right_click_copy => invoke_set_right_click_copy(p0),
        on_set_scrollbar_scale => invoke_set_scrollbar_scale(p0),
        on_set_session_log_enabled => invoke_set_session_log_enabled(p0),
        on_set_sftp_enabled => invoke_set_sftp_enabled(p0),
        on_set_sftp_follow_cd => invoke_set_sftp_follow_cd(p0),
        on_set_small_text_contrast => invoke_set_small_text_contrast(p0),
        on_set_ssh_keepalive => invoke_set_ssh_keepalive(p0, p1, p2),
        on_set_sync_reconnect => invoke_set_sync_reconnect(p0),
        on_set_sync_upload_enabled => invoke_set_sync_upload_enabled(p0),
        on_set_tab_density => invoke_set_tab_density(p0),
        on_set_tab_options => invoke_set_tab_options(p0, p1),
        on_set_term_cursor_color => invoke_set_term_cursor_color(p0),
        on_set_term_cursor_style => invoke_set_term_cursor_style(p0),
        on_set_term_font => invoke_set_term_font(p0),
        on_set_term_font_bold => invoke_set_term_font_bold(p0),
        on_set_term_font_size => invoke_set_term_font_size(p0),
        on_set_term_scheme => invoke_set_term_scheme(p0, p1),
        on_set_terminal_line_spacing => invoke_set_terminal_line_spacing(p0),
        on_set_theme_pref => invoke_set_theme_pref(p0),
        on_set_ui_scale => invoke_set_ui_scale(p0),
        on_set_ui_type => invoke_set_ui_type(p0, p1, p2),
        on_set_update_check_enabled => invoke_set_update_check_enabled(p0),
        on_set_update_proxy => invoke_set_update_proxy(p0, p1),
        on_set_update_mirror_auto => invoke_set_update_mirror_auto(p0),
        on_set_wallpaper => invoke_set_wallpaper(p0),
        on_set_wallpaper_frost => invoke_set_wallpaper_frost(p0),

        on_set_zen_mode => invoke_set_zen_mode(p0),
        on_shortcut_record => invoke_shortcut_record(p0, p1, p2, p3, p4, p5),
        on_shortcut_reset => invoke_shortcut_reset(p0),
        on_shortcut_reset_all => invoke_shortcut_reset_all(),
        on_shortcuts_refresh => invoke_shortcuts_refresh(),
        on_term_scheme_filter => invoke_term_scheme_filter(p0, p1),
        on_test_update_mirrors => invoke_test_update_mirrors(),
        on_toggle_monitor_section => invoke_toggle_monitor_section(p0, p1),
        on_update_action => invoke_update_action(),
        on_update_agent => invoke_update_agent(p0, p1, p2, p3),
        on_update_shell => invoke_update_shell(p0, p1, p2, p3, p4),
        on_webdav_download => invoke_webdav_download(p0, p1),
        on_webdav_upload => invoke_webdav_upload(p0, p1),
    }
    // Each workspace owns a separate pane tree. Run the deferred layout
    // transition in every one, instead of changing just the toggle value.
    child.on_set_welcome_as_sidebar(move |visible| {
        registry.for_each(|weak| {
            if let Some(main) = weak.upgrade() {
                main.invoke_set_welcome_as_sidebar(visible);
            }
        });
    });
    let weak = owner.as_weak();
    child.on_dismiss_settings(move || {
        if let Some(parent) = weak.upgrade() {
            parent.invoke_dismiss_settings();
        }
    });
    let weak = child.as_weak();
    child.window().on_close_requested(move || {
        if let Some(view) = weak.upgrade() {
            view.invoke_dismiss_settings();
        }
        slint::CloseRequestResponse::HideWindow
    });
    super::window::wire_frame(&child);
    #[cfg(target_os = "macos")]
    wire_appkit_resize(&child);
    child.set_interface_open(true);
    child.window().set_size(slint::LogicalSize::new(880., 680.));
    child.show()?;
    apply_window_chrome(child.window());
    child.window().with_winit_window(|w| w.set_resizable(true));
    place_auxiliary(owner, child.window(), (880., 680.));
    let weak = owner.as_weak();
    let host = child.as_weak();
    let updates = slint::Timer::default();
    updates.start(
        slint::TimerMode::Repeated,
        std::time::Duration::from_millis(150),
        move || {
            if let (Some(main), Some(view)) = (weak.upgrade(), host.upgrade()) {
                refresh(&main, &view);
            }
        },
    );
    Ok(Settings {
        view: child,
        _updates: updates,
    })
}

// winit 0.30 drag_resize_window returns NotSupported on macOS. Keep the
// native edge behavior and also resize from the inset Slint edge/grip.
// Convert local pointer coordinates to AppKit screen points on every move
// so resizing from the top or left never moves the opposite edge.
#[cfg(target_os = "macos")]
fn wire_appkit_resize(view: &AppWindow) {
    let weak = view.as_weak();
    let start = Cell::new(None);
    view.on_resize_settings_mac(move |direction, x, y| {
        let Some(view) = weak.upgrade() else { return };
        let Some(window) = appkit_window(view.window()) else { return };
        let frame = window.frame();
        let x = frame.origin.x + f64::from(x);
        let y = frame.origin.y + frame.size.height - f64::from(y);
        if direction >= 0 {
            start.set(Some((direction, x, y, frame)));
            return;
        }
        // -1 is motion, -2 is release (possibly beyond the last motion event).
        let active = if direction == -2 { start.take() } else { start.get() };
        let Some((direction, sx, sy, mut target)) = active else { return };
        let min = window.minSize();
        if matches!(direction, 3 | 5 | 7) {
            let dx = (x - sx).min(target.size.width - min.width.max(780.));
            target.origin.x += dx;
            target.size.width -= dx;
        } else if matches!(direction, 2 | 4 | 6) {
            target.size.width = (target.size.width + x - sx).max(min.width.max(780.));
        }
        if matches!(direction, 1 | 6 | 7) {
            let dy = (y - sy).min(target.size.height - min.height.max(460.));
            target.origin.y += dy;
            target.size.height -= dy;
        } else if matches!(direction, 0 | 4 | 5) {
            target.size.height = (target.size.height + y - sy).max(min.height.max(460.));
        }
        if target != frame {
            window.setFrame_display(target, true);
        }
    });
}

pub(super) fn wire(main: &AppWindow, registry: Rc<WindowRegistry<slint::Weak<AppWindow>>>) {
    let slot = Rc::new(RefCell::new(None::<Settings>));
    let closing = slot.clone();
    main.on_dismiss_settings(move || {
        if let Some(settings) = closing.borrow_mut().take() {
            let _ = settings.view.hide();
        }
    });
    let weak = main.as_weak();
    main.on_open_settings(move |page| {
        if let Some(settings) = slot.borrow().as_ref() {
            if page != "input" {
                settings.view.set_interface_start_page(page);
            }
            raise_to_front(&settings.view);
            return;
        }
        let Some(owner) = weak.upgrade() else { return };
        match create(&owner, page, registry.clone()) {
            Ok(settings) => {
                slot.replace(Some(settings));
            }
            Err(err) => tracing::error!("opening settings window: {err:#}"),
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_actions_use_owner_and_preserve_private_drafts_in_other_windows() {
        std::thread::spawn(|| {
            let (main, _, _) = super::super::modal_layers_tests::host();
            let peer = AppWindow::new().unwrap();
            let registry = Rc::new(WindowRegistry::default());
            registry.register(main.as_weak());
            registry.register(peer.as_weak());
            main.set_data_fonts(ModelRc::new(VecModel::from(vec!["Automatic".into(), "Monospace".into()])));
            main.set_data_choice("Monospace".into());
            main.set_blink_enabled(false);
            main.set_ctrl_d_cleanup(false);
            peer.set_ctrl_d_cleanup(false);
            peer.set_backup_passphrase("peer draft".into());
            let weak = main.as_weak();
            main.on_set_ctrl_d_cleanup(move |flag| {
                weak.upgrade().unwrap().set_ctrl_d_cleanup(flag);
            });
            let dialog = create(&main, "input".into(), registry).unwrap();
            assert_eq!(dialog.view.get_data_fonts().row_count(), 2);
            assert_eq!(dialog.view.get_data_choice(), "Monospace");
            assert!(!dialog.view.get_blink_enabled());
            main.get_data_fonts().set_row_data(1, "Updated".into());
            assert_eq!(dialog.view.get_data_fonts().row_data(1).unwrap(), "Updated");
            main.set_update_ready(true);
            main.set_update_install_supported(true);
            main.set_update_version("v99.0.0".into());
            dialog.view.invoke_backup_page_opened();
            assert!(dialog.view.get_update_ready());
            assert!(dialog.view.get_update_install_supported());
            assert_eq!(dialog.view.get_update_version(), "v99.0.0");
            main.set_update_ready(false);
            main.set_update_via_terminal(true);
            dialog.view.invoke_backup_page_opened();
            assert!(!dialog.view.get_update_ready());
            assert!(dialog.view.get_update_via_terminal());
            dialog.view.set_backup_passphrase("editor draft".into());
            dialog.view.invoke_set_ctrl_d_cleanup(true);
            assert!(main.get_ctrl_d_cleanup() && peer.get_ctrl_d_cleanup());
            assert!(dialog.view.get_ctrl_d_cleanup());
            assert_eq!(main.get_backup_passphrase(), "editor draft");
            assert_eq!(peer.get_backup_passphrase(), "peer draft");
            dialog.view.hide().unwrap();
        })
        .join()
        .unwrap();
    }
}
