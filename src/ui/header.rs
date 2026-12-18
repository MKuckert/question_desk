//! How the header's round details fit the width left of the header buttons.
//!
//! The buttons on the right always get their space. The details on the left give way in a fixed
//! order until they fit: the times go first, then the "Agent disconnected" text (its icon and
//! tooltip stay), then the "Question Desk" wordmark; then the session and the round title are
//! shortened with "…", the session first; then the session goes, and the title takes what is
//! left. Widths include the spacing after each item.

/// Below this header width, the buttons on the right take less room too (see `top_bar_actions`).
pub const COMPACT_BELOW: f32 = 720.0;

/// The session and title keep at least this much before the next step applies.
const MIN_SESSION: f32 = 80.0;
const MIN_TITLE: f32 = 120.0;
/// Below this, a shortened title would be little more than "…", so it is left out.
const MIN_VISIBLE: f32 = 40.0;

/// The natural widths of the header's round details.
#[derive(Debug, Clone, Copy, Default)]
pub struct Widths {
    /// Always shown: the sidebar toggle, the logo and the "/" separator.
    pub fixed: f32,
    pub wordmark: f32,
    pub session: f32,
    /// `0.0` for a round without a title.
    pub title: f32,
    pub times: f32,
    /// The warning icon, always shown while the Agent is disconnected; else `0.0`.
    pub warning_icon: f32,
    /// The "Agent disconnected" text; `0.0` while connected.
    pub warning_text: f32,
}

/// What the header shows; `session` and `title` are the widths they may take.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Plan {
    pub wordmark: bool,
    pub session: Option<f32>,
    pub title: Option<f32>,
    pub times: bool,
    pub warning_text: bool,
}

pub fn plan(available: f32, w: Widths) -> Plan {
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
            - w.fixed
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

    // Shorten the session, then the title, each down to its minimum.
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

    // Without the session, the title takes what is left.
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
        fixed: 80.0,
        wordmark: 110.0,
        session: 300.0,
        title: 260.0,
        times: 90.0,
        warning_icon: 24.0,
        warning_text: 130.0,
    };

    fn total(w: Widths) -> f32 {
        w.fixed + w.wordmark + w.session + w.title + w.times + w.warning_icon + w.warning_text
    }

    /// The width the plan's items take.
    fn used(p: Plan, w: Widths) -> f32 {
        w.fixed
            + w.warning_icon
            + if p.wordmark { w.wordmark } else { 0.0 }
            + if p.times { w.times } else { 0.0 }
            + if p.warning_text { w.warning_text } else { 0.0 }
            + p.session.unwrap_or(0.0)
            + p.title.unwrap_or(0.0)
    }

    #[test]
    fn everything_shows_when_it_fits() {
        let p = plan(total(W), W);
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
        let p = plan(total(W) - 1.0, W);
        assert!(!p.times && p.warning_text && p.wordmark);

        let p = plan(total(W) - W.times - 1.0, W);
        assert!(!p.times && !p.warning_text && p.wordmark);

        let p = plan(total(W) - W.times - W.warning_text - 1.0, W);
        assert!(!p.wordmark && p.session == Some(300.0) && p.title == Some(260.0));
    }

    #[test]
    fn the_session_shortens_before_the_title() {
        let names_only = W.fixed + W.warning_icon;
        let p = plan(names_only + 500.0, W);
        assert_eq!((p.session, p.title), (Some(240.0), Some(260.0)));

        let p = plan(names_only + 300.0, W);
        assert_eq!((p.session, p.title), (Some(MIN_SESSION), Some(220.0)));
    }

    #[test]
    fn the_session_goes_when_both_are_at_their_minimum() {
        let names_only = W.fixed + W.warning_icon;
        let p = plan(names_only + MIN_SESSION + MIN_TITLE - 1.0, W);
        assert_eq!(
            (p.session, p.title),
            (None, Some(MIN_SESSION + MIN_TITLE - 1.0))
        );

        let p = plan(names_only + MIN_VISIBLE - 1.0, W);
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
                let p = plan(available, w);
                let floor = w.fixed + w.warning_icon;
                assert!(
                    used(p, w) <= available.max(floor) + 0.01,
                    "{available}: {p:?} takes {}",
                    used(p, w)
                );
            }
        }
    }
}
