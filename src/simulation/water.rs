//! Mathematical parameters, grid and state are deliberately separate from integration.
use super::{solver::Rk4, Simulation};
use crate::geometry::Vec3;
#[derive(Clone, Copy)]
pub struct WaterModel {
    pub wave_speed: f32,
    pub current: [f32; 2],
    pub damping: f32,
    pub source_amplitude: f32,
    pub source_frequency: f32,
    pub impulse_radius: f32,
}
impl Default for WaterModel {
    fn default() -> Self {
        Self {
            wave_speed: 1.6,
            current: [0.35, 0.12],
            damping: 0.22,
            source_amplitude: 0.12,
            source_frequency: 0.65,
            impulse_radius: 0.23,
        }
    }
}
#[derive(Clone, Copy)]
pub struct Grid {
    pub n: usize,
    pub width: f32,
    pub dx: f32,
}
impl Grid {
    pub fn new(n: usize, width: f32) -> Self {
        assert!((17..=257).contains(&n) && width.is_finite() && width > 0.0);
        Self {
            n,
            width,
            dx: width / (n - 1) as f32,
        }
    }
}
pub struct State {
    pub height: Vec<f32>,
    pub velocity: Vec<f32>,
    pub time: f64,
}
pub struct Water {
    model: WaterModel,
    pub grid: Grid,
    pub state: State,
    solver: Rk4,
    dt: f32,
}
impl Water {
    pub fn new(model: WaterModel, grid: Grid) -> Self {
        assert!(
            model.wave_speed.is_finite()
                && model.wave_speed > 0.0
                && model.damping.is_finite()
                && model.damping >= 0.0
        );
        assert!(
            model.current.iter().all(|v| v.is_finite())
                && model.source_amplitude.is_finite()
                && model.source_frequency.is_finite()
                && model.impulse_radius.is_finite()
                && model.impulse_radius > 0.0
        );
        let rate =
            (model.wave_speed * 2.0_f32.sqrt() + model.current[0].abs() + model.current[1].abs())
                / grid.dx
                + model.damping
                + 3.0;
        let dt = (0.35 / rate).min(1.0 / 120.0);
        let len = grid.n * grid.n;
        Self {
            model,
            grid,
            state: State {
                height: vec![0.0; len],
                velocity: vec![0.0; len],
                time: 0.0,
            },
            solver: Rk4::new(grid, model),
            dt,
        }
    }
    pub fn position(&self, x: usize, z: usize) -> Vec3 {
        Vec3(
            x as f32 * self.grid.dx - self.grid.width * 0.5,
            self.state.height[z * self.grid.n + x],
            z as f32 * self.grid.dx - self.grid.width * 0.5,
        )
    }
}
impl Simulation for Water {
    fn timestep(&self) -> f32 {
        self.dt
    }
    fn step(&mut self) {
        self.solver
            .step(&mut self.state, self.grid, self.model, self.dt);
    }
    fn disturb(&mut self, x: f32, z: f32, strength: f32) {
        if !x.is_finite() || !z.is_finite() || !strength.is_finite() {
            return;
        }
        let radius = self.model.impulse_radius.max(2.0 * self.grid.dx);
        // Saturate externally supplied energy, rather than clipping the evolving solution.
        let peak = self
            .state
            .height
            .iter()
            .fold(0.0_f32, |a, h| a.max(h.abs()));
        let strength = strength / (1.0 + (peak / 0.4).powi(4));
        for j in 1..self.grid.n - 1 {
            for i in 1..self.grid.n - 1 {
                let p = self.position(i, j);
                let r2 = ((p.0 - x).powi(2) + (p.2 - z).powi(2)) / (radius * radius);
                if r2 < 18.0 {
                    let k = j * self.grid.n + i;
                    let delta = strength.max(-2.0).min(2.0) * (1.0 - 0.5 * r2) * (-0.5 * r2).exp();
                    // Bound injected velocity under arbitrarily rapid tapping, without clipping existing waves.
                    let room = (4.0 - self.state.velocity[k].abs()).max(0.0);
                    self.state.velocity[k] += delta.max(-room).min(room);
                }
            }
        }
    }
}
