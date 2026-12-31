#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) enum QueueReturn {
    #[default]
    Bound,
    Leaving,
    Queued {
        displays_at: f64,
    },
}

#[allow(missing_docs)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ChromeReturn {
    Bound,
    Leaving,
    Due(f64),
    Failed,
    Returned,
}

impl QueueReturn {
    pub(super) fn takes_direct_frame(self, displays_at: Option<f64>) -> bool {
        self != Self::Bound && displays_at.is_some()
    }

    pub(super) fn direct_frame(&mut self, displays_at: f64) {
        if *self == Self::Leaving {
            *self = Self::Queued { displays_at };
        }
    }

    pub(super) fn is_queued(self) -> bool {
        matches!(self, Self::Queued { .. })
    }

    pub(super) fn due_in(self, now: f64) -> Option<f64> {
        match self {
            Self::Queued { displays_at } => Some((displays_at - now).max(0.)),
            Self::Bound | Self::Leaving => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LEAD: u32 = 3;

    #[derive(Clone, Copy, Debug, PartialEq)]
    enum Step {
        Moving,
        LinkFrame,
        UntimedFrame,
        Release,
        Refresh,
        Resize,
        Expose,
    }

    const STEPS: [Step; 7] = [
        Step::Moving,
        Step::LinkFrame,
        Step::UntimedFrame,
        Step::Release,
        Step::Refresh,
        Step::Resize,
        Step::Expose,
    ];

    #[derive(Clone)]
    struct Window {
        state: QueueReturn,
        now: u32,
        drawn: u32,
        surface: Option<u32>,
        queue: Vec<(u32, u32)>,
        on_screen: u32,
        exposes_early: bool,
    }

    impl Window {
        fn after_motion(exposes_early: bool) -> Self {
            Self {
                state: QueueReturn::Bound,
                now: 0,
                drawn: 2,
                surface: Some(2),
                queue: vec![(1, 0)],
                on_screen: 2,
                exposes_early,
            }
        }

        fn chrome(&mut self) {
            self.state = QueueReturn::Bound;
            self.surface = Some(self.drawn);
        }

        fn step(&mut self, step: Step) {
            match step {
                Step::Moving => {
                    self.drawn += 1;
                    if self.surface.is_none() {
                        self.state = QueueReturn::Bound;
                    }
                    self.chrome();
                }
                Step::LinkFrame => {
                    self.drawn += 1;
                    let displays_at = self.now + LEAD;
                    if self.surface.is_none() {
                        self.queue.push((self.drawn, displays_at));
                    } else if self.state.takes_direct_frame(Some(f64::from(displays_at))) {
                        self.state.direct_frame(f64::from(displays_at));
                        self.queue.push((self.drawn, displays_at));
                    } else {
                        self.chrome();
                    }
                }
                Step::UntimedFrame => {
                    self.drawn += 1;
                    if self.surface.is_none() {
                        self.queue.push((self.drawn, self.now));
                    } else {
                        assert!(!self.state.takes_direct_frame(None));
                        self.chrome();
                    }
                }
                Step::Release if self.surface.is_some() && !self.state.is_queued() => {
                    self.state = QueueReturn::Leaving;
                }
                Step::Release => {}
                Step::Refresh => self.now += 1,
                Step::Resize => {
                    self.state = QueueReturn::Bound;
                    if self.surface.is_some() {
                        self.step(Step::UntimedFrame);
                    }
                }
                Step::Expose => {
                    let due = self.state.due_in(f64::from(self.now));
                    if due.is_some_and(|wait| wait == 0. || self.exposes_early) {
                        self.state = QueueReturn::Bound;
                        self.surface = None;
                    }
                }
            }
        }

        fn picture(&self) -> u32 {
            self.surface.unwrap_or_else(|| {
                self.queue
                    .iter()
                    .rfind(|(_, at)| *at <= self.now)
                    .map_or(0, |(picture, _)| *picture)
            })
        }
    }

    fn stale_paths(exposes_early: bool, length: u32) -> usize {
        let mut stale = 0;
        let mut frontier = vec![(Window::after_motion(exposes_early), Vec::new())];
        for _ in 0..length {
            let mut next = Vec::with_capacity(frontier.len() * STEPS.len());
            for (window, path) in frontier {
                for step in STEPS {
                    let mut window: Window = window.clone();
                    let mut path: Vec<Step> = path.clone();
                    window.step(step);
                    path.push(step);
                    let picture = window.picture();
                    if picture < window.on_screen {
                        stale += 1;
                        assert!(exposes_early, "{path:?} shows {picture} again");
                        continue;
                    }
                    window.on_screen = picture;
                    next.push((window, path));
                }
            }
            frontier = next;
        }
        for (mut window, path) in frontier {
            for step in [Step::Release, Step::LinkFrame]
                .into_iter()
                .chain([Step::Refresh; LEAD as usize])
                .chain([Step::Expose])
            {
                window.step(step);
            }
            assert_eq!(window.surface, None, "{path:?} never settles");
            assert_eq!(window.picture(), window.drawn, "{path:?} loses a frame");
        }
        stale
    }

    #[test]
    fn no_order_of_events_shows_an_older_picture_or_never_settles() {
        assert_eq!(stale_paths(false, 6), 0);
    }

    #[test]
    fn exposing_the_queue_before_its_picture_is_due_shows_an_older_one() {
        assert!(stale_paths(true, 4) > 0);
    }
}
