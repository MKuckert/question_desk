use std::{
    net::IpAddr,
    time::{Duration, Instant},
};

const INTERVAL: Duration = Duration::from_secs(60);

#[derive(Debug, Clone, Copy)]
pub enum Rejection {
    OriginPresent,
    TokenMissing,
    TokenWrong,
}

impl Rejection {
    fn text(self) -> &'static str {
        match self {
            Self::OriginPresent => "Origin header present",
            Self::TokenMissing => "token missing",
            Self::TokenWrong => "token wrong",
        }
    }
}

#[derive(Default)]
pub struct Rejections {
    throttles: [Throttle; 3],
}

#[derive(Default)]
pub struct UnknownTickets {
    throttle: Throttle,
}

impl UnknownTickets {
    pub fn line_if_due(&mut self, peer: IpAddr, now: Instant) -> Option<String> {
        self.throttle.line_if_due(peer, now, |peer| {
            format!("a request from {peer} asked for an unknown Ticket")
        })
    }
}

#[derive(Default)]
struct Throttle {
    last_line: Option<Instant>,
    unlogged: u64,
}

impl Throttle {
    fn line_if_due(
        &mut self,
        peer: IpAddr,
        now: Instant,
        line: impl FnOnce(IpAddr) -> String,
    ) -> Option<String> {
        if self
            .last_line
            .is_some_and(|last| now.duration_since(last) < INTERVAL)
        {
            self.unlogged += 1;
            return None;
        }
        self.last_line = Some(now);
        // A server on `::` sees IPv4 clients as `::ffff:a.b.c.d`.
        let mut line = line(peer.to_canonical());
        match std::mem::take(&mut self.unlogged) {
            0 => {}
            more => line += &format!(" ({more} more from any address since the last such line)"),
        }
        Some(line)
    }
}

impl Rejections {
    pub fn line_if_due(
        &mut self,
        rejection: Rejection,
        peer: IpAddr,
        now: Instant,
    ) -> Option<String> {
        self.throttles[rejection as usize].line_if_due(peer, now, |peer| {
            format!("rejected a request from {peer}: {}", rejection.text())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{Rejection::*, *};

    const PEER: &str = "192.0.2.7";

    struct Log {
        rejections: Rejections,
        start: Instant,
    }

    impl Log {
        fn new() -> Self {
            Self {
                rejections: Rejections::default(),
                start: Instant::now(),
            }
        }

        fn at(&mut self, seconds: u64, rejection: Rejection, peer: &str) -> Option<String> {
            let now = self.start + Duration::from_secs(seconds);
            self.rejections
                .line_if_due(rejection, peer.parse().unwrap(), now)
        }
    }

    #[test]
    fn the_first_rejection_is_logged_and_the_next_line_counts_those_within_a_minute() {
        let mut log = Log::new();
        assert_eq!(
            log.at(0, TokenWrong, PEER).unwrap(),
            "rejected a request from 192.0.2.7: token wrong"
        );
        assert_eq!(log.at(1, TokenWrong, PEER), None);
        assert_eq!(log.at(59, TokenWrong, PEER), None);
        assert_eq!(
            log.at(60, TokenWrong, "192.0.2.8").unwrap(),
            "rejected a request from 192.0.2.8: token wrong \
             (2 more from any address since the last such line)"
        );
        assert_eq!(log.at(119, TokenWrong, PEER), None);
        assert!(log.at(120, TokenWrong, PEER).unwrap().contains("(1 more "));
    }

    #[test]
    fn a_rejection_after_a_quiet_period_starts_over() {
        let mut log = Log::new();
        let first = log.at(0, TokenMissing, PEER);
        assert!(first.is_some());
        assert_eq!(log.at(3600, TokenMissing, PEER), first);
        assert_eq!(log.at(3601, TokenMissing, PEER), None);
        assert!(
            log.at(7200, TokenMissing, PEER)
                .unwrap()
                .contains("(1 more ")
        );
        assert_eq!(log.at(7260, TokenMissing, PEER), first);
    }

    #[test]
    fn kinds_do_not_affect_each_other() {
        let mut log = Log::new();
        assert!(log.at(0, TokenWrong, PEER).is_some());
        assert_eq!(log.at(1, TokenWrong, PEER), None);
        assert_eq!(
            log.at(2, TokenMissing, PEER).unwrap(),
            "rejected a request from 192.0.2.7: token missing"
        );
        assert_eq!(
            log.at(3, OriginPresent, PEER).unwrap(),
            "rejected a request from 192.0.2.7: Origin header present"
        );
        assert!(log.at(60, TokenWrong, PEER).unwrap().contains("(1 more "));
        assert_eq!(log.at(61, TokenMissing, PEER), None);
    }

    #[test]
    fn many_unknown_tickets_give_one_line_a_minute_with_a_count() {
        let mut unknown = UnknownTickets::default();
        let start = Instant::now();
        let lines: Vec<String> = (0..=600)
            .filter_map(|tenths| {
                let now = start + Duration::from_millis(tenths * 100);
                unknown.line_if_due("::ffff:192.0.2.7".parse().unwrap(), now)
            })
            .collect();
        assert_eq!(
            lines,
            [
                "a request from 192.0.2.7 asked for an unknown Ticket",
                "a request from 192.0.2.7 asked for an unknown Ticket \
                 (599 more from any address since the last such line)",
            ]
        );
    }

    #[test]
    fn an_ipv4_client_of_an_ipv6_server_is_logged_by_its_ipv4_address() {
        let mut log = Log::new();
        let mut from = |rejection, peer| log.at(0, rejection, peer).unwrap();
        assert!(from(TokenWrong, "::ffff:192.0.2.7").contains(" from 192.0.2.7: "));
        assert!(from(TokenMissing, "2001:db8::1").contains(" from 2001:db8::1: "));
    }
}
