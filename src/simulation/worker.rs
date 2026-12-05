//! Fixed-step CPU backend. Rendering never waits for the solver or a snapshot lock.
use super::{
    water::{Grid, Water, WaterModel},
    Simulation,
};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    mpsc::{sync_channel, SyncSender},
    Arc, Mutex,
};
use std::time::{Duration, Instant};
pub struct Snapshot {
    pub height: Vec<f32>,
    pub time: f64,
    pub step_ms: f32,
    pub slowed_seconds: f64,
}
pub struct Worker {
    shared: Arc<Mutex<Snapshot>>,
    sender: SyncSender<(f32, f32, f32)>,
    running: Arc<AtomicBool>,
    active: Arc<AtomicBool>,
}
impl Worker {
    pub fn new(grid: Grid) -> Self {
        let shared = Arc::new(Mutex::new(Snapshot {
            height: vec![0.0; grid.n * grid.n],
            time: 0.0,
            step_ms: 0.0,
            slowed_seconds: 0.0,
        }));
        let running = Arc::new(AtomicBool::new(true));
        let active = Arc::new(AtomicBool::new(true));
        let (sender, receiver) = sync_channel::<(f32, f32, f32)>(64);
        let output = shared.clone();
        let alive = running.clone();
        let enabled = active.clone();
        std::thread::Builder::new()
            .name("memo-water".into())
            .spawn(move || {
                let mut water = Water::new(WaterModel::default(), grid);
                water.disturb(0.0, 0.0, 0.6);
                let dt = water.timestep() as f64;
                let mut previous = Instant::now();
                let mut debt = 0.0;
                let mut slowed = 0.0;
                let mut cost = 0.0;
                while alive.load(Ordering::Relaxed) {
                    let now = Instant::now();
                    let elapsed = now.duration_since(previous).as_secs_f64();
                    previous = now;
                    if !enabled.load(Ordering::Relaxed) {
                        debt = 0.0;
                        std::thread::sleep(Duration::from_millis(20));
                        continue;
                    }
                    debt += elapsed;
                    if debt > 0.1 {
                        slowed += debt - 0.1;
                        debt = 0.1;
                    }
                    for _ in 0..16 {
                        match receiver.try_recv() {
                            Ok((x, z, s)) => water.disturb(x, z, s),
                            Err(_) => break,
                        }
                    }
                    let mut steps = 0;
                    while debt >= dt && steps < 12 {
                        let start = Instant::now();
                        water.step();
                        cost = cost * 0.95 + start.elapsed().as_secs_f32() * 1000.0 * 0.05;
                        debt -= dt;
                        steps += 1;
                    }
                    if steps > 0 {
                        if let Ok(mut snapshot) = output.try_lock() {
                            snapshot.height.copy_from_slice(&water.state.height);
                            snapshot.time = water.state.time;
                            snapshot.step_ms = cost;
                            snapshot.slowed_seconds = slowed;
                        }
                    }
                    std::thread::sleep(Duration::from_secs_f64((dt - debt).max(0.001).min(dt)));
                }
            })
            .expect("Cannot start water solver");
        Self {
            shared,
            sender,
            running,
            active,
        }
    }
    pub fn snapshot(&self, height: &mut [f32]) -> Option<(f64, f32, f64)> {
        if let Ok(s) = self.shared.try_lock() {
            height.copy_from_slice(&s.height);
            Some((s.time, s.step_ms, s.slowed_seconds))
        } else {
            None
        }
    }
    pub fn disturb(&self, x: f32, z: f32) {
        if self.sender.try_send((x, z, 1.8)).is_err() {
            eprintln!("Water impulse queue full; tap dropped");
        }
    }
    pub fn set_active(&self, active: bool) {
        self.active.store(active, Ordering::Relaxed);
    }
}
impl Drop for Worker {
    fn drop(&mut self) {
        self.running.store(false, Ordering::Relaxed);
    }
}
