//! Remote → remote drag routing (#611), exercised through the real panel.
//!
//! The row geometry is the risky part: rows are a fixed 24px, so the folder
//! under the cursor is `source row + floor(offset / 24px)`. Rather than trust
//! a source-level assertion for that arithmetic, the production `SftpPanel` is
//! instantiated here and its drag entry points are driven directly:
//! `begin-drag` → `folder-under` (what the row highlight shows) → `end-drag`
//! (the move). The panel raises `move-into` / `move-selected-into`; the fixture
//! records what those callbacks were handed, which is what the app forwards to
//! `SftpCommand::MoveInto`.
use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};
use slint::platform::{PointerEventButton, WindowEvent};
use slint::{LogicalPosition, ModelRc};

slint::slint! {
    import { SftpPanel, SftpEntry, SftpPlaceRow } from "../ui/sftp_panel.slint";
    import { PageTrack, StripBudget } from "../ui/widgets.slint";
    import { Theme } from "../ui/theme.slint";
    export { SftpEntry }

    export component DragFixture inherits Window {
        preferred-width: 720px; preferred-height: 520px;
        in-out property <[SftpEntry]> items;
        in-out property <int> count;
        in-out property <bool> running-task;
        in-out property <length> panel-width: 400px;
        in-out property <bool> split;
        callback toggle(int, int);
        public function mac-command(pressed: bool) {
            Theme.is-mac = true;
            Theme.file-primary = pressed;
        }
        in-out property <string> moved-path;
        in-out property <string> moved-dir;
        in-out property <bool> moved-selection;
        in-out property <int> moves;
        // Row the checkbox of a synthetic click landed on (0-based), -1 = none.
        in-out property <int> clicked-row: -1;

        // Thin wrappers: a child's public functions are reachable from here,
        // not from the Rust side.
        public function grab(row: int, count: int, ax: length, ay: length) {
            panel.begin-drag("remote", row, count, "drag", ax, ay);
        }
        public function target(source: int, delta-y: length, multi: bool) -> int {
            return panel.resolve-drop(source, delta-y, multi);
        }
        public function release(ax: length, ay: length) {
            panel.end-drag(ax, ay);
        }

        in-out property <string> actions;
        public pure function tier(space: length) -> int {
            return StripBudget.level(space, 120px, 100px, 70px, 80px, 40px, 140px, 110px);
        }
        in-out property <float> position: 0.5;
        in-out property <int> seeks;
        PageTrack {
            x: 500px; y: 100px; width: 20px; height: 220px;
            top: root.position * 200px; size: 20px; page: 0.1;
            seek(p) => { root.position = p; root.seeks += 1; }
        }
        for local[i] in [false, true] : SftpPlaceRow {
            x: 400px; y: i * 26px; width: 300px;
            path: "/srv/data"; removable: true; movable: local;
            go => { root.actions += "go "; }
            move-up => { root.actions += "up "; }
            move-down => { root.actions += "down "; }
            remove => { root.actions += local ? "local " : "remote "; }
        }
        panel := SftpPanel {
            x: 0px; y: 0px;
            width: root.panel-width; height: 400px;
            dual: root.split;
            busy: root.running-task;
            stop-request => { root.actions += "stop "; }
            cut(path) => { root.actions += "cut " + path; }
            // No tree beside the list: the rows start at the panel's left edge.
            show-tree: false;
            entries: root.items;
            selected-count: root.count;
            refresh(path) => { root.actions += "refresh "; }
            select-range(a,b) => { root.actions += a + "-" + b + " "; }
            delete(path) => { root.actions += path; }
            toggle-select(row, prior) => {
                root.actions += "toggle " + row + ":" + prior + " ";
                root.clicked-row = row;
                root.toggle(row, prior);
            }
            move-into(path, dir) => {
                root.moved-path = path;
                root.moved-dir = dir;
                root.moved-selection = false;
                root.moves += 1;
            }
            move-selected-into(dir) => {
                root.moved-path = "";
                root.moved-dir = dir;
                root.moved-selection = true;
                root.moves += 1;
            }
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

fn entry(name: &str, path: &str, is_dir: bool, checked: bool) -> SftpEntry {
    SftpEntry {
        name: name.into(),
        full_path: path.into(),
        is_dir,
        selected: checked,
        ..Default::default()
    }
}

fn rows(entries: Vec<SftpEntry>) -> ModelRc<SftpEntry> {
    ModelRc::from(std::rc::Rc::new(slint::VecModel::from(entries)))
}

#[test]
fn a_remote_row_dropped_on_a_folder_row_moves_there() {
    std::thread::spawn(|| {
        let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        slint::platform::set_platform(Box::new(Backend(window.clone()))).unwrap();
        let ui = DragFixture::new().unwrap();

        for (index, edge) in [120., 220., 290., 370., 410., 550., 660.].into_iter().enumerate() {
            assert_eq!(ui.invoke_tier(edge - 1.), index as i32 + 1);
            assert_eq!(ui.invoke_tier(edge), index as i32 + 2);
        }

        // src (dir, row 0), logs (dir, row 1), notes.txt (file, row 2).
        ui.set_items(rows(vec![
            entry("src", "/srv/src", true, false),
            entry("logs", "/srv/logs", true, false),
            entry("notes.txt", "/srv/notes.txt", false, false),
        ]));

        // Grab row 0 inside the list and move 30px down: rows are 24px, so the
        // cursor sits inside row 1, the folder `logs`.
        ui.invoke_grab(0, 1, 200.0, 100.0);
        assert_eq!(ui.invoke_target(0, 30.0, false), 1, "30px down is row 1");
        ui.invoke_release(200.0, 130.0);

        assert_eq!(ui.get_moves(), 1, "the release must ask for exactly one move");
        assert_eq!(ui.get_moved_path(), "/srv/src");
        assert_eq!(ui.get_moved_dir(), "/srv/logs");
        assert!(!ui.get_moved_selection());

        // A file row is not a drop target.
        ui.invoke_grab(0, 1, 200.0, 100.0);
        assert_eq!(ui.invoke_target(0, 60.0, false), -1);
        ui.invoke_release(200.0, 160.0);
        assert_eq!(ui.get_moves(), 1, "a file row must not accept the drop");

        // Dropping a folder on itself (no vertical movement) is not a move.
        ui.invoke_grab(0, 1, 200.0, 100.0);
        assert_eq!(ui.invoke_target(0, 5.0, false), -1);
        ui.invoke_release(200.0, 105.0);
        assert_eq!(ui.get_moves(), 1, "a row dropped on itself must not move");

        // Releasing outside the remote list (above its content area) cancels.
        ui.invoke_grab(0, 1, 200.0, 100.0);
        ui.invoke_release(200.0, 10.0);
        assert_eq!(ui.get_moves(), 1, "a release outside the list must not move");

        // A checked set travels together: dragging checked row 0 over the
        // unchecked folder at row 1 asks for one batch move.
        ui.set_items(rows(vec![
            entry("src", "/srv/src", true, true),
            entry("logs", "/srv/logs", true, false),
            entry("notes.txt", "/srv/notes.txt", false, true),
        ]));
        ui.invoke_grab(0, 2, 200.0, 100.0);
        assert_eq!(ui.invoke_target(0, 30.0, true), 1);
        ui.invoke_release(200.0, 130.0);
        assert_eq!(ui.get_moves(), 2, "the batch must move once");
        assert!(ui.get_moved_selection());
        assert_eq!(ui.get_moved_dir(), "/srv/logs");

        // Dropping the checked set on a checked folder would half-move it into
        // itself, so the panel refuses it (the move lands on no target).
        ui.invoke_grab(0, 20, 200.0, 100.0);
        assert_eq!(ui.invoke_target(0, 5.0, true), -1);
        ui.invoke_release(200.0, 105.0);
        assert_eq!(ui.get_moves(), 2, "a checked folder cannot absorb its own drag");

        // The same gesture through real pointer events. Row positions depend on
        // the panel's chrome, so find row 0 by clicking its checkbox first.
        window.show().unwrap();
        window.set_size(slint::PhysicalSize::new(720, 520));
        slint::platform::update_timers_and_animations();
        window.request_redraw();
        window.draw_if_needed(|_| {});
        ui.set_items(rows(vec![
            entry("src", "/srv/src", true, false),
            entry("logs", "/srv/logs", true, false),
            entry("notes.txt", "/srv/notes.txt", false, false),
        ]));
        let click = |x: f32, y: f32| {
            let position = LogicalPosition::new(x, y);
            window.dispatch_event(WindowEvent::PointerMoved { position });
            window.dispatch_event(WindowEvent::PointerPressed {
                position,
                button: PointerEventButton::Left,
            });
            window.dispatch_event(WindowEvent::PointerReleased {
                position,
                button: PointerEventButton::Left,
            });
        };
        // Enter the row, then move onto each action. Hover must not unmount the button.
        for y in [13., 39.] {
            window.dispatch_event(WindowEvent::PointerMoved { position: LogicalPosition::new(450., y) });
            click(686., y);
        }
        click(636., 39.);
        click(661., 39.);
        click(450., 13.);
        assert_eq!(ui.get_actions(), "remote local up down go ");
        // The checkbox sits 8px from the row's left edge, 16px wide.
        let mut row0 = None;
        for y in (30..300).step_by(2) {
            click(14.0, y as f32);
            if ui.get_clicked_row() == 0 {
                row0 = Some(y as f32);
                break;
            }
            ui.set_clicked_row(-1);
        }
        let row0 = row0.expect("no row answered a click on its checkbox");

        let before = ui.get_moves();
        let pointer = |y: f32| {
            window.dispatch_event(WindowEvent::PointerMoved {
                position: LogicalPosition::new(200.0, y),
            });
        };
        // Grab row 0 across its middle and drop 30px lower: row 1.
        let y = row0 + 12.0;
        pointer(y);
        window.dispatch_event(WindowEvent::PointerPressed {
            position: LogicalPosition::new(200.0, y),
            button: PointerEventButton::Left,
        });
        pointer(y + 30.0);
        window.dispatch_event(WindowEvent::PointerReleased {
            position: LogicalPosition::new(200.0, y + 30.0),
            button: PointerEventButton::Left,
        });
        assert_eq!(
            ui.get_moves(),
            before + 1,
            "dragging a remote row onto the folder below it must move, through \
             the real pointer path"
        );
        assert_eq!(ui.get_moved_path(), "/srv/src");
        assert_eq!(ui.get_moved_dir(), "/srv/logs");

        use slint::platform::Key;
        let press = |key: Key| window.dispatch_event(WindowEvent::KeyPressed { text: key.into() });
        let release = |key: Key| window.dispatch_event(WindowEvent::KeyReleased { text: key.into() });
        ui.set_actions("".into());
        click(150., y);
        press(Key::Control);
        window.dispatch_event(WindowEvent::KeyPressed {text: "x".into()});
        window.dispatch_event(WindowEvent::KeyReleased {text: "x".into()});
        release(Key::Control);
        assert_eq!(ui.get_actions(), "cut /srv/src");
        ui.set_actions("".into());
        press(Key::F5);
        release(Key::F5);
        press(Key::DownArrow);
        release(Key::DownArrow);
        press(Key::Delete);
        release(Key::Delete);
        assert_eq!(ui.get_actions(), "refresh /srv/logs");
        press(Key::Shift);
        click(150., y+48.);
        release(Key::Shift);
        assert!(ui.get_actions().ends_with("1-2 "));
        press(Key::Control);
        click(150., y+24.);
        release(Key::Control);
        assert_eq!(ui.get_clicked_row(), 1);
        click(150., y);
        ui.set_actions("".into());
        press(Key::Control);
        click(150., y+24.);
        release(Key::Control);
        assert_eq!(ui.get_actions(), "toggle 1:0 ");

        click(145., y);
        ui.set_actions("".into());
        ui.invoke_mac_command(true);
        press(Key::Backspace);
        release(Key::Backspace);
        ui.invoke_mac_command(false);
        assert_eq!(ui.get_actions(), "/srv/src");

        click(510., 202.);
        assert_eq!(ui.get_seeks(), 0);
        click(510., 300.);
        assert!((ui.get_position() - 0.6).abs() < 0.001);
        window.dispatch_event(WindowEvent::PointerPressed {
            position: LogicalPosition::new(510., 225.), button: PointerEventButton::Left,
        });
        window.dispatch_event(WindowEvent::PointerMoved { position: LogicalPosition::new(510., 245.) });
        window.dispatch_event(WindowEvent::PointerReleased {
            position: LogicalPosition::new(510., 245.), button: PointerEventButton::Left,
        });
        assert!((ui.get_position() - 0.7).abs() < 0.001);
        let position = LogicalPosition::new(510., 125.);
        window.dispatch_event(WindowEvent::PointerMoved { position });
        window.dispatch_event(WindowEvent::PointerPressed { position, button: PointerEventButton::Left });
        assert!((ui.get_position() - 0.6).abs() < 0.001);
        std::thread::sleep(std::time::Duration::from_millis(430));
        slint::platform::update_timers_and_animations();
        assert!(ui.get_position() < 0.6);
        window.dispatch_event(WindowEvent::PointerReleased { position, button: PointerEventButton::Left });

        // Exercise the production binding with a new snapshot per transaction.
        // Compare the rendered checkbox and row after moving the pointer away.
        use slint::{ComponentHandle as _, Model as _};
        let weak = ui.as_weak();
        ui.on_toggle(move |index, prior| {
            let ui = weak.upgrade().unwrap();
            let mut items: Vec<_> = ui.get_items().iter().collect();
            if prior >= 0 { items[prior as usize].selected = true; }
            let e = &mut items[index as usize];
            e.selected = !e.selected;
            ui.set_count(items.iter().filter(|e| e.selected).count() as i32);
            ui.set_items(rows(items));
        });
        let sample = || {
            window.dispatch_event(WindowEvent::PointerMoved { position: LogicalPosition::new(600., 450.) });
            slint::platform::update_timers_and_animations();
            let size = window.size();
            let width = size.width as usize;
            let mut pixels = vec![slint::Rgb8Pixel::default(); width*size.height as usize];
            window.request_redraw();
            window.draw_if_needed(|r| {r.render(&mut pixels, width);});
            let row = (row0 + 8.) as usize;
            [row, row+24, row+48].map(|j| (pixels[j*width+11],pixels[j*width+26]))
        };
        click(150., y);
        let before = sample();
        press(Key::Control);
        click(150., y+24.);
        let selected = sample();
        assert_eq!(ui.get_count(),2);
        assert_ne!(before[0].0,selected[0].0);
        assert_ne!(before[1].0,selected[1].0);
        assert_ne!(before[1].1,selected[1].1);
        click(150., y+48.);
        assert_eq!(ui.get_count(),3);
        click(150., y+24.);
        release(Key::Control);
        assert_eq!(ui.get_count(),2);
        assert_eq!(sample()[1],before[1]);
        ui.set_actions("".into());
        press(Key::Shift);
        click(150., y);
        release(Key::Shift);
        assert_eq!(ui.get_actions(),"1-0 ");

        // Locate the stop glyph by the pixels which switch from muted to red.
        let paint = |busy| {
            ui.set_running_task(busy);
            slint::platform::update_timers_and_animations();
            let mut buf = vec![slint::Rgb8Pixel::default();720*520];
            window.request_redraw();
            window.draw_if_needed(|r| {r.render(&mut buf,720);});
            buf
        };
        for (width,split) in [(400.,false),(700.,false),(700.,true)] {
            ui.set_panel_width(width);
            ui.set_split(split);
            let idle=paint(false);
            let active=paint(true);
            let pos=(0..720*130).find(|&i| active[i]!=idle[i] && active[i].r > active[i].g.saturating_add(35))
                .unwrap_or_else(||panic!("missing stop indicator for {width}, split={split}"));
            let (x,y)=((pos%720) as f32,(pos/720) as f32);
            ui.set_actions("".into());
            click(x,y);
            assert_eq!(ui.get_actions(),"stop ");
            paint(false);
            click(x,y);
            assert_eq!(ui.get_actions(),"stop ");
        }
    })
    .join()
    .unwrap();
}
