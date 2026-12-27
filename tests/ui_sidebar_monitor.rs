//! What the monitor panel shows for a remote desktop (#558).
//!
//! An RDP tab has no CPU, memory or disk figures to report — there is nothing on
//! the far side to ask — so the panel swaps the system rows for the session's own
//! telemetry and drops the disk list. That list is what normally absorbs the
//! panel's slack: with it gone, the two sparklines must not grow into the empty
//! space, which is the kind of layout mistake that still compiles and still
//! paints *something*.
use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};
use slint::platform::WindowAdapter;
use slint::{ModelRc, Rgb8Pixel, VecModel};

const W: usize = 260;
const H: usize = 760;
const HISTORY: usize = W - 63;

slint::slint! {
    import { HoverHint } from "../ui/hover_hint.slint";
    import { ProcRow } from "../ui/proc_window.slint";
    import { Sidebar, DiskInfo } from "../ui/sidebar.slint";
    import { Theme, TerminalMeasure } from "../ui/theme.slint";
    import "../ui/fonts/MaterialIcons-Regular.ttf";

    export component MonitorFixture inherits Window {
        width: 260px;
        in property <length> panel-height: 760px;
        height: root.panel-height;
        background: Theme.card-bg;
        in-out property <int> base-size <=> Theme.ui-base-size;
        in-out property <string> family <=> Theme.ui-font-family;
        in-out property <string> data-choice <=> Theme.data-choice;
        in-out property <string> automatic <=> Theme.system-ui-font;
        out property <string> asian: Theme.asian-family;
        out property <string> data: Theme.data-family;
        out property <length> body: Theme.fs-md;
        out property <length> cell-w: probe.cell-w;
        out property <length> cell-h: probe.cell-h;
        probe := TerminalMeasure {}
        in property <string> resource-title;
        in property <bool> remote-session: false;
        in property <string> resolution;
        in property <string> fps;
        in property <[float]> hist;

        in property <bool> local-shell;
        in property <bool> suppress;
        in property <bool> latency: true;
        in property <bool> panel: true;
        in property <[ProcRow]> top;
        in property <[float]> uploads;
        in-out property <bool> memory;
        in-out property <bool> dragging;
        in-out property <bool> dark <=> Theme.dark;
        out property <string> hovered: HoverHint.label;
        in property <[DiskInfo]> mounts;
        callback reorder(string, int);
        callback open-processes();
        callback open-system();
        Sidebar {
            top-processes: root.top;
            top-by-memory <=> root.memory;
            mount-dragging <=> root.dragging;
            system-info-available: root.top.length > 0;
            proc-available: root.top.length > 0;
            monitor-uptime: root.top.length > 0 ? "5d 18:14" : "";
            load-one: root.top.length > 0 ? "0.32, 0.23, 0.18" : "";
            cpu-percent: 0.22;
            mem-percent: 0.4;
            mem-detail: "6.4G/16G";
            swap-detail: "0/2G";
            ssh-rtt: "87ms";
            rtt-history: root.hist;
            rtt-axis: {high: "105", middle: "93.4", low: "81.4"};
            net-top-axis: {high: "995K", middle: "663K", low: "332K"};
            net-top-upload: root.uploads;
            move-mount(path, n) => { root.reorder(path, n); }
            show-processes => { root.open-processes(); }
            show-system-info => { root.open-system(); }
            local-source: root.local-shell;
            shell-no-latency: root.suppress;
            local-latency: root.latency;
            local-panel: root.panel;

            width: parent.width;
            height: parent.height;
            conn-state: 1;
            connection-state: "rdp 192.168.64.4:3389";
            conn-host: "192.168.64.4";
            resource-title: root.resource-title;
            remote-session: root.remote-session;
            session-resolution: root.resolution;
            session-fps: root.fps;
            net-top-up: "33K";
            net-show-selector: root.top.length > 0;
            net-ifaces: ["enp4s0f1", "eth1"];
            net-selected: "enp4s0f1";
            net-top-down: "121.6K";
            net-top-history: root.hist;
            net-top-label: root.remote-session ? "会话带宽" : "";
            net-bot-up: "30.0 KB/s";
            net-bot-down: "30.8 KB/s";
            net-bot-history: root.hist;
            app-version: "0.8.5";
            disks: root.mounts;
        }
    }
}

struct Backend(std::rc::Rc<MinimalSoftwareWindow>);

impl slint::platform::Platform for Backend {
    fn create_window_adapter(
        &self,
    ) -> Result<std::rc::Rc<dyn slint::platform::WindowAdapter>, slint::PlatformError> {
        Ok(self.0.clone())
    }
}

fn history() -> ModelRc<f32> {
    let values: Vec<f32> = (0..HISTORY)
        .map(|i| ((i as f32 * 0.7).sin() * 0.5 + 0.5).clamp(0.0, 1.0))
        .collect();
    ModelRc::from(std::rc::Rc::new(VecModel::from(values)))
}

fn mount_rows(n: usize) -> ModelRc<DiskInfo> {
    let rows = (0..n).map(|i| DiskInfo {
        path: if i == 0 { "/".into() } else { format!("/data-{i}").into() },
        detail: if i == 0 { "1/2 GiB".into() } else { "12/60 GiB".into() },
        percent: if i == 0 { 0.5 } else { 0.8 },
    }).collect::<Vec<_>>();
    ModelRc::new(VecModel::from(rows))
}

fn fixture(remote: bool) -> (std::rc::Rc<MinimalSoftwareWindow>, MonitorFixture) {
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    slint::platform::set_platform(Box::new(Backend(window.clone()))).unwrap();
    let ui = MonitorFixture::new().unwrap();
    window.set_size(slint::PhysicalSize::new(W as u32, H as u32));
    ui.set_resource_title("远程会话".into());
    ui.set_remote_session(remote);
    ui.set_resolution("1374 × 1040".into());
    ui.set_fps("58 fps".into());
    ui.set_hist(history());
    ui.set_mounts(mount_rows(2));
    (window, ui)
}

fn render(window: &MinimalSoftwareWindow) -> Vec<Rgb8Pixel> {
    let mut pixels = vec![Rgb8Pixel::default(); W * H];
    slint::platform::update_timers_and_animations();
    window.request_redraw();
    window.draw_if_needed(|r| {
        let _ = r.render(&mut pixels, W);
    });
    pixels
}

/// Write a frame for eyeballing; a no-op unless the caller asked for it.
fn save_png(name: &str, pixels: &[Rgb8Pixel]) {
    let Ok(dir) = std::env::var("MEATSHELL_MONITOR_QA_DIR") else {
        return;
    };
    if std::fs::create_dir_all(&dir).is_err() {
        return;
    }
    let mut rgb = Vec::with_capacity(W * H * 3);
    for pixel in pixels {
        rgb.extend_from_slice(&[pixel.r, pixel.g, pixel.b]);
    }
    let _ = image::save_buffer(
        std::path::Path::new(&dir).join(name),
        &rgb,
        W as u32,
        H as u32,
        image::ColorType::Rgb8,
    );
}

/// The panel's own fill, taken as whatever covers most of the area: the window
/// behind it is a different colour, so a corner pixel would call every row
/// "painted" and prove nothing.
fn background(pixels: &[Rgb8Pixel]) -> Rgb8Pixel {
    let mut counts: std::collections::HashMap<(u8, u8, u8), usize> = std::collections::HashMap::new();
    for pixel in pixels {
        *counts.entry((pixel.r, pixel.g, pixel.b)).or_default() += 1;
    }
    let (r, g, b) = counts
        .into_iter()
        .max_by_key(|(_, count)| *count)
        .map(|(color, _)| color)
        .unwrap_or((0, 0, 0));
    Rgb8Pixel { r, g, b }
}

/// Rows that have anything but background on them.
fn inked_rows(pixels: &[Rgb8Pixel]) -> Vec<usize> {
    let background = background(pixels);
    // Skip the card's own border: it paints on every row and would make the
    // whole panel look "inked".
    (0..H)
        .filter(|y| {
            (14..W - 14).any(|x| {
                let p = &pixels[y * W + x];
                p.r != background.r || p.g != background.g || p.b != background.b
            })
        })
        .collect()
}

/// The sparklines are what the slack used to stretch: with the disk list gone,
/// the panel must keep them at their own height and leave the rest empty. A
/// stretched graph is not a crash — it just looks wrong, which is exactly the
/// kind of thing only a rendered check catches.
#[test]
fn a_remote_desktop_panel_leaves_the_slack_empty() {
    let (window, _ui) = fixture(true);
    let pixels = render(&window);
    save_png("monitor-rdp.png", &pixels);

    let rows = inked_rows(&pixels);
    assert!(rows.len() > 40, "the panel painted almost nothing: {rows:?}");
    // The removed local footer leaves the slack below the graphs empty.
    let mut longest = 0;
    let mut run = 0;
    for y in 0..H {
        if rows.contains(&y) {
            run = 0;
        } else {
            run += 1;
            longest = longest.max(run);
        }
    }
    assert!(
        longest >= H / 3,
        "no empty band left on the panel (longest {longest} rows of {H}): the \
         graphs grew into the space the disk list used to take"
    );
}

/// The same panel on an SSH tab keeps its normal rows — this is a smoke test
/// that the fixture still paints a resource panel at all.
#[test]
fn an_ssh_panel_still_has_its_resource_rows() {
    let (window, _ui) = fixture(false);
    let pixels = render(&window);
    save_png("monitor-ssh.png", &pixels);
    assert!(
        inked_rows(&pixels).len() > 40,
        "the resource panel painted almost nothing"
    );
}

#[test]
fn hiding_shell_latency_moves_disk_rows_up_without_hiding_traffic() {
    let (window, ui) = fixture(false);
    ui.set_local_shell(true);
    let disk_bottom = |panel, latency, suppress| {
        ui.set_panel(panel);
        ui.set_latency(latency);
        ui.set_suppress(suppress);
        let pixels = render(&window);
        inked_rows(&pixels).into_iter().filter(|y| *y < H - 60).max().unwrap()
    };
    let full = disk_bottom(true, true, false);
    let compact = disk_bottom(true, true, true);
    let hidden = disk_bottom(false, true, true);
    eprintln!("disk bottom: full {full}, compact {compact}, hidden {hidden}");
    assert!(full >= compact + 72 && compact >= hidden + 52);
    assert_eq!(disk_bottom(true, false, true), disk_bottom(true, false, false));
    assert_eq!(disk_bottom(false, true, false), hidden);
    assert_eq!(disk_bottom(true, true, false), full);
}

#[test]
fn interface_typography_does_not_resize_the_terminal_grid() {
    let (_window, ui) = fixture(false);
    ui.set_automatic("System CJK".into());
    ui.set_family("System CJK".into());
    assert_eq!(ui.get_body(), 13.0);
    assert_eq!(ui.get_data(), ui.get_family());
    let grid = (ui.get_cell_w(), ui.get_cell_h());
    ui.set_family("Custom UI".into());
    ui.set_data_choice("Custom Mono".into());
    ui.set_base_size(16);
    assert_eq!(ui.get_body(), 16.0);
    assert_eq!(ui.get_data().as_str(), "Custom Mono");
    assert_eq!(ui.get_asian().as_str(), "System CJK");
    assert_eq!((ui.get_cell_w(), ui.get_cell_h()), grid);
}

#[test]
fn process_columns_and_mount_drag_in_monitor() {
    use slint::platform::{PointerEventButton, WindowEvent};
    let (window, ui) = fixture(false);
    let rows = ["node", "sshd", "python", "bash"].into_iter().enumerate().map(|(i, name)| ProcRow {
        cpu: format!("{}.0", 40 - 10 * i).into(),
        cpu_frac: 0.4 - i as f32 * 0.1,
        command: name.into(),
        mem_mb: "64M".into(),
        mem: "5.0".into(),
        ..Default::default()
    }).collect::<Vec<_>>();
    ui.set_top(ModelRc::new(VecModel::from(rows)));
    ui.set_mounts(mount_rows(32));
    ui.set_uploads(ModelRc::new(VecModel::from((0..HISTORY)
        .map(|i| if i % 27 == 0 { 0.95 } else { 0.07 }).collect::<Vec<_>>())));
    let moved = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let dst = moved.clone();
    ui.on_reorder(move |path, n| dst.borrow_mut().push((path, n)));
    let pixels = render(&window);
    save_png("monitor-full.png", &pixels);
    ui.set_dark(false);
    let day = render(&window);
    save_png("monitor-day.png", &day);
    // Sample inside the fills, away from text and the antialiased edges.
    // This also locks the row positions to the reference at 100% scale.
    let color = |x: usize, y: usize| {
        let p = day[y * W + x];
        u32::from_be_bytes([0, p.r, p.g, p.b])
    };
    for (x, y, rgb) in [
        (14, 69, 0xf0faff), (65, 141, 0xaddcad), (65, 163, 0xfdd2ae),
        (1, 208, 0x5a96d2), (58, 208, 0xc86450), (252, 235, 0xf5fdff),
        (252, 255, 0xe6f5fa), (53, 233, 0xfad3b0), (95, 233, 0xa9ddaf),
        (130, 500, 0xffffff), (250, 500, 0xcbe4de), (250, 520, 0xc7dfd9),
    ] {
        assert_eq!(color(x, y), rgb, "monitor fill at {x}, {y}");
    }
    let chart_contains = |y: usize, rgb| (y..y+54).any(|r| (54..W-9).any(|x| color(x, r) == rgb));
    assert!(chart_contains(330, 0xbed4be) && chart_contains(330, 0xf9b499));
    assert!(chart_contains(410, 0xc2d8f1));
    let actions = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let events = actions.clone();
    ui.on_open_processes(move || events.borrow_mut().push("processes"));
    let events = actions.clone();
    ui.on_open_system(move || events.borrow_mut().push("system"));
    let button = PointerEventButton::Left;
    let click = |x, y| {
        let position = slint::LogicalPosition::new(x, y);
        window.dispatch_event(WindowEvent::PointerMoved { position });
        window.dispatch_event(WindowEvent::PointerPressed { position, button });
        window.dispatch_event(WindowEvent::PointerReleased { position, button });
    };
    click(43., 216.);
    assert!(ui.get_memory());
    click(93., 216.);
    assert!(!ui.get_memory());
    click(159., 216.);
    for y in [235., 255., 275., 295.] { click(93., y); }
    click(232., 78.);
    assert_eq!(*actions.borrow(), ["processes", "processes", "processes", "processes", "processes", "system"]);
    let position = slint::LogicalPosition::new(50., 607.);
    window.dispatch_event(WindowEvent::PointerMoved { position });
    slint::platform::update_timers_and_animations();
    assert_eq!(ui.get_hovered(), "/data-5");
    window.dispatch_event(WindowEvent::PointerMoved { position });
    window.dispatch_event(WindowEvent::PointerPressed { position, button });
    assert!(ui.get_dragging());
    ui.set_hist(history());
    let position = slint::LogicalPosition::new(position.x, 504.);
    window.dispatch_event(WindowEvent::PointerMoved { position });
    save_png("monitor-drag.png", &render(&window));
    window.dispatch_event(WindowEvent::PointerReleased { position, button });
    assert!(!ui.get_dragging());
    assert_eq!(&*moved.borrow(), &[("/data-5".into(), -5)]);

    // A second docked panel halves the available height. The disk list
    // must remain reachable without turning a drag into a scroll gesture.
    ui.set_panel_height(420.);
    window.set_size(slint::PhysicalSize::new(W as u32, 420));
    let before = render(&window);
    let wheel = |delta_y| window.dispatch_event(WindowEvent::PointerScrolled {
        position: slint::LogicalPosition::new(120., 135.), delta_x: 0., delta_y,
    });
    wheel(-400.);
    let after = render(&window);
    assert!(after[..420 * W] != before[..420 * W]);
    let position = slint::LogicalPosition::new(60., 361.);
    window.dispatch_event(WindowEvent::PointerMoved { position });
    window.dispatch_event(WindowEvent::PointerPressed { position, button });
    assert!(ui.get_dragging());
    window.dispatch_event(WindowEvent::PointerReleased { position, button });
    wheel(400.);
    assert!(render(&window)[..420 * W] == before[..420 * W]);
}
