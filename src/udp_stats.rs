//! Shared UDP receive statistics. Sequence numbers start at zero and wrap at u32.
//! Reordering/duplicate detection retains the most recent 65,536 sequence numbers.
//! Jitter is sampled arrival-interval variation, not RFC 3550 transit jitter:
//! the wire format does not contain sender timestamps.
use std::time::Instant;

const WINDOW: u64 = 65_536;

pub struct UdpSeqTracker {
    pub lost: u64,
    pub out_of_order: u64,
    pub duplicate: u64,
    pub packets: u64,
    pub jitter: f64,
    total: u64,
    seen: Vec<bool>,
    last_sample: Option<Instant>,
    last_interval: Option<f64>,
}

impl Default for UdpSeqTracker {
    fn default() -> Self {
        Self::new()
    }
}

impl UdpSeqTracker {
    pub fn new() -> Self {
        Self {
            lost: 0,
            out_of_order: 0,
            duplicate: 0,
            packets: 0,
            jitter: 0.0,
            total: 0,
            seen: vec![false; WINDOW as usize],
            last_sample: None,
            last_interval: None,
        }
    }

    pub fn total(&self) -> u64 {
        self.total
    }

    /// Returns false for duplicates or packets too old to classify reliably.
    pub fn on_packet(&mut self, seq: u32) -> bool {
        self.packets += 1;
        let delta = seq.wrapping_sub(self.total as u32) as i32 as i64;
        let absolute = self.total as i128 + delta as i128;
        if absolute < 0 {
            return false;
        }
        let absolute = absolute as u64;
        if absolute >= self.total {
            let gap = absolute - self.total;
            if gap >= WINDOW {
                self.seen.fill(false);
            } else {
                for n in self.total..=absolute {
                    self.seen[(n % WINDOW) as usize] = false;
                }
            }
            self.lost += gap;
            self.total = absolute + 1;
        } else {
            if self.total - absolute > WINDOW {
                return false;
            }
            if self.seen[(absolute % WINDOW) as usize] {
                self.duplicate += 1;
                return false;
            }
            self.out_of_order += 1;
            self.lost = self.lost.saturating_sub(1);
        }
        self.seen[(absolute % WINDOW) as usize] = true;
        if self.packets & 63 == 0 {
            self.sample(Instant::now());
        }
        true
    }

    fn sample(&mut self, now: Instant) {
        if let Some(previous) = self.last_sample {
            let interval = now.duration_since(previous).as_secs_f64() * 1000.0;
            if let Some(last) = self.last_interval {
                self.jitter += ((interval - last).abs() - self.jitter) / 16.0;
            }
            self.last_interval = Some(interval);
        }
        self.last_sample = Some(now);
    }

    /// Include trailing losses only when the sender supplied its final count.
    pub fn finish(&mut self, sent_packets: u64) {
        if sent_packets > self.total {
            self.lost += sent_packets - self.total;
            self.total = sent_packets;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reordered_packets_repair_loss_and_old_duplicates_are_detected() {
        let mut s = UdpSeqTracker::new();
        for n in [0, 3, 1, 2, 1, 3] {
            s.on_packet(n);
        }
        assert_eq!(
            (s.lost, s.total(), s.out_of_order, s.duplicate),
            (0, 4, 2, 2)
        );
        s.finish(6);
        assert_eq!((s.lost, s.total()), (2, 6));
    }
    #[test]
    fn sequence_wrap_keeps_extended_total() {
        let mut s = UdpSeqTracker::new();
        s.total = u32::MAX as u64;
        s.on_packet(u32::MAX);
        s.on_packet(0);
        s.on_packet(1);
        assert_eq!((s.total(), s.lost), (u32::MAX as u64 + 3, 0));
    }
    #[test]
    fn large_gap_and_old_packets_do_not_corrupt_window() {
        let mut s = UdpSeqTracker::new();
        s.on_packet(0);
        s.on_packet(100_000);
        let lost = s.lost;
        assert!(!s.on_packet(0));
        assert_eq!(s.lost, lost);
        assert!(s.on_packet(99_999));
        assert_eq!(s.lost, lost - 1);
    }
    #[test]
    fn jitter_has_no_startup_spike_and_uses_normalized_ewma() {
        let mut s = UdpSeqTracker::new();
        let t = Instant::now();
        for ms in [0, 10, 20] {
            s.sample(t + std::time::Duration::from_millis(ms));
        }
        assert_eq!(s.jitter, 0.0);
        s.sample(t + std::time::Duration::from_millis(46));
        assert!((s.jitter - 1.0).abs() < 1e-9);
    }
}
