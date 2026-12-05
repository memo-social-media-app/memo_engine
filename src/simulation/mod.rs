mod solver;
pub mod water;
pub mod worker;
/// CPU/GPU backends can share fixed-step scheduling and physical impulse semantics.
pub trait Simulation {
    fn timestep(&self) -> f32;
    fn step(&mut self);
    fn disturb(&mut self, x: f32, z: f32, strength: f32);
}
#[cfg(test)]
mod tests {
    use super::{water::*, Simulation};
    #[test]
    fn equilibrium_and_long_run_stability() {
        let mut model = WaterModel::default();
        model.source_amplitude = 0.0;
        let mut w = Water::new(model, Grid::new(33, 10.0));
        for _ in 0..50 {
            w.step();
        }
        assert!(w.state.height.iter().all(|h| *h == 0.0));
        w.disturb(0.0, 0.0, 1.0);
        for _ in 0..300 {
            w.step();
        }
        let peak = w.state.height.iter().fold(0.0_f32, |a, h| a.max(h.abs()));
        assert!(peak > 0.001);
        for _ in 0..5000 {
            w.step();
        }
        assert!(w
            .state
            .height
            .iter()
            .all(|h| h.is_finite() && h.abs() < peak));
    }
    #[test]
    fn superposition_and_repeated_impulses() {
        let mut model = WaterModel::default();
        model.source_amplitude = 0.0;
        let mut a = Water::new(model, Grid::new(25, 10.0));
        let mut b = Water::new(model, a.grid);
        let mut c = Water::new(model, a.grid);
        a.disturb(-1.0, 0.0, 0.4);
        b.disturb(1.0, 0.0, 0.4);
        c.disturb(-1.0, 0.0, 0.4);
        c.disturb(1.0, 0.0, 0.4);
        for _ in 0..100 {
            a.step();
            b.step();
            c.step();
        }
        for i in 0..a.state.height.len() {
            assert!((a.state.height[i] + b.state.height[i] - c.state.height[i]).abs() < 1e-5);
        }
        for _ in 0..1000 {
            c.disturb(0.0, 0.0, 2.0);
            c.step();
        }
        assert!(c
            .state
            .height
            .iter()
            .all(|h| h.is_finite() && h.abs() < 10.0));
    }
}
