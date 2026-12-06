use crate::{
    camera::{Camera, Projection},
    feed::FeedScene,
    geometry::reference_grid,
    input::{Input, TouchPhase},
    renderer::Renderer,
    simulation::worker::Worker,
    world::World,
};
use std::time::{Duration, Instant};
use winit::{
    event::{ElementState, Event, MouseButton, MouseScrollDelta, VirtualKeyCode, WindowEvent},
    event_loop::{ControlFlow, EventLoop},
    window::WindowBuilder,
};
pub async fn run(event_loop: EventLoop<()>) {
    let window = WindowBuilder::new()
        .with_title("Memo Engine")
        .build(&event_loop)
        .expect("Window creation failed");
    let mut renderer = Renderer::new(&window).await;
    let size = window.inner_size();
    let mut camera = Camera::new(size.width.max(1), size.height.max(1));
    let grid = reference_grid();
    let feed = FeedScene::new();
    let mut world = World::new();
    renderer.set_indices(&world.indices);
    let worker = Worker::new(world.grid);
    let mut input = Input::default();
    let start = Instant::now();
    let mut previous = start;
    let mut report = start;
    let mut frames = 0;
    let mut render_ms = 0.0;
    let mut sim_stats = (0.0, 0.0, 0.0);
    let mut active = true;
    let mut drawable = size.width > 0 && size.height > 0;
    let mut mouse = [0.0; 2];
    let mut mouse_down = false;
    let mut visual_scale = 1.0;
    let mut slow_windows = 0;
    let mut fast_windows = 0;
    let mut prior_slowed = 0.0;
    event_loop.run(move |event,_,control| {
        *control=if active&&drawable{ControlFlow::WaitUntil(Instant::now()+Duration::from_millis(16))}else{ControlFlow::Wait};
        match event {
            Event::Suspended=>{active=false;worker.set_active(false);input.clear();mouse_down=false;},
            Event::Resumed=>{active=true;previous=Instant::now();worker.set_active(drawable);},
            Event::WindowEvent{event,..}=>{
                let mut gesture=None;
                match event {
                    WindowEvent::CloseRequested=>*control=ControlFlow::Exit,
                    WindowEvent::Resized(s)=>{drawable=s.width>0&&s.height>0;worker.set_active(active&&drawable);if drawable{camera.viewport=[s.width as f32,s.height as f32];renderer.resize((s.width as f32*visual_scale) as u32,(s.height as f32*visual_scale) as u32);}input.clear();},
                    WindowEvent::ScaleFactorChanged{new_inner_size:s,..}=>{drawable=s.width>0&&s.height>0;worker.set_active(active&&drawable);if drawable{camera.viewport=[s.width as f32,s.height as f32];renderer.resize((s.width as f32*visual_scale) as u32,(s.height as f32*visual_scale) as u32);}input.clear();},
                    WindowEvent::Focused(false)=>{input.clear();mouse_down=false;},
                    WindowEvent::Touch(t)=>{let scale=window.scale_factor() as f32;gesture=Some(input.touch(t.id,match t.phase {winit::event::TouchPhase::Started=>TouchPhase::Started,winit::event::TouchPhase::Moved=>TouchPhase::Moved,winit::event::TouchPhase::Ended=>TouchPhase::Ended,winit::event::TouchPhase::Cancelled=>TouchPhase::Cancelled},[t.location.x as f32/scale,t.location.y as f32/scale],start.elapsed().as_secs_f64()));},
                    WindowEvent::CursorMoved{position,..}=>{let s=window.scale_factor() as f32;mouse=[position.x as f32/s,position.y as f32/s];if mouse_down{gesture=Some(input.touch(u64::MAX,TouchPhase::Moved,mouse,start.elapsed().as_secs_f64()));}},
                    WindowEvent::MouseInput{button:MouseButton::Left,state,..}=>{mouse_down=state==ElementState::Pressed;gesture=Some(input.touch(u64::MAX,if mouse_down{TouchPhase::Started}else{TouchPhase::Ended},mouse,start.elapsed().as_secs_f64()));},
                    WindowEvent::MouseWheel{delta,..}=>{let y=match delta{MouseScrollDelta::LineDelta(_,y)=>y,MouseScrollDelta::PixelDelta(p)=>p.y as f32/60.0};camera.zoom((y*0.1).exp());},
                    WindowEvent::KeyboardInput{input:k,..} if k.state==ElementState::Pressed=>{match k.virtual_keycode{Some(VirtualKeyCode::O)=>camera.projection=Projection::Orthographic,Some(VirtualKeyCode::P)=>camera.projection=Projection::Perspective,_=>{}}},
                    _=>{}
                }
                if let Some(g)=gesture {let scale=window.scale_factor() as f32;camera.orbit(g.orbit[0],g.orbit[1]);camera.pan(g.pan[0]*scale,g.pan[1]*scale);camera.zoom(g.scale);camera.roll(g.rotation);
                    if let Some(p)=g.tap {if let Some(hit)=world.hit(camera.ray([p[0]*scale,p[1]*scale])){worker.disturb(hit.0,hit.2);}}
                }
            },
            Event::MainEventsCleared if active&&drawable=>window.request_redraw(),
            Event::RedrawRequested(_) if active&&drawable=>{
                let now=Instant::now();let dt=now.duration_since(previous).as_secs_f32().min(0.1);previous=now;
                camera.update(dt);if let Some(stats)=worker.snapshot(&mut world.height){sim_stats=stats;}
                let began=Instant::now();world.update_mesh(&camera);
                match renderer.render(&camera,&grid,&feed.vertices,&world.vertices){Ok(())=>{},Err(wgpu::SwapChainError::OutOfMemory)=>{eprintln!("Graphics device out of memory");*control=ControlFlow::Exit;},Err(wgpu::SwapChainError::Timeout)=>{},Err(_)=>renderer.resize((camera.viewport[0]*visual_scale) as u32,(camera.viewport[1]*visual_scale) as u32)}
                render_ms+=began.elapsed().as_secs_f64()*1000.0;frames+=1;
                let elapsed=report.elapsed().as_secs_f64();if elapsed>=2.0 {
                    let fps=frames as f64/elapsed;let cost=render_ms/frames as f64;
                    eprintln!("Memo: {:.1} fps; render CPU/submit {:.2} ms; solver step {:.2} ms; simulated {:.2}s; overload slowdown {:.3}s; render scale {:.2}",fps,cost,sim_stats.1,sim_stats.0,sim_stats.2,visual_scale);
                    if sim_stats.2>prior_slowed+0.01 {eprintln!("Solver overloaded: simulation clock slowed; stable dt and grid accuracy preserved");}prior_slowed=sim_stats.2;
                    if fps<50.0 {slow_windows+=1;fast_windows=0;}else if fps>57.0&&cost<9.0 {fast_windows+=1;slow_windows=0;}else{slow_windows=0;fast_windows=0;}
                    let old=visual_scale;if slow_windows>=2 {visual_scale=(visual_scale-0.25_f32).max(0.5);slow_windows=0;}else if fast_windows>=5{visual_scale=(visual_scale+0.25).min(1.0);fast_windows=0;}
                    if old!=visual_scale{renderer.resize((camera.viewport[0]*visual_scale) as u32,(camera.viewport[1]*visual_scale) as u32);eprintln!("Visual resolution adjusted to {:.0}%; solver resolution unchanged",visual_scale*100.0);}
                    frames=0;render_ms=0.0;report=Instant::now();
                }
            },_=>{}
        }
    });
}
