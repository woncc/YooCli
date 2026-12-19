//! #32: request bold with only the regular face registered. Test pixels, not
//! just the requested weight, and switch back to catch a poisoned glyph cache.
use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};
use slint::platform::WindowAdapter;
use slint::{ComponentHandle, Rgb8Pixel};
use std::rc::Rc;

slint::slint! {
    import "../ui/fonts/MeatshellMono-Regular.ttf";
    export component FontSample inherits Window {
        background: #ffffff;
        in property <int> weight: 400;
        Text {
            text: "Aa0O1Il 0123456789";
            color: #000000;
            font-family: "Meatshell Mono";
            font-size: 13px;
            font-weight: root.weight;
        }
    }
}

struct Backend(Rc<MinimalSoftwareWindow>);

impl slint::platform::Platform for Backend {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
        Ok(self.0.clone())
    }
}

#[test]
fn missing_bold_face_increases_ink_without_changing_regular() {
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    slint::platform::set_platform(Box::new(Backend(window.clone()))).unwrap();
    let sample = FontSample::new().unwrap();
    sample.show().unwrap();
    for scale_factor in [1.0, 1.25] {
        window.dispatch_event(slint::platform::WindowEvent::ScaleFactorChanged { scale_factor });
        window.set_size(slint::PhysicalSize::new(240, 50));
        let draw = |weight| {
            sample.set_weight(weight);
            window.request_redraw();
            let mut pixels = vec![Rgb8Pixel::default(); 240 * 50];
            window.draw_if_needed(|r| { r.render(&mut pixels, 240); });
            pixels.iter().map(|p| 255 - p.r as u32).sum::<u32>()
        };
        let regular = draw(400);
        let semibold = draw(600);
        let bold = draw(700);
        eprintln!("scale={scale_factor} regular={regular} semibold={semibold} bold={bold}");
        assert!(regular > 0 && bold > semibold && semibold > regular);
        assert_eq!(regular, draw(400));
    }
}
