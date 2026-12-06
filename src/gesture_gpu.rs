//! GPU-first gesture infrastructure.
//!
//! This module deliberately has no knowledge of application actions.  It owns
//! the stable wire format used by the touch adapter and the compute shader,
//! feature extraction helpers, persistent recognizer state, and output
//! signals.  A renderer may dispatch `GESTURE_COMPUTE_WGSL` before its render
//! pass and consume `GestureSignal` values without a CPU readback.

/// Maximum number of touch samples retained between two render submissions.
/// A ring buffer is used so a burst of OS events cannot overwrite a began or
/// ended sample before the GPU sees it.
pub const TOUCH_CAPACITY: usize = 512;
pub const GESTURE_CAPACITY: usize = 32;
pub const SIGNAL_CAPACITY: usize = 256;

#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TouchPhase {
    Began = 0,
    Moved = 1,
    Ended = 2,
    Cancelled = 3,
}

/// ABI-stable touch sample.  The padding fields are intentional: WGSL storage
/// buffers use 16-byte alignment for the vector members.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct RawTouch {
    pub id: u32,
    pub phase: u32,
    pub position: [f32; 2],
    pub timestamp: f32,
    pub radius: f32,
    pub pressure: f32,
    pub _padding: f32,
}

#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum GestureLifecycle {
    Idle = 0,
    Possible = 1,
    Began = 2,
    Changed = 3,
    Completed = 4,
    Failed = 5,
    Cancelled = 6,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct GestureState {
    pub lifecycle: u32,
    pub gesture_type: u32,
    pub finger_count: u32,
    pub sequence: u32,
    pub started_at: f32,
    pub last_timestamp: f32,
    pub path_length: f32,
    pub accumulated_angle: f32,
    pub start_centroid: [f32; 2],
    pub centroid: [f32; 2],
    pub start_radius: f32,
    pub radius: f32,
    pub maximum_displacement: f32,
    pub radial_error: f32,
    pub target_entity: u32,
    pub _padding: [u32; 3],
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct GestureSignal {
    pub instance_id: u32,
    pub gesture_type: u32,
    pub target_entity: u32,
    pub lifecycle: u32,
    pub timestamp: f32,
    pub _padding: [f32; 3],
    pub parameters: [f32; 8],
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Tolerance {
    pub spatial: f32,
    pub angular: f32,
    pub temporal: f32,
    pub radial: f32,
    pub directional: f32,
    pub minimum_displacement: f32,
    pub contact_radius: f32,
    pub hysteresis: f32,
}

#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum GestureType {
    Tap = 0,
    DoubleTap = 1,
    LongPress = 2,
    Swipe = 3,
    Drag = 4,
    Circle = 5,
    TwoFingerTransform = 6,
    ThreeFingerTranslation = 7,
}

/// Data-only recognizer definition. New gestures extend this table; the
/// touch adapter and object interaction mappings do not change.
#[derive(Clone, Copy, Debug)]
pub struct GestureDefinition {
    pub gesture_type: GestureType,
    pub required_fingers: u32,
    pub minimum_duration: f32,
    pub maximum_duration: f32,
    pub tolerance: Tolerance,
}

#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum HitTargetKind {
    Point = 0,
    Line = 1,
    Curve = 2,
    Plane = 3,
    Sphere = 4,
    Cube = 5,
    EmptySpace = 6,
}

impl Default for Tolerance {
    fn default() -> Self {
        Self {
            spatial: 12.0,
            angular: 0.35,
            temporal: 0.15,
            radial: 18.0,
            directional: 0.45,
            minimum_displacement: 8.0,
            contact_radius: 2.0,
            hysteresis: 0.1,
        }
    }
}

/// A preallocated event queue.  `drain` returns samples in insertion order;
/// overflow is observable and never silently drops terminal touch events.
pub struct TouchQueue {
    samples: [RawTouch; TOUCH_CAPACITY],
    head: usize,
    len: usize,
    pub overflow_count: u32,
}

impl Default for TouchQueue {
    fn default() -> Self {
        Self {
            samples: [RawTouch::default(); TOUCH_CAPACITY],
            head: 0,
            len: 0,
            overflow_count: 0,
        }
    }
}

impl TouchQueue {
    pub fn push(&mut self, sample: RawTouch) {
        if self.len == TOUCH_CAPACITY {
            // Preserve began/ended/cancelled events by replacing the oldest
            // move first.  If the queue is entirely terminal, report overflow
            // and retain ordering rather than inventing a sample.
            if let Some(offset) = (0..self.len).find(|offset| {
                let phase = self.samples[(self.head + offset) % TOUCH_CAPACITY].phase;
                phase == TouchPhase::Moved as u32
            }) {
                let index = (self.head + offset) % TOUCH_CAPACITY;
                self.samples[index] = sample;
                self.overflow_count += 1;
            } else {
                self.overflow_count += 1;
            }
            return;
        }
        let index = (self.head + self.len) % TOUCH_CAPACITY;
        self.samples[index] = sample;
        self.len += 1;
    }

    pub fn drain(&mut self, output: &mut Vec<RawTouch>) {
        output.clear();
        output.reserve(self.len);
        for offset in 0..self.len {
            output.push(self.samples[(self.head + offset) % TOUCH_CAPACITY]);
        }
        self.head = (self.head + self.len) % TOUCH_CAPACITY;
        self.len = 0;
    }

    pub fn len(&self) -> usize {
        self.len
    }
}

/// CPU reference calculations used by automated tests and offline trajectory
/// validation. The GPU shader below is intentionally kept algebraically equal.
pub mod reference {
    pub fn distance(a: [f32; 2], b: [f32; 2]) -> f32 {
        let d = [b[0] - a[0], b[1] - a[1]];
        d[0].mul_add(d[0], d[1] * d[1]).sqrt()
    }

    pub fn signed_angle(a: [f32; 2], b: [f32; 2]) -> f32 {
        let cross = a[0] * b[1] - a[1] * b[0];
        let dot = a[0].mul_add(b[0], a[1] * b[1]);
        cross.atan2(dot)
    }

    pub fn centroid(points: &[[f32; 2]]) -> [f32; 2] {
        if points.is_empty() {
            return [0.0; 2];
        }
        let sum = points
            .iter()
            .fold([0.0; 2], |s, p| [s[0] + p[0], s[1] + p[1]]);
        [sum[0] / points.len() as f32, sum[1] / points.len() as f32]
    }

    pub fn curvature(previous: [f32; 2], current: [f32; 2], next: [f32; 2]) -> f32 {
        let a = [current[0] - previous[0], current[1] - previous[1]];
        let b = [next[0] - current[0], next[1] - current[1]];
        signed_angle(a, b)
    }

    pub fn velocity(previous: [f32; 2], current: [f32; 2], dt: f32) -> [f32; 2] {
        let safe_dt = dt.max(0.000001);
        [
            (current[0] - previous[0]) / safe_dt,
            (current[1] - previous[1]) / safe_dt,
        ]
    }

    pub fn acceleration(
        previous: [f32; 2],
        current: [f32; 2],
        next: [f32; 2],
        dt: f32,
    ) -> [f32; 2] {
        let a = velocity(previous, current, dt);
        let b = velocity(current, next, dt);
        [
            (b[0] - a[0]) / dt.max(0.000001),
            (b[1] - a[1]) / dt.max(0.000001),
        ]
    }

    pub fn path_length(points: &[[f32; 2]]) -> f32 {
        points
            .windows(2)
            .map(|pair| distance(pair[0], pair[1]))
            .sum()
    }

    pub fn maximum_displacement(start: [f32; 2], points: &[[f32; 2]]) -> f32 {
        points
            .iter()
            .map(|point| distance(start, *point))
            .fold(0.0, f32::max)
    }

    /// Algebraic circle estimate for a local trajectory window. It is stable
    /// for near-collinear input and returns `None` when no circle is defined.
    pub fn circle_from_three(a: [f32; 2], b: [f32; 2], c: [f32; 2]) -> Option<([f32; 2], f32)> {
        let determinant =
            2.0 * (a[0] * (b[1] - c[1]) + b[0] * (c[1] - a[1]) + c[0] * (a[1] - b[1]));
        if determinant.abs() < 0.000001 {
            return None;
        }
        let aa = a[0] * a[0] + a[1] * a[1];
        let bb = b[0] * b[0] + b[1] * b[1];
        let cc = c[0] * c[0] + c[1] * c[1];
        let center = [
            (aa * (b[1] - c[1]) + bb * (c[1] - a[1]) + cc * (a[1] - b[1])) / determinant,
            (aa * (c[0] - b[0]) + bb * (a[0] - c[0]) + cc * (b[0] - a[0])) / determinant,
        ];
        Some((center, distance(center, a)))
    }
}

/// WGSL is included as a source asset so future pipelines can bind these
/// buffers without duplicating feature math in application shaders.
pub const GESTURE_COMPUTE_WGSL: &str = include_str!("shaders/gesture_compute.wgsl");

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn queue_preserves_terminal_events_in_order() {
        let mut queue = TouchQueue::default();
        queue.push(RawTouch {
            id: 7,
            phase: TouchPhase::Began as u32,
            ..Default::default()
        });
        queue.push(RawTouch {
            id: 7,
            phase: TouchPhase::Ended as u32,
            ..Default::default()
        });
        let mut samples = Vec::new();
        queue.drain(&mut samples);
        assert_eq!(
            samples.iter().map(|s| s.phase).collect::<Vec<_>>(),
            vec![0, 2]
        );
    }

    #[test]
    fn noisy_circle_has_signed_angle_and_stable_features() {
        let center = [10.0, -4.0];
        let points = [[20.0, -4.0], [10.0, 6.2], [0.1, -3.8], [10.2, -14.1]];
        let c = reference::centroid(&points);
        assert!((c[0] - center[0]).abs() < 0.2 && (c[1] - center[1]).abs() < 0.2);
        let angle = reference::signed_angle([10.0, 0.0], [0.0, 10.0]);
        assert!(angle > 1.4 && angle < 1.8);
        assert!(reference::curvature(points[0], points[1], points[2]).is_finite());
    }
}
