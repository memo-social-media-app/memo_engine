use crate::geometry::{Ray, Vec3};
#[derive(Clone, Copy, PartialEq)]
pub enum Projection {
    Perspective,
    Orthographic,
}
#[derive(Clone, Copy)]
struct Pose {
    yaw: f32,
    pitch: f32,
    roll: f32,
    distance: f32,
    target: Vec3,
}
pub struct Camera {
    pose: Pose,
    goal: Pose,
    pub projection: Projection,
    pub viewport: [f32; 2],
}
impl Camera {
    pub fn new(w: u32, h: u32) -> Self {
        let pose = Pose {
            yaw: 0.65,
            pitch: 0.65,
            roll: 0.0,
            distance: 16.0,
            target: Vec3::default(),
        };
        Self {
            pose,
            goal: pose,
            projection: Projection::Perspective,
            viewport: [w as f32, h as f32],
        }
    }
    pub fn update(&mut self, dt: f32) {
        let a = 1.0 - (-16.0 * dt).exp();
        self.pose.yaw += (self.goal.yaw - self.pose.yaw) * a;
        self.pose.pitch += (self.goal.pitch - self.pose.pitch) * a;
        self.pose.roll += (self.goal.roll - self.pose.roll) * a;
        self.pose.distance += (self.goal.distance - self.pose.distance) * a;
        self.pose.target = self.pose.target + (self.goal.target - self.pose.target) * a;
    }
    pub fn orbit(&mut self, dx: f32, dy: f32) {
        self.goal.yaw -= dx * 0.006;
        self.goal.pitch = (self.goal.pitch + dy * 0.006).max(-1.45).min(1.45);
    }
    pub fn zoom(&mut self, ratio: f32) {
        self.goal.distance = (self.goal.distance / ratio.max(0.1)).max(4.0).min(45.0);
    }
    pub fn roll(&mut self, angle: f32) {
        self.goal.roll += angle;
    }
    pub fn pan(&mut self, dx: f32, dy: f32) {
        let (_, r, u, _) = self.basis();
        let s = 2.0 * self.pose.distance * 0.4663 / self.viewport[1].max(1.0);
        self.goal.target = self.goal.target + r * (-dx * s) + u * (dy * s);
    }
    fn basis(&self) -> (Vec3, Vec3, Vec3, Vec3) {
        let p = self.pose;
        let outward = Vec3(
            p.yaw.sin() * p.pitch.cos(),
            p.pitch.sin(),
            p.yaw.cos() * p.pitch.cos(),
        );
        let forward = outward * -1.0;
        let r = forward.cross(Vec3(0.0, 1.0, 0.0)).normalized();
        let u = r.cross(forward);
        (
            p.target + outward * p.distance,
            r * p.roll.cos() + u * p.roll.sin(),
            u * p.roll.cos() - r * p.roll.sin(),
            forward,
        )
    }
    pub fn eye(&self) -> Vec3 {
        self.basis().0
    }
    pub fn clip(&self, p: Vec3) -> [f32; 4] {
        let (eye, r, u, f) = self.basis();
        let d = p - eye;
        let z = d.dot(f);
        let aspect = self.viewport[0] / self.viewport[1].max(1.0);
        let (near, far) = (0.1, 150.0);
        match self.projection {
            Projection::Perspective => [
                d.dot(r) / (0.4663 * aspect),
                d.dot(u) / 0.4663,
                far / (far - near) * z - far * near / (far - near),
                z,
            ],
            Projection::Orthographic => [
                d.dot(r) / (self.pose.distance * 0.4663 * aspect),
                d.dot(u) / (self.pose.distance * 0.4663),
                (z - near) / (far - near),
                1.0,
            ],
        }
    }
    pub fn ray(&self, p: [f32; 2]) -> Ray {
        let (eye, r, u, f) = self.basis();
        let x =
            (2.0 * p[0] / self.viewport[0] - 1.0) * self.viewport[0] / self.viewport[1] * 0.4663;
        let y = (1.0 - 2.0 * p[1] / self.viewport[1]) * 0.4663;
        match self.projection {
            Projection::Perspective => Ray {
                origin: eye,
                direction: (f + r * x + u * y).normalized(),
            },
            Projection::Orthographic => Ray {
                origin: eye + (r * x + u * y) * self.pose.distance,
                direction: f,
            },
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn screen_world_roundtrip() {
        for projection in [Projection::Perspective, Projection::Orthographic].iter() {
            let mut c = Camera::new(390, 844);
            c.projection = *projection;
            let p = Vec3(1.2, 0.0, -0.8);
            let q = c.clip(p);
            let screen = [(q[0] / q[3] + 1.0) * 195.0, (1.0 - q[1] / q[3]) * 422.0];
            let ray = c.ray(screen);
            assert!((p - ray.origin).cross(ray.direction).length() < 1e-4);
        }
    }
}
