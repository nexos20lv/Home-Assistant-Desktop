//! Smart Connect: choose between the local and remote Home Assistant URLs.

use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};

/// Where the dashboard is currently connected.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Target {
    Local,
    Remote,
    Offline,
}

impl Target {
    pub fn as_str(self) -> &'static str {
        match self {
            Target::Local => "local",
            Target::Remote => "remote",
            Target::Offline => "offline",
        }
    }
}

/// Which URL should be used, given the settings and the reachability results.
///
/// This is a pure function so the full decision table can be tested.
pub fn desired_target(
    use_remote: bool,
    smart_connect: bool,
    has_local: bool,
    has_remote: bool,
    local_ok: bool,
    remote_ok: bool,
) -> Target {
    if use_remote && has_remote {
        return Target::Remote;
    }
    if !smart_connect {
        return if has_local {
            Target::Local
        } else if has_remote {
            Target::Remote
        } else {
            Target::Offline
        };
    }
    if has_local && local_ok {
        Target::Local
    } else if has_remote && remote_ok {
        Target::Remote
    } else if has_local && !has_remote {
        // Only a local URL is configured and it is unreachable.
        Target::Offline
    } else if has_remote && !has_local {
        Target::Offline
    } else {
        Target::Offline
    }
}

/// State machine that applies the switch cooldown.
#[derive(Debug)]
pub struct SmartConnect {
    cooldown: Duration,
    current: Option<Target>,
    last_switch: Option<Instant>,
}

impl SmartConnect {
    pub const DEFAULT_COOLDOWN: Duration = Duration::from_secs(120);

    pub fn new(cooldown: Duration) -> Self {
        Self {
            cooldown,
            current: None,
            last_switch: None,
        }
    }

    /// Current target, or `None` before the first evaluation.
    pub fn current(&self) -> Option<Target> {
        self.current
    }

    /// Forget the current target (used after a server change).
    pub fn reset(&mut self) {
        self.current = None;
        self.last_switch = None;
    }

    /// Apply the desired target and return the target that must be used.
    ///
    /// The first switch is always allowed. After it, flapping between Local
    /// and Remote is blocked for `cooldown`. Going offline, or coming back
    /// online, is always allowed immediately.
    pub fn decide(&mut self, now: Instant, desired: Target) -> Target {
        let Some(current) = self.current else {
            // First evaluation: adopt the result without starting a cooldown.
            self.current = Some(desired);
            return desired;
        };
        if current == desired {
            return current;
        }
        let both_online = current != Target::Offline && desired != Target::Offline;
        if both_online {
            if let Some(last) = self.last_switch {
                if now.saturating_duration_since(last) < self.cooldown {
                    return current;
                }
            }
        }
        self.current = Some(desired);
        self.last_switch = Some(now);
        desired
    }
}

impl Default for SmartConnect {
    fn default() -> Self {
        Self::new(Self::DEFAULT_COOLDOWN)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prefers_local_when_both_are_reachable() {
        assert_eq!(desired_target(false, true, true, true, true, true), Target::Local);
    }

    #[test]
    fn falls_back_to_remote_when_local_is_down() {
        assert_eq!(desired_target(false, true, true, true, false, true), Target::Remote);
    }

    #[test]
    fn goes_offline_when_nothing_answers() {
        assert_eq!(desired_target(false, true, true, true, false, false), Target::Offline);
        assert_eq!(desired_target(false, true, false, false, false, false), Target::Offline);
    }

    #[test]
    fn force_remote_skips_local() {
        assert_eq!(desired_target(true, true, true, true, true, false), Target::Remote);
    }

    #[test]
    fn disabled_smart_connect_uses_local_even_if_down() {
        assert_eq!(desired_target(false, false, true, true, false, true), Target::Local);
        assert_eq!(desired_target(false, false, false, true, false, true), Target::Remote);
    }

    #[test]
    fn cooldown_blocks_flapping_between_local_and_remote() {
        let mut sc = SmartConnect::new(Duration::from_secs(120));
        let t0 = Instant::now();
        assert_eq!(sc.decide(t0, Target::Local), Target::Local);
        // The first switch is immediate, then the cooldown starts.
        assert_eq!(sc.decide(t0 + Duration::from_secs(10), Target::Remote), Target::Remote);
        // Wants to go back local 10 s later: blocked.
        assert_eq!(sc.decide(t0 + Duration::from_secs(20), Target::Local), Target::Remote);
        // Still blocked just before the cooldown ends.
        assert_eq!(sc.decide(t0 + Duration::from_secs(129), Target::Local), Target::Remote);
        // Allowed once the cooldown has elapsed.
        assert_eq!(sc.decide(t0 + Duration::from_secs(131), Target::Local), Target::Local);
        // The new switch starts a fresh cooldown.
        assert_eq!(sc.decide(t0 + Duration::from_secs(140), Target::Remote), Target::Local);
        assert_eq!(sc.decide(t0 + Duration::from_secs(260), Target::Remote), Target::Remote);
    }

    #[test]
    fn offline_transitions_are_immediate() {
        let mut sc = SmartConnect::new(Duration::from_secs(120));
        let t0 = Instant::now();
        assert_eq!(sc.decide(t0, Target::Local), Target::Local);
        assert_eq!(sc.decide(t0 + Duration::from_secs(1), Target::Offline), Target::Offline);
        assert_eq!(sc.decide(t0 + Duration::from_secs(2), Target::Remote), Target::Remote);
        // Local to Remote is now rate limited.
        assert_eq!(sc.decide(t0 + Duration::from_secs(3), Target::Local), Target::Remote);
    }

    #[test]
    fn reset_forgets_previous_state() {
        let mut sc = SmartConnect::new(Duration::from_secs(120));
        let t0 = Instant::now();
        sc.decide(t0, Target::Local);
        sc.decide(t0, Target::Remote); // blocked
        sc.reset();
        assert_eq!(sc.current(), None);
        assert_eq!(sc.decide(t0 + Duration::from_secs(1), Target::Remote), Target::Remote);
    }
}
