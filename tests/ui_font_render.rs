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

/// Opt-in comparison with the face and sizes reported in #32. The font files
/// are local test inputs, never installed or bundled with the application.
#[test]
fn sarasa_small_text() {
    let Some(dir) = std::env::var_os("YOOCLI_SARASA_DIR").map(std::path::PathBuf::from) else {
        return;
    };
    let out = std::path::PathBuf::from(std::env::var_os("YOOCLI_FONT_SAMPLE_DIR").unwrap());
    std::fs::create_dir_all(&out).unwrap();
    let enhanced = std::env::var_os("YOOCLI_TEST_CONTRAST").is_some();
    i_slint_backend_winit::set_small_text_contrast(enhanced);
    slint::slint! {
        export component Rows inherits Window {
            background: #000;
            in property <float> spacing;
            in property <int> weight;
            in property <bool> gray;
            for i in 5 : Text {
                text: "Aa0O1Il 0123456789 中文测试 日本語 한글";
                x: 0px;
                y: i * self.preferred-height * root.spacing;
                font-size: 12px;
                font-family: "Sarasa Fixed SC";
                color: root.gray ? #c0c0c0 : #fff;
                font-weight: root.weight;
            }
        }
    }
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    slint::platform::set_platform(Box::new(Backend(window.clone()))).unwrap();
    let sample = Rows::new().unwrap();
    for face in ["Regular", "Bold"] {
        window.renderer().register_font_from_path(&dir.join(format!("SarasaFixedSC-{face}.ttf"))).unwrap();
    }
    sample.show().unwrap();
    for scale_factor in [1.0, 1.25] {
        window.dispatch_event(slint::platform::WindowEvent::ScaleFactorChanged { scale_factor });
        window.set_size(slint::PhysicalSize::new(360, 130));
        let mut sheet = Vec::new();
        for spacing in [1.0, 0.9] {
            sample.set_spacing(spacing);
            for weight in [400, 700] {
                sample.set_weight(weight);
                for gray in [false, true] {
                    sample.set_gray(gray);
                    window.request_redraw();
                    let mut pixels = vec![Rgb8Pixel::default(); 360 * 130];
                    window.draw_if_needed(|r| { r.render(&mut pixels, 360); });
                    let ink: u32 = pixels.iter().map(|p| u32::from(p.r)).sum();
                    assert!(ink > 0);
                    eprintln!("{scale_factor} {spacing} {weight} {gray} ink={ink}");
                    sheet.extend(pixels.iter().flat_map(|p| [p.r, p.g, p.b]));
                }
            }
        }
        image::save_buffer(out.join(format!("sarasa-{scale_factor}-{enhanced}.png")),
                           &sheet, 360, 1040, image::ExtendedColorType::Rgb8).unwrap();
    }
}
