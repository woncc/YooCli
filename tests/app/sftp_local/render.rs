//! Visual QA for the split (dual-pane) SFTP view: renders the real window with
//! the local browser on the left and the remote listing on the right, and saves
//! the frame to `target/sftp-split-qa.png`.
//!
//! A rendering smoke test catches the mistakes a type check cannot: a pane
//! collapsing to zero width, the local pane painting over the remote one, or
//! the transfer buttons disappearing in a narrow dock.

use super::*;

use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, Rgb8Pixel};
struct Backend(std::rc::Rc<MinimalSoftwareWindow>);

impl slint::platform::Platform for Backend {
    fn create_window_adapter(
        &self,
    ) -> Result<std::rc::Rc<dyn slint::platform::WindowAdapter>, slint::PlatformError> {
        Ok(self.0.clone())
    }
}

fn row(name: &str, is_dir: bool, size: &str, modified: &str) -> SftpEntry {
    SftpEntry {
        name: name.into(),
        full_path: format!("/{name}").into(),
        is_dir,
        size: size.into(),
        size_bytes: 0.0,
        modified: modified.into(),
        modified_ts: 0.0,
        mode: 0,
        file_type: if is_dir { "文件夹".into() } else { "文件".into() },
        permissions: "".into(),
        permissions_mode: 0,
        owner: "".into(),
        group: "".into(),
        selected: false,
    }
}

fn terminal(
    dual: bool,
    local_entries: Vec<SftpEntry>,
    remote_entries: Vec<SftpEntry>,
    panel_width: f32,
    local_pane_width: f32,
) -> TerminalState {
    TerminalState {
        disconnected_at: Default::default(),
        id: "t1".into(),
        ssh: true,
        status: "connected".into(),
        spans: ModelRc::from(Rc::new(VecModel::default())),
        cursor_row: 0,
        cursor_col: 0,
        rows_used: 0,
        scroll_max: 0,
        scroll_offset: 0,
        is_alt_screen: false,
        mouse_tracked: false,
        hint_items: ModelRc::from(Rc::new(VecModel::default())),
        hint_row: -1,
        hint_col: 0,
        auth_prompt: false,
        find_matches: ModelRc::from(Rc::new(VecModel::default())),
        find_current: Default::default(),
        selection: ModelRc::from(Rc::new(VecModel::default())),
        sftp_path: "/home/me".into(),
        sftp_entries: ModelRc::from(Rc::new(VecModel::from(remote_entries))),
        sftp_all_entries: ModelRc::from(Rc::new(VecModel::<SftpEntry>::default())),
        sftp_filter: "".into(),
        sftp_navigation_errors: 0,
        sftp_status: "/home/me".into(),
        sftp_notice: Default::default(),
        sftp_activity: Default::default(),
        sftp_busy: false,
        sftp_loading: false,
        sftp_tree_nodes: ModelRc::from(Rc::new(VecModel::default())),
        sftp_selected_count: 0,
        sftp_sort_key: "".into(),
        sftp_sort_dir: 0,
        sftp_available: true,
        sftp_bookmarks: ModelRc::from(Rc::new(VecModel::default())),
        sftp_recent: ModelRc::from(Rc::new(VecModel::default())),
        sftp_bookmarked: false,
        sftp_dual: dual,
        sftp_local_path: "C:\\Users\\me\\work".into(),
        sftp_local_entries: ModelRc::from(Rc::new(VecModel::from(local_entries))),
        sftp_local_status: "C:\\Users\\me\\work".into(),
        sftp_local_loading: false,
        sftp_local_selected_count: 0,
        sftp_local_pane_width: local_pane_width,
        sftp_local_quick_places: ModelRc::from(Rc::new(VecModel::default())),
        sftp_local_drive_places: ModelRc::from(Rc::new(VecModel::default())),
        sftp_local_bookmarks: ModelRc::from(Rc::new(VecModel::default())),
        sftp_local_recent: ModelRc::from(Rc::new(VecModel::default())),
        sftp_local_bookmarked: false,
        sftp_local_show_hidden: false,
        sftp_local_sort_key: "".into(),
        sftp_local_sort_dir: 0,
        sftp_local_filter: "".into(),
        sftp_local_all_entries: ModelRc::from(Rc::new(VecModel::default())),
        sftp_suggest: empty_suggestions(),
        sftp_local_suggest: empty_suggestions(),
        picker_open: false,
        picker_path: "/".into(),
        picker_entries: ModelRc::from(Rc::new(VecModel::default())),
        picker_loading: false,
        picker_message: "".into(),
        picker_insert: "".into(),
        picker_insert_sequence: 0,
        font_size: 0,
        tunnels: ModelRc::from(Rc::new(VecModel::default())),
        sftp_collapsed: false,
        sftp_panel_height: 300.0,
        sftp_panel_width: panel_width,
        sftp_saved_height: 300.0,
    }
}

fn tab(id: &str) -> TabInfo {
    TabInfo {
        id: id.into(),
        title: "host".into(),
        title_len: 4,
        kind: "terminal".into(),
        notice: 0,
        disconnected: false,
        connected: true,
        local: false,
    }
}

/// Build the real window showing the split view with a few local and remote
/// rows, sized as requested. Returns the component (so callbacks can be wired)
/// and the software-renderer window (so pointer events can be dispatched).
fn build_ui(
    dual: bool,
    panel_width: f32,
    local_pane_width: f32,
    window_width: u32,
    window_height: u32,
    dock: &str,
) -> (AppWindow, Rc<MinimalSoftwareWindow>) {
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    slint::platform::set_platform(Box::new(Backend(window.clone()))).unwrap();
    let ui = AppWindow::new().unwrap();

    ui.set_terminals(ModelRc::from(Rc::new(VecModel::from(vec![terminal(
        dual,
        vec![
            row("src", true, "", "2026-10-27 10:00"),
            row("notes.txt", false, "1.2 KB", "2026-10-26 22:15"),
            row("build.log", false, "12.4 KB", "2026-10-27 09:58"),
        ],
        vec![
            row("www", true, "", "2026-10-20 08:00"),
            row("nginx.conf", false, "2.8 KB", "2026-10-19 17:42"),
        ],
        panel_width,
        local_pane_width,
    )]))));
    ui.set_tabs(ModelRc::from(Rc::new(VecModel::from(vec![tab("t1")]))));
    ui.set_panes(ModelRc::from(Rc::new(VecModel::from(vec![PaneInfo {
        picker: false,
        id: 0,
        x: 0.0,
        y: 0.0,
        w: window_width as f32,
        h: window_height as f32,
        active_id: "t1".into(),
        focused: true,
        reserve_right: 0.0,
        tabs: ModelRc::from(Rc::new(VecModel::from(vec![tab("t1")]))),
    }]))));
    ui.set_active_tab_id("t1".into());
    // The Rust dock engine normally owns this central rect; give it the whole
    // window so the panel is not clipped by a stale default width.
    ui.set_dock_central_x(0.0);
    ui.set_dock_central_y(0.0);
    ui.set_dock_central_w(window_width as f32);
    ui.set_dock_central_h(window_height as f32);
    // The engine also insets the central card (#560); the pane above already
    // spans the whole window, so keep the card flush with it.
    ui.set_central_inset_left(0.0);
    ui.set_central_inset_top(0.0);
    ui.set_central_inset_right(0.0);
    ui.set_central_inset_bottom(0.0);
    ui.set_sftp_dock(dock.into());
    ui.set_sftp_panel_height(300.0);
    ui.set_sftp_panel_width(panel_width);
    ui.show().unwrap();
    window.set_size(slint::PhysicalSize::new(window_width, window_height));
    (ui, window)
}

fn render_frame(window: &MinimalSoftwareWindow, width: u32, height: u32) -> Vec<Rgb8Pixel> {
    let mut pixels = vec![Rgb8Pixel::default(); (width * height) as usize];
    window.request_redraw();
    assert!(window.draw_if_needed(|renderer| {
        renderer.render(&mut pixels, width as usize);
    }));
    pixels
}

fn render_split_view(
    dual: bool,
    panel_width: f32,
    local_pane_width: f32,
    window_width: u32,
    window_height: u32,
    dock: &str,
    shot: &str,
) -> Vec<Rgb8Pixel> {
    let (_ui, window) = build_ui(
        dual,
        panel_width,
        local_pane_width,
        window_width,
        window_height,
        dock,
    );
    let width = window_width;
    let height = window_height;
    let pixels = render_frame(&window, width, height);
    let bytes: Vec<u8> = pixels.iter().flat_map(|p| [p.r, p.g, p.b]).collect();
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(shot);
    image::save_buffer(path, &bytes, width, height, image::ColorType::Rgb8).unwrap();
    pixels
}

#[test]
fn split_view_renders_both_panes() {
    std::thread::spawn(|| {
        let pixels = render_split_view(
            true,
            300.0,
            300.0,
            1100,
            800,
            "bottom",
            "target/sftp-split-qa.png",
        );
        // Both halves must paint content: the local pane's status bar and rows
        // on the left, the remote column header and rows on the right.
        let width = 1100usize;
        let left = pixels
            .iter()
            .enumerate()
            .filter(|(i, p)| i % width < 290 && p.r > 0)
            .count();
        let right = pixels
            .iter()
            .enumerate()
            .filter(|(i, p)| i % width > 320 && p.r > 0)
            .count();
        assert!(left > 50, "local pane painted almost nothing ({left})");
        assert!(right > 50, "remote pane painted almost nothing ({right})");
    })
    .join()
    .unwrap();
}

#[test]
fn split_view_defaults_to_an_even_split() {
    // No dragged width (0) → the divider sits in the middle of the panel, and
    // the geometry Rust uses for OS-drop hit testing agrees with it.
    std::thread::spawn(|| {
        let pixels = render_split_view(
            true,
            300.0,
            0.0,
            1100,
            800,
            "bottom",
            "target/sftp-split-half-qa.png",
        );
        let width = 1100usize;
        let is_border = |pixel: Rgb8Pixel| {
            pixel.r.abs_diff(58) < 8 && pixel.g.abs_diff(61) < 8 && pixel.b.abs_diff(70) < 8
        };
        let mut best = (0usize, 0usize);
        for x in 120..980 {
            let count = (520..780).filter(|&y| is_border(pixels[y * width + x])).count();
            if count > best.1 {
                best = (x, count);
            }
        }
        assert!(best.1 > 120, "split divider not found (best {best:?})");
        assert!(
            (best.0 as i32 - 550).abs() <= 8,
            "divider at x={} should be in the middle (550)",
            best.0
        );
    })
    .join()
    .unwrap();
}

#[test]
fn split_view_honours_the_remembered_ratio() {
    // A divider share saved from a previous session (#532) must place the
    // divider and the OS-drop hit test at the same x.
    std::thread::spawn(|| {
        let (ui, window) = build_ui(true, 300.0, 0.0, 1100, 800, "bottom");
        ui.set_sftp_local_split(0.3);
        let pixels = render_frame(&window, 1100, 800);
        let width = 1100usize;
        let is_border = |pixel: Rgb8Pixel| {
            pixel.r.abs_diff(58) < 8 && pixel.g.abs_diff(61) < 8 && pixel.b.abs_diff(70) < 8
        };
        let mut best = (0usize, 0usize);
        for x in 120..980 {
            let count = (520..780).filter(|&y| is_border(pixels[y * width + x])).count();
            if count > best.1 {
                best = (x, count);
            }
        }
        assert!(best.1 > 120, "split divider not found (best {best:?})");
        assert!(
            (best.0 as i32 - 330).abs() <= 8,
            "divider at x={} should honour a 30% share (330)",
            best.0
        );
        let (_, rect) = active_sftp_local_pane_rect(&ui).expect("local half");
        ui.set_hide_connection_line(true);
        let (_, bottom) = active_sftp_local_pane_rect(&ui).unwrap();
        assert_eq!((bottom.y, bottom.h), (rect.y, rect.h));
        ui.set_sftp_dock("left".into());
        let (_, expanded) = active_sftp_local_pane_rect(&ui).unwrap();
        ui.set_hide_connection_line(false);
        let (_, normal) = active_sftp_local_pane_rect(&ui).unwrap();
        assert_eq!(expanded.y, normal.y - 24.);
        assert_eq!(expanded.h, normal.h + 24.);
        assert!(
            (rect.w - 330.0).abs() <= 8.0,
            "hit-test width {} should match the 30% share",
            rect.w
        );
    })
    .join()
    .unwrap();
}

#[test]
fn local_places_are_mirrored_into_tabs() {
    // The bookmarks / recent lists are machine-wide AppWindow properties; every
    // tab keeps a copy for its menu, and the star follows the folder it shows.
    std::thread::spawn(|| {
        let (ui, _window) = build_ui(true, 300.0, 0.0, 1100, 800, "bottom");
        let folder = SharedString::from("C:\\Users\\me\\work");
        ui.set_local_bookmarks(ModelRc::from(Rc::new(VecModel::from(vec![folder.clone()]))));
        ui.set_local_recent(ModelRc::from(Rc::new(VecModel::from(vec![folder]))));
        publish_local_places(&ui);

        let terminals = ui.get_terminals();
        let model = terminals
            .as_any()
            .downcast_ref::<VecModel<TerminalState>>()
            .expect("terminals model");
        let row = model.row_data(0).expect("tab");
        assert_eq!(row.sftp_local_bookmarks.row_count(), 1);
        assert_eq!(row.sftp_local_recent.row_count(), 1);
        // The harness tab is showing that same folder, so the star lights up.
        #[cfg(windows)]
        assert!(row.sftp_local_bookmarked, "the current folder is bookmarked");
    })
    .join()
    .unwrap();
}

#[test]
fn split_view_survives_a_side_dock() {
    // A side-docked panel hides the tree and uses the compact toolbar; the two
    // panes still have to appear side by side.
    std::thread::spawn(|| {
        let pixels = render_split_view(
            true,
            520.0,
            260.0,
            1400,
            800,
            "right",
            "target/sftp-split-side-qa.png",
        );
        let width = 1400usize;
        // Panel occupies the right 520px: local pane on its left, remote right.
        let local = pixels
            .iter()
            .enumerate()
            .filter(|(i, p)| {
                let x = i % width;
                (940..1000).contains(&x) && p.r > 0
            })
            .count();
        let remote = pixels
            .iter()
            .enumerate()
            .filter(|(i, p)| {
                let x = i % width;
                (1020..1380).contains(&x) && p.r > 0
            })
            .count();
        assert!(local > 50, "local pane missing in a side dock ({local})");
        assert!(remote > 50, "remote pane missing in a side dock ({remote})");
    })
    .join()
    .unwrap();
}

#[test]
fn split_view_uses_the_single_row_toolbar_in_a_side_dock() {
    // The remote path bar lives in the right pane now, so the split view keeps
    // one 34px toolbar row even when the dock is narrower than the 560px
    // compact threshold. Rust's drop rect must mirror that: it used to assume
    // the 62px two-row toolbar and started the local half 28px too low in a
    // narrow side dock. Comparing a narrow and a wide dock avoids hard-coding
    // the window chrome (the custom title bar differs per platform).
    let pane_top = |panel_width: f32| {
        std::thread::spawn(move || {
            let (ui, _window) = build_ui(true, panel_width, 260.0, 1400, 800, "right");
            let (_tab, rect) =
                active_sftp_local_pane_rect(&ui).expect("split view should expose the local half");
            rect.y
        })
        .join()
        .unwrap()
    };
    let narrow = pane_top(520.0);
    let wide = pane_top(900.0);
    assert!(
        (narrow - wide).abs() <= 0.5,
        "local half starts at {narrow} in a 520px dock but {wide} in a 900px dock; \
         the split view must use the same single-row toolbar in both"
    );
}

#[test]
fn os_drop_hit_test_matches_the_visible_split() {
    // The OS drop handler routes a file to the local half by geometry; it must
    // agree with the pane the user actually sees (even split by default).
    std::thread::spawn(|| {
        let (ui, _window) = build_ui(true, 300.0, 0.0, 1100, 800, "bottom");
        let (tab, rect) =
            active_sftp_local_pane_rect(&ui).expect("split view should expose the local half");
        assert_eq!(tab, "t1");
        assert!(
            (rect.w - 550.0).abs() <= 8.0,
            "even split: local half is {}px, expected ~550",
            rect.w
        );
        let inside = rect.y + 40.0;
        assert!(
            sftp_local_pane_hit(&ui, rect.x + 40.0, inside).is_some(),
            "left half must accept a local copy drop"
        );
        assert!(
            sftp_local_pane_hit(&ui, rect.x + rect.w + 80.0, inside).is_none(),
            "right half must fall through to the upload path"
        );
        assert!(
            sftp_local_pane_hit(&ui, rect.x + 40.0, rect.y - 40.0).is_none(),
            "the toolbar is not a drop target"
        );
    })
    .join()
    .unwrap();
}

#[test]
fn remote_filter_narrows_the_right_listing() {
    // The remote filter box writes through `sftp-set-filter` into the tab; the
    // full listing stays in `sftp-all-entries`, so clearing the text restores
    // every row without another SFTP round trip.
    std::thread::spawn(|| {
        let (ui, window) = build_ui(true, 300.0, 300.0, 1100, 800, "bottom");
        {
            let terminals = ui.get_terminals();
            let model = terminals
                .as_any()
                .downcast_ref::<VecModel<TerminalState>>()
                .expect("terminals model");
            let mut t = model.row_data(0).expect("tab");
            let all = vec![
                row("src", true, "", "2026-10-27 10:00"),
                row("notes.txt", false, "1.2 KB", "2026-10-26 22:15"),
                row("nginx.conf", false, "2.8 KB", "2026-10-19 17:42"),
            ];
            t.sftp_all_entries = ModelRc::from(Rc::new(VecModel::from(all.clone())));
            t.sftp_entries = ModelRc::from(Rc::new(VecModel::from(all)));
            model.set_row_data(0, t);
        }

        let names = |ui: &AppWindow| -> Vec<String> {
            let terminals = ui.get_terminals();
            let model = terminals
                .as_any()
                .downcast_ref::<VecModel<TerminalState>>()
                .expect("terminals model");
            let t = model.row_data(0).expect("tab");
            (0..t.sftp_entries.row_count())
                .filter_map(|i| t.sftp_entries.row_data(i))
                .map(|entry| entry.name.to_string())
                .collect()
        };

        // Case-insensitive substring, with the folder-first order preserved.
        set_remote_filter(&ui, "t1", "NGINX");
        assert_eq!(names(&ui), ["nginx.conf"]);
        // Visual QA: the right filter box shows the text, the listing shrinks.
        let pixels = render_frame(&window, 1100, 800);
        let bytes: Vec<u8> = pixels.iter().flat_map(|p| [p.r, p.g, p.b]).collect();
        image::save_buffer(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/sftp-filter-qa.png"),
            &bytes,
            1100,
            800,
            image::ColorType::Rgb8,
        )
        .unwrap();
        let terminals = ui.get_terminals();
        let model = terminals.as_any().downcast_ref::<VecModel<TerminalState>>().unwrap();
        assert_eq!(model.row_data(0).unwrap().sftp_filter.as_str(), "NGINX");

        // Clearing the filter brings the whole listing back.
        set_remote_filter(&ui, "t1", "");
        assert_eq!(names(&ui), ["src", "nginx.conf", "notes.txt"]);
        assert!(names(&ui).len() == 3);

        // A filter that matches nothing leaves an empty list, not everything.
        set_remote_filter(&ui, "t1", "zzz");
        assert!(names(&ui).is_empty());
    })
    .join()
    .unwrap();
}

#[test]
fn path_completion_popup_renders_under_the_remote_path_bar() {
    // The popup is driven by the tab's suggestion cache: focus the remote path
    // field, type a character, and the rows Rust would have produced are shown
    // below the field. The callback itself is not wired in this harness.
    std::thread::spawn(|| {
        let (ui, window) = build_ui(true, 300.0, 300.0, 1100, 800, "bottom");
        {
            let terminals = ui.get_terminals();
            let model = terminals
                .as_any()
                .downcast_ref::<VecModel<TerminalState>>()
                .expect("terminals model");
            let mut t = model.row_data(0).expect("tab");
            t.sftp_suggest = SftpPathSuggestions {
                dir: "/home/".into(),
                prefix: "/home/".into(),
                sep: "/".into(),
                fragment: "".into(),
                names: ModelRc::from(Rc::new(VecModel::from(vec![
                    SharedString::from("alice"),
                    SharedString::from("bob"),
                ]))),
                entries: ModelRc::from(Rc::new(VecModel::from(vec![
                    SftpPathSuggestion {
                        name: "alice".into(),
                        path: "/home/alice/".into(),
                    },
                    SftpPathSuggestion {
                        name: "bob".into(),
                        path: "/home/bob/".into(),
                    },
                ]))),
            };
            model.set_row_data(0, t);
        }
        render_frame(&window, 1100, 800);
        // Click the remote path field (300px local pane + divider, field spans
        // the rest of the 1100px panel at the top of the split view).
        press(&window, 500.0, 587.0);
        release(&window, 500.0, 587.0);
        window.dispatch_event(WindowEvent::KeyPressed {
            text: "x".into(),
        });
        let pixels = render_frame(&window, 1100, 800);
        let bytes: Vec<u8> = pixels.iter().flat_map(|p| [p.r, p.g, p.b]).collect();
        image::save_buffer(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/sftp-complete-qa.png"),
            &bytes,
            1100,
            800,
            image::ColorType::Rgb8,
        )
        .unwrap();
        // Two folder glyphs are accent-coloured; the file rows below sit behind
        // the popup, so any accent pixels in this band belong to the popup.
        let accent = (610..680)
            .flat_map(|y| (335..560).map(move |x| (x, y)))
            .filter(|(x, y)| is_accent(pixels[y * 1100 + x]))
            .count();
        assert!(
            accent > 20,
            "path completion popup painted almost no folder icons ({accent})"
        );

        // Clicking a row navigates to the completed path.
        let picked = Rc::new(RefCell::new(Vec::<String>::new()));
        {
            let picked = picked.clone();
            ui.on_sftp_navigate(move |_tab: SharedString, path: SharedString| {
                picked.borrow_mut().push(path.to_string());
            });
        }
        press(&window, 400.0, 639.0);
        release(&window, 400.0, 639.0);
        assert_eq!(picked.borrow().as_slice(), ["/home/bob/"]);

        // The caret sits at the end of the completed path: typing appends, so
        // Enter navigates to "/home/bob/x" (not "/home/bobx/").
        window.dispatch_event(WindowEvent::KeyPressed {
            text: "x".into(),
        });
        window.dispatch_event(WindowEvent::KeyPressed {
            text: Key::Escape.into(),
        });
        window.dispatch_event(WindowEvent::KeyPressed {
            text: Key::Return.into(),
        });
        assert_eq!(
            picked.borrow().as_slice(),
            ["/home/bob/", "/home/bob/x"],
            "the caret should be at the end of a completed path"
        );

        // A failed request restores the last successful listing, even when
        // the backing path did not change and there is no new listing event.
        let model = ui.get_terminals();
        let mut tab = model.row_data(0).unwrap();
        window.dispatch_event(WindowEvent::KeyReleased { text: Key::Return.into() });
        tab.sftp_navigation_errors += 1;
        model.set_row_data(0, tab);
        // First update the repeated terminal delegate, then run its change handlers.
        for _ in 0..2 {
            render_frame(&window, 1100, 800);
            slint::platform::update_timers_and_animations();
        }
        press(&window, 500.0, 587.0);
        release(&window, 500.0, 587.0);
        window.dispatch_event(WindowEvent::KeyPressed { text: Key::Return.into() });
        assert_eq!(picked.borrow().len(), 3);
        assert_eq!(picked.borrow().last().unwrap(), "/home/me");
    })
    .join()
    .unwrap();
}

#[test]
fn path_completion_popup_works_in_the_local_pane() {
    std::thread::spawn(|| {
        let (ui, window) = build_ui(true, 300.0, 300.0, 1100, 800, "bottom");
        {
            let terminals = ui.get_terminals();
            let model = terminals
                .as_any()
                .downcast_ref::<VecModel<TerminalState>>()
                .expect("terminals model");
            let mut t = model.row_data(0).expect("tab");
            t.sftp_local_suggest = SftpPathSuggestions {
                dir: "C:\\Users\\me\\".into(),
                prefix: "C:\\Users\\me\\".into(),
                sep: "\\".into(),
                fragment: "".into(),
                names: ModelRc::from(Rc::new(VecModel::from(vec![
                    SharedString::from("Downloads"),
                    SharedString::from("docs"),
                ]))),
                entries: ModelRc::from(Rc::new(VecModel::from(vec![
                    SftpPathSuggestion {
                        name: "Downloads".into(),
                        path: "C:\\Users\\me\\Downloads\\".into(),
                    },
                    SftpPathSuggestion {
                        name: "docs".into(),
                        path: "C:\\Users\\me\\docs\\".into(),
                    },
                ]))),
            };
            model.set_row_data(0, t);
        }
        render_frame(&window, 1100, 800);
        // Focus the local pane's path field and type: the popup opens with the
        // rows Rust would have produced.
        press(&window, 120.0, 587.0);
        release(&window, 120.0, 587.0);
        window.dispatch_event(WindowEvent::KeyPressed {
            text: "x".into(),
        });
        let pixels = render_frame(&window, 1100, 800);
        let bytes: Vec<u8> = pixels.iter().flat_map(|p| [p.r, p.g, p.b]).collect();
        image::save_buffer(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("target/sftp-complete-local-qa.png"),
            &bytes,
            1100,
            800,
            image::ColorType::Rgb8,
        )
        .unwrap();
        let accent = (610..680)
            .flat_map(|y| (20..280).map(move |x| (x, y)))
            .filter(|(x, y)| is_accent(pixels[y * 1100 + x]))
            .count();
        assert!(
            accent > 20,
            "local path completion popup painted almost no folder icons ({accent})"
        );

        // Picking a row completes the field and puts the caret at the end, so
        // typing continues after the completed folder.
        let picked = Rc::new(RefCell::new(Vec::<String>::new()));
        {
            let picked = picked.clone();
            ui.on_sftp_local_navigate(move |_tab: SharedString, path: SharedString| {
                picked.borrow_mut().push(path.to_string());
            });
        }
        press(&window, 100.0, 639.0);
        release(&window, 100.0, 639.0);
        assert_eq!(picked.borrow().as_slice(), ["C:\\Users\\me\\docs\\"]);
        window.dispatch_event(WindowEvent::KeyPressed {
            text: "x".into(),
        });
        window.dispatch_event(WindowEvent::KeyPressed {
            text: Key::Escape.into(),
        });
        window.dispatch_event(WindowEvent::KeyPressed {
            text: Key::Return.into(),
        });
        assert_eq!(
            picked.borrow().as_slice(),
            ["C:\\Users\\me\\docs\\", "C:\\Users\\me\\docs\\x"],
            "the local caret should be at the end of a completed path"
        );
    })
    .join()
    .unwrap();
}

#[test]
fn remote_peek_fills_the_suggestion_cache() {
    // One SFTP peek answers the fragment typed since it was requested; a late
    // listing for another folder is dropped.
    std::thread::spawn(|| {
        let (ui, _window) = build_ui(true, 300.0, 300.0, 1100, 800, "bottom");
        let terminals = ui.get_terminals();
        let model = terminals
            .as_any()
            .downcast_ref::<VecModel<TerminalState>>()
            .expect("terminals model");
        let mut t = model.row_data(0).expect("tab");
        t.sftp_suggest = SftpPathSuggestions {
            dir: "/home/".into(),
            prefix: "/home/".into(),
            sep: "/".into(),
            fragment: "u".into(),
            names: ModelRc::from(Rc::new(VecModel::default())),
            entries: ModelRc::from(Rc::new(VecModel::default())),
        };
        apply_remote_peek(
            &mut t,
            "/home/",
            &[
                "var".to_string(),
                "usr".to_string(),
                "bob".to_string(),
            ],
        );
        let paths = |t: &TerminalState| -> Vec<String> {
            (0..t.sftp_suggest.entries.row_count())
                .filter_map(|i| t.sftp_suggest.entries.row_data(i))
                .map(|s| s.path.to_string())
                .collect()
        };
        assert_eq!(paths(&t), ["/home/usr/"]);
        apply_remote_peek(&mut t, "/tmp/", &["tmp".to_string()]);
        assert_eq!(paths(&t), ["/home/usr/"], "stale listing must be dropped");
    })
    .join()
    .unwrap();
}

#[test]
fn local_peek_fills_the_local_suggestion_cache() {
    std::thread::spawn(|| {
        let (ui, _window) = build_ui(true, 300.0, 300.0, 1100, 800, "bottom");
        let terminals = ui.get_terminals();
        let model = terminals
            .as_any()
            .downcast_ref::<VecModel<TerminalState>>()
            .expect("terminals model");
        let mut t = model.row_data(0).expect("tab");
        t.sftp_local_suggest = SftpPathSuggestions {
            dir: "/home/me/".into(),
            prefix: "/home/me/".into(),
            sep: "/".into(),
            fragment: "Do".into(),
            names: ModelRc::from(Rc::new(VecModel::default())),
            entries: ModelRc::from(Rc::new(VecModel::default())),
        };
        apply_local_peek(
            &mut t,
            "/home/me/",
            &["docs".to_string(), "Downloads".to_string()],
        );
        let paths = |t: &TerminalState| -> Vec<String> {
            (0..t.sftp_local_suggest.entries.row_count())
                .filter_map(|i| t.sftp_local_suggest.entries.row_data(i))
                .map(|s| s.path.to_string())
                .collect()
        };
        assert_eq!(paths(&t), ["/home/me/docs/", "/home/me/Downloads/"]);
        apply_local_peek(&mut t, "/tmp/", &["tmp".to_string()]);
        assert_eq!(
            paths(&t),
            ["/home/me/docs/", "/home/me/Downloads/"],
            "stale listing must be dropped"
        );
    })
    .join()
    .unwrap();
}

#[test]
fn classic_view_still_renders_without_the_local_pane() {
    std::thread::spawn(|| {
        let (ui, window) = build_ui(false, 700.0, 0.0, 700, 700, "bottom");
        let pixels = render_frame(&window, 700, 700);
        assert!(pixels.iter().any(|p| p.r > 0));
        // Without the split view there is no local half to drop onto.
        assert!(active_sftp_local_pane_rect(&ui).is_none());
    })
    .join()
    .unwrap();
}

// ---------------------------------------------------------------------------
// Split-view drag & drop
// ---------------------------------------------------------------------------

/// `Theme.accent` (#4a90e2): folder icons and active toolbar buttons.
fn is_accent(pixel: Rgb8Pixel) -> bool {
    pixel.r.abs_diff(74) < 20 && pixel.g.abs_diff(144) < 20 && pixel.b.abs_diff(226) < 20
}

/// Bands of consecutive rows that contain an accent pixel in `x0..x1`.
/// Folder icons are accent-coloured, so this finds the rows in a pane without
/// hard-coding the layout heights.
fn accent_bands(
    pixels: &[Rgb8Pixel],
    width: usize,
    x0: usize,
    x1: usize,
    y0: usize,
    y1: usize,
) -> Vec<(usize, usize)> {
    let mut bands: Vec<(usize, usize)> = Vec::new();
    for y in y0..y1 {
        if (x0..x1).any(|x| is_accent(pixels[y * width + x])) {
            match bands.last_mut() {
                Some((_, end)) if y <= *end + 2 => *end = y,
                _ => bands.push((y, y)),
            }
        }
    }
    bands
}

fn press(window: &MinimalSoftwareWindow, x: f32, y: f32) {
    window.dispatch_event(WindowEvent::PointerPressed {
        position: LogicalPosition::new(x, y),
        button: PointerEventButton::Left,
    });
}

fn move_to(window: &MinimalSoftwareWindow, x: f32, y: f32) {
    window.dispatch_event(WindowEvent::PointerMoved {
        position: LogicalPosition::new(x, y),
    });
}

fn release(window: &MinimalSoftwareWindow, x: f32, y: f32) {
    window.dispatch_event(WindowEvent::PointerReleased {
        position: LogicalPosition::new(x, y),
        button: PointerEventButton::Left,
    });
}

#[test]
fn dragging_a_row_onto_the_other_pane_transfers_it() {
    std::thread::spawn(|| {
        let (ui, window) = build_ui(true, 300.0, 300.0, 1100, 800, "bottom");
        let uploads = Rc::new(RefCell::new(Vec::<String>::new()));
        let downloads = Rc::new(RefCell::new(Vec::<String>::new()));
        {
            let uploads = uploads.clone();
            ui.on_sftp_local_upload(move |tab: SharedString, path: SharedString| {
                uploads.borrow_mut().push(format!("{tab}|{path}"));
            });
        }
        {
            let downloads = downloads.clone();
            ui.on_sftp_download_to_local(move |tab: SharedString, path: SharedString| {
                downloads.borrow_mut().push(format!("{tab}|{path}"));
            });
        }

        let frame = render_frame(&window, 1100, 800);
        // Local rows: folder icon at pane x 30..50 (the toolbar's "Files" tab is
        // accent too, but sits above the rows — hence the last band).
        let local_bands = accent_bands(&frame, 1100, 30, 50, 500, 800);
        // Remote rows: local half 300px + 5px divider + checkbox/icon chrome.
        let remote_bands = accent_bands(&frame, 1100, 334, 356, 400, 800);
        let local_y = local_bands
            .last()
            .map(|(start, _)| *start as f32 + 6.0)
            .expect("no local folder row");
        let remote_y = remote_bands
            .last()
            .map(|(start, _)| *start as f32 + 6.0)
            .expect("no remote folder row");

        // Local → remote: drop on the right half uploads the dragged folder.
        press(&window, 40.0, local_y);
        move_to(&window, 130.0, local_y);
        move_to(&window, 700.0, local_y);
        assert_eq!(uploads.borrow().len(), 0, "transfer must wait for the drop");
        // Visual: the drag ghost and the highlighted drop pane while hovering.
        let hovering = render_frame(&window, 1100, 800);
        let bytes: Vec<u8> = hovering.iter().flat_map(|p| [p.r, p.g, p.b]).collect();
        image::save_buffer(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/sftp-drag-qa.png"),
            &bytes,
            1100,
            800,
            image::ColorType::Rgb8,
        )
        .unwrap();
        release(&window, 700.0, local_y);
        assert_eq!(
            uploads.borrow().as_slice(),
            ["t1|/src"],
            "dragging a local row onto the remote pane must upload it"
        );
        assert!(downloads.borrow().is_empty());

        // Remote → local: drop on the left half downloads.
        press(&window, 340.0, remote_y);
        move_to(&window, 260.0, remote_y);
        move_to(&window, 120.0, remote_y);
        release(&window, 120.0, remote_y);
        assert_eq!(
            downloads.borrow().as_slice(),
            ["t1|/www"],
            "dragging a remote row onto the local pane must download it"
        );
        assert_eq!(uploads.borrow().len(), 1);

        // Dropping back on the same pane transfers nothing.
        press(&window, 40.0, local_y);
        move_to(&window, 200.0, local_y);
        release(&window, 200.0, local_y);
        assert_eq!(uploads.borrow().len(), 1, "same-pane drop must be a no-op");
        assert_eq!(downloads.borrow().len(), 1);
    })
    .join()
    .unwrap();
}

#[test]
fn dragging_a_checked_row_drags_the_whole_checked_set() {
    std::thread::spawn(|| {
        let (ui, window) = build_ui(true, 300.0, 300.0, 1100, 800, "bottom");
        let uploads = Rc::new(RefCell::new(Vec::<String>::new()));
        let bulk = Rc::new(RefCell::new(Vec::<usize>::new()));
        {
            let uploads = uploads.clone();
            ui.on_sftp_local_upload(move |_tab: SharedString, path: SharedString| {
                uploads.borrow_mut().push(path.to_string());
            });
        }
        {
            let bulk = bulk.clone();
            ui.on_sftp_local_upload_selected(move |_tab: SharedString| {
                bulk.borrow_mut().push(1);
            });
        }
        // Two checked local rows: the row we drag is one of several checked
        // items, so the whole set must travel.
        {
            let terminals = ui.get_terminals();
            let model = terminals
                .as_any()
                .downcast_ref::<VecModel<TerminalState>>()
                .unwrap();
            let mut row = model.row_data(0).unwrap();
            let entries = row
                .sftp_local_entries
                .as_any()
                .downcast_ref::<VecModel<SftpEntry>>()
                .unwrap();
            for i in 0..entries.row_count() {
                let mut entry = entries.row_data(i).unwrap();
                entry.selected = true;
                entries.set_row_data(i, entry);
            }
            row.sftp_local_selected_count = entries.row_count() as i32;
            model.set_row_data(0, row);
        }
        let frame = render_frame(&window, 1100, 800);
        let bands = accent_bands(&frame, 1100, 30, 50, 500, 800);
        let row_y = bands
            .last()
            .map(|(start, _)| *start as f32 + 6.0)
            .expect("no local folder row");

        press(&window, 40.0, row_y);
        move_to(&window, 130.0, row_y);
        move_to(&window, 700.0, row_y);
        release(&window, 700.0, row_y);
        assert_eq!(
            bulk.borrow().len(),
            1,
            "a checked row drags the whole checked set"
        );
        assert!(uploads.borrow().is_empty(), "single-item upload must not run");
    })
    .join()
    .unwrap();
}

// ---------------------------------------------------------------------------
// Wheel scrolling in the remote file list (#540)
// ---------------------------------------------------------------------------

#[test]
fn wheel_over_file_rows_scrolls_the_list() {
    std::thread::spawn(|| {
        let (ui, window) = build_ui(false, 700.0, 0.0, 1400, 900, "right");
        // Enough folders to overflow the list (folder icons are accent-coloured).
        {
            let terminals = ui.get_terminals();
            let model = terminals.as_any().downcast_ref::<VecModel<TerminalState>>().unwrap();
            let mut row = model.row_data(0).unwrap();
            let entries: Vec<SftpEntry> =
                (0..80).map(|i| self::row(&format!("dir{i:02}"), true, "", "2026-11-01 10:00")).collect();
            row.sftp_entries = ModelRc::from(Rc::new(VecModel::from(entries)));
            model.set_row_data(0, row);
        }
        // The file-name column's pixels: rows move in whole-row steps, so a
        // scroll shows up as different names, not as a shifted first row.
        let name_column = |window: &MinimalSoftwareWindow| -> Vec<(u8, u8, u8)> {
            let frame = render_frame(window, 1400, 900);
            (160..880)
                .flat_map(|y| (745..800).map(move |x| (x, y)))
                .map(|(x, y)| {
                    let p = frame[y * 1400 + x];
                    (p.r, p.g, p.b)
                })
                .collect()
        };
        let wheel = |x: f32, y: f32, dy: f32| {
            window.dispatch_event(WindowEvent::PointerMoved { position: LogicalPosition::new(x, y) });
            window.dispatch_event(WindowEvent::PointerScrolled {
                position: LogicalPosition::new(x, y),
                delta_x: 0.0,
                delta_y: dy,
            });
        };
        press(&window, 770., 400.);
        release(&window, 770., 400.);
        let top = name_column(&window);
        let page = |key: Key| {
            window.dispatch_event(WindowEvent::KeyPressed { text: key.into() });
            window.dispatch_event(WindowEvent::KeyReleased { text: key.into() });
            name_column(&window)
        };
        let next = page(Key::PageDown);
        assert!(next != top, "PgDn must scroll over focused rows");
        assert!(page(Key::PageUp) == top, "PgUp must return to the first row");
        // Over a row's file name, the list itself must scroll.
        wheel(770.0, 400.0, -120.0);
        assert!(name_column(&window) != top, "wheel over a file name did not scroll the list");
    })
    .join()
    .unwrap();
}

// ---------------------------------------------------------------------------
// Tab menu: start / stop a session log (#535)
// ---------------------------------------------------------------------------

#[test]
fn tab_menu_session_log_item_toggles_that_tab() {
    std::thread::spawn(|| {
        let (ui, window) = build_ui(false, 700.0, 0.0, 1400, 900, "right");
        let toggled = Rc::new(RefCell::new(Vec::<String>::new()));
        ui.on_tab_log_active(|_tab: SharedString| false);
        {
            let toggled = toggled.clone();
            ui.on_tab_log_toggle(move |tab: SharedString| toggled.borrow_mut().push(tab.to_string()));
        }
        render_frame(&window, 1400, 900);
        let right_click = |x: f32, y: f32| {
            window.dispatch_event(WindowEvent::PointerPressed {
                position: LogicalPosition::new(x, y),
                button: PointerEventButton::Right,
            });
            window.dispatch_event(WindowEvent::PointerReleased {
                position: LogicalPosition::new(x, y),
                button: PointerEventButton::Right,
            });
        };
        // The "host" tab sits at the left of the tab strip.
        right_click(40.0, 55.0);
        let menu = render_frame(&window, 1400, 900);
        let bytes: Vec<u8> = menu.iter().flat_map(|p| [p.r, p.g, p.b]).collect();
        image::save_buffer(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/tab-log-menu-qa.png"),
            &bytes,
            1400,
            900,
            image::ColorType::Rgb8,
        )
        .unwrap();
        // Fourth item: 4px padding + 3 × (28px item + 1px spacing) + half an item.
        let item_y = 55.0 + 4.0 + 3.0 * 29.0 + 14.0;
        press(&window, 100.0, item_y);
        release(&window, 100.0, item_y);
        assert_eq!(toggled.borrow().as_slice(), ["t1"]);
    })
    .join()
    .unwrap();
}

// ---------------------------------------------------------------------------
// Deleting checked remote entries (#531)
// ---------------------------------------------------------------------------

/// Check (or uncheck) every remote entry and update the selected count.
fn check_all_remote(ui: &AppWindow, checked: bool) {
    let terminals = ui.get_terminals();
    let model = terminals
        .as_any()
        .downcast_ref::<VecModel<TerminalState>>()
        .unwrap();
    let mut row = model.row_data(0).unwrap();
    let entries = row
        .sftp_entries
        .as_any()
        .downcast_ref::<VecModel<SftpEntry>>()
        .unwrap();
    for i in 0..entries.row_count() {
        let mut entry = entries.row_data(i).unwrap();
        entry.selected = checked;
        entries.set_row_data(i, entry);
    }
    row.sftp_selected_count = if checked { entries.row_count() as i32 } else { 0 };
    model.set_row_data(0, row);
}

/// Classic (single-pane) view docked right at full height, so the context
/// menu opens below the rows without being pushed around by the window edge.
/// Returns the y of the last remote row (nginx.conf).
fn classic_right_dock() -> (AppWindow, Rc<MinimalSoftwareWindow>, f32) {
    let (ui, window) = build_ui(false, 700.0, 0.0, 1400, 900, "right");
    check_all_remote(&ui, true);
    let frame = render_frame(&window, 1400, 900);
    // Checked rows paint an accent checkbox at the start of the row.
    let bands = accent_bands(&frame, 1400, 700, 760, 0, 900);
    let row_y = bands
        .last()
        .map(|(start, end)| (*start + *end) as f32 / 2.0)
        .expect("no checked remote row");
    (ui, window, row_y)
}

/// Centre of the red "Delete" menu item (`#d86c6c` text) in a menu opened
/// below `below_y` (the toolbar's red delete-checked icon sits above it).
fn find_delete_item(pixels: &[Rgb8Pixel], width: usize, height: usize, below_y: f32) -> (f32, f32) {
    let is_red =
        |p: Rgb8Pixel| p.r.abs_diff(216) < 24 && p.g.abs_diff(108) < 24 && p.b.abs_diff(108) < 24;
    let (mut x0, mut x1, mut y0, mut y1) = (usize::MAX, 0, usize::MAX, 0);
    for y in (below_y as usize + 8)..height {
        for x in 0..width {
            if is_red(pixels[y * width + x]) {
                x0 = x0.min(x);
                x1 = x1.max(x);
                y0 = y0.min(y);
                y1 = y1.max(y);
            }
        }
    }
    assert!(x0 <= x1, "Delete menu item not painted");
    ((x0 + x1) as f32 / 2.0, (y0 + y1) as f32 / 2.0)
}

#[test]
fn context_menu_delete_on_a_checked_row_deletes_the_whole_selection() {
    std::thread::spawn(|| {
        let (ui, window, row_y) = classic_right_dock();
        window.dispatch_event(WindowEvent::PointerPressed {
            position: LogicalPosition::new(900.0, row_y),
            button: PointerEventButton::Right,
        });
        window.dispatch_event(WindowEvent::PointerReleased {
            position: LogicalPosition::new(900.0, row_y),
            button: PointerEventButton::Right,
        });
        let menu = render_frame(&window, 1400, 900);
        let bytes: Vec<u8> = menu.iter().flat_map(|p| [p.r, p.g, p.b]).collect();
        image::save_buffer(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/sftp-delete-menu-qa.png"),
            &bytes,
            1400,
            900,
            image::ColorType::Rgb8,
        )
        .unwrap();
        let (x, y) = find_delete_item(&menu, 1400, 900, row_y);
        press(&window, x, y);
        release(&window, x, y);
        assert!(ui.get_confirm_delete_open(), "Delete must ask for confirmation");
        assert!(
            ui.get_confirm_delete_batch(),
            "right-clicking a checked row must delete every checked entry, not only that row"
        );
    })
    .join()
    .unwrap();
}

#[test]
fn delete_key_deletes_checked_entries_or_the_highlighted_row() {
    std::thread::spawn(|| {
        use slint::platform::Key;
        let (ui, window, row_y) = classic_right_dock();
        let delete_key = || {
            window.dispatch_event(WindowEvent::KeyPressed { text: Key::Delete.into() });
            window.dispatch_event(WindowEvent::KeyReleased { text: Key::Delete.into() });
        };
        // A plain click highlights the row and focuses the list.
        press(&window, 900.0, row_y);
        release(&window, 900.0, row_y);
        delete_key();
        assert!(ui.get_confirm_delete_open(), "Del must open the delete confirmation");
        assert!(ui.get_confirm_delete_batch(), "Del with checked entries deletes all of them");

        ui.set_confirm_delete_open(false);
        ui.set_confirm_delete_batch(false);
        check_all_remote(&ui, false);
        render_frame(&window, 1400, 900);
        press(&window, 900.0, row_y);
        release(&window, 900.0, row_y);
        delete_key();
        assert!(ui.get_confirm_delete_open());
        assert!(!ui.get_confirm_delete_batch());
        assert_eq!(ui.get_confirm_delete_path().as_str(), "/nginx.conf");
    })
    .join()
    .unwrap();
}

#[test]
fn flat_panels_are_square_and_flush() {
    // Settings › Wallpaper & theme › Flat panels: no card gap, no rounding;
    // the panels are flush and separated by hairlines. Saves
    // `target/flat-panels-qa.png` for a visual check.
    std::thread::spawn(|| {
        let (width, height) = (1300u32, 760u32);
        let (ui, window) = build_ui(false, 300.0, 0.0, width, height, "bottom");
        let dock_h = height as f32 - 38.0;
        let (left_w, right_w) = (280.0, 230.0);
        ui.set_welcome_as_sidebar(true);
        ui.set_flat_panels(true);
        let panel = |kind: &str, edge: &str, x: f32, w: f32| PanelGeomInfo {
            kind: kind.into(),
            edge: edge.into(),
            x,
            y: 0.0,
            w,
            h: dock_h,
        };
        ui.set_dock_panels(ModelRc::from(Rc::new(VecModel::from(vec![
            panel("welcome", "left", 0.0, left_w),
            panel("sidebar", "right", width as f32 - right_w, right_w),
        ]))));
        let central_w = width as f32 - left_w - right_w;
        ui.set_dock_central_x(left_w);
        ui.set_dock_central_w(central_w);
        ui.set_dock_central_h(dock_h);
        let [l, t, r, b] = super::super::panes::central_insets(&["left", "right"], ui.get_effective_panel_gap());
        ui.set_central_inset_left(l);
        ui.set_central_inset_top(t);
        ui.set_central_inset_right(r);
        ui.set_central_inset_bottom(b);
        let mut pane = ui.get_panes().row_data(0).unwrap();
        pane.w = central_w - l - r;
        pane.h = dock_h - t - b;
        ui.set_panes(ModelRc::from(Rc::new(VecModel::from(vec![pane]))));
        assert_eq!((l, t, r, b), (0.0, 0.0, 0.0, 0.0));

        let pixels = render_frame(&window, width, height);
        let bytes: Vec<u8> = pixels.iter().flat_map(|p| [p.r, p.g, p.b]).collect();
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/flat-panels-qa.png");
        image::save_buffer(path, &bytes, width, height, image::ColorType::Rgb8).unwrap();
    })
    .join()
    .unwrap();
}

#[test]
fn docked_panels_and_the_terminal_are_floating_cards() {
    // #560: the session list (left), the resource panel (right) and the
    // tab/terminal area are all inset cards with one 10px gap, top edges
    // level. Saves `target/floating-cards-qa.png` for a visual check.
    std::thread::spawn(|| {
        let (width, height) = (1300u32, 760u32);
        let (ui, window) = build_ui(false, 300.0, 0.0, width, height, "bottom");
        let dock_h = height as f32 - 38.0;
        let (left_w, right_w) = (280.0, 230.0);
        ui.set_welcome_as_sidebar(true);
        let panel = |kind: &str, edge: &str, x: f32, w: f32| PanelGeomInfo {
            kind: kind.into(),
            edge: edge.into(),
            x,
            y: 0.0,
            w,
            h: dock_h,
        };
        ui.set_dock_panels(ModelRc::from(Rc::new(VecModel::from(vec![
            panel("welcome", "left", 0.0, left_w),
            panel("sidebar", "right", width as f32 - right_w, right_w),
        ]))));
        let central_w = width as f32 - left_w - right_w;
        ui.set_dock_central_x(left_w);
        ui.set_dock_central_w(central_w);
        ui.set_dock_central_h(dock_h);
        let [l, t, r, b] = super::super::panes::central_insets(&["left", "right"], ui.get_effective_panel_gap());
        ui.set_central_inset_left(l);
        ui.set_central_inset_top(t);
        ui.set_central_inset_right(r);
        ui.set_central_inset_bottom(b);
        let mut pane = ui.get_panes().row_data(0).unwrap();
        pane.w = central_w - l - r;
        pane.h = dock_h - t - b;
        ui.set_panes(ModelRc::from(Rc::new(VecModel::from(vec![pane]))));
        assert_eq!((l, t, r, b), (0.0, 10.0, 0.0, 10.0));

        let pixels = render_frame(&window, width, height);
        let bytes: Vec<u8> = pixels.iter().flat_map(|p| [p.r, p.g, p.b]).collect();
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/floating-cards-qa.png");
        image::save_buffer(path, &bytes, width, height, image::ColorType::Rgb8).unwrap();
    })
    .join()
    .unwrap();
}

#[test]
fn backspace_navigates_only_in_the_remote_list_and_stops_at_root() {
    std::thread::spawn(|| {
        let (ui, window, row_y) = classic_right_dock();
        let requests = Rc::new(RefCell::new(Vec::new()));
        let recorded = requests.clone();
        ui.on_sftp_navigate(move |tab, path| recorded.borrow_mut().push((tab, path)));
        let backspace = || {
            window.dispatch_event(WindowEvent::KeyPressed { text: Key::Backspace.into() });
            window.dispatch_event(WindowEvent::KeyReleased { text: Key::Backspace.into() });
        };
        backspace();
        assert!(requests.borrow().is_empty());
        press(&window, 900.0, row_y);
        release(&window, 900.0, row_y);
        backspace();
        assert_eq!(requests.borrow().as_slice(), [(SharedString::from("t1"), SharedString::from(".."))]);
        assert!(!ui.get_confirm_delete_open());

        let terminals = ui.get_terminals();
        let mut tab = terminals.row_data(0).unwrap();
        tab.sftp_path = "/".into();
        terminals.set_row_data(0, tab);
        render_frame(&window, 1400, 900);
        press(&window, 900.0, row_y);
        release(&window, 900.0, row_y);
        backspace();
        assert_eq!(requests.borrow().len(), 1);
        assert!(!ui.get_confirm_delete_open());
    })
    .join()
    .unwrap();
}

#[test]
fn focus_mode_reclaims_panel_space_and_restores_the_previous_layout() {
    std::thread::spawn(|| {
        let (ui, window) = build_ui(false, 420.0, 0.0, 1400, 900, "right");
        let size = Rc::new(std::cell::Cell::new((0., 0.)));
        let measured = size.clone();
        ui.on_terminal_resize(move |_, cols, rows| measured.set((cols, rows)));
        let measure = || {
            render_frame(&window, 1400, 900);
            slint::platform::update_timers_and_animations();
            size.get()
        };
        ui.set_cmd_bar_hidden(true);
        let without_bar = measure();
        ui.set_cmd_bar_hidden(false);
        let normal = measure();
        assert!(normal.0 > 0. && normal.1 < without_bar.1);
        ui.set_hide_connection_line(true);
        assert!(measure().1 > normal.1);
        ui.set_hide_connection_line(false);
        assert_eq!(measure(), normal);
        ui.set_zen_mode(true);
        let focused = measure();
        assert!(focused.0 > normal.0 && focused.1 > without_bar.1);
        ui.set_hide_connection_line(true);
        assert_eq!(measure(), focused);
        ui.set_hide_connection_line(false);
        assert!(!ui.get_cmd_bar_hidden());
        ui.set_zen_mode(false);
        assert_eq!(measure(), normal);
        ui.set_cmd_bar_hidden(true);
        ui.set_zen_mode(true);
        assert_eq!(measure(), focused);
        ui.set_zen_mode(false);
        assert_eq!(measure(), without_bar);
    })
    .join()
    .unwrap();
}

#[test]
fn ssh_offline_has_no_remote_graph_and_sftp_off_reclaims_space() {
    std::thread::spawn(|| {
        let (ui, window) = build_ui(true, 300.0, 0.0, 1100, 800, "bottom");
        let statuses = crate::resource::TabStatuses::default();
        let local = crate::resource::LocalSnap::default();
        let hist = crate::resource::NetHist::default();
        for state in [1, 2, 0, 1] {
            statuses.lock().unwrap().insert("t1".into(), crate::resource::TabStatus {
                state, is_ssh: true, host: "test".into(), ..Default::default()
            });
            crate::app::refresh_sidebar(&ui, &statuses, &local, &hist);
            assert_eq!(ui.get_conn_state(), i32::from(state));
            assert_eq!(ui.get_resource_title().is_empty(), state != 1);
            assert_eq!(ui.get_net_top_up().is_empty(), state != 1);
            assert!(!ui.get_net_bot_up().is_empty());
        }
        let size = Rc::new(std::cell::Cell::new(0.));
        let measured = size.clone();
        ui.on_terminal_resize(move |_, _, rows| measured.set(rows));
        let measure = |enabled| {
            ui.set_sftp_enabled(enabled);
            render_frame(&window, 1100, 800);
            slint::platform::update_timers_and_animations();
            size.get()
        };
        let hidden = measure(false);
        let expanded = measure(true);
        assert!(expanded > 0. && expanded < hidden);
        assert!(active_sftp_local_pane_rect(&ui).is_some());
        assert!(measure(false) > expanded);
        // The dock engine receives the space above the global bar, even with SFTP open.
        let available = Rc::new(std::cell::Cell::new(0.));
        let observed = available.clone();
        ui.on_content_resized(move |_, height| observed.set(height));
        ui.set_hide_normal_status(true);
        measure(true);
        let full = available.get();
        assert!(full > 300.);
        ui.set_hide_normal_status(false);
        measure(true);
        assert_eq!(available.get(), full - 24.);
        measure(false);
        assert_eq!(available.get(), full - 24.);
        assert!(active_sftp_local_pane_rect(&ui).is_none());
        assert_eq!(measure(true), expanded);
    }).join().unwrap();
}

#[test]
fn editor_open_clears_only_its_own_sftp_progress() {
    use crate::ssh::SessionEvent;
    std::thread::spawn(|| {
        let (ui, _window) = build_ui(false, 300.0, 0.0, 1200, 800, "bottom");
        let editor = crate::ui::EditorWindow::new().unwrap();
        ui.set_editor_embedded(true);
        let send = |event| crate::app::apply_session_event_to_window(
            &ui, &editor, 0, "t1", event, &Default::default(), &Default::default(),
            &Default::default(), &Default::default(), &Default::default(),
        );
        send(SessionEvent::SftpBusy(Some("Refreshing…".into())));
        send(SessionEvent::SftpEntries { path: "/home/me".into(), entries: vec![] });
        send(SessionEvent::SftpStatus("/home/me".into()));
        assert_eq!(ui.get_terminals().row_data(0).unwrap().sftp_activity, "Refreshing…");
        assert!(ui.get_terminals().row_data(0).unwrap().sftp_busy);
        send(SessionEvent::SftpBusy(None));
        let idle = ui.get_terminals().row_data(0).unwrap();
        assert!(idle.sftp_activity.is_empty() && idle.sftp_status.contains("0 "));
        assert!(!ui.get_terminals().row_data(0).unwrap().sftp_busy);
        send(SessionEvent::SftpStatus("/home/me".into()));
        let row=ui.get_terminals().row_data(0).unwrap();
        assert!(row.sftp_status.contains("items") || row.sftp_status.contains("共 "));
        let open = |edit| SessionEvent::SftpFileText {
            path: "/demo.txt".into(), name: "demo.txt".into(), content: "demo".into(),
            edit, error: String::new(),
        };
        for edit in [true, false] {
            send(SessionEvent::SftpStatus(crate::sftp::opening_status("demo.txt")));
            send(open(edit));
            assert_eq!(ui.get_terminals().row_data(0).unwrap().sftp_status, "/home/me");
        }
        send(SessionEvent::SftpStatus("uploading".into()));
        send(open(true));
        assert_eq!(ui.get_terminals().row_data(0).unwrap().sftp_status, "uploading");
    }).join().unwrap();
}

#[test]
fn same_host_ssh_monitors_survive_unfocus_without_mixing_samples() {
    use crate::app::{apply_session_event_to_window, refresh_sidebar};
    use crate::resource::{LocalSnap, NetHist, TabStatus, TabStatuses};
    use crate::ssh::SessionEvent;
    use std::time::Instant;

    std::thread::spawn(|| {
        let (ui, _window) = build_ui(false, 300.0, 0.0, 1200, 800, "right");
        let editor = crate::ui::EditorWindow::new().unwrap();
        let statuses = TabStatuses::default();
        let local = LocalSnap::default();
        let history = NetHist::default();
        for id in ["t1", "t2"] {
            statuses.lock().unwrap().insert(id.into(), TabStatus {
                state: 1,
                is_ssh: true,
                host: "same-host".into(),
                ..Default::default()
            });
        }
        let send = |id, event| {
            apply_session_event_to_window(
                &ui, &editor, 0, id, event, &Default::default(), &Default::default(),
                &statuses, &local, &history,
            );
        };
        let sample = |rate: u64, detail: bool| SessionEvent::ResourceStats {
            sampled_at: Instant::now(),
            load_one: Some(1.25),
            load_long: Some((0.8, 0.5)),
            uptime_secs: Some(86400 + 3600 + 120),
            cpu_percent: 0.5,
            mem_used_kib: rate,
            mem_total_kib: 100,
            swap_used_kib: 0,
            swap_total_kib: 0,
            net: vec![("eth0".into(), rate, 0), ("eth1".into(), 0, 1)],
            disks: vec![(format!("/disk-{rate}"), 25, 100)],
            current_user: String::new(),
            procs: Vec::new(),
            sys: detail.then(Default::default),
        };
        let ping = |millis| SessionEvent::SshRtt { sampled_at: Instant::now(), millis };
        ui.set_sidebar_collapsed(false);
        ui.set_window_focused(false);
        ui.set_dynamic_ui_active(true);
        send("t1", ping(10.0));
        send("t1", sample(10, false));
        send("t2", ping(20.0));
        send("t2", sample(20, false));
        send("t1", sample(99, true));
        assert_eq!(ui.get_disks().row_data(0).unwrap().path, "/disk-10");
        assert_eq!(ui.get_ssh_rtt(), "10ms");
        ui.set_zen_mode(true);
        ui.set_dynamic_ui_active(false);
        send("t1", sample(30, false));
        ui.set_zen_mode(false);
        assert_eq!(ui.get_disks().row_data(0).unwrap().path, "/disk-10");
        ui.set_dynamic_ui_active(true);
        ui.set_active_tab_id("t2".into());
        ui.set_sidebar_width(700.0);
        refresh_sidebar(&ui, &statuses, &local, &history);
        assert_eq!(ui.get_chart_minutes(), 10);
        assert_eq!(ui.get_load_one(), "1.25, 0.80, 0.50");
        assert!(ui.get_monitor_uptime().ends_with("01:02"));
        let procs = (1..=6).map(|pid| crate::ssh::ProcInfo {
            pid, user: "test".into(), cpu: pid as f32, mem: 1., rss_kib: Some((7 - pid) as u64 * 1024),
            command: format!("proc-{pid}"), ports: vec![],
        }).collect();
        send("t2", SessionEvent::ProcessStats { current_user: "test".into(), procs });
        refresh_sidebar(&ui, &statuses, &local, &history);
        assert_eq!(ui.get_top_processes().row_data(0).unwrap().pid, "6");
        ui.set_top_by_memory(true);
        refresh_sidebar(&ui, &statuses, &local, &history);
        assert_eq!(ui.get_top_processes().row_data(0).unwrap().pid, "1");
        assert_eq!(ui.get_top_processes().row_count(), 4);
        assert_eq!(statuses.lock().unwrap()["t2"].iface_histories["eth0"].len(), 1);
        ui.set_mount_dragging(true);
        statuses.lock().unwrap().get_mut("t2").unwrap().selected_iface = "eth1".into();
        send("t2", sample(29, false));
        statuses.lock().unwrap().get_mut("t2").unwrap().selected_iface = "eth0".into();
        assert_eq!(ui.get_disks().row_data(0).unwrap().path, "/disk-20");
        ui.set_mount_dragging(false);
        let original = ui.get_net_top_history();
        send("t2", sample(20, false));
        assert!(original == ui.get_net_top_history(), "a tick must reuse the chart model");
        assert_eq!(ui.get_net_top_history().row_count(), 600);
        assert_eq!(ui.get_ssh_rtt(), "20ms");
        assert_eq!(ui.get_disks().row_data(0).unwrap().path, "/disk-20");
        send("t1", SessionEvent::Closed("end".into()));
        send("t1", ping(99.0));
        send("t1", sample(90, false));
        let tabs = statuses.lock().unwrap();
        assert!(tabs["t1"].frozen_at.is_some());
        assert!(tabs["t1"].iface_histories["eth0"].len() > 0);
        assert_eq!(tabs["t1"].rtt_hist.len(), 1);
        drop(tabs);
        ui.set_active_tab_id("t1".into());
        refresh_sidebar(&ui, &statuses, &local, &history);
        assert_eq!(ui.get_conn_state(), 2);
        assert_eq!(ui.get_ssh_rtt(), "10ms");
        assert_eq!(ui.get_disks().row_data(0).unwrap().path, "/disk-30");
        send("t1", SessionEvent::Connected);
        assert_eq!(ui.get_conn_state(), 1);
        assert!(statuses.lock().unwrap()["t1"].frozen_at.is_none());
        send("t1", sample(40, false));
        refresh_sidebar(&ui, &statuses, &local, &history);
        assert_eq!(ui.get_disks().row_data(0).unwrap().path, "/disk-40");
        let tabs = statuses.lock().unwrap();
        assert_eq!(tabs["t2"].iface_histories["eth1"].len(), 3);
        // The two extra samples during and after dragging belong only to t2.
        assert_eq!(tabs["t2"].iface_histories["eth0"].len(), 3);
        assert_eq!(tabs["t2"].rtt_hist.len(), 1);
        drop(tabs);
        ui.set_active_tab_id("welcome".into());
        refresh_sidebar(&ui, &statuses, &local, &history);
        assert_eq!(ui.get_conn_state(), -1);
    }).join().unwrap();
}

#[test]
fn local_latency_suppression_only_applies_to_windows_shells() {
    std::thread::spawn(|| {
        let (ui, window) = build_ui(true, 300.0, 0.0, 1100, 800, "bottom");
        let tabs = crate::resource::TabStatuses::default();
        let local = crate::resource::LocalSnap::default();
        let hist = crate::resource::NetHist::default();
        assert!(ui.get_local_panel() && ui.get_local_latency());
        assert!(!ui.get_hide_shell_latency() && !ui.get_alt_history());
        for (id, local_shell, hide) in [("system:cmd", true, true), ("system:powershell", true, true),
                                        ("system:zsh", true, false), ("system:cmd", false, false)] {
            tabs.lock().unwrap().insert("t1".into(), crate::resource::TabStatus {
                session_id: id.into(), is_local: local_shell, is_ssh: !local_shell,
                state: 1, ..Default::default()
            });
            for panel in [false, true] {
                for latency in [false, true] {
                    ui.set_local_panel(panel);
                    ui.set_local_latency(latency);
                    ui.set_hide_shell_latency(true);
                    crate::app::refresh_sidebar(&ui, &tabs, &local, &hist);
                    assert_eq!(ui.get_shell_no_latency(), hide);
                    assert_eq!(ui.get_local_source(), local_shell);
                    assert!(!ui.get_net_bot_up().is_empty());
                    render_frame(&window, 1100, 800);
                }
            }
        }
    }).join().unwrap();
}

#[test]
fn panel_density_keeps_resize_hit_area_at_narrow_width() {
    std::thread::spawn(|| {
        let (width, height) = (840, 620);
        let (ui, window) = build_ui(false, 300.0, 0.0, width, height, "bottom");
        ui.set_welcome_as_sidebar(true);
        ui.set_dock_panels(ModelRc::from(Rc::new(VecModel::from(vec![PanelGeomInfo {
            kind: "welcome".into(), edge: "left".into(), x: 0.0, y: 0.0,
            w: 240.0, h: 582.0,
        }]))));
        ui.set_dock_central_x(240.0);
        ui.set_dock_central_w(600.0);
        ui.set_dock_central_h(582.0);
        let moved = Rc::new(std::cell::Cell::new(0.0));
        let result = moved.clone();
        ui.on_panel_extent_drag(move |_, extent| result.set(extent));
        for (density, stroke, scale, gap) in [(0, 1, 1.0, 10.0), (1, 2, 0.9, 7.0), (2, 3, 1.2, 4.0)] {
            ui.set_ui_scale(scale);
            ui.set_panel_density(density);
            ui.set_panel_border(stroke);
            assert_eq!(ui.get_effective_panel_gap(), gap);
            let _ = render_frame(&window, width, height);
            moved.set(0.0);
            press(&window, 238.0, 230.0);
            move_to(&window, 268.0, 230.0);
            release(&window, 268.0, 230.0);
            assert!((moved.get() - 268.0).abs() < 1.0, "density {density}: {}", moved.get());
        }
        ui.set_flat_panels(true);
        assert_eq!(ui.get_effective_panel_gap(), 0.0);
    }).join().unwrap();
}

#[test]
fn hidden_monitor_has_no_dock_or_folded_strip_outside_focus_mode() {
    std::thread::spawn(|| {
        use super::super::panes::{panel_edge, strip_on_edge};
        let (ui, _window) = build_ui(false, 400.0, 0.0, 1100, 800, "bottom");
        ui.set_sidebar_dock("left".into());
        ui.set_welcome_as_sidebar(false);
        ui.set_quick_panel_open(false);
        ui.set_sidebar_collapsed(false);
        assert_eq!(panel_edge(&ui, "sidebar"), Some("left"));
        ui.set_monitor_hidden(ModelRc::new(VecModel::from(vec![true; 7])));
        assert!(panel_edge(&ui, "sidebar").is_none());
        ui.set_sidebar_collapsed(true);
        assert!(!strip_on_edge(&ui, "left"));
        assert!(!ui.get_zen_mode() && !ui.get_term_fullscreen());
        ui.set_monitor_hidden(ModelRc::new(VecModel::from(vec![false; 7])));
        assert!(strip_on_edge(&ui, "left"));
    }).join().unwrap();
}

#[test]
fn collapsed_sftp_expands_from_the_middle_of_the_side_strip() {
    std::thread::spawn(|| {
        let (ui, window) = build_ui(false, 400.0, 0.0, 1100, 800, "right");
        let terminals = ui.get_terminals();
        let mut row = terminals.row_data(0).unwrap();
        row.sftp_collapsed = true;
        terminals.set_row_data(0, row);
        let clicks = Rc::new(std::cell::Cell::new(0));
        let result = clicks.clone();
        ui.on_set_pane_sftp_collapsed(move |id, collapsed| {
            if id == "t1" && !collapsed { result.set(result.get() + 1); }
        });
        render_frame(&window, 1100, 800);
        press(&window, 1080., 400.);
        release(&window, 1080., 400.);
        assert_eq!(clicks.get(), 1);
    }).join().unwrap();
}

#[test]
fn detached_editor_waits_for_its_own_sftp_save_and_keeps_later_edits() {
    use crate::sftp::{SftpCommand, SftpHandle, SftpHandles};
    use crate::ssh::SessionEvent;
    std::thread::spawn(|| {
        let (ui, _window) = build_ui(false, 300.0, 0.0, 1200, 800, "bottom");
        let editor = crate::ui::EditorWindow::new().unwrap();
        let runtime = tokio::runtime::Builder::new_current_thread().build().unwrap();
        let (commands, mut writes) = tokio::sync::mpsc::unbounded_channel();
        let handles = SftpHandles::default();
        handles.lock().unwrap().insert("t1".into(), SftpHandle {
            endpoint: vec![],
            stop: tokio::sync::watch::channel(0).0,
            commands,
            join: runtime.spawn(async {}),
        });
        crate::app::wire_editor_window(&editor, handles);
        editor.set_editor_open(true);
        editor.set_editor_tab_id("t1".into());
        editor.set_editor_path("/demo.txt".into());
        editor.invoke_reset_history("original".into());
        let edit = |text: &str| {
            editor.set_editor_content(text.into());
            editor.invoke_edited(text.into());
        };
        let send = |owner, event| crate::app::apply_session_event_to_window(
            &ui, &editor, 0, owner, event, &Default::default(), &Default::default(),
            &Default::default(), &Default::default(), &Default::default(),
        );
        let saved = |path: &str| SessionEvent::SftpFileSaved {
            path: path.into(), content: "first".into(),
        };

        edit("first");
        editor.invoke_save_file();
        assert!(matches!(writes.try_recv(), Ok(SftpCommand::WriteText { remote, content })
            if remote == "/demo.txt" && content == "first"));
        assert!(editor.get_editor_dirty());
        assert!(!editor.get_save_failed());
        send("t1", SessionEvent::SftpSaveFailed {
            path: "/demo.txt".into(), message: "permission denied".into(),
        });
        assert_eq!(ui.get_terminals().row_data(0).unwrap().sftp_status, "permission denied");
        editor.invoke_request_close();
        assert!(editor.get_discard_confirm_open());
        editor.set_discard_confirm_open(false);
        ui.set_editor_embedded(false);
        send("t1", SessionEvent::SftpFileText {
            path: "/other.txt".into(), name: "other.txt".into(), content: "other".into(),
            edit: true, error: String::new(),
        });
        assert_eq!(editor.get_editor_path(), "/demo.txt");
        assert_eq!(editor.get_editor_content(), "first");
        send("t2", saved("/demo.txt"));
        send("t1", saved("/other.txt"));
        assert!(editor.get_save_failed() && editor.get_editor_dirty());

        editor.invoke_save_file();
        edit("second");
        send("t1", saved("/demo.txt"));
        assert!(!editor.get_save_failed());
        assert!(editor.get_editor_dirty());
        editor.invoke_history_step(false);
        assert_eq!(editor.get_editor_content(), "first");
        assert!(!editor.get_editor_dirty());
        drop(writes);
        edit("offline");
        editor.invoke_save_file();
        assert!(editor.get_save_failed() && editor.get_editor_dirty());
    }).join().unwrap();
}

#[test]
fn directory_tree_pages_and_activates_the_keyboard_selection() {
    std::thread::spawn(|| {
        let (ui, window) = build_ui(false, 700.0, 0.0, 1400, 900, "bottom");
        let terminals = ui.get_terminals();
        let model = terminals.as_any().downcast_ref::<VecModel<TerminalState>>().unwrap();
        let mut row = model.row_data(0).unwrap();
        row.sftp_tree_nodes = ModelRc::new(VecModel::from((0..100).map(|i| crate::ui::SftpTreeNode {
            name: format!("folder{i}").into(), path: format!("/{i}").into(), depth: 1,
            ..Default::default()
        }).collect::<Vec<_>>()));
        model.set_row_data(0, row);
        let selected = Rc::new(std::cell::Cell::new(-1));
        let last = selected.clone();
        ui.on_sftp_tree_expand(move |_, path| last.set(path[1..].parse::<i32>().unwrap()));
        render_frame(&window, 1400, 900);
        let click = || {
            press(&window, 72., 732.);
            release(&window, 72., 732.);
            selected.get()
        };
        let first = click();
        assert!(first >= 0);
        let key = |key: Key| {
            window.dispatch_event(WindowEvent::KeyPressed { text: key.into() });
            window.dispatch_event(WindowEvent::KeyReleased { text: key.into() });
        };
        key(Key::PageDown);
        key(Key::DownArrow);
        key(Key::Return);
        assert!(selected.get() > first + 1);
        key(Key::PageUp);
        key(Key::UpArrow);
        key(Key::Return);
        assert_eq!(selected.get(), first);
        let before = click();
        window.dispatch_event(WindowEvent::PointerScrolled {
            position: LogicalPosition::new(72., 732.), delta_x: 0., delta_y: -120.,
        });
        render_frame(&window, 1400, 900);
        assert!(click() > before);
    }).join().unwrap();
}

#[test]
fn unsupported_sessions_never_reserve_a_folded_or_expanded_sftp_dock() {
    std::thread::spawn(|| {
        let (ui, window) = build_ui(false, 320., 0., 1200, 800, "bottom");
        let terminals = ui.get_terminals();
        let model = terminals.as_any().downcast_ref::<VecModel<TerminalState>>().unwrap();
        let frame = |available, collapsed| {
            let mut row = model.row_data(0).unwrap();
            row.sftp_available = available;
            row.sftp_collapsed = collapsed;
            model.set_row_data(0, row);
            render_frame(&window, 1200, 800)
        };
        for dock in ["bottom", "right"] {
            ui.set_sftp_dock(dock.into());
            let expanded = frame(true, false);
            let local = frame(false, false);
            assert!(expanded != local);
            assert!(local == frame(false, true));
            assert!(local != frame(true, true));
            assert!(expanded == frame(true, false));
        }
    }).join().unwrap();
}

#[test]
fn local_delete_confirms_in_app_and_cancellation_drops_the_snapshot() {
    std::thread::spawn(|| {
        let (ui, _window) = build_ui(true, 600., 300., 1200, 800, "bottom");
        let editor = crate::ui::EditorWindow::new().unwrap();
        crate::app::sftp_callbacks::wire_sftp_callbacks(
            &ui, &editor, Default::default(), Default::default(),
        );
        let dir = temp_dir("confirmation");
        let file = dir.join("keep.txt");
        std::fs::write(&file, b"keep").unwrap();
        let terminals = ui.get_terminals();
        let model = terminals.as_any().downcast_ref::<VecModel<TerminalState>>().unwrap();
        let mut tab = model.row_data(0).unwrap();
        tab.sftp_local_path = display_path(&dir).into();
        model.set_row_data(0, tab);
        ui.invoke_sftp_local_action("t1".into(), "delete".into(), display_path(&file).into());
        assert!(ui.get_confirm_delete_open() && ui.get_confirm_delete_local());
        assert_eq!(ui.get_confirm_delete_path().as_str(), display_path(&file));
        ui.invoke_finish_local_delete(false);
        ui.invoke_finish_local_delete(true);
        assert_eq!(std::fs::read(&file).unwrap(), b"keep");
        std::fs::remove_dir_all(dir).unwrap();
    }).join().unwrap();
}
