//! UI and terminal font discovery.

use super::*;

use i_slint_core::textlayout::sharedparley::fontique;

/// Choose a UI font family that fontdb can actually resolve, falling back to the
/// embedded "Meatshell Mono" when the system font database is empty/unreadable.
///
/// macOS 26 (Tahoe) shipped a system where fontdb couldn't register the named
/// CJK font ("PingFang SC"), so hard-coding that name made the whole UI render
/// blank (#129). This probes the loaded faces and picks the first CJK-capable
/// family that exists; if none do, it returns the embedded font so the window is
/// still visible (Latin text shows; CJK may tofu — far better than a blank UI).
///
/// Emits a one-line WARN summary (faces loaded + chosen font) so the choice lands
/// in `error.log` for diagnostics without needing RUST_LOG.
pub(super) fn resolve_ui_font_family(lists: &FontLists) -> slint::SharedString {
    use fontdb::{Database, Family, Query, Stretch, Style, Weight};

    // Diagnostic / escape hatch (#129): force a specific UI font without a rebuild.
    // e.g. MEATSHELL_UI_FONT="Meatshell Mono" to test whether the embedded font
    // renders when system fonts don't. Empty value is ignored.
    if let Some(f) = std::env::var_os("MEATSHELL_UI_FONT") {
        let f = f.to_string_lossy().into_owned();
        if !f.trim().is_empty() {
            tracing::debug!(font = %f, "ui-font: overridden via MEATSHELL_UI_FONT");
            return f.into();
        }
    }

    if cfg!(windows) {
        // The DirectWrite collection may expose different names from fontdb.
        // Prefer a loadable face with Chinese coverage in the actual renderer.
        for name in ["Microsoft YaHei UI", "Microsoft YaHei", "SimHei", "SimSun"] {
            if let Some(found) = lists.chinese.iter().find(|n| n.eq_ignore_ascii_case(name)) {
                return found.clone();
            }
        }
        return lists.chinese.first().or(lists.asian.first()).or(lists.ui.first())
            .cloned().unwrap_or_else(|| crate::terminal::BUNDLED_TERM_FONT.into());
    }

    let mut db = Database::new();
    db.load_system_fonts();
    let face_count = db.faces().count();

    // CJK-capable system families, most-preferred first, per platform. The UI
    // default font must cover CJK because TextInput doesn't glyph-fallback (#54).
    //
    // macOS note (#129): the modern system CJK fonts (PingFang SC, Hiragino) fail
    // to rasterize under femtovg on some macOS 26 machines — fontdb finds them but
    // every glyph comes out blank. The older Heiti/Songti faces render fine and
    // ship on every macOS, so we prefer them and keep PingFang only as a late
    // fallback. (Verified on an M2/macOS 26: Heiti SC/STHeiti/Songti SC render,
    // PingFang/Hiragino don't.) Power users can still force one via
    // MEATSHELL_UI_FONT. Heiti SC is a clean sans-serif (better for UI than the
    // serif Songti), so it leads.
    #[cfg(target_os = "macos")]
    let candidates: &[&str] = &[
        "Heiti SC",
        "STHeiti",
        "Songti SC",
        "PingFang SC",
        "Hiragino Sans GB",
    ];
    #[cfg(not(target_os = "macos"))]
    let candidates: &[&str] = &[
        "Noto Sans CJK SC",
        "Noto Sans CJK",
        "Source Han Sans SC",
        "WenQuanYi Micro Hei",
        "Droid Sans Fallback",
    ];

    for name in candidates {
        let q = Query {
            families: &[Family::Name(name)],
            weight: Weight::NORMAL,
            stretch: Stretch::Normal,
            style: Style::Normal,
        };
        if db.query(&q).is_some() {
            tracing::debug!(
                faces = face_count,
                font = name,
                "ui-font: using system CJK font"
            );
            return (*name).into();
        }
    }

    // No preferred family resolved. List what *is* available (if anything) so the
    // log shows whether enumeration is empty or just missing our candidates (#129).
    if face_count > 0 {
        let mut fams: Vec<String> = db
            .faces()
            .filter_map(|f| f.families.first().map(|(n, _)| n.clone()))
            .collect();
        fams.sort();
        fams.dedup();
        let sample: Vec<String> = fams.into_iter().take(40).collect();
        tracing::warn!(faces = face_count, available = ?sample,
            "ui-font: no preferred CJK font resolved; listing available families");
    }
    tracing::warn!(
        faces = face_count,
        "ui-font: falling back to embedded 'Meatshell Mono' (system fonts unusable, #129)"
    );
    "Meatshell Mono".into()
}

#[derive(Default)]
pub(super) struct FontLists {
    chinese: Vec<slint::SharedString>,
    pub mono: Vec<slint::SharedString>,
    pub asian: Vec<slint::SharedString>,
    pub ui: Vec<slint::SharedString>,
}

// Query a named family directly. Generic fallback must not turn a missing
// family into a successful hit. Keep the face index for TTC/OTC collections.
fn normal_face(collection: &mut fontique::Collection, name: &str) -> Option<(fontique::Blob<u8>, u32)> {
    let family = collection.family_by_name(name)?;
    let face = family.match_font(Default::default(), Default::default(), Default::default(), false)?;
    Some((face.load(None)?, face.index()))
}

fn renderer_fonts(collection: &mut fontique::Collection) -> FontLists {
    let mut names: Vec<_> = collection.family_names().map(str::to_owned).collect();
    names.sort();
    names.dedup();
    let mut lists = FontLists::default();
    lists.mono.push("YooCli Mono".into());
    for name in names {
        if name.starts_with(['.', '@']) || name == crate::terminal::BUNDLED_TERM_FONT || name == "YooCli Mono" {
            continue;
        }
        let Some((blob, index)) = normal_face(collection, &name) else { continue };
        let Ok(face) = ttf_parser::Face::parse(blob.data(), index) else { continue };
        let has = |ch| face.glyph_index(ch).is_some();
        if has('中') {
            lists.chinese.push(name.as_str().into());
        }
        if has('中') || has('あ') || has('한') {
            lists.asian.push(name.as_str().into());
        }
        if !['A', 'a', '0', '?'].into_iter().all(has) {
            continue;
        }
        lists.ui.push(name.as_str().into());
        // Some variable monospace fonts omit the fixed-pitch flag. Check
        // actual advances at the default instance instead of trusting the flag.
        let advance = |ch| face.glyph_hor_advance(face.glyph_index(ch)?);
        if let Some(cell) = advance('M').filter(|width| *width > 0) {
            if (' '..='~').all(|ch| advance(ch) == Some(cell)) {
                lists.mono.push(name.into());
            }
        }
    }
    lists
}

pub(super) fn installed_font_lists(window: &slint::Window) -> FontLists {
    if cfg!(windows) {
        let ctx = i_slint_core::window::WindowInner::from_pub(window).context();
        return renderer_fonts(&mut ctx.font_context().borrow_mut().inner.collection);
    }
    let mut db = fontdb::Database::new();
    db.load_system_fonts();
    let mut names: Vec<String> = db
        .faces()
        .filter(|f| f.monospaced)
        .filter_map(|f| f.families.first().map(|(n, _)| n.clone()))
        .collect();
    names.sort();
    names.dedup();
    // Surface the built-in glyph-complete font first so it's selectable and the
    // default selection is shown — it isn't a system face so fontdb won't list it
    // (#114).
    names.retain(|n| n != crate::terminal::BUNDLED_TERM_FONT && n != "YooCli Mono");
    let mut out = vec![slint::SharedString::from("YooCli Mono")];
    out.extend(names.into_iter().map(slint::SharedString::from));

    // A CJK face need not be monospaced. Inspect one regular face per family,
    // without building a full coverage table for every system font.
    let mut asian = Vec::new();
    let mut ui = Vec::new();
    for face in db.faces().filter(|f| f.style == fontdb::Style::Normal && f.weight == fontdb::Weight::NORMAL) {
        let Some((name, _)) = face.families.first() else { continue };
        if name.starts_with('.') { continue; }
        if db.with_face_data(face.id, |data, index| {
            ttf_parser::Face::parse(data, index).is_ok_and(|font| {
                // Exclude symbol-only faces from the interface picker.
                if ['A', 'a', '0', '?'].iter().all(|&ch| font.glyph_index(ch).is_some()) {
                    ui.push(name.clone());
                }
                ['中', 'あ', '한'].iter().any(|&ch| font.glyph_index(ch).is_some())
            })
        }) == Some(true) {
            asian.push(name.clone());
        }
    }
    asian.sort();
    asian.dedup();
    ui.sort();
    ui.dedup();
    FontLists {
        chinese: Vec::new(),
        mono: out,
        asian: asian.into_iter().map(Into::into).collect(),
        ui: ui.into_iter().map(Into::into).collect(),
    }
}

/// System families tried, in order, for glyphs the terminal font lacks (#461).
/// Symbol-heavy fonts first; a Nerd Font symbols-only face wins when present
/// so Powerline/devicon glyphs in prompts render too. Each list ends with a
/// Korean (KS X 1001) face for the enclosed CJK symbols the others lack, such
/// as `㉿` (U+327F) in Kali's default `┌──(user㉿host)` prompt, which otherwise
/// showed as a blank two-cell gap (#559).
#[cfg(target_os = "windows")]
const GLYPH_FALLBACK_FAMILIES: &[&str] = &[
    "Symbols Nerd Font Mono",
    "Segoe UI Symbol",
    "Cambria Math",
    "Segoe UI",
    "Microsoft YaHei",
    "Malgun Gothic",
];
#[cfg(target_os = "macos")]
const GLYPH_FALLBACK_FAMILIES: &[&str] = &[
    "Symbols Nerd Font Mono",
    "Menlo",
    "Apple Symbols",
    "Zapf Dingbats",
    "STIX Two Math",
    "Apple SD Gothic Neo",
];
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
const GLYPH_FALLBACK_FAMILIES: &[&str] = &[
    "Symbols Nerd Font Mono",
    "DejaVu Sans Mono",
    "Noto Sans Mono",
    "DejaVu Sans",
    "Noto Sans Symbols 2",
    "Noto Sans Symbols",
    "Noto Sans Math",
    "Symbola",
    "Noto Sans CJK KR",
    "Noto Sans CJK SC",
    "NanumGothic",
];

fn face_coverage(db: &fontdb::Database, family: &str) -> Option<crate::terminal::Coverage> {
    use fontdb::{Family, Query, Stretch, Style, Weight};
    let id = db.query(&Query {
        families: &[Family::Name(family)],
        weight: Weight::NORMAL,
        stretch: Stretch::Normal,
        style: Style::Normal,
    })?;
    db.with_face_data(id, |data, index| {
        crate::terminal::Coverage::from_font_data(data, index)
    })
    .flatten()
}

/// Build the glyph-fallback table for `term_family` (empty = bundled font).
/// `None` when the terminal font can't be read (we can't tell what it lacks)
/// or no fallback family is installed; rendering then stays as before.
fn build_glyph_fallback(term_family: &str) -> Option<crate::terminal::GlyphFallback> {
    use crate::terminal::{Coverage, GlyphFallback, BUNDLED_TERM_FONT};
    let mut coverage: Box<dyn FnMut(&str) -> Option<Coverage>> = if cfg!(windows) {
        // This runs on the worker, not in the UI thread's FontContext.
        let mut db = fontique::Collection::new(Default::default());
        Box::new(move |name| {
            let (blob, index) = normal_face(&mut db, name)?;
            Coverage::from_font_data(blob.data(), index)
        })
    } else {
        let mut db = fontdb::Database::new();
        db.load_system_fonts();
        Box::new(move |name| face_coverage(&db, name))
    };
    let primary = if term_family == BUNDLED_TERM_FONT {
        Coverage::bundled()
    } else {
        coverage(term_family)?
    };
    let fallbacks: Vec<_> = GLYPH_FALLBACK_FAMILIES
        .iter()
        .filter(|family| !family.eq_ignore_ascii_case(term_family))
        .filter_map(|family| {
            coverage(family)
                .map(|coverage| (slint::SharedString::from(*family), coverage))
        })
        .collect();
    tracing::debug!(
        term_font = term_family,
        fallbacks = ?fallbacks.iter().map(|(family, _)| family.as_str()).collect::<Vec<_>>(),
        "terminal glyph fallback resolved"
    );
    (!fallbacks.is_empty()).then(|| GlyphFallback::new(primary, fallbacks))
}

/// (Re)build the terminal glyph-fallback table for the current terminal font on
/// a background thread (font enumeration and cmap parsing stay off the UI
/// thread), then redraw this window's terminals so already-printed prompts pick
/// up the fallback. Repeated calls for the same family are no-ops (#461).
pub(super) fn refresh_glyph_fallback(term_family: &str, window: &AppWindow, bufs: &TermBuffers) {
    use std::sync::Mutex;
    static CURRENT: Mutex<Option<String>> = Mutex::new(None);

    let family = if term_family.trim().is_empty() {
        crate::terminal::BUNDLED_TERM_FONT.to_string()
    } else {
        term_family.to_string()
    };
    {
        let mut current = CURRENT.lock().unwrap_or_else(|e| e.into_inner());
        if current.as_deref() == Some(family.as_str()) {
            return;
        }
        *current = Some(family.clone());
    }

    let weak = window.as_weak();
    let bufs = bufs.clone();
    let spawned = std::thread::Builder::new()
        .name("glyph-fallback".into())
        .spawn(move || {
            let fallback = build_glyph_fallback(&family);
            // A newer font choice may have superseded this one meanwhile.
            if CURRENT.lock().unwrap_or_else(|e| e.into_inner()).as_deref() != Some(family.as_str())
            {
                return;
            }
            crate::terminal::install_glyph_fallback(fallback);
            let _ = weak.upgrade_in_event_loop(move |window| {
                let tab_ids: Vec<String> = bufs.lock().unwrap().keys().cloned().collect();
                for tab_id in tab_ids {
                    rebuild_tab_display(&window, &bufs, &tab_id);
                }
            });
        });
    if let Err(error) = spawned {
        tracing::warn!(%error, "failed to start glyph-fallback thread");
    }
}

#[cfg(test)]
mod glyph_fallback_tests {
    use super::*;

    #[test]
    fn renderer_picker_checks_loaded_faces_without_generic_fallback() {
        let mut db = fontique::Collection::new(fontique::CollectionOptions {
            system_fonts: false, ..Default::default()
        });
        let font = include_bytes!("../../ui/fonts/MeatshellMono-Regular.ttf");
        db.register_fonts(fontique::Blob::new(std::sync::Arc::new(font.as_slice())), None);
        assert!(normal_face(&mut db, crate::terminal::BUNDLED_TERM_FONT).is_some());
        assert!(normal_face(&mut db, "Missing test face").is_none());
        let lists = renderer_fonts(&mut db);
        assert_eq!(lists.mono, vec![slint::SharedString::from("YooCli Mono")]);
        assert!(lists.asian.is_empty());
    }

    #[test]
    fn the_bundled_font_lacks_the_kali_prompt_symbol() {
        // #559: the gap in `(root㉿host)` is this glyph, not a space.
        assert!(!crate::terminal::Coverage::bundled().contains('\u{327F}'));
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn windows_fallback_draws_the_kali_prompt_symbol() {
        let mut db = fontdb::Database::new();
        db.load_system_fonts();
        // Malgun Gothic ships with Windows; skip on a stripped-down system.
        if face_coverage(&db, "Malgun Gothic").is_none() {
            return;
        }
        let fallback = build_glyph_fallback(crate::terminal::BUNDLED_TERM_FONT).unwrap();
        assert_eq!(
            fallback.font_for("\u{327F}").map(|family| family.as_str()),
            Some("Malgun Gothic")
        );
        // Characters an earlier fallback already draws keep that font.
        assert_ne!(
            fallback.font_for("\u{279C}").map(|family| family.as_str()),
            Some("Malgun Gothic")
        );
    }
}
