//! Editor tabs (#494): with Settings → SFTP "Open files in a tab" on, a text
//! file opened from the SFTP panel becomes a tab of kind "editor" in the
//! window's panes instead of the detached `EditorWindow`.
//!
//! Each open file is one `EditorDoc` row in `AppWindow.editor-docs`, keyed by
//! its tab id. The row is authoritative: the pane reports every edit back, so
//! a tab moved to another pane (or re-shown) reloads the latest text. The
//! layout is not persisted across restarts, so editor tabs never come back on
//! their own; their owner may live in another window after a drag.

use super::*;
use std::cell::Cell;

/// Models the editor tabs touch to add, focus and re-flatten tabs.
pub(super) struct EditorTabModels {
    pub(super) docs: Rc<VecModel<EditorDoc>>,
    pub(super) tabs: Rc<VecModel<TabInfo>>,
    pub(super) layout: Rc<RefCell<crate::layout::Layout>>,
    pub(super) content_size: Rc<Cell<(f32, f32)>>,
    pub(super) panes: Rc<VecModel<PaneInfo>>,
    pub(super) splitters: Rc<VecModel<SplitterInfo>>,
}

impl EditorTabModels {
    fn refresh(&self, win: &AppWindow) {
        // Snapshot the layout so no RefCell guard is alive while Slint models
        // change (a binding callback could re-enter `layout.borrow*()`).
        let lay = (*self.layout.borrow()).clone();
        refresh_panes(
            win,
            &lay,
            self.content_size.get(),
            &self.tabs,
            &self.panes,
            &self.splitters,
        );
    }

    fn focus(&self, tab_id: &str) {
        let mut lay = self.layout.borrow_mut();
        if let Some(leaf) = lay.leaf_of_tab(tab_id) {
            lay.focused = leaf;
            if let Some(l) = lay.leaf_mut(leaf) {
                l.active = tab_id.to_string();
            }
        }
    }
}

thread_local! {
    static NEXT_EDITOR_TAB: Cell<u64> = const { Cell::new(1) };
}

// Slint strings share their backing storage. Bound both snapshot count and
// retained bytes per direction, keeping at least one step for large documents.
fn push_snapshot(stack: &mut ModelRc<SharedString>, text: SharedString) {
    let mut items = vec![text];
    let mut budget = (8usize * 1024 * 1024).saturating_sub(items[0].len());
    for item in stack.iter().take(63) {
        if item.len() > budget {
            break;
        }
        budget -= item.len();
        items.push(item);
    }
    *stack = ModelRc::new(VecModel::from(items));
}

pub(super) fn record_edit(doc: &mut EditorDoc, next: SharedString) {
    if doc.readonly || next == doc.content {
        return;
    }
    push_snapshot(&mut doc.past, std::mem::replace(&mut doc.content, next));
    doc.future = Default::default();
    doc.dirty = doc.content != doc.saved;
}

pub(super) fn history_step(doc: &mut EditorDoc, redo: bool) -> bool {
    if doc.readonly {
        return false;
    }
    let (from, to) = if redo {
        (&mut doc.future, &mut doc.past)
    } else {
        (&mut doc.past, &mut doc.future)
    };
    let Some(next) = from.row_data(0) else {
        return false;
    };
    *from = ModelRc::new(VecModel::from(from.iter().skip(1).collect::<Vec<_>>()));
    push_snapshot(to, std::mem::replace(&mut doc.content, next));
    doc.dirty = doc.content != doc.saved;
    doc.revision += 1;
    true
}

#[test]
fn history_is_per_document_and_compares_to_the_last_save() {
    let mut a = EditorDoc::default();
    let mut b = EditorDoc::default();
    record_edit(&mut a, "first".into());
    a.saved = a.content.clone();
    record_edit(&mut a, "second".into());
    assert!(history_step(&mut a, false) && !a.dirty);
    assert!(!history_step(&mut b, true));
    assert!(history_step(&mut a, true) && a.dirty);
    assert!(history_step(&mut a, false));
    record_edit(&mut a, "branch".into());
    assert!(!history_step(&mut a, true));
    for i in 0..100 {
        record_edit(&mut b, i.to_string().into());
    }
    assert_eq!(b.past.row_count(), 64);
    assert_eq!(a.content.as_str(), "branch");
}

fn next_tab_id() -> String {
    NEXT_EDITOR_TAB.with(|n| {
        let id = n.get();
        n.set(id + 1);
        format!("editor-{id}")
    })
}

/// Apply `f` to the doc row `id` in place. Returns false when there is none.
fn update_doc(docs: &VecModel<EditorDoc>, id: &str, f: impl FnOnce(&mut EditorDoc)) -> bool {
    for i in 0..docs.row_count() {
        if let Some(mut row) = docs.row_data(i) {
            if row.id.as_str() == id {
                f(&mut row);
                docs.set_row_data(i, row);
                return true;
            }
        }
    }
    false
}

fn find_doc(docs: &VecModel<EditorDoc>, id: &str) -> Option<EditorDoc> {
    docs.iter().find(|d| d.id.as_str() == id)
}

/// Show an editor tab's unsaved state on its strip dot. Tab strips render
/// per-pane snapshots of `tabs`, so update those too (as session events do).
fn set_tab_saved(win: &AppWindow, tabs: &VecModel<TabInfo>, id: &str, saved: bool) {
    let apply = |model: &VecModel<TabInfo>| {
        for i in 0..model.row_count() {
            if let Some(mut row) = model.row_data(i) {
                if row.id.as_str() == id {
                    if row.connected != saved {
                        row.connected = saved;
                        model.set_row_data(i, row);
                    }
                    return;
                }
            }
        }
    };
    apply(tabs);
    let panes = win.get_panes();
    if let Some(pm) = panes.as_any().downcast_ref::<VecModel<PaneInfo>>() {
        for pi in 0..pm.row_count() {
            if let Some(pane) = pm.row_data(pi) {
                if let Some(tm) = pane.tabs.as_any().downcast_ref::<VecModel<TabInfo>>() {
                    apply(tm);
                }
            }
        }
    }
}

fn recolour(doc: &mut EditorDoc, dark: bool) {
    doc.language = editor_syntax::language(doc.path.as_str()).into();
    doc.syntax_spans =
        editor_syntax::themed_spans(doc.content.as_str(), doc.path.as_str(), dark).into();
    doc.syntax_source = doc.content.clone();
}

/// Tab-close hook: an editor tab with unsaved edits asks first. Returns true
/// when the close was deferred to the confirmation dialog.
pub(super) fn close_needs_confirm(win: &AppWindow, tab_id: &str) -> bool {
    let docs_rc = win.get_editor_docs();
    let Some(docs) = docs_rc.as_any().downcast_ref::<VecModel<EditorDoc>>() else {
        return false;
    };
    match find_doc(docs, tab_id) {
        Some(doc) if doc.dirty && !doc.readonly => {
            win.set_editor_discard_id(tab_id.into());
            win.set_editor_discard_confirm_open(true);
            true
        }
        _ => false,
    }
}

/// Tab-close hook, after the tab left the models: drop a closed editor tab's
/// document, and mark documents opened through a closed terminal as orphaned
/// (their SFTP channel is gone, so Save is disabled).
pub(super) fn forget_tab(win: &AppWindow, tab_id: &str) {
    let docs_rc = win.get_editor_docs();
    let Some(docs) = docs_rc.as_any().downcast_ref::<VecModel<EditorDoc>>() else {
        return;
    };
    if let Some(i) =
        (0..docs.row_count()).find(|&i| docs.row_data(i).is_some_and(|d| d.id.as_str() == tab_id))
    {
        docs.remove(i);
        return;
    }
    for other in std::iter::once(win.clone_strong()).chain(editor_windows()) {
        let docs = other.get_editor_docs();
        let Some(docs) = docs.as_any().downcast_ref::<VecModel<EditorDoc>>() else {
            continue;
        };
        for i in 0..docs.row_count() {
            if let Some(mut row) = docs.row_data(i) {
                if row.owner.as_str() == tab_id && !row.orphaned {
                    row.orphaned = true;
                    docs.set_row_data(i, row);
                }
            }
        }
    }
}

// Save replies arrive in the SSH owner's window, which may no longer
// contain the document. Keep only weak UI references on the UI thread.
thread_local! {
    static EDITORS: RefCell<Vec<slint::Weak<AppWindow>>> = const { RefCell::new(Vec::new()) };
}
pub(super) fn editor_windows() -> Vec<AppWindow> {
    EDITORS.with(|list| list.borrow().iter().filter_map(|w| w.upgrade()).collect())
}

pub(super) fn wire_editor_tabs(
    window: &AppWindow,
    models: EditorTabModels,
    core: std::rc::Weak<AppCore>,
) {
    EDITORS.with(|list| {
        let mut list = list.borrow_mut();
        list.retain(|w| w.upgrade().is_some());
        list.push(window.as_weak());
    });
    let models = Rc::new(models);

    // Open (or re-open) a file from the SFTP panel as an editor tab.
    {
        let weak = window.as_weak();
        let models = models.clone();
        window.on_open_editor_tab(
            move |owner: SharedString,
                  path: SharedString,
                  name: SharedString,
                  content: SharedString,
                  readonly: bool| {
                let Some(w) = weak.upgrade() else { return };
                let dark = w.get_dark_mode();
                let docs = &models.docs;
                // The same file from the same terminal is already open: switch
                // to it, and reload it unless it has unsaved edits.
                let existing = docs
                    .iter()
                    .find(|d| d.owner == owner && d.path == path)
                    .map(|d| d.id.to_string());
                let id = match existing {
                    Some(id) => {
                        update_doc(docs, &id, |d| {
                            if !d.dirty {
                                d.content = content.clone();
                                d.saved = content.clone();
                                d.past = Default::default();
                                d.future = Default::default();
                                d.revision += 1;
                                d.readonly = readonly;
                                recolour(d, dark);
                            }
                        });
                        id
                    }
                    None => {
                        let id = next_tab_id();
                        let mut doc = EditorDoc {
                            id: id.clone().into(),
                            owner,
                            path,
                            name: name.clone(),
                            saved: content.clone(),
                            past: Default::default(),
                            future: Default::default(),
                            content,
                            revision: 0,
                            readonly,
                            dirty: false,
                            save_failed: false,
                            orphaned: false,
                            language: SharedString::default(),
                            syntax_source: SharedString::default(),
                            syntax_spans: SharedString::default(),
                        };
                        recolour(&mut doc, dark);
                        docs.push(doc);
                        models.tabs.push(TabInfo {
                            id: id.clone().into(),
                            title_len: tab_title_len(name.as_str()),
                            title: name,
                            kind: "editor".into(),
                            notice: 0,
                            disconnected: false,
                            connected: true,
                            local: false,
                        });
                        // Joins the focused pane, like a new terminal tab.
                        models.layout.borrow_mut().add_tab(id.clone());
                        id
                    }
                };
                models.focus(&id);
                models.refresh(&w);
            },
        );
    }

    // Every edit lands in the row so the text survives re-shows and moves.
    {
        let weak = window.as_weak();
        let models = models.clone();
        window.on_editor_doc_edited(move |id: SharedString, content: SharedString| {
            let mut changed = None;
            update_doc(&models.docs, id.as_str(), |d| {
                let before = d.dirty;
                record_edit(d, content);
                if before != d.dirty {
                    changed = Some(!d.dirty);
                }
            });
            if let (Some(saved), Some(w)) = (changed, weak.upgrade()) {
                set_tab_saved(&w, &models.tabs, id.as_str(), saved);
            }
        });
    }
    {
        let weak = window.as_weak();
        let models = models.clone();
        window.on_editor_doc_history(move |id, redo| {
            let Some(w) = weak.upgrade() else { return };
            update_doc(&models.docs, id.as_str(), |doc| {
                if history_step(doc, redo) {
                    recolour(doc, w.get_dark_mode());
                    set_tab_saved(&w, &models.tabs, id.as_str(), !doc.dirty);
                }
            });
        });
    }

    // Debounced syntax refresh from the pane.
    {
        let weak = window.as_weak();
        let models = models.clone();
        window.on_editor_doc_highlight(move |id: SharedString, text: SharedString| {
            let dark = weak.upgrade().map(|w| w.get_dark_mode()).unwrap_or(true);
            update_doc(&models.docs, id.as_str(), |d| {
                d.syntax_spans =
                    editor_syntax::themed_spans(text.as_str(), d.path.as_str(), dark).into();
                d.syntax_source = text;
            });
        });
    }

    // Save through the SFTP channel of the terminal the file came from.
    {
        let models = models.clone();
        window.on_editor_doc_save(move |id: SharedString| {
            let Some(doc) = find_doc(&models.docs, id.as_str()) else {
                return;
            };
            if doc.readonly || doc.orphaned {
                return;
            }
            let queued = core.upgrade().is_some_and(|core| {
                core.window_states.borrow().values().any(|st| {
                    st.sftp_handles.lock().is_ok_and(|handles| {
                        handles.get(doc.owner.as_str()).is_some_and(|sftp| {
                            sftp.write_text(doc.path.to_string(), doc.content.to_string())
                        })
                    })
                })
            });
            if !queued {
                update_doc(&models.docs, id.as_str(), |d| d.save_failed = true);
            }
        });
    }
    {
        let models = models.clone();
        window.on_editor_doc_save_failed(move |owner, path| {
            let target = models
                .docs
                .iter()
                .find(|d| d.owner == owner && d.path == path);
            if let Some(row) = target {
                update_doc(&models.docs, row.id.as_str(), |d| d.save_failed = true);
            }
        });
    }
    {
        let weak = window.as_weak();
        let models = models.clone();
        window.on_editor_doc_saved(move |owner, path, content| {
            let Some(w) = weak.upgrade() else { return };
            let target = models
                .docs
                .iter()
                .find(|d| d.owner == owner && d.path == path);
            if let Some(row) = target {
                update_doc(&models.docs, row.id.as_str(), |d| {
                    d.save_failed = false;
                    d.saved = content;
                    d.dirty = d.content != d.saved;
                    set_tab_saved(&w, &models.tabs, d.id.as_str(), !d.dirty);
                });
            }
        });
    }

    {
        let weak = window.as_weak();
        let models = models.clone();
        window.on_editor_doc_replace_all(
            move |id: SharedString, query: SharedString, replacement: SharedString| {
                if query.is_empty() {
                    return;
                }
                let dark = weak.upgrade().map(|w| w.get_dark_mode()).unwrap_or(true);
                let mut saved = None;
                update_doc(&models.docs, id.as_str(), |d| {
                    if d.readonly || !d.content.contains(query.as_str()) {
                        return;
                    }
                    let next = d
                        .content
                        .replace(query.as_str(), replacement.as_str())
                        .into();
                    record_edit(d, next);
                    d.revision += 1;
                    recolour(d, dark);
                    saved = Some(!d.dirty);
                });
                if let (Some(saved), Some(w)) = (saved, weak.upgrade()) {
                    set_tab_saved(&w, &models.tabs, id.as_str(), saved);
                }
            },
        );
    }

    // Theme switch: recolour every open document.
    {
        let weak = window.as_weak();
        let models = models.clone();
        window.on_refresh_editor_syntax(move || {
            let Some(w) = weak.upgrade() else { return };
            let dark = w.get_dark_mode();
            for i in 0..models.docs.row_count() {
                if let Some(mut d) = models.docs.row_data(i) {
                    recolour(&mut d, dark);
                    models.docs.set_row_data(i, d);
                }
            }
        });
    }

    // "Discard and close" in the unsaved-changes dialog: clear the flag and
    // run the normal tab close, which no longer needs to ask.
    {
        let weak = window.as_weak();
        let models = models.clone();
        window.on_editor_discard_confirmed(move |id: SharedString| {
            update_doc(&models.docs, id.as_str(), |d| d.dirty = false);
            if let Some(w) = weak.upgrade() {
                w.invoke_pane_tab_closed(0, id);
            }
        });
    }

    window.on_editor_count_matches(|content: SharedString, query: SharedString| {
        count_matches(content.as_str(), query.as_str())
    });
    window.on_editor_chord(super::shortcuts::editor_chord);
    window.on_editor_find_step(
        |content: SharedString, query: SharedString, current: i32, reverse: bool| {
            find_step(content.as_str(), query.as_str(), current, reverse)
        },
    );
}
