//! Coordinate math uses a right-handed world: Y up, water in XZ.
#[derive(Clone, Copy, Debug, Default)]
pub struct Vec3(pub f32, pub f32, pub f32);
impl Vec3 {
    pub fn dot(self, b: Self) -> f32 {
        self.0 * b.0 + self.1 * b.1 + self.2 * b.2
    }
    pub fn cross(self, b: Self) -> Self {
        Self(
            self.1 * b.2 - self.2 * b.1,
            self.2 * b.0 - self.0 * b.2,
            self.0 * b.1 - self.1 * b.0,
        )
    }
    pub fn length(self) -> f32 {
        self.dot(self).sqrt()
    }
    pub fn normalized(self) -> Self {
        self * (1.0 / self.length().max(1e-8))
    }
}
impl std::ops::Add for Vec3 {
    type Output = Self;
    fn add(self, b: Self) -> Self {
        Self(self.0 + b.0, self.1 + b.1, self.2 + b.2)
    }
}
impl std::ops::Sub for Vec3 {
    type Output = Self;
    fn sub(self, b: Self) -> Self {
        Self(self.0 - b.0, self.1 - b.1, self.2 - b.2)
    }
}
impl std::ops::Mul<f32> for Vec3 {
    type Output = Self;
    fn mul(self, b: f32) -> Self {
        Self(self.0 * b, self.1 * b, self.2 * b)
    }
}
#[derive(Clone, Copy)]
pub struct Ray {
    pub origin: Vec3,
    pub direction: Vec3,
}
impl Ray {
    pub fn triangle(self, a: Vec3, b: Vec3, c: Vec3) -> Option<f32> {
        let e = b - a;
        let f = c - a;
        let p = self.direction.cross(f);
        let det = e.dot(p);
        if det.abs() < 1e-7 {
            return None;
        }
        let s = self.origin - a;
        let u = s.dot(p) / det;
        let q = s.cross(e);
        let v = self.direction.dot(q) / det;
        let t = f.dot(q) / det;
        if u >= 0.0 && v >= 0.0 && u + v <= 1.0 && t > 0.0 {
            Some(t)
        } else {
            None
        }
    }
}
#[derive(Clone, Copy)]
pub struct Vertex {
    pub position: Vec3,
    pub color: [f32; 4],
}
pub fn reference_grid() -> Vec<Vertex> {
    let mut v = Vec::new();
    let mut line = |a, b, color| {
        v.push(Vertex { position: a, color });
        v.push(Vertex { position: b, color });
    };
    for i in -6..=6 {
        let t = i as f32;
        let c = [0.78, 0.82, 0.85, 1.0];
        line(Vec3(t, -0.65, -6.0), Vec3(t, -0.65, 6.0), c);
        line(Vec3(-6.0, -0.65, t), Vec3(6.0, -0.65, t), c);
    }
    line(
        Vec3(-6.0, 0.0, 0.0),
        Vec3(6.0, 0.0, 0.0),
        [0.8, 0.18, 0.18, 1.0],
    );
    line(
        Vec3(0.0, -1.0, 0.0),
        Vec3(0.0, 4.0, 0.0),
        [0.12, 0.55, 0.28, 1.0],
    );
    line(
        Vec3(0.0, 0.0, -6.0),
        Vec3(0.0, 0.0, 6.0),
        [0.16, 0.32, 0.8, 1.0],
    );
    v
}
