//! Recent connections: the floating "Recent" card in the empty main area of
//! the welcome-sidebar layout, and the shelf of tiles on the full welcome page.
//!
//! The history itself is `ConfigStore::recent_connections` (session ids with a
//! time). This module turns it into display rows, skipping sessions that no
//! longer exist, and keeps the relative times ("5 min ago") fresh: the UI asks
//! for a refresh once a minute while a recents view is on screen.

use std::cell::RefCell;
use std::rc::Rc;

use chrono::{DateTime, Local, TimeZone};
use slint::{ComponentHandle as _, Model as _, ModelRc, VecModel};

use crate::config::{ConfigStore, RecentConnection, Session, SessionKind};
use crate::i18n::{is_en, t};
use crate::ui::{AppWindow, RecentSession};

/// Rebuild the window's recents model from the store.
pub(super) fn publish(window: &AppWindow, store: &ConfigStore) {
    let rows = rows(store);
    window.set_recent_sessions(ModelRc::new(VecModel::from(rows)));
}

/// Remember that `id` was opened, save, and show it at the top right away.
pub(super) fn record(window: &AppWindow, store: &RefCell<ConfigStore>, id: &str) {
    {
        let mut s = store.borrow_mut();
        s.record_connection(id);
        if let Err(error) = s.save() {
            tracing::warn!("failed to save recent connections: {error:#}");
        }
    }
    publish(window, &store.borrow());
}

pub(super) fn wire(window: &AppWindow, store: Rc<RefCell<ConfigStore>>, registry: Rc<super::WindowRegistry<slint::Weak<AppWindow>>>) {
    let weak = window.as_weak();
    let source = store.clone();
    window.on_apply_history(move |clear, rows, single| {
        let keys: std::collections::HashSet<_> = rows.iter()
            .filter(|r| r.checked && !r.event_id.is_empty())
            .map(|r| r.event_id.to_string())
            .chain((!single.is_empty()).then(|| single.to_string())).collect();
        let mut s = source.borrow_mut();
        let before = s.cache.recent_connections.clone();
        if clear { s.clear_recent_connections(); } else { s.remove_recent_connections(&keys); }
        if let Err(error) = s.save() {
            s.cache.recent_connections = before;
            tracing::warn!("Could not save history: {error}");
            return;
        }
        drop(s);
        registry.for_each(|win| {
            if let Some(w) = win.upgrade() { publish(&w, &source.borrow()); }
        });
    });
    window.on_refresh_recents(move || {
        if let Some(w) = weak.upgrade() {
            let entries = rows(&store.borrow());
            let model = w.get_recent_sessions();
            if entries.len() != model.row_count() || entries.iter().zip(model.iter()).any(|(a,b)| a.event_id != b.event_id) {
                w.set_recent_sessions(ModelRc::new(VecModel::from(entries)));
            } else {
                for (i, entry) in entries.into_iter().enumerate() {
                    if model.row_data(i).is_some_and(|r| r.when != entry.when) {
                        model.set_row_data(i, entry);
                    }
                }
            }
        }
    });
}

fn rows(store: &ConfigStore) -> Vec<RecentSession> {
    let entries = store.recent_connections();
    // Generated shells and agents are only looked up when one is in the list:
    // finding them scans the disk.
    let generated: Vec<Session> = if entries.iter().any(|entry| is_generated(&entry.id)) {
        super::session_models::quick_connect_builtin_sessions(store)
    } else {
        Vec::new()
    };
    entries
        .iter()
        .filter_map(|entry| {
            let session = if is_generated(&entry.id) {
                generated.iter().find(|s| s.id == entry.id)
            } else {
                store.get(&entry.id)
            }?;
            Some(row(session, entry))
        })
        .take(store.recent_limit())
        .collect()
}

fn is_generated(id: &str) -> bool {
    id.starts_with("system:") || id.starts_with(super::agents::AGENT_ID_PREFIX)
}

fn row(session: &Session, entry: &RecentConnection) -> RecentSession {
    RecentSession {
        id: entry.id.clone().into(),
        name: session.name.clone().into(),
        detail: detail(session).into(),
        event_id: entry.event_id.clone().into(),
        when: when_label(at_local(entry.at), Local::now(), is_en()).into(),
        timestamp: at_local(entry.at).format("%Y-%m-%d %H:%M:%S").to_string().into(),
        icon: icon(session, &entry.id).into(),
    }
}

/// Second line under the name: where the connection goes.
fn detail(session: &Session) -> String {
    let at_host = |default_port: u16| {
        let host = if session.port == 0 || session.port == default_port {
            session.host.clone()
        } else {
            format!("{}:{}", session.host, session.port)
        };
        if session.login_user().is_empty() {
            host
        } else {
            format!("{}@{host}", session.login_user())
        }
    };
    match session.kind {
        SessionKind::Ssh => at_host(22),
        SessionKind::Rdp => at_host(3389),
        SessionKind::Telnet => format!("telnet {}", at_host(23)),
        SessionKind::Serial => format!("{} · {}", session.serial_port, session.baud_rate),
        // Agents keep the program they run in `note` (see agents.rs).
        SessionKind::Local if !session.note.is_empty() => session.note.clone(),
        SessionKind::Local => t("本地终端", "Local shell").to_string(),
    }
}

/// Material Icons glyph for the row's tile.
fn icon(session: &Session, id: &str) -> &'static str {
    if id.starts_with(super::agents::AGENT_ID_PREFIX) {
        return "\u{F06C}"; // smart_toy
    }
    match session.kind {
        SessionKind::Ssh => "\u{E875}",    // dns
        SessionKind::Local => "\u{EB8E}",  // terminal
        SessionKind::Rdp => "\u{E30C}",    // desktop_windows
        SessionKind::Telnet => "\u{EB2F}", // lan
        SessionKind::Serial => "\u{EFE6}", // cable
    }
}

fn at_local(at: i64) -> DateTime<Local> {
    Local
        .timestamp_opt(at, 0)
        .single()
        .unwrap_or_else(Local::now)
}

/// Elapsed time stays continuous through midnight and timezone changes.
fn when_label<Tz: TimeZone>(then: DateTime<Tz>, now: DateTime<Tz>, en: bool) -> String {
    let seconds = (now - then).num_seconds();
    let (n, unit) = match seconds {
        ..60 => return if en { "Just now" } else { "刚刚" }.into(),
        ..3600 => (seconds / 60, if en { "min ago" } else { "分钟前" }),
        ..172800 => (seconds / 3600, if en { "hr ago" } else { "小时前" }),
        _ => (seconds / 86400, if en { "days ago" } else { "天前" }),
    };
    format!("{n} {unit}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::FixedOffset;

    fn at(y: i32, mo: u32, d: u32, h: u32, mi: u32) -> DateTime<FixedOffset> {
        FixedOffset::east_opt(8 * 3600)
            .unwrap()
            .with_ymd_and_hms(y, mo, d, h, mi, 0)
            .unwrap()
    }

    #[test]
    fn elapsed_across_midnight() {
        let now = at(2026, 11, 18, 0, 18);
        for (seconds, zh, en) in [
            (-10, "刚刚", "Just now"), (59, "刚刚", "Just now"),
            (60, "1 分钟前", "1 min ago"), (2160, "36 分钟前", "36 min ago"),
            (3599, "59 分钟前", "59 min ago"), (3600, "1 小时前", "1 hr ago"),
            (4380, "1 小时前", "1 hr ago"), (22680, "6 小时前", "6 hr ago"),
            (90000, "25 小时前", "25 hr ago"), (172740, "47 小时前", "47 hr ago"),
            (172799, "47 小时前", "47 hr ago"), (172800, "2 天前", "2 days ago"),
            (8640000, "100 天前", "100 days ago"),
        ] {
            let then = now - chrono::Duration::seconds(seconds);
            assert_eq!(when_label(then, now, false), zh);
            assert_eq!(when_label(then, now, true), en);
        }
    }

    #[test]
    fn details_hide_default_ports() {
        let mut ssh = Session::new_empty();
        ssh.user = "jeff".into();
        ssh.host = "192.168.100.41".into();
        ssh.port = 22;
        assert_eq!(detail(&ssh), "jeff@192.168.100.41");
        ssh.port = 2222;
        assert_eq!(detail(&ssh), "jeff@192.168.100.41:2222");

        let mut blank = ssh.clone();
        blank.user.clear();
        assert_eq!(detail(&blank), "192.168.100.41:2222");
        blank.default_root = true;
        assert_eq!(detail(&blank), "root@192.168.100.41:2222");

        let mut rdp = ssh.clone();
        rdp.kind = SessionKind::Rdp;
        rdp.port = 3389;
        assert_eq!(detail(&rdp), "jeff@192.168.100.41");
        assert_eq!(icon(&rdp, "x"), "\u{E30C}");
    }
}
