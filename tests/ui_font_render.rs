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
        in property <string> family: "Meatshell Mono";
        in property <string> sample-text: "Aa0O1Il 0123456789";
        Text {
            text: root.sample-text;
            color: #000000;
            font-family: root.family;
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
    let samples = std::env::var_os("YOOCLI_FONT_SAMPLE_DIR").map(std::path::PathBuf::from);
    for scale_factor in [1.0, 1.25] {
        window.dispatch_event(slint::platform::WindowEvent::ScaleFactorChanged { scale_factor });
        window.set_size(slint::PhysicalSize::new(240, 50));
        let render = |weight| {
            sample.set_weight(weight);
            window.request_redraw();
            let mut pixels = vec![Rgb8Pixel::default(); 240 * 50];
            window.draw_if_needed(|r| { r.render(&mut pixels, 240); });
            pixels
        };
        let draw = |weight| {
            render(weight).iter().map(|p| 255 - p.r as u32).sum::<u32>()
        };
        let regular = draw(400);
        let semibold = draw(600);
        let bold = draw(700);
        eprintln!("scale={scale_factor} regular={regular} semibold={semibold} bold={bold}");
        assert!(regular > 0 && bold > semibold && semibold > regular);
        assert_eq!(regular, draw(400));

        // Store unscaled rows in request order. The renderer trace identifies
        // substitutions on runners without a requested system font.
        if let Some(dir) = &samples {
            std::fs::create_dir_all(dir).unwrap();
            let mut sheet = Vec::new();
            let families = if cfg!(windows) {
                ["Segoe UI", "Consolas", "Microsoft YaHei UI"]
            } else {
                ["Helvetica Neue", "Menlo", "PingFang SC"]
            };
            for (family, text) in families.into_iter().zip([
                "Settings 0123", "Aa0O1Il 0123456789", "设置 终端 字体 123"
            ]) {
                sample.set_family(family.into());
                sample.set_sample_text(text.into());
                for weight in [400, 600, 700] {
                    let pixels = render(weight);
                    assert!(pixels.iter().any(|p| p.r < 255));
                    sheet.extend(pixels.iter().flat_map(|p| [p.r, p.g, p.b]));
                }
            }
            image::save_buffer(dir.join(format!("sample-{scale_factor}.png")),
                               &sheet, 240, 450, image::ExtendedColorType::Rgb8).unwrap();
            sample.set_family("Meatshell Mono".into());
            sample.set_sample_text("Aa0O1Il 0123456789".into());
        }
    }
}
