//! YooCli #32. Record the face actually passed to the software rasterizer.
//! Opt-in, bounded, no input text, glyph IDs, terminal contents or font paths.
use i_slint_common::sharedfontique::fontique;
use i_slint_core::graphics::FontRequest;
use skrifa::{MetadataProvider, string::StringId};
use std::{collections::HashSet, fs::File, io::Write, sync::{Mutex, OnceLock}};

type Key = (u64, u32, i32, u32, u32, bool, alloc::string::String, alloc::vec::Vec<i16>);
static TRACE: OnceLock<Option<Mutex<(File, HashSet<Key>)>>> = OnceLock::new();

pub(super) fn enabled() -> bool {
    TRACE.get_or_init(|| {
        let path = std::env::var_os("YOOCLI_FONT_TRACE")?;
        let file = File::options().write(true).create_new(true).open(path).ok()?;
        Some(Mutex::new((file, HashSet::new())))
    }).is_some()
}

pub(super) fn record(request: &FontRequest, scale: f32, size: f32, blob: &fontique::Blob<u8>,
                     index: u32, coords: &[i16], synthesis: &fontique::Synthesis, hinted: bool) {
    let Some(Some(trace)) = TRACE.get() else { return };
    let Ok(mut trace) = trace.lock() else { return };
    if trace.1.len() >= 1024 { return; }
    let family = request.family.as_deref().unwrap_or_default();
    let weight = request.weight.unwrap_or(400);
    let bold = synthesis.embolden();
    if !trace.1.insert((blob.id(), index, weight, scale.to_bits(), size.to_bits(), bold, family.into(), coords.into())) {
        return;
    }
    let Ok(face) = skrifa::FontRef::from_index(blob.data(), index) else { return };
    let name = face.localized_strings(StringId::FULL_NAME).english_or_first();
    let face_weight = face.attributes().weight.value();
    let axes = synthesis.variation_settings();
    let _ = writeln!(trace.0, "software scale={scale} px={size} requested={family:?}/{weight} face={:?} index={index} base_weight={face_weight} axes={axes:?} coords={coords:?} synthetic_bold={bold} hint={hinted}",
        name.map(|n| alloc::format!("{n}")));
}
