use std::time::Duration;

pub const MAX_ITERATIONS: u32 = 1_000;
pub const MAX_DELAY_MS: u64 = 600_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RunPacing {
    iterations: u32,
    delay_ms: u64,
}

impl Default for RunPacing {
    fn default() -> Self {
        RunPacing {
            iterations: 1,
            delay_ms: 0,
        }
    }
}

impl RunPacing {
    pub fn new(iterations: u32, delay_ms: u64) -> Self {
        RunPacing {
            iterations: iterations.clamp(1, MAX_ITERATIONS),
            delay_ms: delay_ms.min(MAX_DELAY_MS),
        }
    }

    pub fn iterations(&self) -> u32 {
        self.iterations
    }

    pub fn delay(&self) -> Duration {
        Duration::from_millis(self.delay_ms)
    }

    pub fn delay_ms(&self) -> u64 {
        self.delay_ms
    }

    pub fn step_count(&self, requests: usize) -> usize {
        requests.saturating_mul(self.iterations as usize)
    }

    pub fn pauses_after(&self, completed: usize, requests: usize) -> bool {
        self.delay_ms > 0 && completed < self.step_count(requests)
    }
}
