//! Retry queue for sensor reports that failed to reach Home Assistant.

use serde_json::Value;
use std::collections::VecDeque;
use std::time::{Duration, Instant};

pub const MAX_QUEUE: usize = 1000;

#[derive(Clone, Debug, PartialEq)]
pub struct QueuedReport {
    pub base_url: String,
    pub token: String,
    pub entity_id: String,
    pub payload: Value,
    pub attempts: u32,
    pub next_attempt: Instant,
}

/// Exponential backoff: 10 s, 20 s, 40 s, ... capped at 5 minutes.
pub fn backoff(attempts: u32) -> Duration {
    let factor = 1u64.checked_shl(attempts.min(10)).unwrap_or(1024);
    Duration::from_secs(5u64.saturating_mul(factor).min(300))
}

pub struct DeliveryQueue {
    items: VecDeque<QueuedReport>,
    max: usize,
}

impl Default for DeliveryQueue {
    fn default() -> Self {
        Self::new(MAX_QUEUE)
    }
}

impl DeliveryQueue {
    pub fn new(max: usize) -> Self {
        Self {
            items: VecDeque::with_capacity(max.min(1024)),
            max: max.max(1),
        }
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Queue a failed report. The oldest entry is dropped when the queue is full.
    pub fn push(&mut self, base_url: String, token: String, entity_id: String, payload: Value, now: Instant) {
        if self.items.len() >= self.max {
            self.items.pop_front();
        }
        self.items.push_back(QueuedReport {
            base_url,
            token,
            entity_id,
            payload,
            attempts: 0,
            next_attempt: now,
        });
    }

    /// Remove every entry whose retry time has come.
    pub fn take_due(&mut self, now: Instant) -> Vec<QueuedReport> {
        let mut due = Vec::new();
        let mut waiting = VecDeque::with_capacity(self.items.len());
        while let Some(item) = self.items.pop_front() {
            if item.next_attempt <= now {
                due.push(item);
            } else {
                waiting.push_back(item);
            }
        }
        self.items = waiting;
        due
    }

    /// Put a failed entry back with an increased attempt counter.
    pub fn requeue(&mut self, mut item: QueuedReport, now: Instant) {
        item.attempts = item.attempts.saturating_add(1);
        item.next_attempt = now + backoff(item.attempts);
        if self.items.len() >= self.max {
            self.items.pop_front();
        }
        self.items.push_back(item);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn sample(entity: &str) -> (String, String, String, Value) {
        (
            "http://ha.local:8123".to_string(),
            "token".to_string(),
            entity.to_string(),
            json!({"state": 1}),
        )
    }

    #[test]
    fn backoff_grows_and_is_capped() {
        assert_eq!(backoff(1), Duration::from_secs(10));
        assert_eq!(backoff(2), Duration::from_secs(20));
        assert_eq!(backoff(3), Duration::from_secs(40));
        assert_eq!(backoff(10), Duration::from_secs(300));
        assert_eq!(backoff(50), Duration::from_secs(300));
    }

    #[test]
    fn takes_only_due_items() {
        let now = Instant::now();
        let mut queue = DeliveryQueue::new(10);
        let (url, token, entity, payload) = sample("sensor.a");
        queue.push(url, token, entity, payload, now);
        assert_eq!(queue.len(), 1);
        assert_eq!(queue.take_due(now).len(), 1);
        assert!(queue.is_empty());
    }

    #[test]
    fn requeues_with_backoff() {
        let now = Instant::now();
        let mut queue = DeliveryQueue::new(10);
        let (url, token, entity, payload) = sample("sensor.a");
        queue.push(url, token, entity, payload, now);
        let mut item = queue.take_due(now).pop().unwrap();
        queue.requeue(item.clone(), now);
        assert_eq!(queue.take_due(now + Duration::from_secs(9)).len(), 0);
        item = queue.take_due(now + Duration::from_secs(10)).pop().unwrap();
        assert_eq!(item.attempts, 1);
        queue.requeue(item, now + Duration::from_secs(10));
        assert_eq!(queue.take_due(now + Duration::from_secs(29)).len(), 0);
        assert_eq!(queue.take_due(now + Duration::from_secs(30)).len(), 1);
    }

    #[test]
    fn drops_the_oldest_entry_when_full() {
        let now = Instant::now();
        let mut queue = DeliveryQueue::new(2);
        for name in ["sensor.old", "sensor.mid", "sensor.new"] {
            let (url, token, entity, payload) = sample(name);
            queue.push(url, token, entity, payload, now);
        }
        assert_eq!(queue.len(), 2);
        let due = queue.take_due(now);
        let ids: Vec<&str> = due.iter().map(|i| i.entity_id.as_str()).collect();
        assert_eq!(ids, vec!["sensor.mid", "sensor.new"]);
    }
}
