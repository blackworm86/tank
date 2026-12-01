//! Frame-time numbers: the moving window the overlay shows and the whole-run summary an automatic run prints.

use std::collections::VecDeque;

use bevy::prelude::Resource;

/// Width of one bin of the whole-run histogram, milliseconds.
const BIN_MS: f32 = 0.05;
/// Bins of the whole-run histogram: 0 to 100 ms; a slower frame falls in the last bin and is still counted as worst.
const BINS: usize = 2000;

/// Frame times of a run, after its warm-up.
///
/// The moving window answers "how is it going now" (overlay); the histogram answers "how did the whole run go" with
/// bounded memory, to 0.05 ms, however long the run.
#[derive(Resource, Debug, Clone)]
pub struct FrameStats {
    warmup: u32,
    skipped: u32,
    window: usize,
    budget_ms: f32,
    recent: VecDeque<f32>,
    /// Reused by [`FrameStats::recent_p99`] so the overlay does not allocate every frame.
    scratch: Vec<f32>,
    hist: Vec<u32>,
    count: u64,
    sum_ms: f64,
    worst_ms: f32,
    over_budget: u64,
}

/// The whole run, from the end of the warm-up.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RunSummary {
    /// Frames measured.
    pub frames: u64,
    /// Mean frame time, ms.
    pub mean_ms: f32,
    /// 99th percentile, ms, to the histogram's bin width.
    pub p99_ms: f32,
    /// Slowest frame, ms.
    pub worst_ms: f32,
    /// Frames slower than the budget.
    pub over_budget: u64,
}

impl FrameStats {
    /// Measures after `warmup` frames, keeps a moving window of `window` frames and counts frames over `budget_ms`.
    pub fn new(warmup: u32, window: u32, budget_ms: f32) -> Self {
        let window = window.max(1) as usize;
        Self {
            warmup,
            skipped: 0,
            window,
            budget_ms,
            recent: VecDeque::with_capacity(window),
            scratch: Vec::with_capacity(window),
            hist: vec![0; BINS],
            count: 0,
            sum_ms: 0.0,
            worst_ms: 0.0,
            over_budget: 0,
        }
    }

    /// Records one frame time in milliseconds; frames of the warm-up are left out.
    pub fn push(&mut self, ms: f32) {
        if self.skipped < self.warmup {
            self.skipped += 1;
            return;
        }
        if !ms.is_finite() || ms < 0.0 {
            return;
        }
        if self.recent.len() == self.window {
            self.recent.pop_front();
        }
        self.recent.push_back(ms);
        let bin = ((ms / BIN_MS) as usize).min(BINS - 1);
        self.hist[bin] += 1;
        self.count += 1;
        self.sum_ms += f64::from(ms);
        self.worst_ms = self.worst_ms.max(ms);
        if ms > self.budget_ms {
            self.over_budget += 1;
        }
    }

    /// True while the warm-up is still running.
    pub fn warming_up(&self) -> bool {
        self.skipped < self.warmup
    }

    /// Frames in the moving window.
    pub fn recent_len(&self) -> usize {
        self.recent.len()
    }

    /// The slowest frame of the moving window, ms (0 when empty).
    pub fn recent_worst(&self) -> f32 {
        self.recent.iter().copied().fold(0.0, f32::max)
    }

    /// The 99th percentile of the moving window, ms (0 when empty), nearest-rank. Sorts into a reused buffer: no
    /// allocation after the first call.
    ///
    /// ```
    /// let mut s = rustline::core::FrameStats::new(0, 100, 16.6);
    /// (1..=100).for_each(|i| s.push(i as f32 * 0.1));
    /// assert!((s.recent_p99() - 9.9).abs() < 1e-4);
    /// ```
    pub fn recent_p99(&mut self) -> f32 {
        if self.recent.is_empty() {
            return 0.0;
        }
        self.scratch.clear();
        self.scratch.extend(self.recent.iter().copied());
        self.scratch.sort_unstable_by(f32::total_cmp);
        self.scratch[nearest_rank(self.scratch.len(), 0.99)]
    }

    /// The whole run so far.
    pub fn summary(&self) -> RunSummary {
        RunSummary {
            frames: self.count,
            mean_ms: if self.count == 0 { 0.0 } else { (self.sum_ms / self.count as f64) as f32 },
            p99_ms: self.hist_percentile(0.99),
            worst_ms: self.worst_ms,
            over_budget: self.over_budget,
        }
    }

    /// Upper edge of the bin holding the `p` quantile; the worst frame when that bin is the last one.
    fn hist_percentile(&self, p: f64) -> f32 {
        if self.count == 0 {
            return 0.0;
        }
        let rank = nearest_rank(self.count as usize, p) as u64 + 1;
        let mut seen = 0u64;
        for (i, &n) in self.hist.iter().enumerate() {
            seen += u64::from(n);
            if seen >= rank {
                let edge = (i + 1) as f32 * BIN_MS;
                return if i == BINS - 1 { self.worst_ms } else { edge.min(self.worst_ms) };
            }
        }
        self.worst_ms
    }
}

/// Zero-based index of the nearest-rank `p` quantile in `n` sorted samples.
fn nearest_rank(n: usize, p: f64) -> usize {
    ((p * n as f64).ceil() as usize).clamp(1, n) - 1
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A stats with no warm-up, a window of `window` frames and a 16.6 ms budget.
    fn stats(window: u32) -> FrameStats {
        FrameStats::new(0, window, 16.6)
    }

    #[test]
    fn warm_up_frames_are_left_out_of_every_number() {
        let mut s = FrameStats::new(3, 10, 16.6);
        for ms in [100.0, 100.0, 100.0, 2.0] {
            s.push(ms);
        }
        assert!(!s.warming_up());
        assert_eq!(s.summary().frames, 1);
        assert_eq!(s.summary().worst_ms, 2.0);
    }

    #[test]
    fn the_window_forgets_frames_older_than_its_length() {
        let mut s = stats(3);
        for ms in [50.0, 1.0, 1.0, 1.0] {
            s.push(ms);
        }
        assert_eq!(s.recent_len(), 3);
        assert_eq!(s.recent_worst(), 1.0);
        assert_eq!(s.summary().worst_ms, 50.0, "the run keeps it");
    }

    #[test]
    fn p99_of_a_hundred_frames_is_the_ninety_ninth() {
        let mut s = stats(100);
        for i in 1..=100 {
            s.push(i as f32 * 0.1);
        }
        assert!((s.recent_p99() - 9.9).abs() < 1e-4);
        let run = s.summary().p99_ms;
        assert!((run - 9.9).abs() <= BIN_MS + 1e-4, "histogram p99 {run}");
    }

    #[test]
    fn frames_over_budget_are_counted() {
        let mut s = stats(10);
        for ms in [16.0, 16.6, 16.7, 40.0] {
            s.push(ms);
        }
        assert_eq!(s.summary().over_budget, 2);
    }

    #[test]
    fn a_frame_slower_than_the_histogram_is_still_the_worst() {
        let mut s = stats(10);
        s.push(250.0);
        assert_eq!(s.summary().worst_ms, 250.0);
        assert_eq!(s.summary().p99_ms, 250.0);
    }

    #[test]
    fn an_empty_run_reports_zeros() {
        let mut s = stats(10);
        assert_eq!(s.summary(), RunSummary { frames: 0, mean_ms: 0.0, p99_ms: 0.0, worst_ms: 0.0, over_budget: 0 });
        assert_eq!(s.recent_p99(), 0.0);
    }

    #[test]
    fn a_non_finite_time_is_ignored() {
        let mut s = stats(10);
        s.push(f32::NAN);
        s.push(-1.0);
        assert_eq!(s.summary().frames, 0);
    }
}
