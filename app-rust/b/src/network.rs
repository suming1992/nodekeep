// This state never determines whether a command may be sent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Network {
    Ready,
    Offline,
    Checking,
    AwaitingTraffic,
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
        if *self == Self::AwaitingTraffic { *self = Self::Ready; }
    }

    pub fn confirm(&mut self) {
        if *self == Self::Checking {
            *self = Self::AwaitingTraffic;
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
pub enum Display { Normal, Unknown, Updating, Stale, Unreachable, Checking }

pub fn display(network: Network, disconnected: bool, retrying: bool, updated: bool, age: Option<i64>) -> Display {
    if disconnected { return Display::Normal; }
    match network {
        Network::Offline if retrying => Display::Unreachable,
        Network::Offline if age.is_some_and(|ms|ms>=5000) => Display::Stale,
        Network::Offline if updated => Display::Updating,
        Network::Offline => Display::Unknown,
        Network::Ready => Display::Normal,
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
