// This state never determines whether a command may be sent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Network {
    Ready,
    Offline,
    Checking,
    AwaitingTraffic,
    SilentChecking,
    SilentAwaiting,
}

impl Network {
    pub fn change(&mut self, online: bool, connected: bool) -> bool {
        if !online {
            *self = Self::Offline;
        } else if *self == Self::Offline {
            *self = if connected { Self::Checking } else { Self::Ready };
            return connected;
        }
        false
    }

    pub fn traffic(&mut self) {
        if self.awaiting() { *self = Self::Ready; }
    }

    pub fn checking(self) -> bool { matches!(self, Self::Checking | Self::SilentChecking) }
    pub fn awaiting(self) -> bool { matches!(self, Self::AwaitingTraffic | Self::SilentAwaiting) }

    pub fn confirm(&mut self) {
        if *self == Self::Checking {
            *self = Self::AwaitingTraffic;
        } else if *self == Self::SilentChecking {
            *self = Self::SilentAwaiting;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Network::*;

    #[test]
    fn local_success_cannot_override_offline_and_recovery_checks_once() {
        let mut state = Ready;
        assert!(!state.change(false, true));
        state.confirm();
        assert_eq!(state, Offline);
        assert!(state.change(true, true));
        assert!(!state.change(true, true));
        assert_eq!(state, Checking);
        assert!(!state.change(false, true));
        state.confirm();
        assert_eq!(state, Offline);
        assert!(state.change(true, true));
        state.traffic();
        assert_eq!(state, Checking);
        state.confirm();
        assert_eq!(state, AwaitingTraffic);
        state.traffic();
        assert_eq!(state, Ready);
    }

    #[test]
    fn disconnected_sessions_do_not_start_an_extra_probe() {
        let mut state = Offline;
        assert!(!state.change(true, false));
        assert_eq!(state, Ready);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Display { Normal, Unknown, Updating, Stale, Unreachable, Checking, Silent }

pub fn display(network: Network, disconnected: bool, retrying: bool, updated: bool, age: Option<i64>) -> Display {
    if disconnected { return Display::Normal; }
    match network {
        Network::Offline if retrying => Display::Unreachable,
        Network::Offline if age.is_some_and(|ms|ms>=5000) => Display::Stale,
        Network::Offline if updated => Display::Updating,
        Network::Offline => Display::Unknown,
        Network::Ready => Display::Normal,
        Network::SilentChecking | Network::SilentAwaiting => Display::Silent,
        _ => Display::Checking,
    }
}

#[test]
fn display_priorities_and_staleness() {
    use Display::*;
    let state = |ms,updated| display(Network::Offline,false,false,updated,Some(ms));
    assert_eq!(state(0,false), Unknown);
    assert_eq!(state(4999,true), Updating);
    assert_eq!(state(5000,true), Stale);
    assert_eq!(state(0,true), Updating);
    assert_eq!(display(Network::Offline,false,true,true,Some(6000)), Unreachable);
    assert_eq!(display(Network::Offline,true,true,false,None), Normal);
    assert_eq!(display(Network::AwaitingTraffic,false,false,true,None), Checking);
}

// Only count continuous foreground observation. A suspended timer or clock
// adjustment must not turn time spent asleep into a missed traffic frame.
#[derive(Default)]
pub struct Silence {
    previous: Option<i64>,
    since: i64,
}

impl Silence {
    pub fn expired(&mut self, now: i64, last: Option<i64>, watching: bool) -> bool {
        if !watching || last.is_none() {
            *self = Self::default();
            return false;
        }
        if self.previous.replace(now).is_none_or(|t| !(0..=2000).contains(&(now - t))) {
            self.since = now;
        }
        now - self.since.max(last.unwrap()) >= 15_000
    }
}

#[test]
fn silence_requires_continuous_foreground_and_an_initial_frame() {
    let mut watch = Silence::default();
    for t in (0..20000).step_by(250) { assert!(!watch.expired(t,None,true)); }
    for t in (20000..40000).step_by(250) { assert!(!watch.expired(t,Some(t),true)); }
    assert!(!watch.expired(40000,Some(40000),false));
    for t in (50000..64000).step_by(250) { assert!(!watch.expired(t,Some(40000),true)); }
    for t in (100000..115000).step_by(250) { assert!(!watch.expired(t,Some(40000),true)); }
    assert!(!watch.expired(114999,Some(40000),true));
    assert!(watch.expired(115000,Some(40000),true));
    let mut n = Network::SilentChecking;
    n.traffic();
    assert!(n.checking());
    n.confirm();
    assert_eq!(display(n,false,false,false,None),Display::Silent);
    n.traffic();
    assert_eq!(n,Network::Ready);
}
