use crate::{camera::Camera, geometry::Vertex};
use winit::window::Window;
pub struct Renderer {
    _instance: wgpu::Instance,
    surface: wgpu::Surface,
    device: wgpu::Device,
    queue: wgpu::Queue,
    desc: wgpu::SwapChainDescriptor,
    swap: wgpu::SwapChain,
    depth: wgpu::TextureView,
    lines: wgpu::RenderPipeline,
    water: wgpu::RenderPipeline,
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    bytes: Vec<u8>,
    index_count: u32,
}
impl Renderer {
    pub async fn new(window: &Window) -> Self {
        #[cfg(target_os = "ios")]
        let backend = wgpu::BackendBit::METAL;
        #[cfg(not(target_os = "ios"))]
        let backend = wgpu::BackendBit::PRIMARY;
        let instance = wgpu::Instance::new(backend);
        let surface = unsafe { instance.create_surface(window) };
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::Default,
                compatible_surface: Some(&surface),
            })
            .await
            .expect("No compatible graphics adapter");
        let (device, queue) = adapter
            .request_device(
                &wgpu::DeviceDescriptor {
                    features: wgpu::Features::empty(),
                    limits: wgpu::Limits::default(),
                    shader_validation: true,
                },
                None,
            )
            .await
            .expect("Graphics device creation failed");
        #[cfg(target_os = "android")]
        let format = wgpu::TextureFormat::Rgba8UnormSrgb;
        #[cfg(not(target_os = "android"))]
        let format = wgpu::TextureFormat::Bgra8UnormSrgb;
        let size = window.inner_size();
        let desc = wgpu::SwapChainDescriptor {
            usage: wgpu::TextureUsage::OUTPUT_ATTACHMENT,
            format,
            width: size.width.max(1),
            height: size.height.max(1),
            present_mode: wgpu::PresentMode::Fifo,
        };
        let swap = device.create_swap_chain(&surface, &desc);
        let depth = Self::depth(&device, &desc);
        let vs=device.create_shader_module(wgpu::include_spirv!("shaders/scene.vert.spv"));
        let fs=device.create_shader_module(wgpu::include_spirv!("shaders/scene.frag.spv"));
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[],
            push_constant_ranges: &[],
        });
        let pipeline = |topology, transparent| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("Scientific scene"),
                layout: Some(&layout),
                vertex_stage: wgpu::ProgrammableStageDescriptor {
                    module: &vs,
                    entry_point: "main",
                },
                fragment_stage: Some(wgpu::ProgrammableStageDescriptor {
                    module: &fs,
                    entry_point: "main",
                }),
                rasterization_state: None,
                primitive_topology: topology,
                color_states: &[wgpu::ColorStateDescriptor {
                    format,
                    color_blend: if transparent {
                        wgpu::BlendDescriptor {
                            src_factor: wgpu::BlendFactor::SrcAlpha,
                            dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                            operation: wgpu::BlendOperation::Add,
                        }
                    } else {
                        wgpu::BlendDescriptor::REPLACE
                    },
                    alpha_blend: wgpu::BlendDescriptor::REPLACE,
                    write_mask: wgpu::ColorWrite::ALL,
                }],
                depth_stencil_state: Some(wgpu::DepthStencilStateDescriptor {
                    format: wgpu::TextureFormat::Depth32Float,
                    depth_write_enabled: true,
                    depth_compare: wgpu::CompareFunction::LessEqual,
                    stencil: Default::default(),
                }),
                vertex_state: wgpu::VertexStateDescriptor {
                    index_format: wgpu::IndexFormat::Uint32,
                    vertex_buffers: &[wgpu::VertexBufferDescriptor {
                        stride: 32,
                        step_mode: wgpu::InputStepMode::Vertex,
                        attributes: &[
                            wgpu::VertexAttributeDescriptor {
                                offset: 0,
                                shader_location: 0,
                                format: wgpu::VertexFormat::Float4,
                            },
                            wgpu::VertexAttributeDescriptor {
                                offset: 16,
                                shader_location: 1,
                                format: wgpu::VertexFormat::Float4,
                            },
                        ],
                    }],
                },
                sample_count: 1,
                sample_mask: !0,
                alpha_to_coverage_enabled: false,
            })
        };
        let lines = pipeline(wgpu::PrimitiveTopology::LineList, false);
        let water = pipeline(wgpu::PrimitiveTopology::TriangleList, true);
        let vertices = device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: 4 * 1024 * 1024,
            usage: wgpu::BufferUsage::VERTEX | wgpu::BufferUsage::COPY_DST,
            mapped_at_creation: false,
        });
        let indices = device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: 4 * 1024 * 1024,
            usage: wgpu::BufferUsage::INDEX | wgpu::BufferUsage::COPY_DST,
            mapped_at_creation: false,
        });
        Self {
            _instance: instance,
            surface,
            device,
            queue,
            desc,
            swap,
            depth,
            lines,
            water,
            vertices,
            indices,
            bytes: Vec::with_capacity(4 * 1024 * 1024),
            index_count: 0,
        }
    }
    fn depth(device: &wgpu::Device, d: &wgpu::SwapChainDescriptor) -> wgpu::TextureView {
        device
            .create_texture(&wgpu::TextureDescriptor {
                label: None,
                size: wgpu::Extent3d {
                    width: d.width,
                    height: d.height,
                    depth: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Depth32Float,
                usage: wgpu::TextureUsage::OUTPUT_ATTACHMENT,
            })
            .create_view(&Default::default())
    }
    pub fn resize(&mut self, w: u32, h: u32) {
        if w == 0 || h == 0 {
            return;
        }
        self.desc.width = w;
        self.desc.height = h;
        self.swap = self.device.create_swap_chain(&self.surface, &self.desc);
        self.depth = Self::depth(&self.device, &self.desc);
    }
    pub fn set_indices(&mut self, indices: &[u32]) {
        self.bytes.clear();
        for i in indices {
            self.bytes.extend_from_slice(&i.to_ne_bytes());
        }
        self.queue.write_buffer(&self.indices, 0, &self.bytes);
        self.index_count = indices.len() as u32;
    }
    pub fn render(
        &mut self,
        camera: &Camera,
        grid: &[Vertex],
        feed: &[Vertex],
        water: &[Vertex],
    ) -> Result<(), wgpu::SwapChainError> {
        let frame = self.swap.get_current_frame()?.output;
        self.bytes.clear();
        for v in grid.iter().chain(feed.iter()).chain(water.iter()) {
            for f in camera.clip(v.position).iter().chain(v.color.iter()) {
                self.bytes.extend_from_slice(&f.to_ne_bytes());
            }
        }
        self.queue.write_buffer(&self.vertices, 0, &self.bytes);
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                color_attachments: &[wgpu::RenderPassColorAttachmentDescriptor {
                    attachment: &frame.view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: 1.0,
                            g: 1.0,
                            b: 1.0,
                            a: 1.0,
                        }),
                        store: true,
                    },
                }],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachmentDescriptor {
                    attachment: &self.depth,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: true,
                    }),
                    stencil_ops: None,
                }),
            });
            pass.set_pipeline(&self.lines);
            pass.set_vertex_buffer(0, self.vertices.slice(..));
            pass.draw(0..(grid.len() + feed.len()) as u32, 0..1);
            if !water.is_empty() {
                pass.set_pipeline(&self.water);
                pass.set_index_buffer(self.indices.slice(..));
                pass.draw_indexed(0..self.index_count, (grid.len() + feed.len()) as i32, 0..1);
            }
        }
        self.queue.submit(Some(encoder.finish()));
        Ok(())
    }
}
