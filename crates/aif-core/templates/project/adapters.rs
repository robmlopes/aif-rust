//! Implementations of the ports.
#![forbid(unsafe_code)]

use std::time::{SystemTime, UNIX_EPOCH};

use ports::Clock;

pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> u64 {
        let since = SystemTime::now().duration_since(UNIX_EPOCH);
        since.map_or(0, |elapsed| elapsed.as_secs())
    }
}
