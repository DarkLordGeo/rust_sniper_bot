use std::time::Duration;

/// Exponential reconnect backoff with jitter, reset after a healthy session.
#[derive(Debug, Clone)]
pub struct Backoff {
    base: Duration,
    max: Duration,
    attempt: u32,
}

impl Backoff {
    pub fn new(base: Duration, max: Duration) -> Self {
        Self { base, max, attempt: 0 }
    }

    pub fn attempt(&self) -> u32 {
        self.attempt
    }

    /// Delay before the next attempt (without jitter), then advance.
    pub fn next_delay(&mut self) -> Duration {
        let factor = 2u32.saturating_pow(self.attempt.min(16));
        self.attempt = self.attempt.saturating_add(1);
        self.base.saturating_mul(factor).min(self.max)
    }

    pub fn next_delay_jittered(&mut self) -> Duration {
        let d = self.next_delay();
        let jitter_ms = rand::random_range(0..=(d.as_millis() as u64 / 4).max(1));
        d + Duration::from_millis(jitter_ms)
    }

    pub fn reset(&mut self) {
        self.attempt = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grows_exponentially_caps_and_resets() {
        let mut b = Backoff::new(Duration::from_millis(500), Duration::from_secs(8));
        let seq: Vec<u64> = (0..7).map(|_| b.next_delay().as_millis() as u64).collect();
        assert_eq!(seq, vec![500, 1000, 2000, 4000, 8000, 8000, 8000]);
        b.reset();
        assert_eq!(b.next_delay(), Duration::from_millis(500));
    }

    #[test]
    fn jitter_stays_within_25_percent() {
        let mut b = Backoff::new(Duration::from_millis(1000), Duration::from_secs(30));
        let d = b.next_delay_jittered();
        assert!(d >= Duration::from_millis(1000) && d <= Duration::from_millis(1250), "{d:?}");
    }
}
