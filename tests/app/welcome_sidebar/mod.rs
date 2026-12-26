use super::update_welcome_tab;
use crate::layout::Layout;

#[test]
fn welcome_tab_can_toggle_from_an_empty_layout_without_duplicates() {
    let tabs = slint::VecModel::default();
    let mut layout = Layout::new(Vec::new(), String::new());

    update_welcome_tab(&mut layout, &tabs, false);
    update_welcome_tab(&mut layout, &tabs, false);
    let pane = &layout.flatten(0.0, 0.0, 800.0, 600.0).0[0];
    assert_eq!(pane.tabs.len(), 1);
    assert!(pane.active.starts_with("picker-"));
    let id = pane.active.clone();

    update_welcome_tab(&mut layout, &tabs, true);
    update_welcome_tab(&mut layout, &tabs, true);
    assert!(layout.leaf_of_tab(&id).is_none());
}

#[test]
fn hiding_welcome_preserves_open_session_tabs() {
    let tabs = slint::VecModel::from(vec![crate::ui::TabInfo { id: "welcome".into(), ..Default::default() }]);
    let mut layout = Layout::new(vec!["welcome".into(), "session-1".into()], "welcome".into());

    update_welcome_tab(&mut layout, &tabs, true);
    let pane = &layout.flatten(0.0, 0.0, 800.0, 600.0).0[0];
    assert_eq!(pane.tabs, ["session-1"]);
    assert_eq!(pane.active, "session-1");
}
