use super::*;

#[test]
fn right_click_without_a_selection_requests_paste() {
    let mut buffer = make_buf(2, 20, &[], &["one"], 0);
    assert_eq!(buffer.take_right_click_selection(), None);
    buffer.sel_anchor = Some((0, 1));
    buffer.sel_focus = Some((0, 1));
    assert_eq!(buffer.take_right_click_selection(), None);
}

#[test]
fn right_click_copies_selection_and_clears_it() {
    let mut buffer = make_buf(2, 20, &[], &["one two"], 0);
    buffer.sel_anchor = Some((0, 0));
    buffer.sel_focus = Some((0, 2));
    buffer.sel_ranges.push(((0, 0), (0, 2)));
    assert_eq!(buffer.take_right_click_selection(), Some("one".into()));
    assert!(buffer.sel_anchor.is_none());
    assert!(buffer.sel_focus.is_none());
    assert!(buffer.sel_ranges.is_empty());
    assert_eq!(buffer.take_right_click_selection(), None);
}

#[test]
fn right_click_on_blank_selection_does_not_request_paste() {
    let mut buffer = make_buf(2, 20, &[], &[""], 0);
    buffer.sel_anchor = Some((0, 0));
    buffer.sel_focus = Some((0, 2));
    assert_eq!(buffer.take_right_click_selection(), Some(String::new()));
}

#[test]
fn plain_click_has_no_selection_extent() {
    let mut buffer = make_buf(2, 20, &[], &["one"], 0);
    buffer.sel_anchor = Some((0, 1));
    buffer.sel_focus = Some((0, 1));
    buffer.sel_ranges.push(((0, 1), (0, 1)));
    assert!(!buffer.selection_has_extent());

    buffer.sel_focus = Some((0, 2));
    buffer.sel_ranges[0].1 = (0, 2);
    assert!(buffer.selection_has_extent());
}

#[test]
fn double_click_selects_shell_word_and_keeps_paths_together() {
    let mut buffer = make_buf(2, 80, &[], &["ssh user@host /var/log/app.log"], 0);
    buffer.render();
    let selected = buffer.select_word_at(0, 20).expect("word under cursor");
    assert_eq!(selected, "/var/log/app.log");
    assert_eq!(buffer.extract_selection_text(), "/var/log/app.log");
}

#[test]
fn vis_to_abs_maps_live_and_scrolled_consistently() {
    // history H0..H2 (3 lines), live LIVE0/LIVE1 → combined len 5.
    let live = make_buf(5, 20, &["H0", "H1", "H2"], &["LIVE0", "LIVE1"], 0);
    assert_eq!(live.vis_to_abs(0), 3, "live row 0 is first live line");
    assert_eq!(live.vis_to_abs(1), 4);

    // Scrolled to the very top (offset = history len).
    let top = make_buf(5, 20, &["H0", "H1", "H2"], &["LIVE0", "LIVE1"], 3);
    assert_eq!(top.vis_to_abs(0), 0, "top row 0 is oldest history line");
    assert_eq!(top.vis_to_abs(2), 2);
    assert_eq!(top.vis_to_abs(3), 3, "row 3 crosses into live content");
}

#[test]
fn extract_spans_history_and_live() {
    let mut buf = make_buf(5, 20, &["HIST0", "HIST1", "HIST2"], &["LIVE0", "LIVE1"], 3);
    buf.sel_anchor = Some((0, 0)); // top of history
    buf.sel_focus = Some((4, 19)); // end of last live line
    assert_eq!(
        buf.extract_selection_text(),
        "HIST0\nHIST1\nHIST2\nLIVE0\nLIVE1"
    );
}

#[test]
fn extract_is_view_independent() {
    // The same absolute selection copies identically whether the view is
    // scrolled to the top or sitting at the live bottom — this is the whole
    // point of the fix (a top-to-bottom selection survives auto-scrolling).
    let sel = |off| {
        let mut b = make_buf(
            5,
            20,
            &["HIST0", "HIST1", "HIST2"],
            &["LIVE0", "LIVE1"],
            off,
        );
        b.sel_anchor = Some((0, 0));
        b.sel_focus = Some((4, 19));
        b.extract_selection_text()
    };
    assert_eq!(sel(3), sel(0));
    assert_eq!(sel(3), "HIST0\nHIST1\nHIST2\nLIVE0\nLIVE1");
}

#[test]
fn extract_joins_soft_wrapped_rows() {
    let mut buf = make_buf(5, 10, &[], &["x"], 0);
    buf.history = VecDeque::from([
        wrapped_hist_line("0123456789").into(),
        wrapped_hist_line("abcdefghij").into(),
        hist_line("klmnop").into(),
        hist_line("next").into(),
    ]);
    buf.sel_anchor = Some((0, 0));
    buf.sel_focus = Some((3, 9));
    assert_eq!(
        buf.extract_selection_text(),
        "0123456789abcdefghijklmnop\nnext"
    );
}

#[test]
fn highlight_clipped_to_current_view() {
    // Scrolled to the top: a history selection is on-screen and highlighted.
    let mut top = make_buf(5, 20, &["HIST0", "HIST1", "HIST2"], &["LIVE0", "LIVE1"], 3);
    top.sel_anchor = Some((0, 2));
    top.sel_focus = Some((2, 4));
    let rects = top.selection_rects_visible(20);
    assert_eq!(
        rects.len(),
        3,
        "rows 0,1,2 (the 3 history lines) highlighted"
    );
    assert_eq!(rects[0].row, 0);
    assert_eq!(rects[2].row, 2);

    // At the live bottom the same history selection is scrolled off → none.
    let mut live = make_buf(5, 20, &["HIST0", "HIST1", "HIST2"], &["LIVE0", "LIVE1"], 0);
    live.sel_anchor = Some((0, 2));
    live.sel_focus = Some((2, 4));
    assert!(live.selection_rects_visible(20).is_empty());
}

#[test]
fn extract_handles_wide_cjk_columns() {
    // Regression for #132: copying after CJK glyphs drifted right by the
    // number of wide chars before the selection (e.g. selecting "1pctl"
    // yielded "ctl…"). The history line lays out on the grid as:
    //   提(0-1) 示(2-3) :(4) space(5) 1(6) p(7) c(8) t(9) l(10)
    let mut buf = make_buf(5, 20, &["提示: 1pctl"], &["x"], 0);

    // The "1pctl" run sits at grid cols 6..=10.
    buf.sel_anchor = Some((0, 6));
    buf.sel_focus = Some((0, 10));
    assert_eq!(buf.extract_selection_text(), "1pctl");

    // Selecting from the second CJK glyph through the end.
    buf.sel_anchor = Some((0, 2));
    buf.sel_focus = Some((0, 10));
    assert_eq!(buf.extract_selection_text(), "示: 1pctl");

    // Anchoring on the *second* cell of a wide glyph still grabs the whole
    // glyph — you can't half-select a CJK char.
    buf.sel_anchor = Some((0, 3));
    buf.sel_focus = Some((0, 10));
    assert_eq!(buf.extract_selection_text(), "示: 1pctl");
}

#[test]
fn find_matches_report_grid_columns_past_cjk() {
    // Highlight rects must sit at the GRID column, not the char index, so
    // they line up over the text after CJK glyphs (#132).
    let rows = vec!["提示: 1pctl".to_string()];
    let m = compute_find_matches(&rows, "1pctl");
    assert_eq!(m.len(), 1);
    assert_eq!(m[0].col, 6, "grid column 6, not char index 4");
    assert_eq!(m[0].len, 5);

    // A CJK query spans two grid cells per glyph.
    let m2 = compute_find_matches(&rows, "提示");
    assert_eq!(m2.len(), 1);
    assert_eq!(m2[0].col, 0);
    assert_eq!(m2[0].len, 4, "two wide glyphs span four grid cells");
}

#[test]
fn select_line_handles_plain_single_char_cjk_blank_and_soft_wrapped_lines() {
    // Plain, single-char ("1"), CJK, and blank rows (#64).
    let mut buf = make_buf(5, 20, &[], &["hello world", "1", "提示: 1pctl", ""], 0);
    buf.render();

    assert_eq!(buf.select_line_at(0).as_deref(), Some("hello world"));
    assert!(buf.selection_has_extent());
    assert_eq!(buf.extract_selection_text(), "hello world");

    assert_eq!(buf.select_line_at(1).as_deref(), Some("1"));
    assert!(buf.selection_has_extent(), "single-char row must keep highlight extent");
    assert_eq!(buf.extract_selection_text(), "1");

    assert_eq!(buf.select_line_at(2).as_deref(), Some("提示: 1pctl"));
    assert_eq!(buf.extract_selection_text(), "提示: 1pctl");

    assert_eq!(buf.select_line_at(3), None);
    assert!(!buf.selection_has_extent());

    // Soft-wrapped logical line joins contiguous wrapped rows.
    let mut wrapped = make_buf(5, 10, &[], &["tail"], 0);
    wrapped.history = VecDeque::from([
        wrapped_hist_line("0123456789").into(),
        wrapped_hist_line("abcdefghij").into(),
        hist_line("klmnop").into(),
        hist_line("next").into(),
    ]);
    wrapped.view_offset = 4;
    wrapped.render();
    assert_eq!(
        wrapped.select_line_at(1).as_deref(),
        Some("0123456789abcdefghijklmnop")
    );
    assert_eq!(
        wrapped.extract_selection_text(),
        "0123456789abcdefghijklmnop"
    );
}

#[test]
fn selection_shifts_up_with_new_output_and_clears_cleanly_after_history_eviction() {
    let mut buf = make_buf(4, 20, &[], &[], 0);
    buf.history_limit = 5;
    buf.ingest(b"line-0\r\nline-1\r\nline-2\r\nline-3");
    buf.render();

    // Triple-click "line-1" at visible row 1.
    assert_eq!(buf.select_line_at(1).as_deref(), Some("line-1"));
    assert_eq!(buf.selection_rects_visible(20)[0].row, 1);

    // Emit 2 new lines: "line-1" moves into history (abs row 1, top=2), still retained.
    buf.ingest(b"\r\nline-4\r\nline-5");
    buf.render();
    assert_eq!(buf.extract_selection_text(), "line-1");
    assert!(buf.selection_rects_visible(20).is_empty(), "scrolled above live viewport");

    // Scrolling back into history reveals the highlight on the exact row.
    buf.view_offset = 2;
    buf.render();
    let rects = buf.selection_rects_visible(20);
    assert_eq!(rects.len(), 1);
    assert_eq!(rects[0].row, 1);

    // Emit enough lines to evict "line-1" past history_limit = 5.
    buf.view_offset = 0;
    buf.ingest(b"\r\nline-6\r\nline-7\r\nline-8\r\nline-9\r\nline-10\r\nline-11");
    buf.render();
    assert!(buf.sel_anchor.is_none(), "evicted sel_anchor must clear to None");
    assert!(buf.sel_focus.is_none(), "evicted sel_focus must clear to None");
    assert!(buf.sel_ranges.is_empty(), "evicted sel_ranges must be empty");
    assert!(buf.selection_rects_visible(20).is_empty());
    assert_eq!(buf.extract_selection_text(), "");
}

#[test]
fn alt_screen_local_history_maps_and_evicts_selection_cleanly() {
    let mut buf = make_buf(4, 20, &[], &[], 0);
    buf.alt_history_enabled = true;
    buf.history_limit = 3;
    // Enter alt screen and produce scrolling lines captured into alt_lines.
    buf.ingest(b"\x1b[?1049hrow-a\r\nrow-b\r\nrow-c\r\nrow-d");
    buf.ingest(b"\r\nrow-e\r\nrow-f");
    buf.render();
    assert!(!buf.alt_lines.is_empty());

    buf.view_offset = buf.alt_lines.len();
    buf.render();
    let picked = buf.select_line_at(0).expect("select oldest alt_lines row");
    assert_eq!(picked, "row-a");
    assert_eq!(buf.extract_selection_text(), "row-a");

    // Push enough lines to evict "row-a" past history_limit = 3 in alt_lines.
    buf.view_offset = 0;
    buf.ingest(b"\r\nrow-g\r\nrow-h\r\nrow-i\r\nrow-j");
    buf.render();
    assert!(buf.sel_anchor.is_none());
    assert!(buf.sel_focus.is_none());
    assert!(buf.sel_ranges.is_empty());
}

#[test]
fn selected_soft_wrap_keeps_interior_spaces_and_discards_padding() {
    let mut buf = make_buf(3, 6, &[], &["world"], 1);
    buf.history.push_back(wrapped_hist_line("hello ").into());
    assert_eq!(buf.select_line_at(1).as_deref(), Some("hello world"));
}

#[test]
fn reducing_history_limit_shifts_only_the_displayed_queue() {
    let mut b = make_buf(4, 20, &["primary"], &[], 0);
    b.alt_history_enabled = true;
    b.ingest(b"\x1b[?1049hvisible");
    b.alt_lines = ["one", "two", "three"].map(|s| hist_line(s).into()).into();
    b.view_offset = 3;
    assert_eq!(b.select_line_at(1).as_deref(), Some("two"));
    b.set_history_limit(2);
    assert_eq!(b.extract_selection_text(), "two");
    assert_eq!(b.sel_anchor, Some((0, 0)));
    b.set_history_limit(1);
    assert!(b.sel_anchor.is_none() && b.sel_focus.is_none() && b.sel_ranges.is_empty());
}

#[test]
fn word_and_drag_marks_follow_output_while_scrolled() {
    let mut b = make_buf(4, 20, &[], &[], 0);
    b.history_limit = 4;
    b.ingest(b"one\r\ntwo word\r\nthree\r\nfour");
    b.render();
    assert_eq!(b.select_word_at(1, 5).as_deref(), Some("word"));
    b.ingest(b"\r\nfive\r\nsix");
    b.view_offset = 2;
    b.ingest(b"\r\nseven");
    assert_eq!(b.selection_rects_visible(20)[0].row, 1);
    assert_eq!(b.extract_selection_text(), "word");
    b.sel_ranges.push(((3, 3), (2, 1)));
    b.ingest(b"\r\neight\r\nnine\r\nten");
    assert_eq!(b.extract_selection_text(), "hree\nfour");
    b.ingest(b"\r\neleven\r\ntwelve");
    assert!(b.sel_ranges.is_empty() && b.sel_anchor.is_none() && b.sel_focus.is_none());
}
