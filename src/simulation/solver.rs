//! Method of lines: centered Laplacian, first-order upwind advection, classical RK4.
use super::water::{Grid, State, WaterModel};
pub struct Rk4 {
    temp_h: Vec<f32>,
    temp_v: Vec<f32>,
    dh: Vec<f32>,
    dv: Vec<f32>,
    sum_h: Vec<f32>,
    sum_v: Vec<f32>,
    forcing: Vec<f32>,
    damping: Vec<f32>,
}
impl Rk4 {
    pub fn new(g: Grid, m: WaterModel) -> Self {
        let n = g.n * g.n;
        let mut forcing = vec![0.0; n];
        let mut damping = vec![0.0; n];
        for z in 0..g.n {
            for x in 0..g.n {
                let edge = x.min(z).min(g.n - 1 - x).min(g.n - 1 - z) as f32 * g.dx;
                let px = x as f32 * g.dx - g.width * 0.5;
                let pz = z as f32 * g.dx - g.width * 0.5;
                forcing[z * g.n + x] =
                    (-((px + g.width * 0.32) / 0.38).powi(2) - (pz / 1.8).powi(2)).exp();
                damping[z * g.n + x] = m.damping + 3.0 * (1.0 - edge / 0.8).max(0.0).powi(2);
            }
        }
        Self {
            forcing,
            damping,
            temp_h: vec![0.0; n],
            temp_v: vec![0.0; n],
            dh: vec![0.0; n],
            dv: vec![0.0; n],
            sum_h: vec![0.0; n],
            sum_v: vec![0.0; n],
        }
    }
    pub fn step(&mut self, s: &mut State, g: Grid, m: WaterModel, dt: f32) {
        self.temp_h.copy_from_slice(&s.height);
        self.temp_v.copy_from_slice(&s.velocity);
        self.sum_h.fill(0.0);
        self.sum_v.fill(0.0);
        for stage in 0..4 {
            let time = s.time
                + if stage == 0 {
                    0.0
                } else if stage == 3 {
                    dt as f64
                } else {
                    dt as f64 * 0.5
                };
            rhs(
                &self.temp_h,
                &self.temp_v,
                &mut self.dh,
                &mut self.dv,
                g,
                m,
                time,
                &self.forcing,
                &self.damping,
            );
            let weight = if stage == 0 || stage == 3 {
                1.0 / 6.0
            } else {
                1.0 / 3.0
            };
            let next = if stage == 2 { dt } else { dt * 0.5 };
            for i in 0..s.height.len() {
                self.sum_h[i] += weight * self.dh[i];
                self.sum_v[i] += weight * self.dv[i];
                self.temp_h[i] = s.height[i] + next * self.dh[i];
                self.temp_v[i] = s.velocity[i] + next * self.dv[i];
            }
        }
        for i in 0..s.height.len() {
            s.height[i] += dt * self.sum_h[i];
            s.velocity[i] += dt * self.sum_v[i];
        }
        s.time += dt as f64;
    }
}
fn rhs(
    h: &[f32],
    v: &[f32],
    dh: &mut [f32],
    dv: &mut [f32],
    g: Grid,
    m: WaterModel,
    time: f64,
    forcing_map: &[f32],
    damping: &[f32],
) {
    let n = g.n;
    let inv = 1.0 / g.dx;
    let inv2 = inv * inv;
    dh.fill(0.0);
    dv.fill(0.0);
    let source = m.source_amplitude
        * (std::f64::consts::TAU * m.source_frequency as f64 * time).sin() as f32;
    for z in 1..n - 1 {
        for x in 1..n - 1 {
            let i = z * n + x;
            let advect = |a: &[f32]| {
                let dx = if m.current[0] >= 0.0 {
                    a[i] - a[i - 1]
                } else {
                    a[i + 1] - a[i]
                };
                let dz = if m.current[1] >= 0.0 {
                    a[i] - a[i - n]
                } else {
                    a[i + n] - a[i]
                };
                (m.current[0] * dx + m.current[1] * dz) * inv
            };
            let lap = (h[i - 1] + h[i + 1] + h[i - n] + h[i + n] - 4.0 * h[i]) * inv2;
            let forcing = source * forcing_map[i];
            dh[i] = v[i] - advect(h);
            dv[i] = m.wave_speed * m.wave_speed * lap - advect(v) - damping[i] * v[i] + forcing;
        }
    }
}
