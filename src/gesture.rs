//! Gesture deltas are expressed in logical points, independently of display scale.
#[derive(Default, Debug)]
pub struct Gesture {
    pub orbit: [f32; 2],
    pub pan: [f32; 2],
    pub scale: f32,
    pub rotation: f32,
    pub tap: Option<[f32; 2]>,
}
pub fn pair_delta(old: [[f32; 2]; 2], new: [[f32; 2]; 2]) -> Gesture {
    let a = [old[1][0] - old[0][0], old[1][1] - old[0][1]];
    let b = [new[1][0] - new[0][0], new[1][1] - new[0][1]];
    let la = (a[0] * a[0] + a[1] * a[1]).sqrt();
    let lb = (b[0] * b[0] + b[1] * b[1]).sqrt();
    let mut g = Gesture {
        scale: 1.0,
        ..Default::default()
    };
    g.pan = [
        (new[0][0] + new[1][0] - old[0][0] - old[1][0]) * 0.5,
        (new[0][1] + new[1][1] - old[0][1] - old[1][1]) * 0.5,
    ];
    if la > 4.0 && lb > 4.0 {
        g.scale = lb / la;
        g.rotation = (a[0] * b[1] - a[1] * b[0]).atan2(a[0] * b[0] + a[1] * b[1]);
    }
    g
}
