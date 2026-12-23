//! Which moment is on screen, and how it moves.

#[derive(Clone, Debug, PartialEq)]
pub struct Playback {
    /// Moment on screen, Myr.
    pub t: f32,
    /// Stay on the newest computed moment.
    pub follow: bool,
    pub playing: bool,
    /// Replay speed, Myr per second.
    pub rate: f32,
    /// The simulation is allowed to compute.
    pub running: bool,
    pub start: f32,
    /// Where the simulation will stop.
    pub until: f32,
}

impl Playback {
    pub fn new(start: f32, until: f32) -> Playback {
        Playback { t: start, follow: true, playing: true, rate: 40.0, running: true, start, until }
    }
    /// Is time visibly passing? Decides between a play and a pause button.
    pub fn moving(&self, head: f32) -> bool {
        self.playing && (!self.follow || self.running && head < self.until)
    }
    /// Let `dt` seconds pass. `head` is the newest computed moment.
    pub fn advance(&mut self, dt: f32, head: f32) {
        if self.playing && !self.follow && self.t < head {
            self.t += self.rate * dt;
        }
        // Join the simulation on reaching it. Far ahead of it means history is being rebuilt.
        if self.playing && self.t >= head && self.t - head < 20.0 {
            self.follow = true;
        }
        if self.follow {
            self.t = head;
        }
    }
    /// Jump to a moment, no later than the newest computed one.
    pub fn go(&mut self, t: f32, head: f32) {
        self.t = t.min(head).max(self.start);
        self.follow = self.t >= head;
    }
    /// The play button. Computing must be switched to `running` afterwards.
    pub fn toggle(&mut self, head: f32) {
        if self.moving(head) {
            // Hold this moment. Any unfinished history keeps computing behind it.
            (self.playing, self.follow) = (false, false);
            return;
        }
        self.playing = true;
        if self.t >= head {
            if head >= self.until {
                // Nothing left to compute: replay from the start.
                self.go(self.start, head);
            } else {
                (self.follow, self.running) = (true, true);
            }
        }
    }
    /// Recompute from `self.t` onward, then carry on from there.
    pub fn rebuild(&mut self) {
        (self.running, self.follow, self.playing) = (true, false, true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_press_replays_a_finished_history() {
        let mut p = Playback::new(-4000.0, 0.0);
        p.advance(0.1, 0.0);
        assert!(p.follow && !p.moving(0.0));
        p.toggle(0.0);
        assert!(p.moving(0.0), "a single press starts the replay");
        assert_eq!(p.t, -4000.0);
        p.advance(0.5, 0.0);
        assert_eq!(p.t, -3980.0);
    }
    #[test]
    fn pausing_holds_the_moment_while_computing_goes_on() {
        let mut p = Playback::new(-4000.0, 0.0);
        p.advance(0.1, -3000.0);
        p.toggle(-3000.0);
        assert!(p.running && !p.moving(-3000.0));
        p.advance(0.1, -2900.0);
        assert_eq!(p.t, -3000.0);
        p.toggle(-2900.0);
        assert!(p.moving(-2900.0));
    }
    #[test]
    fn play_resumes_a_stopped_simulation() {
        let mut p = Playback::new(-4000.0, 0.0);
        p.advance(0.1, -3000.0);
        p.running = false;
        assert!(!p.moving(-3000.0));
        p.toggle(-3000.0);
        assert!(p.running && p.moving(-3000.0));
    }
    #[test]
    fn a_rebuild_waits_for_history_to_catch_up() {
        let mut p = Playback::new(-4000.0, 0.0);
        p.go(-2000.0, 0.0);
        p.rebuild();
        // The simulation restarts from an earlier checkpoint; the chosen moment must not move.
        p.advance(0.1, -2090.0);
        assert_eq!(p.t, -2000.0);
        assert!(!p.follow);
        p.advance(0.1, -1999.0);
        assert!(p.t > -2000.0);
    }
}
