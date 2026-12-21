//! Where the shell-prompt completion popup lands (#583 follow-up).
//!
//! A wrong popup position is the kind of bug that only shows up on screen, so
//! this renders the production `TerminalView` and measures pixels instead of
//! trusting the bindings: the list must start on the line below the cursor, and
//! flip to the lines above it when the grid has no room underneath.
use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};
use slint::{ModelRc, Rgb8Pixel, SharedString, VecModel};
use std::rc::Rc;

slint::slint! {
    import { TerminalView, TermSpan } from "../ui/terminal_view.slint";
    import { Theme } from "../ui/theme.slint";
    import "../ui/fonts/MeatshellMono-Regular.ttf";

    export component HintFixture inherits Window {
        width: 760px;
        height: 460px;
        background: Theme.term-bg;
        in property <[TermSpan]> spans;
        in property <[string]> hint-items;
        in property <int> hint-row: -1;
        in property <int> hint-col: 0;
        in property <int> rows: 6;
        in-out property <int> cols;
        in-out property <int> lines;
        in-out property <int> hit-col: -1;
        in-out property <int> hit-row: -1;
        in property <bool> alternate;
        in property <float> spacing: 1;
        public function layout-grid(l: int, r: int, t: int, b: int, tracking: int) {
            Theme.metrics.left = l;
            Theme.metrics.right = r;
            Theme.metrics.top = t;
            Theme.metrics.bottom = b;
            Theme.metrics.tracking = tracking;
        }
        forward-focus: terminal;
        in-out property <int> pastes;
        in-out property <int> inserts;
        in-out property <int> arrows;
        in-out property <int> accepted-index: -1;
        out property <int> selected: terminal.hint-selected;
        in property <int> depth;
        in property <int> history-offset;
        in property <int> bar-width: 1;
        in-out property <int> jumped: -1;
        in property <bool> resizing;
        in property <bool> extra-paste: true;
        terminal := TerminalView {
            match-shortcut(text, ctrl, meta, alt, shift, screen) => {
                return root.extra-paste && shift && text == Key.Insert ? "paste" : "";
            }
            paste-from-clipboard => { root.pastes += 1; }
            scroll-max: root.depth;
            scroll-offset: root.history-offset;
            scrollbar-scale: root.bar-width;
            resize-active: root.resizing;
            terminal-scroll-to(index) => { root.jumped = index; }
            accept-hint(index) => { root.accepted-index = index; }
            send-key(text, ctrl, alt, shift) => {
                if (text == Key.UpArrow || text == Key.DownArrow) { root.arrows += 1; }
                if (text == Key.Insert) { root.inserts += 1; }
            }
            is-alt-screen: root.alternate;
            mouse-tracked: root.alternate;
            terminal-line-spacing: root.spacing;
            terminal-resize(cols, rows) => { root.cols = cols; root.lines = rows; }
            terminal-mouse(kind, button, row, col) => {
                root.hit-col = col;
                root.hit-row = row;
                return true;
            }
            spans: root.spans;
            hint-items: root.hint-items;
            hint-row: root.hint-row;
            hint-col: root.hint-col;
            rows-used: root.rows;
            cursor-row: root.hint-row;
            cursor-col: root.hint-col;
            term-font-size-px: 14.0;
            // A colour the terminal never paints, so the cursor cell can be
            // located exactly and the cell metrics derived from it.
            cursor-color: #ff00ff;
        }
    }
}

struct Backend(Rc<MinimalSoftwareWindow>);
impl slint::platform::Platform for Backend {
    fn create_window_adapter(
        &self,
    ) -> Result<Rc<dyn slint::platform::WindowAdapter>, slint::PlatformError> {
        Ok(self.0.clone())
    }
}

const W: usize = 760;
const H: usize = 460;

fn span(text: &str, row: i32, col: i32) -> TermSpan {
    TermSpan {
        text: text.into(),
        fg: slint::Color::from_rgb_u8(220, 220, 220),
        bg: slint::Color::from_argb_u8(0, 0, 0, 0),
        bold: false,
        underline: false,
        row,
        col,
        cells: text.chars().count() as i32,
        cjk: false,
        hangul: false,
        font: "".into(),
        emoji: false,
        emoji_image: slint::Image::default(),
    }
}

type Rect = (usize, usize, usize, usize); // left, top, right, bottom

fn grown(found: Option<Rect>, x: usize, y: usize) -> Option<Rect> {
    Some(match found {
        None => (x, y, x, y),
        Some((l, t, r, b)) => (l.min(x), t.min(y), r.max(x), b.max(y)),
    })
}

fn bbox_where(pixels: &[Rgb8Pixel], hits: impl Fn(&Rgb8Pixel) -> bool) -> Option<Rect> {
    let mut found = None;
    for y in 0..H {
        for x in 0..W {
            if hits(&pixels[y * W + x]) {
                found = grown(found, x, y);
            }
        }
    }
    found
}

fn diff_bbox(a: &[Rgb8Pixel], b: &[Rgb8Pixel]) -> Option<Rect> {
    let mut found = None;
    for y in 0..H {
        for x in 0..W {
            let (p, q) = (&b[y * W + x], &a[y * W + x]);
            if p.r != q.r || p.g != q.g || p.b != q.b {
                found = grown(found, x, y);
            }
        }
    }
    found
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

const MAGENTA: Rgb8Pixel = Rgb8Pixel {
    r: 255,
    g: 0,
    b: 255,
};

#[test]
fn popup_lands_under_the_cursor_and_flips_when_the_grid_is_full() {
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    slint::platform::set_platform(Box::new(Backend(window.clone()))).unwrap();
    let ui = HintFixture::new().unwrap();
    window.set_size(slint::PhysicalSize::new(W as u32, H as u32));

    // A real screen, exactly as the shell leaves it after `cle` is typed: the
    // cursor position comes from vt100, not from a hardcoded number.
    let mut parser = vt100::Parser::new(
        std::num::NonZeroU16::new(6).unwrap(),
        std::num::NonZeroU16::new(80).unwrap(),
        0,
    );
    parser.process("╭─[far@MacBook-Air]──[~/projects]──[11:19:13]\r\n╰─❯ cle".as_bytes());
    let (cursor_row, cursor_col) = parser.screen().cursor_position();

    let spans = vec![
        span("╭─[far@MacBook-Air]──[~/projects]──[11:19:13]", 0, 0),
        span("╰─❯ cle", 1, 0),
    ];
    ui.set_spans(ModelRc::from(Rc::new(VecModel::from(spans))));
    ui.set_hint_row(cursor_row as i32);
    ui.set_hint_col(cursor_col as i32);

    // 1. No popup: the only magenta on screen is the cursor cell itself.
    let quiet = render(&window);
    let (cx, cy, cr, cb) = bbox_where(&quiet, |p| *p == MAGENTA).expect("the cursor cell is visible");
    let cell_w = cr - cx + 1;
    let cell_h = cb - cy + 1;
    println!("cursor cell at ({cx},{cy}) size {cell_w}x{cell_h}");

    // 2. Popup open under the cursor: only the list area may change.
    // What `prompt_hint` returns for `cle` (covered by its own unit tests).
    let items: Vec<SharedString> = ["clear", "clearer", "clears"]
        .iter()
        .map(|s| SharedString::from(*s))
        .collect();
    assert!(items.len() >= 2, "the fixture needs a real candidate list");
    ui.set_hint_items(ModelRc::from(Rc::new(VecModel::from(items.clone()))));
    let open = render(&window);
    let (l, t, r, b) = diff_bbox(&quiet, &open).expect("the popup must paint something");
    println!("popup bbox ({l},{t})-({r},{b})");

    assert!(
        t >= cy + cell_h - 1,
        "the list starts below the cursor row (cursor top {cy}, cell {cell_h}, list top {t})"
    );
    assert!(
        l + 1 >= cx,
        "the list is anchored at the cursor column (cursor x {cx}, list left {l})"
    );
    assert!(
        r - l > 100 && b - t > 60,
        "the list is big enough to be a real popup: {}x{}",
        r - l,
        b - t
    );

    // 3. Cursor on the last row of a full grid: the list has to flip above.
    ui.set_rows(40);
    ui.set_hint_row(39);
    ui.set_hint_items(ModelRc::from(Rc::new(VecModel::<SharedString>::default())));
    let quiet_bottom = render(&window);
    let (_, cursor_top) = bbox_where(&quiet_bottom, |p| *p == MAGENTA)
        .map(|r| (r.1, r.1))
        .expect("the cursor is on the last row");
    ui.set_hint_items(ModelRc::from(Rc::new(VecModel::from(items))));
    let open_bottom = render(&window);
    let (_, t2, _, b2) = diff_bbox(&quiet_bottom, &open_bottom).expect("the popup must paint something");
    println!("full-grid popup top {t2} bottom {b2}, cursor top {cursor_top}");
    assert!(
        t2 + 1 < cursor_top,
        "with no room below, the list flips above the cursor (list top {t2}, cursor top {cursor_top})"
    );
    assert!(
        b2 <= cursor_top + 1,
        "the flipped list ends at the cursor row, not over it (list bottom {b2}, cursor top {cursor_top})"
    );

    check_terminal_layout(&ui, &window);

    // Eye-check renders, written only when asked.
    if let Ok(dir) = std::env::var("MEATSHELL_HINT_QA_DIR") {
        std::fs::create_dir_all(&dir).unwrap();
        for (name, pixels) in [("below.png", &open), ("above.png", &open_bottom)] {
            let bytes: Vec<u8> = pixels.iter().flat_map(|p| [p.r, p.g, p.b]).collect();
            image::save_buffer(
                std::path::Path::new(&dir).join(name),
                &bytes,
                W as u32,
                H as u32,
                image::ColorType::Rgb8,
            )
            .unwrap();
        }
    }
}

// Use the same software window because Slint installs one platform per process.
fn check_terminal_layout(ui: &HintFixture, window: &MinimalSoftwareWindow) {
    use slint::platform::{PointerEventButton, WindowEvent};
    use slint::ComponentHandle;
    ui.set_hint_items(ModelRc::default());
    ui.set_spans(ModelRc::default());
    ui.set_alternate(true);
    ui.set_hint_col(11);
    ui.set_hint_row(3);
    let cursor = || bbox_where(&render(window), |p| *p == MAGENTA).unwrap();
    let (x, y, _, _) = cursor();
    let original = (ui.get_cols(), ui.get_lines());
    ui.set_depth(100);
    ui.set_history_offset(5);
    assert!(bbox_where(&render(window), |p| *p == MAGENTA).is_none());
    ui.set_history_offset(0);
    ui.set_bar_width(3);
    assert_eq!(cursor().0, x);
    assert!(ui.get_cols() < original.0);
    std::thread::sleep(std::time::Duration::from_millis(180));
    let _ = render(window);
    ui.set_resizing(true);
    ui.invoke_layout_grid(10, 46, 8, 8, 0);
    let preview = render(window);
    ui.set_resizing(false);
    let settled = render(window);
    let (l, t, r, b) = diff_bbox(&preview, &settled).expect("visible resize badge");
    // Center in the terminal, excluding the status strip, command bar,
    // bottom SFTP panel and its splitter.
    let center_y_twice = 24 + H - 34 - 220 - 4;
    assert!((l + r).abs_diff(W) < 6 && (t + b).abs_diff(center_y_twice) < 6, "{l},{t}..{r},{b}");
    ui.invoke_layout_grid(-1, -1, -1, -1, 0);
    let _ = render(window);
    let position = slint::LogicalPosition::new(W as f32 - 18., 100.);
    let button = PointerEventButton::Left;
    ui.window().dispatch_event(WindowEvent::PointerPressed { position, button });
    ui.window().dispatch_event(WindowEvent::PointerReleased { position, button });
    assert!((1..100).contains(&ui.get_jumped()));
    ui.set_depth(0);
    ui.set_bar_width(1);
    let _ = render(window);
    assert!(original.0 > 10 && original.1 > 5);
    ui.invoke_layout_grid(0, 0, 0, 0, 0);
    let (x0, y0, _, _) = cursor();
    assert_eq!((x - x0, y - y0), (10, 8));
    let zero = (ui.get_cols(), ui.get_lines());
    ui.invoke_layout_grid(0, 40, 0, 40, 0);
    assert_eq!(cursor().0, x0);
    assert!(ui.get_cols() < zero.0 && ui.get_lines() < zero.1);
    for tracking in [-1, 0, 3] {
        ui.invoke_layout_grid(17, 9, 12, 7, tracking);
        ui.set_spacing(1.2);
        let (left, top, right, bottom) = cursor();
        assert!((left as i32 - x0 as i32 - 17 - 11 * tracking).abs() <= 1);
        let position = slint::LogicalPosition::new((left + right) as f32 / 2., (top + bottom) as f32 / 2.);
        ui.set_hit_col(-1);
        for event in [
            WindowEvent::PointerPressed { position, button: PointerEventButton::Left },
            WindowEvent::PointerReleased { position, button: PointerEventButton::Left },
        ] {
            ui.window().dispatch_event(event);
        }
        assert_eq!((ui.get_hit_col(), ui.get_hit_row()), (11, 3));
    }
    ui.set_spacing(1.);
    ui.invoke_layout_grid(-1, -1, -1, -1, 0);
    assert_eq!(cursor().0, x);
    assert_eq!((ui.get_cols(), ui.get_lines()), original);
}

// Exercise the real terminal input control, including OS auto-repeat.
// The Windows keymap itself is covered in tests/app/shortcuts.
#[test]
fn shift_insert_pastes_once_per_press_in_the_terminal() {
    use slint::platform::{Key, WindowEvent::*};
    use slint::ComponentHandle;
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    slint::platform::set_platform(Box::new(Backend(window.clone()))).unwrap();
    let ui = HintFixture::new().unwrap();
    ui.set_hint_row(1);
    ui.show().unwrap();
    window.set_size(slint::PhysicalSize::new(W as u32, H as u32));
    let _ = render(&window);
    let send = |e| ui.window().dispatch_event(e);
    ui.set_hint_items(ModelRc::new(VecModel::from(vec!["one".into(), "two".into()])));
    let press = |key: Key| {
        send(KeyPressed { text: key.into() });
        send(KeyReleased { text: key.into() });
    };
    press(Key::UpArrow);
    press(Key::UpArrow);
    press(Key::DownArrow);
    assert_eq!((ui.get_arrows(), ui.get_selected()), (3, 0));
    send(KeyPressed { text: Key::Shift.into() });
    press(Key::DownArrow);
    assert_eq!((ui.get_arrows(), ui.get_selected()), (3, 1));
    send(KeyReleased { text: Key::Shift.into() });
    press(Key::Tab);
    assert_eq!(ui.get_accepted_index(), 1);
    ui.set_hint_items(ModelRc::default());
    for side in [Key::Shift, Key::ShiftR] {
        send(KeyPressed { text: side.into() });
        send(KeyPressed { text: Key::Insert.into() });
        send(KeyPressRepeated { text: Key::Insert.into() });
        send(KeyReleased { text: Key::Insert.into() });
        send(KeyReleased { text: side.into() });
        send(KeyPressed { text: Key::Insert.into() });
        send(KeyReleased { text: Key::Insert.into() });
    }
    assert_eq!((ui.get_pastes(), ui.get_inserts()), (2, 2));
    ui.set_extra_paste(false);
    send(KeyPressed { text: Key::ShiftR.into() });
    send(KeyPressed { text: Key::Insert.into() });
    assert_eq!((ui.get_pastes(), ui.get_inserts()), (2, 3));
}
