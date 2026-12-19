use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};
use slint::platform::{Platform, WindowAdapter, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, Rgb8Pixel};
use std::rc::Rc;

slint::slint! {
    import { HoverHint, HintArea, HintOverlay } from "../ui/hover_hint.slint";
    export component HintFixture inherits Window {
        width: 260px;
        height: 200px;
        background: #222222;
        out property <string> hint: HoverHint.label;
        in property <bool> english;
        for side in [0, 1] : Rectangle {
            x: side * 236px;
            y: side * 176px;
            width: 24px;
            height: 24px;
            clip: true;
            HintArea { hint: root.english ? "Collapse quick connect" : "收起快速连接"; }
        }
        HintOverlay { width: parent.width; height: parent.height; }
    }
}

struct Backend(Rc<MinimalSoftwareWindow>);
impl Platform for Backend {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
        Ok(self.0.clone())
    }
}

#[test]
fn clipped_corner_buttons_paint_inside_the_window_away_from_the_pointer() {
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    slint::platform::set_platform(Box::new(Backend(window.clone()))).unwrap();
    let ui = HintFixture::new().unwrap();
    ui.show().unwrap();
    window.set_size(slint::PhysicalSize::new(260, 200));
    let frame = |x, y| {
        window.dispatch_event(WindowEvent::PointerMoved { position: LogicalPosition::new(x,y) });
        slint::platform::update_timers_and_animations();
        let mut pixels = vec![Rgb8Pixel::default(); 260 * 200];
        window.request_redraw();
        window.draw_if_needed(|renderer| { renderer.render(&mut pixels, 260); });
        pixels
    };
    let blank = frame(130., 100.);
    for (x,y,rows) in [(12.,12.,30..80), (248.,188.,120..170)] {
        ui.set_english(false);
        frame(x,y);
        assert_eq!(ui.get_hint(), "收起快速连接");
        ui.set_english(true);
        let painted = frame(x,y);
        assert_eq!(ui.get_hint(), "Collapse quick connect");
        let count = painted.iter().enumerate().filter(|(i,p)| {
            rows.contains(&(i/260)) && (24..236).contains(&(i%260)) && **p != blank[*i]
        }).count();
        assert!(count > 500, "tooltip painted only {count} pixels outside the clip");
        frame(130.,100.);
        assert!(ui.get_hint().is_empty());
    }
}
