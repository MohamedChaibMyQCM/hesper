//! Session states (specification 11.2). Every change goes through
//! [`Session::go`], so an impossible jump is an error and nothing is unlogged.

use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum State {
    Idle,
    Discovering,
    Authenticating,
    Connecting,
    Negotiating,
    Streaming,
    Reconnecting,
    Terminated,
}

impl State {
    pub fn can_go(self, next: State) -> bool {
        use State::*;
        match (self, next) {
            (Idle, Discovering)
            | (Discovering, Authenticating)
            | (Authenticating, Connecting)
            | (Connecting, Negotiating)
            | (Negotiating, Streaming)
            | (Streaming, Reconnecting)
            // The connection can also fail again while settings are agreed.
            | (Negotiating, Reconnecting)
            | (Reconnecting, Negotiating)
            | (Terminated, Idle) => true,
            // Any active state can end.
            (Idle | Terminated, Terminated) => false,
            (_, Terminated) => true,
            _ => false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Change {
    pub at_ms: u64,
    pub from: State,
    pub to: State,
    pub why: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotAllowed {
    pub from: State,
    pub to: State,
}

impl std::fmt::Display for NotAllowed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "a session can't go from {:?} to {:?}", self.from, self.to)
    }
}
impl std::error::Error for NotAllowed {}

/// Keep the log useful but bounded.
const MAX_LOG: usize = 200;

#[derive(Debug, Clone)]
pub struct Session {
    state: State,
    log: Vec<Change>,
}

impl Default for Session {
    fn default() -> Self {
        Self {
            state: State::Idle,
            log: Vec::new(),
        }
    }
}

impl Session {
    pub fn state(&self) -> State {
        self.state
    }

    pub fn log(&self) -> &[Change] {
        &self.log
    }

    pub fn go(&mut self, to: State, at_ms: u64, why: &str) -> Result<(), NotAllowed> {
        let from = self.state;
        if !from.can_go(to) {
            return Err(NotAllowed { from, to });
        }
        self.state = to;
        if self.log.len() == MAX_LOG {
            self.log.remove(0);
        }
        self.log.push(Change {
            at_ms,
            from,
            to,
            why: why.to_owned(),
        });
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use State::*;

    const ALL: [State; 8] = [
        Idle,
        Discovering,
        Authenticating,
        Connecting,
        Negotiating,
        Streaming,
        Reconnecting,
        Terminated,
    ];

    #[test]
    fn the_usual_order_works() {
        let mut s = Session::default();
        for to in &ALL[1..6] {
            s.go(*to, 0, "").unwrap();
        }
        for to in [Reconnecting, Negotiating, Streaming, Terminated, Idle] {
            s.go(to, 0, "").unwrap();
        }
        assert_eq!(s.log().len(), 10);
    }

    #[test]
    fn nothing_streams_without_authentication() {
        for from in [Idle, Discovering, Authenticating, Connecting, Reconnecting, Terminated] {
            assert!(!from.can_go(Streaming), "{from:?}");
        }
    }

    #[test]
    fn every_active_state_can_end() {
        for from in ALL {
            assert_eq!(from.can_go(Terminated), !matches!(from, Idle | Terminated));
        }
    }

    #[test]
    fn a_refused_change_leaves_no_trace() {
        let mut s = Session::default();
        assert!(s.go(Streaming, 5, "").is_err());
        assert_eq!((s.state(), s.log().len()), (Idle, 0));
    }

    #[test]
    fn the_log_does_not_grow_forever() {
        let mut s = Session::default();
        for to in &ALL[1..6] {
            s.go(*to, 0, "").unwrap();
        }
        for _ in 0..500 {
            for to in [Reconnecting, Negotiating, Streaming] {
                s.go(to, 0, "").unwrap();
            }
        }
        assert_eq!(s.log().len(), MAX_LOG);
    }
}
