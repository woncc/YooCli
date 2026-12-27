use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use crate::ssh::{GpuSample, ProcInfo, SystemDetails};

use sysinfo::{Disks, Networks, System};

/// Snapshot passed to the UI each tick.
#[derive(Debug, Clone, Default)]
pub struct SystemSnapshot {
    pub cpu_percent: f32,
    pub mem_percent: f32,
    pub swap_percent: f32,
    pub mem_used_mib: u64,
    pub mem_total_mib: u64,
    pub swap_used_mib: u64,
    pub swap_total_mib: u64,
    pub net_rx_per_sec: u64,
    pub net_tx_per_sec: u64,
    /// Per-filesystem (mount, available_bytes, total_bytes).
    pub disks: Vec<(String, u64, u64)>,
}

/// Stateful sampler. Construct once per process and poll via [`Self::sample`].
pub struct SystemSampler {
    pub(super) sys: System,
    pub(super) nets: Networks,
    pub(super) disks: Disks,
    pub(super) last_rx_total: u64,
    pub(super) last_tx_total: u64,
    pub(super) last_instant: std::time::Instant,
}

#[derive(Clone, Default)]
pub(crate) struct TabStatus {
    // Connection-time values, independent of subsequent edits to the profile.
    pub(crate) ssh_port: u16,
    pub(crate) term_type: String,
    pub(crate) host: String,
    pub(crate) user: String,
    pub(crate) session_id: String,
    pub(crate) state: u8,
    /// True for built-in local shell tabs (system:*). Those should show the
    /// local machine's resource panel, not the (empty) remote stats fields.
    pub(crate) is_local: bool,
    pub(crate) is_ssh: bool,
    pub(crate) sampled: bool,
    pub(crate) frozen_at: Option<std::time::Instant>,
    pub(crate) is_serial: bool,
    pub(crate) disconnecting: bool,
    /// True for an RDP tab. A remote desktop carries no CPU, memory or disk
    /// figures — there is nothing on the far side to ask — so the panel shows
    /// the session's own telemetry (`resolution`, `fps`, `net`) instead of
    /// reporting zeros as if they were measurements.
    pub(crate) is_rdp: bool,
    /// The desktop the session is running at, e.g. `1374 × 1040`.
    pub(crate) resolution: String,
    /// Frames delivered per second over the last sampling interval.
    pub(crate) fps: f32,
    pub(crate) load_one: Option<f32>,
    pub(crate) load_long: Option<(f32, f32)>,
    pub(crate) uptime_secs: Option<u64>,
    pub(crate) cpu: f32,
    pub(crate) mem_used_kib: u64,
    pub(crate) mem_total_kib: u64,
    pub(crate) swap_used_kib: u64,
    pub(crate) swap_total_kib: u64,
    pub(crate) net: Vec<(String, u64, u64)>,
    pub(crate) selected_iface: String,
    // SSH records every interface, independent of the displayed one.
    pub(crate) iface_histories: Arc<HashMap<String, SampleHistory>>,
    pub(crate) net_hist: SampleHistory,
    pub(crate) rtt_hist: SampleHistory,
    pub(crate) disks: Vec<(String, u64, u64)>,
    pub(crate) procs: Vec<ProcInfo>,
    /// Per-GPU samples from the dedicated GPU channel; empty when unavailable.
    pub(crate) gpus: Vec<GpuSample>,
    pub(crate) sys: SystemDetails,
}

pub(crate) type TabStatuses = Arc<Mutex<HashMap<String, TabStatus>>>;
pub(crate) type LocalSnap = Arc<Mutex<SystemSnapshot>>;
pub(crate) type NetHist = Arc<Mutex<SampleHistory>>;

use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// Timestamps belong to acquisition, not UI delivery. Each connection has
/// independent series; a gap is never a zero-valued observation.
#[derive(Clone, Default)]
pub(crate) struct SampleHistory(VecDeque<(Instant, f32, f32, u64)>);

impl SampleHistory {
    pub(crate) const SECONDS: usize = 600;

    pub(crate) fn clear(&mut self) {
        self.0.clear();
    }

    pub(crate) fn len(&self) -> usize {
        self.0.len()
    }

    pub(crate) fn expire(&mut self, now: Instant) {
        while self.0.front().is_some_and(|(at, ..)| {
            now.saturating_duration_since(*at).as_secs() >= Self::SECONDS as u64
        }) {
            self.0.pop_front();
        }
    }

    pub(crate) fn push(&mut self, at: Instant, value: f32) {
        self.push_pair(at, value, 0.0);
    }

    pub(crate) fn push_pair(&mut self, at: Instant, value: f32, tx: f32) {
        if !tx.is_finite() || tx < 0.0 || !value.is_finite() || value < 0.0 || self.0.back().is_some_and(|(last, ..)| at < *last) {
            return;
        }
        self.expire(at);
        if self.0.len() == Self::SECONDS {
            self.0.pop_front();
        }
        // Quantize once at acquisition. A 990/1010 ms pair occupies two
        // adjacent columns regardless of when the UI thread repaints.
        let tick = self.0.back().map_or(0, |(prev, _, _, id)| {
            id + at.duration_since(*prev).as_secs_f64().round() as u64
        });
        self.0.push_back((at, value, tx, tick));
    }

    pub(crate) fn latest(&self, now: Instant) -> Option<f32> {
        self.0.back().filter(|(at, ..)| now.saturating_duration_since(*at) < Duration::from_secs(3))
            .map(|(_, v, ..)| *v)
    }

    /// Leave true gaps in acquisition transparent.
    pub(crate) fn window(&self, now: Instant, seconds: usize) -> Vec<f32> {
        let (mut rx, tx) = self.directions(now, seconds);
        for (a, b) in rx.iter_mut().zip(tx) {
            if b >= 0.0 { *a += b; }
        }
        rx
    }

    pub(crate) fn directions(&self, now: Instant, seconds: usize) -> (Vec<f32>, Vec<f32>) {
        let n = seconds.clamp(1, Self::SECONDS);
        let mut slots = vec![-1.0; n];
        let mut uploads = slots.clone();
        if let Some(&(last, _, _, tick)) = self.0.back() {
            // Keep the newest slot until a late sample misses its interval.
            let elapsed = now.saturating_duration_since(last);
            let idle = if elapsed < Duration::from_millis(1500) { 0 } else { elapsed.as_secs() };
            for &(at, value, tx, id) in self.0.iter().rev() {
                let age = tick - id + idle;
                if age >= n as u64 || now.saturating_duration_since(at).as_secs() >= Self::SECONDS as u64 { break; }
                let i = n - age as usize - 1;
                slots[i] = f32::max(slots[i], value);
                uploads[i] = f32::max(uploads[i], tx);
            }
        }
        (slots, uploads)
    }
}

#[cfg(test)]
mod history_tests {
    use super::*;

    #[test]
    fn samples_expire_by_time_even_after_a_long_gap() {
        let start = Instant::now();
        let mut history = SampleHistory::default();
        history.push(start, 40.0);
        history.push(start + Duration::from_secs(599), 5.0);
        history.expire(start + Duration::from_secs(600));
        assert_eq!(history.len(), 1);
        history.expire(start + Duration::from_secs(1199));
        assert_eq!(history.len(), 0);
    }

    #[test]
    fn chart_width_does_not_change_storage_or_fill_missing_samples() {
        let start = Instant::now();
        let mut history = SampleHistory::default();
        for i in 0..=1200 {
            if i != 1199 {
                history.push(start + Duration::from_secs(i), i as f32);
            }
        }
        let end = start + Duration::from_secs(1200);
        assert_eq!(history.window(end, 3), [1198.0, -1.0, 1200.0]);
        assert_eq!(history.window(end, 900)[0], 601.0);
        assert_eq!(history.len(), 599);
        assert_eq!(history.latest(end + Duration::from_secs(3)), None);
    }

    #[test]
    fn acquisition_jitter_never_changes_columns_or_loses_a_peak_on_repaint() {
        let start = Instant::now();
        let mut series = SampleHistory::default();
        for (ms, value) in [(0, 10.), (1010, 199.75), (2000, 199.28), (3002, 12.)] {
            series.push_pair(start + Duration::from_millis(ms), value, 2. * value);
        }
        for ms in [3002, 3009, 3011, 3999, 4003] {
            let (rx, tx) = series.directions(start + Duration::from_millis(ms), 4);
            assert_eq!(rx, [10., 199.75, 199.28, 12.]);
            assert_eq!(tx, [20., 399.5, 398.56, 24.]);
        }
    }

    #[test]
    fn burst_is_bounded_and_independent_between_tabs_and_series() {
        let now = Instant::now();
        let mut a = TabStatus::default();
        let mut b = TabStatus::default();
        for i in 0..5000 {
            a.net_hist.push(now, i as f32);
        }
        a.rtt_hist.push(now, 0.0);
        b.net_hist.push(now, 5.0);
        assert_eq!(a.net_hist.len(), 600);
        assert_eq!(a.net_hist.window(now, 1), [4999.0]);
        assert_eq!(a.rtt_hist.window(now, 2), [-1.0, 0.0]);
        a.net_hist.clear();
        assert_eq!(b.net_hist.window(now, 2), [-1.0, 5.0]);
        assert!(b.rtt_hist.latest(now).is_none());
    }
}
