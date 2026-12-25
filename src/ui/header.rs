pub const COMPACT_BELOW: f32 = 720.0;

const MIN_SESSION: f32 = 80.0;
const MIN_TITLE: f32 = 120.0;
const MIN_VISIBLE: f32 = 40.0;

#[derive(Debug, Clone, Copy, Default)]
pub struct Widths {
    pub separator: f32,
    pub wordmark: f32,
    pub session: f32,
    pub title: f32,
    pub times: f32,
    pub warning_icon: f32,
    pub warning_text: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Plan {
    pub wordmark: bool,
    pub session: Option<f32>,
    pub title: Option<f32>,
    pub times: bool,
    pub warning_text: bool,
}

impl Widths {
    fn with_gaps(self, gap: f32) -> Self {
        let spaced = |width: f32| if width > 0.0 { width + gap } else { 0.0 };
        Self {
            separator: spaced(self.separator),
            wordmark: spaced(self.wordmark),
            session: spaced(self.session),
            title: spaced(self.title),
            times: spaced(self.times),
            warning_icon: spaced(self.warning_icon),
            warning_text: spaced(self.warning_text),
        }
    }
}

pub fn plan(available: f32, gap: f32, widths: Widths) -> Plan {
    let plan = plan_with_gaps(available + gap, widths.with_gaps(gap));
    let without_gap = |width: f32| width - gap;
    Plan {
        session: plan.session.map(without_gap),
        title: plan.title.map(without_gap),
        ..plan
    }
}

fn plan_with_gaps(available: f32, w: Widths) -> Plan {
    let title = (w.title > 0.0).then_some(w.title);
    let mut plan = Plan {
        wordmark: true,
        session: Some(w.session),
        title,
        times: true,
        warning_text: w.warning_text > 0.0,
    };
    let names = w.session + w.title;
    let rest = |plan: &Plan| {
        available
            - w.separator
            - w.warning_icon
            - if plan.wordmark { w.wordmark } else { 0.0 }
            - if plan.times { w.times } else { 0.0 }
            - if plan.warning_text {
                w.warning_text
            } else {
                0.0
            }
    };

    for give_way in [
        |p: &mut Plan| p.times = false,
        |p: &mut Plan| p.warning_text = false,
        |p: &mut Plan| p.wordmark = false,
    ] {
        if names <= rest(&plan) {
            return plan;
        }
        give_way(&mut plan);
    }
    let rest = rest(&plan).max(0.0);
    if names <= rest {
        return plan;
    }

    let session = (rest - w.title).clamp(MIN_SESSION.min(w.session), w.session);
    if session + w.title <= rest {
        plan.session = Some(session);
        return plan;
    }
    let title = (rest - session).clamp(MIN_TITLE.min(w.title), w.title);
    if session + title <= rest {
        plan.session = Some(session);
        plan.title = plan.title.map(|_| title);
        return plan;
    }

    plan.session = None;
    plan.title = plan
        .title
        .map(|_| rest.min(w.title))
        .filter(|&t| t >= MIN_VISIBLE);
    plan
}

#[cfg(test)]
mod tests {
    use super::*;

    const W: Widths = Widths {
        separator: 80.0,
        wordmark: 110.0,
        session: 300.0,
        title: 260.0,
        times: 90.0,
        warning_icon: 24.0,
        warning_text: 130.0,
    };

    fn total(w: Widths) -> f32 {
        w.separator + w.wordmark + w.session + w.title + w.times + w.warning_icon + w.warning_text
    }

    fn used(p: Plan, w: Widths) -> f32 {
        w.separator
            + w.warning_icon
            + if p.wordmark { w.wordmark } else { 0.0 }
            + if p.times { w.times } else { 0.0 }
            + if p.warning_text { w.warning_text } else { 0.0 }
            + p.session.unwrap_or(0.0)
            + p.title.unwrap_or(0.0)
    }

    #[test]
    fn everything_shows_when_it_fits() {
        let p = plan(total(W), 0.0, W);
        assert_eq!(
            p,
            Plan {
                wordmark: true,
                session: Some(300.0),
                title: Some(260.0),
                times: true,
                warning_text: true,
            }
        );
    }

    #[test]
    fn details_give_way_in_order() {
        let p = plan(total(W) - 1.0, 0.0, W);
        assert!(!p.times && p.warning_text && p.wordmark);

        let p = plan(total(W) - W.times - 1.0, 0.0, W);
        assert!(!p.times && !p.warning_text && p.wordmark);

        let p = plan(total(W) - W.times - W.warning_text - 1.0, 0.0, W);
        assert!(!p.wordmark && p.session == Some(300.0) && p.title == Some(260.0));
    }

    #[test]
    fn the_session_shortens_before_the_title() {
        let names_only = W.separator + W.warning_icon;
        let p = plan(names_only + 500.0, 0.0, W);
        assert_eq!((p.session, p.title), (Some(240.0), Some(260.0)));

        let p = plan(names_only + 300.0, 0.0, W);
        assert_eq!((p.session, p.title), (Some(MIN_SESSION), Some(220.0)));
    }

    #[test]
    fn the_session_goes_when_both_are_at_their_minimum() {
        let names_only = W.separator + W.warning_icon;
        let p = plan(names_only + MIN_SESSION + MIN_TITLE - 1.0, 0.0, W);
        assert_eq!(
            (p.session, p.title),
            (None, Some(MIN_SESSION + MIN_TITLE - 1.0))
        );

        let p = plan(names_only + MIN_VISIBLE - 1.0, 0.0, W);
        assert_eq!((p.session, p.title), (None, None));
    }

    #[test]
    fn the_plan_never_takes_more_than_available() {
        for available in (0..2000).step_by(7).map(|a| a as f32) {
            for w in [
                W,
                Widths { title: 0.0, ..W },
                Widths {
                    warning_icon: 0.0,
                    warning_text: 0.0,
                    ..W
                },
                Widths {
                    session: 20.0,
                    title: 30.0,
                    ..W
                },
            ] {
                let p = plan(available, 0.0, w);
                let floor = w.separator + w.warning_icon;
                assert!(
                    used(p, w) <= available.max(floor) + 0.01,
                    "{available}: {p:?} takes {}",
                    used(p, w)
                );
            }
        }
    }

    #[test]
    fn gaps_go_between_the_items_but_not_after_the_last() {
        let everything = total(W) + 6.0 * 8.0;
        let p = plan(everything, 8.0, W);
        assert!(p.times);
        assert_eq!((p.session, p.title), (Some(W.session), Some(W.title)));
        assert!(!plan(everything - 1.0, 8.0, W).times);
    }
}
