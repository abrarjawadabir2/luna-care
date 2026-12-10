use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy)]
struct Bucket {
    count: u32,
    reset_at: Instant,
}

#[derive(Debug, Clone, Copy)]
pub struct RateLimitDecision {
    pub allowed: bool,
    pub limit: u32,
    pub remaining: u32,
    pub reset_in_sec: u64,
}

pub struct MemoryRateLimiter {
    buckets: Mutex<HashMap<String, Bucket>>,
}

impl Default for MemoryRateLimiter {
    fn default() -> Self {
        Self::new()
    }
}

impl MemoryRateLimiter {
    const MAX_BUCKETS: usize = 10_000;

    pub fn new() -> Self {
        Self {
            buckets: Mutex::new(HashMap::new()),
        }
    }

    pub fn consume(&self, key: &str, max_limit: u32, window: Duration) -> RateLimitDecision {
        let now = Instant::now();
        let mut map = self
            .buckets
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());

        if let Some(bucket) = map.get_mut(key) {
            if bucket.reset_at > now {
                let reset_in_sec = bucket
                    .reset_at
                    .saturating_duration_since(now)
                    .as_secs()
                    .max(1);
                if bucket.count >= max_limit {
                    return RateLimitDecision {
                        allowed: false,
                        limit: max_limit,
                        remaining: 0,
                        reset_in_sec,
                    };
                }
                bucket.count += 1;
                return RateLimitDecision {
                    allowed: true,
                    limit: max_limit,
                    remaining: max_limit.saturating_sub(bucket.count),
                    reset_in_sec,
                };
            }
        }

        if map.len() >= Self::MAX_BUCKETS {
            map.retain(|_, b| b.reset_at > now);
            if map.len() >= Self::MAX_BUCKETS {
                if let Some(arbitrary_key) = map.keys().next().cloned() {
                    map.remove(&arbitrary_key);
                }
            }
        }

        let reset_at = now + window;
        map.insert(key.to_string(), Bucket { count: 1, reset_at });
        RateLimitDecision {
            allowed: true,
            limit: max_limit,
            remaining: max_limit.saturating_sub(1),
            reset_in_sec: window.as_secs().max(1),
        }
    }

    pub fn reset(&self) {
        let mut map = self
            .buckets
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        map.clear();
    }
}
