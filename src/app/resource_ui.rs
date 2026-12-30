use super::*;

// Sidebar-only formatting. Keep the detailed units in popups and file lists.
pub(super) fn monitor_size(bytes: u64) -> String {
    compact_size(bytes, false)
}

fn compact_size(bytes: u64, axis: bool) -> String {
    if bytes == 0 { return "0".into(); }
    let mut n = bytes as f64;
    let mut unit = "B";
    for next in ["K", "M", "G", "T", "P", "E"] {
        if n < 1024. { break; }
        n /= 1024.;
        unit = next;
    }
    let number = if n >= 1000. || (axis && n >= 100.) {
        format!("{n:.0}")
    } else {
        format!("{n:.1}")
    };
    format!("{}{unit}", number.trim_end_matches(".0"))
}

fn latency_label(ms: f32) -> String {
    if ms >= 1000. { format!("{:.1}s", ms / 1000.) }
    else if ms >= 100. { format!("{ms:.0}") }
    else if ms >= 1. { format!("{ms:.1}") }
    else { format!("{ms:.2}") }
}

// One logical pixel is one second. Reserve the 42px axis, 3px gap and 9px insets.
// Only the view is cropped. The stored samples keep their original timestamps.
pub(super) fn chart_seconds(width: f32) -> usize {
    (width as usize).saturating_sub(63).clamp(1, 600)
}

pub(super) fn chart_data(rx: &[f32], tx: &[f32], width: f32, latency: bool)
    -> (Vec<f32>, Vec<f32>, crate::ui::ChartAxis)
{
    let count = chart_seconds(width);
    let rx = &rx[rx.len().saturating_sub(count)..];
    let tx = &tx[tx.len().saturating_sub(count)..];
    let peak = rx.iter().chain(tx).copied().fold(0.0_f32, f32::max);
    let scale = peak.max(if latency { 0.1 } else { 2.0 });
    // A narrow RTT range exposes jitter. Never turn a missing sample into
    // a plotted observation or let a constant series collapse the range.
    let floor = if latency {
        rx.iter().copied().filter(|v| *v >= 0.).reduce(f32::min)
            .map_or(0., |lo| (lo - (scale - lo).max(1.) * 0.1).max(0.))
    } else { 0. };
    let floor = if floor < scale { floor } else { 0. };
    let project = |values: &[f32]| {
        values.iter().map(|&v| {
            if v < 0.0 { -1.0 } else { (v - floor) / (scale - floor) }
        }).collect::<Vec<_>>()
    };
    let label = |v: f32| -> SharedString {
        if latency {
            latency_label(v).into()
        } else {
            compact_size(v.round() as u64, true).into()
        }
    };
    (
        project(rx),
        project(tx),
        crate::ui::ChartAxis {
            high: label(scale),
            middle: label(if latency { (scale + floor) / 2. } else { scale * 2. / 3. }),
            low: label(if latency { floor } else { scale / 3. }),
        },
    )
}

/// One collapsed sidebar row for all GPUs.
pub(super) struct GpuSummary {
    /// Busiest card's utilization; `None` when every card reports `[N/A]`.
    pub(super) percent: Option<f32>,
    pub(super) detail: String,
}

/// Collapse per-GPU samples into one sidebar row: the busiest GPU's utilization
/// (averaging hides a single saturated card) and total VRAM across cards.
/// `None` means the host has no usable GPU data, so the row is hidden.
pub(super) fn gpu_summary(gpus: &[GpuSample]) -> Option<GpuSummary> {
    if gpus.is_empty() {
        return None;
    }
    let percent = gpus
        .iter()
        .filter_map(|gpu| gpu.utilization)
        .fold(None::<f32>, |acc, value| {
            Some(acc.map_or(value, |max| max.max(value)))
        });

    let mut used_mib = 0u64;
    let mut total_mib = 0u64;
    let mut have_memory = false;
    for gpu in gpus {
        if let (Some(used), Some(total)) = (gpu.mem_used_mib, gpu.mem_total_mib) {
            used_mib = used_mib.saturating_add(used);
            total_mib = total_mib.saturating_add(total);
            have_memory = true;
        }
    }

    let mut detail = if have_memory && total_mib > 0 {
        format_mem(used_mib, total_mib)
    } else {
        "—".to_string()
    };
    if gpus.len() > 1 {
        detail.push_str(&format!(" ×{}", gpus.len()));
    }
    Some(GpuSummary { percent, detail })
}

/// Per-card rows for the detached system-info window:
/// Name / Utilization / VRAM / Memory %.
pub(super) fn gpu_detail_rows(gpus: &[GpuSample]) -> Vec<SysInfoRow> {
    gpus.iter()
        .map(|gpu| {
            let utilization = gpu
                .utilization
                .map(|value| format!("{:.0}%", value * 100.0))
                .unwrap_or_else(|| "—".to_string());
            let (vram, memory_percent) = match (gpu.mem_used_mib, gpu.mem_total_mib) {
                (Some(used), Some(total)) if total > 0 => (
                    format_mem(used, total),
                    format!("{:.0}%", used as f32 / total as f32 * 100.0),
                ),
                _ => ("—".to_string(), "—".to_string()),
            };
            SysInfoRow {
                c1: format!("GPU{}  {}", gpu.index, gpu.name).into(),
                c2: utilization.into(),
                c3: vram.into(),
                c4: memory_percent.into(),
                c5: "".into(),
            }
        })
        .collect()
}

/// SVG polyline for the Signal Room's 18px strip.
///
/// Slint 1.18 refuses `for` inside a `Path`, so the trace is built here, where
/// a loop is allowed. The viewbox is fixed at 1000 × 18 and the widget stretches
/// it, so only the sample count matters: x runs edge to edge, y runs from the
/// carrier (15.5) up to the top (3) as the rate rises, and the curve is
/// normalised against the window's own peak so an idle link still shows a line
/// instead of collapsing onto the baseline.
pub(super) fn trace_path(buf: &[f32]) -> String {
    let max = buf.iter().cloned().fold(1.0_f32, f32::max);
    let n = buf.len();
    if n == 0 {
        return "M 0 15.5 L 1000 15.5".to_string();
    }
    let mut path = String::with_capacity(n * 16 + 16);
    for (i, v) in buf.iter().enumerate() {
        let x = i as f32 / (n - 1).max(1) as f32 * 1000.0;
        if *v < 0.0 { continue; }
        let t = (v / max).clamp(0.0, 1.0).powf(0.6);
        let y = 15.5 - t * 12.5;
        if i == 0 || buf[i - 1] < 0.0 {
            path.push_str(&format!("M {x:.1} {y:.1}"));
        } else {
            path.push_str(&format!(" L {x:.1} {y:.1}"));
        }
    }
    path
}

/// Build the filesystem-usage model (path, "avail/total", used fraction).
pub(super) fn disk_rows(disks: &[(String, u64, u64)]) -> Vec<DiskInfo> {
    disks
        .iter()
        .map(|(mount, avail, total)| {
            let used = total.saturating_sub(*avail);
            let percent = if *total > 0 {
                used as f32 / *total as f32
            } else {
                0.0
            };
            DiskInfo {
                path: mount.clone().into(),
                detail: format!("{}/{}", monitor_size(*avail), monitor_size(*total)).into(),
                percent,
            }
        })
        .collect()
}

/// Build the process-monitor model for the popup (#23). `cpu`/`mem` are
/// pre-formatted to one decimal; `cpu_frac` (0..1) drives the row's load bar.
pub(super) fn set_process_action_error(weak: &slint::Weak<ProcWindow>, message: &str) {
    if let Some(window) = weak.upgrade() {
        window.set_action_busy(false);
        window.set_action_error(true);
        window.set_action_status(message.into());
    }
}

/// A root login can signal any process directly. Non-root logins may signal
/// only their own processes; root and other users' processes require `su`.
pub(super) fn process_needs_root(current_user: &str, process_user: &str) -> bool {
    current_user != "root" && process_user != current_user
}

#[cfg(test)]
pub(super) fn proc_rows(procs: &[ProcInfo], user: &str, tab: &str, query: &str) -> Vec<ProcRow> {
    sorted_proc_rows(procs, user, tab, query, 0)
}

fn resident_size(kib: Option<u64>) -> String {
    match kib {
        None => "—".into(),
        Some(n @ 0..=1023) => format!("{n} KiB"),
        Some(n @ 1024..=1048575) => format!("{:.1} MiB", n as f64 / 1024.0),
        Some(n) => format!("{:.2} GiB", n as f64 / 1048576.0),
    }
}

pub(super) fn sorted_proc_rows(
    procs: &[ProcInfo],
    current_user: &str,
    tab_id: &str,
    query: &str,
    sort: i32,
) -> Vec<ProcRow> {
    process_rows(procs, current_user, tab_id, query, sort, false)
}

pub(super) fn top_process_rows(procs: &[ProcInfo], user: &str, tab: &str, order: i32) -> Vec<ProcRow> {
    process_rows(procs, user, tab, "", order, true)
}

fn process_rows(
    procs: &[ProcInfo], current_user: &str, tab_id: &str, query: &str, sort: i32, compact: bool,
) -> Vec<ProcRow> {
    // Multiple searches are separated by commas and ORed together, so
    // "mysql, nginx, 3306" shows processes matching any of the three.
    let terms: Vec<String> = query
        .split(',')
        .map(|term| term.trim().to_lowercase())
        .filter(|term| !term.is_empty())
        .collect();
    let mut filtered: Vec<_> = procs.iter().filter(|p| proc_matches(p, &terms)).collect();
    // Signed column number. Keep missing RSS last in either direction.
    if sort != 0 {
        filtered.sort_by(|a, b| {
            let order = match sort.abs() {
                1 => a.pid.cmp(&b.pid),
                2 => a.user.cmp(&b.user),
                3 => a.cpu.total_cmp(&b.cpu),
                4 => a.mem.total_cmp(&b.mem),
                5 => match (a.rss_kib, b.rss_kib) {
                    (Some(x), Some(y)) => x.cmp(&y),
                    _ => return b.rss_kib.cmp(&a.rss_kib).then(a.pid.cmp(&b.pid)),
                },
                _ => a.command.cmp(&b.command),
            };
            (if sort < 0 { order.reverse() } else { order }).then(a.pid.cmp(&b.pid))
        });
    }
    if compact { filtered.truncate(4); }
    filtered.into_iter()
        .map(|p| ProcRow {
            tab_id: tab_id.into(),
            pid: p.pid.to_string().into(),
            user: p.user.clone().into(),
            cpu: format!("{:.1}", p.cpu).into(),
            mem: format!("{:.1}", p.mem).into(),
            mem_mb: match (compact, p.rss_kib) {
                (true, Some(kib)) => monitor_size(kib.saturating_mul(1024)),
                _ => resident_size(p.rss_kib),
            }.into(),
            command: p.command.clone().into(),
            cpu_frac: (p.cpu / 100.0).clamp(0.0, 1.0),
            own_process: !process_needs_root(current_user, &p.user),
        })
        .collect()
}

/// Fuzzy process filter: case-insensitive substring over the command (app
/// name), plus PID and listening port. Any term may match; no terms keeps every
/// row.
fn proc_matches(process: &ProcInfo, terms: &[String]) -> bool {
    if terms.is_empty() {
        return true;
    }
    let pid = process.pid.to_string();
    let command = process.command.to_lowercase();
    terms.iter().any(|term| {
        pid.contains(term)
            || command.contains(term)
            || process.ports.iter().any(|port| port.to_string().contains(term))
    })
}

#[cfg(test)]
#[path = "../../tests/app/process_monitor/mod.rs"]
mod process_row_tests;

pub(super) fn metric_rows(
    cpu: f32,
    mem: f32,
    swap: f32,
    mem_detail: impl Into<SharedString>,
    swap_detail: impl Into<SharedString>,
) -> Vec<SysMetricRow> {
    vec![
        SysMetricRow {
            label: "CPU".into(),
            percent: cpu,
            detail: "".into(),
            kind: 0,
        },
        SysMetricRow {
            label: t("内存", "Memory").into(),
            percent: mem,
            detail: mem_detail.into(),
            kind: 1,
        },
        SysMetricRow {
            label: t("交换", "Swap").into(),
            percent: swap,
            detail: swap_detail.into(),
            kind: 2,
        },
    ]
}

pub(super) fn net_rows(net: &[(String, u64, u64)]) -> Vec<SysNetRow> {
    net.iter()
        .map(|(name, rx, tx)| SysNetRow {
            name: name.clone().into(),
            up: format_bytes_per_sec(*tx).into(),
            down: format_bytes_per_sec(*rx).into(),
        })
        .collect()
}

pub(super) fn pairs_to_overview_rows(pairs: &[(String, String)]) -> Vec<SysInfoRow> {
    pairs
        .chunks(2)
        .map(|chunk| {
            let first = &chunk[0];
            let second = chunk.get(1);
            SysInfoRow {
                c1: first.0.clone().into(),
                c2: first.1.clone().into(),
                c3: second.map(|p| p.0.clone()).unwrap_or_default().into(),
                c4: second.map(|p| p.1.clone()).unwrap_or_default().into(),
                c5: "".into(),
            }
        })
        .collect()
}

pub(super) fn pairs_to_one_row(pairs: &[(String, String)]) -> Vec<SysInfoRow> {
    let value = |idx: usize| {
        pairs
            .get(idx)
            .map(|(_, v)| v.clone())
            .unwrap_or_else(|| "-".to_string())
    };
    vec![SysInfoRow {
        c1: value(0).into(),
        c2: value(1).into(),
        c3: value(2).into(),
        c4: value(3).into(),
        c5: value(4).into(),
    }]
}

pub(super) fn pairs_to_rows(pairs: &[(String, String)], width: usize) -> Vec<SysInfoRow> {
    pairs
        .chunks(width)
        .filter(|chunk| {
            chunk
                .iter()
                .any(|(_, v)| !v.trim().is_empty() && v.trim() != "-")
        })
        .map(|chunk| {
            let value = |idx: usize| {
                chunk
                    .get(idx)
                    .map(|(_, v)| v.clone())
                    .unwrap_or_else(|| "-".to_string())
            };
            SysInfoRow {
                c1: value(0).into(),
                c2: value(1).into(),
                c3: value(2).into(),
                c4: value(3).into(),
                c5: value(4).into(),
            }
        })
        .collect()
}

pub(super) fn cpu_usage_detail_rows(pairs: &[(String, String)]) -> Vec<SysInfoRow> {
    let value = |idx: usize| {
        pairs
            .get(idx)
            .map(|(_, v)| v.clone())
            .unwrap_or_else(|| "0.0%".to_string())
    };
    let extra = pairs
        .iter()
        .skip(4)
        .map(|(k, v)| format!("{k} {v}"))
        .collect::<Vec<_>>()
        .join(" / ");
    vec![SysInfoRow {
        c1: value(0).into(),
        c2: value(2).into(),
        c3: value(1).into(),
        c4: value(3).into(),
        c5: extra.into(),
    }]
}

pub(super) fn tuple5_rows(rows: &[(String, String, String, String, String)]) -> Vec<SysInfoRow> {
    rows.iter()
        .map(|r| SysInfoRow {
            c1: r.0.clone().into(),
            c2: r.1.clone().into(),
            c3: r.2.clone().into(),
            c4: r.3.clone().into(),
            c5: r.4.clone().into(),
        })
        .collect()
}

/// Mirror the main window's theme/scale/UI-font onto the detached process
/// window. Theme is a per-window Slint global, so a detached window keeps its
/// compile-time (dark) defaults until we copy these across (#23).
pub(super) fn sync_proc_theme(main: &AppWindow, proc: &ProcWindow) {
    proc.set_dark_mode(main.get_dark_mode());
    proc.set_ui_scale(main.get_ui_scale());
    proc.set_ui_font_family(main.get_ui_font_family());
    proc.set_ui_base_size(main.get_ui_base_size());
    proc.set_data_choice(main.get_data_choice());
    // Mirror the immersive wallpaper so the detached window shares the frosted
    // backdrop instead of a flat panel.
    proc.set_wallpaper_img(main.get_wallpaper_img());
    proc.set_wallpaper_blurred(main.get_wallpaper_blurred());
    proc.set_wallpaper_frost(main.get_wallpaper_frost());
    proc.set_wallpaper_active(main.get_wallpaper_active());
    proc.set_wallpaper_overlay(main.get_wallpaper_overlay());
    proc.set_opaque_popups(main.get_opaque_popups());
    proc.set_wp_accent(main.get_wp_accent());
    proc.set_wp_tint(main.get_wp_tint());
    proc.set_theme_palette_dark(main.get_theme_palette_dark());
    proc.set_theme_palette_light(main.get_theme_palette_light());
    proc.set_immersive_colors(main.get_immersive_colors());
}

pub(super) fn sync_system_info_theme(main: &AppWindow, sys: &SystemInfoWindow) {
    sys.set_dark_mode(main.get_dark_mode());
    sys.set_ui_scale(main.get_ui_scale());
    sys.set_ui_font_family(main.get_ui_font_family());
    sys.set_ui_base_size(main.get_ui_base_size());
    sys.set_data_choice(main.get_data_choice());
    sys.set_wallpaper_img(main.get_wallpaper_img());
    sys.set_wallpaper_blurred(main.get_wallpaper_blurred());
    sys.set_wallpaper_frost(main.get_wallpaper_frost());
    sys.set_wallpaper_active(main.get_wallpaper_active());
    sys.set_wallpaper_overlay(main.get_wallpaper_overlay());
    sys.set_opaque_popups(main.get_opaque_popups());
    sys.set_wp_accent(main.get_wp_accent());
    sys.set_wp_tint(main.get_wp_tint());
    sys.set_theme_palette_dark(main.get_theme_palette_dark());
    sys.set_theme_palette_light(main.get_theme_palette_light());
    sys.set_immersive_colors(main.get_immersive_colors());
}

pub(super) fn sync_editor_theme(main: &AppWindow, editor: &EditorWindow) {
    editor.set_dark_mode(main.get_dark_mode());
    editor.set_ui_scale(main.get_ui_scale());
    editor.set_ui_font_family(main.get_ui_font_family());
    editor.set_ui_base_size(main.get_ui_base_size());
    editor.set_data_choice(main.get_data_choice());
    editor.set_wallpaper_img(main.get_wallpaper_img());
    editor.set_wallpaper_blurred(main.get_wallpaper_blurred());
    editor.set_wallpaper_frost(main.get_wallpaper_frost());
    editor.set_wallpaper_active(main.get_wallpaper_active());
    editor.set_wallpaper_overlay(main.get_wallpaper_overlay());
    editor.set_opaque_popups(main.get_opaque_popups());
    editor.set_wp_accent(main.get_wp_accent());
    editor.set_wp_tint(main.get_wp_tint());
    editor.set_theme_palette_dark(main.get_theme_palette_dark());
    editor.set_theme_palette_light(main.get_theme_palette_light());
    editor.set_immersive_colors(main.get_immersive_colors());
}

/// Center in one coordinate space, including screens left of the primary.
/// A window larger than the usable span keeps its leading edge accessible.
fn centered(origin: f64, span: f64, child: f64, work: f64, available: f64) -> f64 {
    (origin + (span - child) * 0.5).round().clamp(work, work + (available - child).max(0.))
}

#[cfg(test)]
#[test]
fn auxiliary_placement_uses_owner_and_clamps_to_work_area() {
    assert_eq!(centered(-1550., 800., 640., -1920., 1920.), -1470.);
    assert_eq!(centered(100., 1200., 880., 0., 1920.), 260.);
    assert_eq!(centered(0., 300., 680., 28., 900.), 28.);
    assert_eq!(centered(1700., 600., 640., 0., 1920.), 1280.);
    assert_eq!(centered(300., 400., 620., -600., 580.), -600.);
}

#[cfg(target_os = "macos")]
pub(super) fn appkit_window(window: &slint::Window) -> Option<objc2::rc::Retained<objc2_app_kit::NSWindow>> {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    window.with_winit_window(|native| {
        let RawWindowHandle::AppKit(handle) = native.window_handle().ok()?.as_raw() else { return None };
        // The winit window owns this view throughout the callback on the UI thread.
        let view = unsafe { &*handle.ns_view.as_ptr().cast::<objc2_app_kit::NSView>() };
        view.window()
    }).flatten()
}

#[cfg(windows)]
pub(super) fn monitor_work_area(native: &i_slint_backend_winit::winit::window::Window) -> Option<[f64; 4]> {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows::Win32::Foundation::HWND;
    use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST};
    let RawWindowHandle::Win32(handle) = native.window_handle().ok()?.as_raw() else { return None };
    let mut info = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
    // Query this window's monitor, not the primary taskbar work area.
    unsafe {
        let monitor = MonitorFromWindow(HWND(handle.hwnd.get() as *mut _), MONITOR_DEFAULTTONEAREST);
        if !GetMonitorInfoW(monitor, &mut info).as_bool() { return None; }
    }
    let r = info.rcWork;
    Some([r.left as _, r.top as _, (r.right-r.left) as _, (r.bottom-r.top) as _])
}

/// Run after show(), when decorated frame sizes are known. AppKit uses
/// bottom-left coordinates in points across displays with differing scales.
pub(super) fn place_auxiliary(main: &AppWindow, child: &slint::Window, fallback: (f64, f64)) {
    #[cfg(target_os = "macos")]
    if let (Some(owner), Some(panel)) = (appkit_window(main.window()), appkit_window(child)) {
        if let Some(screen) = owner.screen() {
            let area = screen.visibleFrame();
            let frame = owner.frame();
            let size = panel.frame().size;
            let mut point = area.origin;
            point.x = centered(frame.origin.x, frame.size.width, size.width, area.origin.x, area.size.width);
            point.y = centered(frame.origin.y, frame.size.height, size.height, area.origin.y, area.size.height);
            panel.setFrameOrigin(point);
            return;
        }
    }
    let Some((pos, owner, work, scale)) = main.window().with_winit_window(|w| {
        let monitor = w.current_monitor().or_else(|| w.primary_monitor())?;
        let p = monitor.position();
        let s = monitor.size();
        let work = [p.x as f64, p.y as f64, s.width as f64, s.height as f64];
        #[cfg(windows)]
        let work = monitor_work_area(w).unwrap_or(work);
        Some((w.outer_position().ok()?, w.outer_size(), work, w.scale_factor()))
    }).flatten() else { return };
    let size = child.with_winit_window(|w| w.outer_size()).unwrap_or_default();
    let width = if size.width > 0 { size.width as f64 } else { fallback.0 * scale };
    let height = if size.height > 0 { size.height as f64 } else { fallback.1 * scale };
    let [left, top, w, h] = work;
    child.set_position(slint::PhysicalPosition::new(
        centered(pos.x as f64, owner.width as f64, width, left, w) as i32,
        centered(pos.y as f64, owner.height as f64, height, top, h) as i32,
    ));
}

pub(super) fn place_system_info_window(main: &AppWindow, sys: &SystemInfoWindow) {
    let owner = main.window().size().to_logical(main.window().scale_factor());
    let (mw, mh) = main.window().with_winit_window(|w| {
        let m = w.current_monitor()?;
        Some((m.size().width as f64 / m.scale_factor(), m.size().height as f64 / m.scale_factor()))
    }).flatten().unwrap_or((1200., 900.));
    let width = (f64::from(owner.width) * 0.86).min(mw * 0.9).clamp(620., 980.);
    let height = (f64::from(owner.height) * 0.86).min(mh * 0.86).clamp(400., 680.);
    sys.window().set_size(slint::LogicalSize::new(width as f32, height as f32));
    place_auxiliary(main, sys.window(), (width, height));
}

pub(super) fn place_process_window(main: &AppWindow, process: &ProcWindow) {
    place_auxiliary(main, process.window(), (640., 520.));
}

#[cfg(test)]
mod gpu_tests {
    use super::{gpu_detail_rows, gpu_summary};
    use crate::ssh::GpuSample;

    fn sample(
        index: u32,
        utilization: Option<f32>,
        mem_used_mib: Option<u64>,
        mem_total_mib: Option<u64>,
    ) -> GpuSample {
        GpuSample {
            index,
            name: format!("GPU {index}"),
            utilization,
            mem_used_mib,
            mem_total_mib,
        }
    }

    #[test]
    fn summary_uses_max_utilization_and_sums_vram() {
        let gpus = vec![
            sample(0, Some(0.2), Some(1024), Some(8192)),
            sample(1, Some(0.9), Some(2048), Some(8192)),
        ];
        let summary = gpu_summary(&gpus).expect("has gpu data");
        assert!((summary.percent.expect("has utilization") - 0.9).abs() < f32::EPSILON);
        assert_eq!(summary.detail, "3G/16G ×2");
    }

    #[test]
    fn summary_marks_utilization_na_when_every_card_is_na() {
        // A 0% bar would read as "idle"; vGPU/MIG cards must not claim that.
        let gpus = vec![
            sample(0, None, Some(1024), Some(8192)),
            sample(1, None, Some(2048), Some(8192)),
        ];
        let summary = gpu_summary(&gpus).expect("has gpu data");
        assert!(summary.percent.is_none());
        assert_eq!(summary.detail, "3G/16G ×2");
    }

    #[test]
    fn summary_is_hidden_without_gpus() {
        assert!(gpu_summary(&[]).is_none());
    }

    #[test]
    fn detail_rows_keep_vram_when_utilization_is_na() {
        let rows = gpu_detail_rows(&[sample(1, None, Some(4096), Some(81920))]);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].c2.as_str(), "—");
        assert_eq!(rows[0].c3.as_str(), "4G/80G");
    }
}
