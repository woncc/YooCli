//! Exercise the real tab strip, popup and mixed-font probes without an SSH server.
use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};
use slint::platform::{PointerEventButton, WindowAdapter, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, Rgb8Pixel};
use std::rc::Rc;

slint::slint! {
    import "../ui/fonts/MaterialIcons-Regular.ttf";
    import "../ui/fonts/MeatshellMono-Regular.ttf";
    import { Theme, TerminalMeasure } from "../ui/theme.slint";
    import { TabBar, LaunchItem } from "../ui/tabs.slint";
    export { LaunchItem }

    export component Fixture inherits Window {
        preferred-width: 480px; preferred-height: 420px;
        in-out property <int> density <=> Theme.tab-density;
        in-out property <bool> enabled <=> Theme.launch-menu-enabled;
        in property <bool> masked;
        in property <[LaunchItem]> hosts;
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
        TabBar {
            width: parent.width; y: 0px; show-new-tab: false;
            mask-list: root.masked; lang-en: true;
            saved-ssh-items => { return root.hosts; }
            open-saved(id, force) => { root.result = id + (force ? "+" : ""); }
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
fn launch_in_place_or_force_new_and_align_text() {
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    slint::platform::set_platform(Box::new(Backend(window.clone()))).unwrap();
    let f = Fixture::new().unwrap();
    f.set_hosts(slint::ModelRc::new(slint::VecModel::from(vec![
        LaunchItem { id: "node".into(), name: "Group / demo".into() }
    ])));
    f.show().unwrap();
    window.set_size(slint::PhysicalSize::new(480, 420));
    frame(&window);
    click(&window, 12., 18.);
    if let Some(path) = std::env::var_os("YOOCLI_LAUNCH_SAMPLE") {
        let pixels: Vec<_> = frame(&window).iter().flat_map(|p| [p.r, p.g, p.b]).collect();
        image::save_buffer(path, &pixels, 480, 420, image::ExtendedColorType::Rgb8).unwrap();
    }
    click(&window, 70., 78.);
    assert_eq!(f.get_result(), "node");
    f.set_density(2);
    f.set_masked(true);
    frame(&window);
    click(&window, 12., 13.);
    let masked = frame(&window);
    click(&window, 254., 68.);
    assert_eq!(f.get_result(), "node+");
    // Changing the underlying group and name must not change a masked row.
    f.set_hosts(slint::ModelRc::new(slint::VecModel::from(vec![
        LaunchItem { id: "other".into(), name: "Different group / private".into() }
    ])));
    click(&window, 12., 13.);
    let other = frame(&window);
    assert!(masked[56 * 480..81 * 480] == other[56 * 480..81 * 480]);
    click(&window, 400., 200.);
    f.set_enabled(false);
    frame(&window);
    click(&window, 12., 13.);
    click(&window, 70., 68.);
    assert_eq!(f.get_result(), "node+");
    for scale_factor in [1., 1.25, 1.5] {
        window.dispatch_event(WindowEvent::ScaleFactorChanged { scale_factor });
        for spacing in [0.8, 1., 1.2] {
            f.set_spacing(spacing);
            assert!(f.get_primary() > 0.);
            assert!((f.get_primary() - f.get_asian()).abs() < 0.01);
        }
    }
}
