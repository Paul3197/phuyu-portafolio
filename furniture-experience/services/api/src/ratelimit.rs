//! Límite de intentos en memoria (ventana deslizante). Basta para una demo de un
//! solo proceso; con varias réplicas habría que moverlo a Redis/PostgreSQL.

use std::{
    collections::HashMap,
    sync::Mutex,
    time::{Duration, Instant},
};

const MAX_KEYS: usize = 10_000;

pub struct RateLimiter {
    max: usize,
    window: Duration,
    hits: Mutex<HashMap<String, Vec<Instant>>>,
}

impl RateLimiter {
    pub fn new(max: usize, window: Duration) -> Self {
        Self {
            max,
            window,
            hits: Mutex::new(HashMap::new()),
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<String, Vec<Instant>>> {
        self.hits.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// `true` si la clave ya agotó sus intentos dentro de la ventana.
    pub fn is_limited(&self, key: &str) -> bool {
        let mut hits = self.lock();
        let Some(list) = hits.get_mut(key) else {
            return false;
        };
        list.retain(|t| t.elapsed() < self.window);
        list.len() >= self.max
    }

    pub fn record(&self, key: &str) {
        let mut hits = self.lock();
        if hits.len() >= MAX_KEYS {
            hits.retain(|_, list| list.iter().any(|t| t.elapsed() < self.window));
        }
        hits.entry(key.to_owned()).or_default().push(Instant::now());
    }

    pub fn clear(&self, key: &str) {
        self.lock().remove(key);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limits_after_max_and_clears() {
        let limiter = RateLimiter::new(2, Duration::from_secs(60));
        assert!(!limiter.is_limited("a"));
        limiter.record("a");
        assert!(!limiter.is_limited("a"));
        limiter.record("a");
        assert!(limiter.is_limited("a"));
        assert!(!limiter.is_limited("b"));
        limiter.clear("a");
        assert!(!limiter.is_limited("a"));
    }

    #[test]
    fn window_expires() {
        let limiter = RateLimiter::new(1, Duration::from_millis(20));
        limiter.record("a");
        assert!(limiter.is_limited("a"));
        std::thread::sleep(Duration::from_millis(40));
        assert!(!limiter.is_limited("a"));
    }
}
