//! Exercise the real tab strip, popup and mixed-font probes without an SSH server.
use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};
use slint::platform::{PointerEventButton, WindowAdapter, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, Rgb8Pixel};
use std::rc::Rc;

slint::slint! {
    import "../ui/fonts/MaterialIcons-Regular.ttf";
    import "../ui/fonts/MeatshellMono-Regular.ttf";
    import { Theme, TerminalMeasure } from "../ui/theme.slint";
    import { TabBar, TabInfo } from "../ui/tabs.slint";
    export { TabInfo }

    export component Fixture inherits Window {
        preferred-width: 480px; preferred-height: 420px;
        in-out property <int> density <=> Theme.tab-density;
        out property <length> offset: bar.offset;
        in property <bool> masked;
        in property <[TabInfo]> hosts;
        in-out property <string> result;
        in property <float> spacing: 1;
        init => {
            Theme.metrics.asian-family = "Meatshell Mono";
            Theme.metrics.asian-size = 17;
        }
        measure := TerminalMeasure { terminal-line-spacing: root.spacing; }
        a := Text { text: "M"; font-family: Theme.term-font-family; font-size: Theme.term-font-size; opacity: 0; }
        b := Text { text: "M"; font-family: Theme.asian-family; font-size: 17px; opacity: 0; }
        out property <length> primary: measure.primary-y + a.font-metrics.ascent;
        out property <length> asian: measure.asian-y + b.font-metrics.ascent;
        bar := TabBar {
            width: parent.width; y: 0px;
            mask-list: root.masked; lang-en: true;
            tabs: root.hosts;
            active-id: root.result;
            new-tab => { root.result = "+"; }
            list-tabs => { return root.hosts; }
            switch-to(id) => { root.result = id; }
            tab-selected(id) => { root.result = id; }
        }
    }
}
struct Backend(Rc<MinimalSoftwareWindow>);
impl slint::platform::Platform for Backend {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
        Ok(self.0.clone())
    }
}

fn frame(window: &MinimalSoftwareWindow) -> Vec<Rgb8Pixel> {
    slint::platform::update_timers_and_animations();
    window.request_redraw();
    let mut pixels = vec![Rgb8Pixel::default(); 480 * 420];
    window.draw_if_needed(|r| {
        r.render(&mut pixels, 480);
    });
    pixels
}

fn click(window: &MinimalSoftwareWindow, x: f32, y: f32) {
    let position = LogicalPosition::new(x, y);
    let button = PointerEventButton::Left;
    window.dispatch_event(WindowEvent::PointerMoved { position });
    window.dispatch_event(WindowEvent::PointerPressed { position, button });
    window.dispatch_event(WindowEvent::PointerReleased { position, button });
    frame(window);
}

#[test]
fn overflow_controls_switcher_and_text_alignment() {
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    slint::platform::set_platform(Box::new(Backend(window.clone()))).unwrap();
    let f = Fixture::new().unwrap();
    f.show().unwrap();
    window.set_size(slint::PhysicalSize::new(480, 420));
    frame(&window);
    click(&window, 14., 18.);
    assert_eq!(f.get_result(), "+");
    f.set_hosts(slint::ModelRc::new(slint::VecModel::from((0..18).map(|i| TabInfo {
        id: format!("t{i}").into(), title: format!("Demo session {i}").into(),
        kind: "terminal".into(), ..Default::default()
    }).collect::<Vec<_>>())));
    f.set_result("t0".into());
    frame(&window);
    // Allow the initial selection reveal to finish before manually scrolling.
    std::thread::sleep(std::time::Duration::from_millis(10));
    frame(&window);
    click(&window, 438., 18.);
    assert!(f.get_offset() < 0.);
    assert_eq!(f.get_result(), "t0");
    click(&window, 412., 18.);
    assert_eq!(f.get_offset(), 0.);
    let button = PointerEventButton::Left;
    let position = LogicalPosition::new(438., 18.);
    window.dispatch_event(WindowEvent::PointerMoved { position });
    window.dispatch_event(WindowEvent::PointerPressed { position, button });
    frame(&window);
    std::thread::sleep(std::time::Duration::from_millis(125));
    frame(&window);
    window.dispatch_event(WindowEvent::PointerReleased { position, button });
    assert!(f.get_offset() <= -240.);
    assert_eq!(f.get_result(), "t0");
    click(&window, 412., 18.);
    click(&window, 412., 18.);
    assert_eq!(f.get_offset(), 0.);
    window.dispatch_event(WindowEvent::PointerScrolled {
        position: LogicalPosition::new(60., 18.), delta_x: 0., delta_y: -20.,
    });
    frame(&window);
    assert!(f.get_offset() < -120., "wheel offset {}", f.get_offset());
    assert_eq!(f.get_result(), "t0");
    click(&window, 463., 18.);
    click(&window, 280., 84.);
    assert_eq!(f.get_result(), "t1");
    std::thread::sleep(std::time::Duration::from_millis(10));
    frame(&window);
    assert!(f.get_offset() > -220., "selected tab must scroll into view");
    f.set_density(2);
    f.set_masked(true);
    frame(&window);
    click(&window, 463., 13.);
    click(&window, 280., 104.);
    assert_eq!(f.get_result(), "t2");
    for scale_factor in [1., 1.25, 1.5] {
        window.dispatch_event(WindowEvent::ScaleFactorChanged { scale_factor });
        for spacing in [0.8, 1., 1.2] {
            f.set_spacing(spacing);
            assert!(f.get_primary() > 0.);
            assert!((f.get_primary() - f.get_asian()).abs() < 0.01);
        }
    }
}
