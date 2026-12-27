use super::*;

fn sample(pid: u32, user: &str, command: &str, ports: &[u16]) -> ProcInfo {
    ProcInfo {
        pid,
        user: user.into(),
        cpu: 1.0,
        mem: 2.0,
        rss_kib: Some(131584),
        command: command.into(),
        ports: ports.to_vec(),
    }
}

#[test]
fn marks_owner_and_preserves_source_tab() {
    let input = vec![sample(10, "alice", "own", &[]), sample(11, "root", "other", &[])];
    let rows = proc_rows(&input, "alice", "term-a", "");
    assert!(rows[0].own_process);
    assert!(!rows[1].own_process);
    assert!(rows.iter().all(|row| row.tab_id.as_str() == "term-a"));
    assert_eq!(rows[0].mem_mb.as_str(), "128.5 MiB");
}

#[test]
fn privilege_rules_match_effective_login_user() {
    assert!(!process_needs_root("alice", "alice"));
    assert!(process_needs_root("alice", "root"));
    assert!(process_needs_root("alice", "bob"));
    assert!(!process_needs_root("root", "root"));
    assert!(!process_needs_root("root", "alice"));
}

#[test]
fn search_matches_command_name_pid_and_port() {
    let input = vec![
        sample(4242, "mysql", "/usr/sbin/mysqld --defaults-file=/etc/my.cnf", &[3306]),
        sample(900, "root", "nginx: worker process", &[80, 443]),
        sample(71, "root", "/usr/bin/python3 app.py", &[]),
    ];

    // Fuzzy app name: a substring is enough (mysql → mysqld).
    let rows = proc_rows(&input, "mysql", "tab", "mysql");
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].pid.as_str(), "4242");

    // Case-insensitive.
    assert_eq!(proc_rows(&input, "mysql", "tab", "MYSQLD").len(), 1);

    // PID search.
    let rows = proc_rows(&input, "mysql", "tab", "900");
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].command.as_str(), "nginx: worker process");

    // Port search (exact daemon port).
    let rows = proc_rows(&input, "mysql", "tab", "3306");
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].pid.as_str(), "4242");
    assert_eq!(proc_rows(&input, "mysql", "tab", "44").len(), 1); // nginx :443

    // Empty query keeps everything (including whitespace/empty comma terms).
    assert_eq!(proc_rows(&input, "mysql", "tab", "  ").len(), 3);
    assert_eq!(proc_rows(&input, "mysql", "tab", " , ,").len(), 3);

    // Multiple searches are ORed, separated by English commas.
    let rows = proc_rows(&input, "mysql", "tab", "mysql,nginx");
    assert_eq!(rows.len(), 2);
    let rows = proc_rows(&input, "mysql", "tab", " mysql , 443 ");
    assert_eq!(rows.len(), 2);
    // Name + PID can be combined too.
    let rows = proc_rows(&input, "mysql", "tab", "python3,4242");
    assert_eq!(rows.len(), 2);

    // No match yields no rows.
    assert!(proc_rows(&input, "mysql", "tab", "postgres,oracle").is_empty());
}

#[test]
fn sorting_uses_raw_values_and_keeps_missing_rss_last() {
    let input = [(51, Some(750), 90.0, 2.0), (8, Some(2048), 9.0, 15.0),
                 (10, Some(2097152), 10.0, 4.0), (2, None, 1.0, 3.0)]
        .map(|(pid, rss_kib, cpu, mem)| ProcInfo {
            rss_kib, cpu, mem, ..sample(pid, "user", "worker", &[])
        });
    let rows = |sort| sorted_proc_rows(&input, "user", "tab", "work", sort);
    let ids = |sort| rows(sort).iter().map(|r| r.pid.parse::<u32>().unwrap()).collect::<Vec<_>>();
    assert_eq!(ids(5), [51, 8, 10, 2]);
    assert_eq!(ids(-5), [10, 8, 51, 2]);
    assert_eq!(ids(3), [2, 8, 10, 51]);
    assert_eq!(ids(-4), [8, 10, 2, 51]);
    assert_eq!(ids(1), [2, 8, 10, 51]);
    assert_eq!(rows(5).iter().map(|r| r.mem_mb.to_string()).collect::<Vec<_>>(),
               ["750 KiB", "2.0 MiB", "2.00 GiB", "—"]);
}

#[test]
fn rate_axis_uses_only_the_visible_peak_across_both_directions() {
    let mut tab = crate::resource::TabStatus::default();
    let now = std::time::Instant::now();
    tab.net_hist.push_pair(now, 1.0, 4096.0);
    let later = now + std::time::Duration::from_secs(61);
    tab.net_hist.push_pair(later, 512.0, 0.0);
    let view = |width| {
        let (rx, tx) = tab.net_hist.directions(later, chart_seconds(width));
        chart_data(&rx, &tx, width, false)
    };
    let (rx, tx, axis) = view(111.0);
    assert_eq!(axis.high, "512B");
    assert_eq!(rx.last().copied(), Some(1.0));
    assert_eq!(tx.last().copied(), Some(0.0));
    assert_eq!(rx.first().copied(), Some(-1.0));
    assert_eq!(view(520.0).2.high, "4K");
    assert_eq!(chart_data(&[0.0], &[0.0], 160.0, false).2.high, "2B");
    assert_eq!(chart_data(&[0.5], &[], 160.0, true).2.high, "0.50");
}

#[test]
fn sidebar_units_and_latency_range_keep_significant_values_and_gaps() {
    assert_eq!(monitor_size(0), "0");
    assert_eq!(monitor_size(512 * 1024), "512K");
    assert_eq!(monitor_size(124_518), "121.6K");
    assert_eq!(monitor_size(200 * 1024 * 1024 * 1024), "200G");
    let (bars, _, axis) = chart_data(&[-1., 87., 105.4], &[], 257., true);
    assert_eq!(bars[0], -1.);
    assert!(bars[1] > 0. && bars[1] < bars[2]);
    assert_eq!(bars[2], 1.);
    assert_eq!(axis.high, "105");
    let (bars, _, _) = chart_data(&[87., 87.], &[], 257., true);
    assert_eq!(bars, [1., 1.]);
}

#[test]
fn each_monitor_sample_occupies_one_pixel_and_widening_restores_history() {
    let history: Vec<_> = (1..=600).map(|i| i as f32).collect();
    for (width, count) in [(720., 600), (257., 194), (111., 48), (720., 600)] {
        let (down, up, _) = chart_data(&history, &history, width, false);
        for bars in [down, up] {
            assert_eq!(bars.len(), count);
            for i in 0..count {
                assert_eq!(bars.get(i).copied(), Some(history[600 - count + i] / 600.));
            }
        }
    }
}
