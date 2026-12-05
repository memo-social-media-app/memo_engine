use crate::{
    camera::Camera,
    geometry::{Ray, Vec3, Vertex},
    simulation::water::Grid,
};
pub struct World {
    pub grid: Grid,
    pub height: Vec<f32>,
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
}
impl World {
    pub fn new() -> Self {
        let grid = Grid::new(97, 10.0);
        let n = grid.n;
        let vertices = vec![
            Vertex {
                position: Vec3::default(),
                color: [0.0; 4]
            };
            n * n
        ];
        let mut indices = Vec::with_capacity((n - 1) * (n - 1) * 6);
        for z in 0..n - 1 {
            for x in 0..n - 1 {
                let a = (z * n + x) as u32;
                let b = a + 1;
                let c = a + n as u32;
                let d = c + 1;
                indices.extend_from_slice(&[a, c, b, b, c, d]);
            }
        }
        Self {
            grid,
            height: vec![0.0; n * n],
            vertices,
            indices,
        }
    }
    pub fn position(&self, x: usize, z: usize) -> Vec3 {
        Vec3(
            x as f32 * self.grid.dx - self.grid.width * 0.5,
            self.height[z * self.grid.n + x],
            z as f32 * self.grid.dx - self.grid.width * 0.5,
        )
    }
    pub fn update_mesh(&mut self, camera: &Camera) {
        let n = self.grid.n;
        let dx = self.grid.dx;
        for z in 0..n {
            for x in 0..n {
                let index = z * n + x;
                let h = &self.height;
                let normal = Vec3(
                    -(h[z * n + (x + 1).min(n - 1)] - h[z * n + x.saturating_sub(1)])
                        / (if x == 0 || x == n - 1 { dx } else { 2.0 * dx }),
                    1.0,
                    -(h[(z + 1).min(n - 1) * n + x] - h[z.saturating_sub(1) * n + x])
                        / (if z == 0 || z == n - 1 { dx } else { 2.0 * dx }),
                )
                .normalized();
                let p = self.position(x, z);
                let view = (camera.eye() - p).normalized();
                let normal = if normal.dot(view) < 0.0 {
                    normal * -1.0
                } else {
                    normal
                };
                let light = Vec3(-0.3, 1.0, 0.4).normalized();
                let diffuse = normal.dot(light).max(0.0);
                let spec = normal.dot((light + view).normalized()).max(0.0).powi(80) * 0.7;
                let fresnel = 0.02 + 0.98 * (1.0 - normal.dot(view).max(0.0)).powi(5);
                let shade = 0.65 + 0.35 * diffuse;
                self.vertices[index] = Vertex {
                    position: p,
                    color: [
                        (0.08 * shade + spec + fresnel * 0.5).min(1.0),
                        (0.43 * shade + spec + fresnel * 0.35).min(1.0),
                        (0.72 * shade + spec + fresnel * 0.2).min(1.0),
                        0.72 + fresnel * 0.2,
                    ],
                };
            }
        }
    }
    /// Intersect the actual deformed mesh, including the same cell diagonal as rendering.
    pub fn hit(&self, ray: Ray) -> Option<Vec3> {
        let n = self.grid.n;
        let mut nearest = f32::INFINITY;
        for z in 0..n - 1 {
            for x in 0..n - 1 {
                let a = self.position(x, z);
                let b = self.position(x + 1, z);
                let c = self.position(x, z + 1);
                let d = self.position(x + 1, z + 1);
                for triangle in [(a, c, b), (b, c, d)].iter() {
                    if let Some(t) = ray.triangle(triangle.0, triangle.1, triangle.2) {
                        nearest = nearest.min(t);
                    }
                }
            }
        }
        if nearest.is_finite() {
            Some(ray.origin + ray.direction * nearest)
        } else {
            None
        }
    }
}
