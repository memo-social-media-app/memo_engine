mod camera;
mod engine;
mod feed;
mod geometry;
mod gesture;
mod gesture_gpu;
mod input;
mod renderer;
mod simulation;
mod world;
use mobile_entry_point::mobile_entry_point;
#[mobile_entry_point]
fn main() {
    #[cfg(not(target_os = "android"))]
    wgpu_subscriber::initialize_default_subscriber(None);
    #[cfg(target_os = "android")]
    android_logger::init_once(android_logger::Config::default().with_min_level(log::Level::Info).with_tag("memoengine"));
    futures::executor::block_on(engine::run(winit::event_loop::EventLoop::new()));
}
