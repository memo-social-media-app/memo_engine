use crate::gesture::{pair_delta, Gesture};
#[derive(Clone, Copy, PartialEq)]
pub enum TouchPhase {
    Started,
    Moved,
    Ended,
    Cancelled,
}
#[derive(Clone, Copy)]
struct Finger {
    id: u64,
    position: [f32; 2],
    previous: [f32; 2],
    start: [f32; 2],
    started: f64,
    updated: f64,
    max_distance: f32,
    tap_eligible: bool,
}
pub struct Input {
    fingers: [Option<Finger>; 10],
    pub tap_distance: f32,
    pub tap_seconds: f64,
}
impl Default for Input {
    fn default() -> Self {
        Self {
            fingers: [None; 10],
            tap_distance: 8.0,
            tap_seconds: 0.28,
        }
    }
}
impl Input {
    pub fn clear(&mut self) {
        self.fingers = [None; 10];
    }
    pub fn touch(&mut self, id: u64, phase: TouchPhase, p: [f32; 2], now: f64) -> Gesture {
        let mut g = Gesture {
            scale: 1.0,
            ..Default::default()
        };
        if phase == TouchPhase::Started {
            if self.fingers.iter().flatten().any(|f| f.id == id) {
                return g;
            }
            if let Some(slot) = self.fingers.iter_mut().find(|f| f.is_none()) {
                *slot = Some(Finger {
                    id,
                    position: p,
                    previous: p,
                    start: p,
                    started: now,
                    updated: now,
                    max_distance: 0.0,
                    tap_eligible: true,
                });
            }
            if self.fingers.iter().flatten().count() > 1 {
                for f in self.fingers.iter_mut().flatten() {
                    f.tap_eligible = false;
                }
            }
            return g;
        }
        let i = match self
            .fingers
            .iter()
            .position(|f| f.map(|f| f.id == id).unwrap_or(false))
        {
            Some(i) => i,
            None => return g,
        };
        let mut old = [[0.0; 2]; 2];
        let mut count = 0;
        for f in self.fingers.iter().flatten() {
            if count < 2 {
                old[count] = f.position;
            }
            count += 1;
        }
        let f = self.fingers[i].as_mut().unwrap();
        f.previous = f.position;
        f.position = p;
        f.updated = now;
        let d = ((p[0] - f.start[0]).powi(2) + (p[1] - f.start[1]).powi(2)).sqrt();
        f.max_distance = f.max_distance.max(d);
        if phase == TouchPhase::Ended || phase == TouchPhase::Cancelled {
            if phase == TouchPhase::Ended
                && f.tap_eligible
                && f.max_distance <= self.tap_distance
                && now - f.started <= self.tap_seconds
            {
                g.tap = Some(p);
            }
            self.fingers[i] = None;
            return g;
        }
        if count == 1 && f.max_distance > self.tap_distance {
            g.orbit = [p[0] - f.previous[0], p[1] - f.previous[1]];
        }
        if count == 2 {
            let mut new = [[0.0; 2]; 2];
            for (j, f) in self.fingers.iter().flatten().enumerate() {
                new[j] = f.position;
            }
            g = pair_delta(old, new);
        }
        g
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tap_drag_cancel_and_multitouch() {
        let mut i = Input::default();
        i.touch(7, TouchPhase::Started, [10.0, 10.0], 0.0);
        assert!(i
            .touch(7, TouchPhase::Ended, [11.0, 10.0], 0.1)
            .tap
            .is_some());
        i.touch(8, TouchPhase::Started, [0.0, 0.0], 1.0);
        i.touch(8, TouchPhase::Moved, [30.0, 0.0], 1.1);
        assert!(i.touch(8, TouchPhase::Ended, [0.0, 0.0], 1.2).tap.is_none());
        i.touch(9, TouchPhase::Started, [0.0, 0.0], 2.0);
        i.touch(10, TouchPhase::Started, [20.0, 0.0], 2.01);
        let g = i.touch(10, TouchPhase::Moved, [30.0, 10.0], 2.1);
        assert!(g.scale > 1.0 && g.rotation > 0.0 && g.pan[0] > 0.0);
        assert!(i.touch(9, TouchPhase::Ended, [0.0, 0.0], 2.2).tap.is_none());
        assert!(i
            .touch(10, TouchPhase::Cancelled, [30.0, 10.0], 2.21)
            .tap
            .is_none());
    }
}
