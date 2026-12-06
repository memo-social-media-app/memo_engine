//! Spatial social-feed prototype.
//!
//! Posts are deliberately represented as geometry and data, not as platform
//! views. At the normal camera distance the cards read as a vertical social
//! feed. Pulling the camera back reveals the cards following an organic,
//! intestine-like loop in the surrounding abdominal space.

use crate::geometry::{Vec3, Vertex};
use std::f32::consts::TAU;

#[derive(Clone, Copy)]
pub struct FeedPost {
    pub id: u32,
    pub author_color: [f32; 4],
    pub image_color: [f32; 4],
    pub accent_color: [f32; 4],
}

pub struct FeedScene {
    pub posts: Vec<FeedPost>,
    pub vertices: Vec<Vertex>,
}

impl FeedScene {
    pub fn new() -> Self {
        let posts = vec![
            FeedPost { id: 1, author_color: [0.98, 0.35, 0.25, 1.0], image_color: [0.95, 0.58, 0.32, 1.0], accent_color: [1.0, 0.80, 0.42, 1.0] },
            FeedPost { id: 2, author_color: [0.28, 0.72, 0.95, 1.0], image_color: [0.18, 0.44, 0.82, 1.0], accent_color: [0.42, 0.90, 0.88, 1.0] },
            FeedPost { id: 3, author_color: [0.82, 0.30, 0.75, 1.0], image_color: [0.52, 0.20, 0.62, 1.0], accent_color: [0.95, 0.45, 0.78, 1.0] },
            FeedPost { id: 4, author_color: [0.35, 0.85, 0.48, 1.0], image_color: [0.16, 0.52, 0.34, 1.0], accent_color: [0.72, 0.98, 0.48, 1.0] },
            FeedPost { id: 5, author_color: [0.95, 0.48, 0.18, 1.0], image_color: [0.72, 0.23, 0.18, 1.0], accent_color: [1.0, 0.72, 0.25, 1.0] },
            FeedPost { id: 6, author_color: [0.46, 0.42, 0.95, 1.0], image_color: [0.28, 0.25, 0.62, 1.0], accent_color: [0.60, 0.72, 1.0, 1.0] },
        ];
        let mut scene = Self { posts, vertices: Vec::new() };
        scene.rebuild();
        scene
    }

    /// Rebuilds the static feed geometry. The loop is a smooth spatial
    /// container; cards are the Instagram-like feed surface placed on it.
    pub fn rebuild(&mut self) {
        self.vertices.clear();
        self.add_abdominal_loop();
        let count = self.posts.len();
        for index in 0..count {
            let post = self.posts[index];
            let t = index as f32 / count as f32 * TAU;
            self.add_post(&post, t);
        }
    }

    fn loop_point(t: f32, radius_scale: f32) -> Vec3 {
        let wobble = 1.0 + 0.08 * (t * 3.0).sin();
        Vec3(
            4.7 * radius_scale * wobble * t.cos(),
            0.72 + 0.22 * (t * 2.0).sin(),
            3.0 * radius_scale * wobble * t.sin(),
        )
    }

    fn add_segment(&mut self, a: Vec3, b: Vec3, color: [f32; 4]) {
        self.vertices.push(Vertex { position: a, color });
        self.vertices.push(Vertex { position: b, color });
    }

    fn add_abdominal_loop(&mut self) {
        let outer = [0.98, 0.35, 0.42, 0.42];
        let inner = [0.98, 0.62, 0.46, 0.22];
        let count = 64;
        for i in 0..count {
            let a = i as f32 / count as f32 * TAU;
            let b = (i + 1) as f32 / count as f32 * TAU;
            self.add_segment(Self::loop_point(a, 1.0), Self::loop_point(b, 1.0), outer);
            self.add_segment(Self::loop_point(a, 0.82), Self::loop_point(b, 0.82), inner);
        }
    }

    fn add_post(&mut self, post: &FeedPost, t: f32) {
        let center = Self::loop_point(t, 0.9) + Vec3(0.0, 0.42, 0.0);
        let tangent = Vec3(-t.sin(), 0.0, t.cos()).normalized();
        let across = Vec3(-tangent.2, 0.0, tangent.0);
        let width = 1.28;
        let height = 0.92;
        let outline = [0.98, 0.93, 0.82, 0.95];
        let p = |x: f32, z: f32| center + tangent * x + across * z;
        let corners = [p(-width, -height), p(width, -height), p(width, height), p(-width, height)];
        for i in 0..4 { self.add_segment(corners[i], corners[(i + 1) % 4], outline); }
        self.add_segment(p(-width + 0.14, height - 0.22), p(width - 0.14, height - 0.22), post.author_color);
        self.add_segment(p(-width + 0.18, -height + 0.16), p(width - 0.18, -height + 0.16), post.accent_color);
        self.add_segment(p(-width + 0.16, -height + 0.32), p(width - 0.16, height - 0.40), post.image_color);
        self.add_segment(p(width - 0.16, -height + 0.32), p(-width + 0.16, height - 0.40), post.image_color);
    }
}
