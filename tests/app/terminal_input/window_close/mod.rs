use super::super::*;

#[test]
fn confirmed_exit_never_reopens_close_prompt() {
    for active in [false, true] {
        assert_eq!(close_action(false, true, active, true), CloseAction::Close);
        assert_eq!(close_action(true, true, active, true), CloseAction::Close);
    }
}

#[test]
fn window_close_and_explicit_quit_matrix() {
    use CloseAction::*;
    for (tray, confirm, idle, live, quit_live) in [
        (false, false, Close, Close, Close),
        (false, true, Close, Confirm, Confirm),
        (true, false, Hide, Hide, Close),
        (true, true, Hide, Hide, Confirm),
    ] {
        assert_eq!(close_action(tray, confirm, false, false), idle);
        assert_eq!(close_action(tray, confirm, true, false), live);
        assert_eq!(close_action(false, confirm, false, false), Close);
        assert_eq!(close_action(false, confirm, true, false), quit_live);
    }
}
