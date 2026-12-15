use std::sync::Arc;

#[cfg(test)]
use std::sync::atomic::{AtomicI64, Ordering};

use chrono::{DateTime, Utc};
#[cfg(test)]
use chrono::{Duration, TimeZone};

pub trait Clock: Send + Sync {
  fn now(&self) -> DateTime<Utc>;
}

#[derive(Debug, Default, Clone, Copy)]
pub struct SystemClock;

impl Clock for SystemClock {
  fn now(&self) -> DateTime<Utc> {
    Utc::now()
  }
}

pub type SharedClock = Arc<dyn Clock>;

pub fn system_clock() -> SharedClock {
  Arc::new(SystemClock)
}

/// Manually controlled clock for deterministic expiry tests.
#[cfg(test)]
pub struct TestClock {
  now_millis: AtomicI64,
}

#[cfg(test)]
impl TestClock {
  pub fn new(now: DateTime<Utc>) -> Self {
    Self {
      now_millis: AtomicI64::new(now.timestamp_millis()),
    }
  }

  pub fn advance(&self, duration: Duration) {
    self
      .now_millis
      .fetch_add(duration.num_milliseconds(), Ordering::SeqCst);
  }
}

#[cfg(test)]
impl Clock for TestClock {
  fn now(&self) -> DateTime<Utc> {
    let millis = self.now_millis.load(Ordering::SeqCst);
    Utc
      .timestamp_millis_opt(millis)
      .single()
      .expect("test clock timestamp is in range")
  }
}
