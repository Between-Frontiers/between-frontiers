//! The borders of the theatres on the GPU (`theatres.wgsl`): the lines go up once, the first time
//! the lens shows, and a frame only says where the camera is.

use std::ops::Range;
use std::sync::Arc;

use bytemuck::{Pod, Zeroable};
use egui_wgpu::wgpu;
use egui_wgpu::{CallbackResources, CallbackTrait, ScreenDescriptor};

use super::gpu::MapGpu;

/// How heavy a line is: the numbers are those of `theatres.wgsl`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Weight {
    Theatre = 0,
    /// Round a power system.
    System = 1,
    /// Between two countries, in the lens of the systems.
    Country = 2,
}

/// A point of a line, in texels, and its mark: the theatres on its sides plus one, 8 bits each,
/// and the weight over them; 0 where no stretch begins.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct Point {
    pub at: [f32; 2],
    pub mark: u32,
}

/// Lines one after the other, each with its ends twice: a stretch reads the point before it and
/// the point after it.
#[derive(Default)]
pub struct Lines(pub Vec<Point>);

impl Lines {
    pub fn add(&mut self, points: &[egui::Pos2], sides: [u8; 2], weight: Weight) {
        let (Some(first), Some(last)) = (points.first(), points.last()) else {
            return;
        };
        let mark =
            (u32::from(sides[0]) + 1) | (u32::from(sides[1]) + 1) << 8 | (weight as u32) << 16;
        let point = |p: &egui::Pos2, mark| Point {
            at: [p.x, p.y],
            mark,
        };
        self.0.push(point(first, 0));
        let inner = &points[..points.len() - 1];
        self.0.extend(inner.iter().map(|p| point(p, mark)));
        self.0.extend([point(last, 0), point(last, 0)]);
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct Uniforms {
    pub ink: [f32; 4],
    pub paper: [f32; 4],
    pub origin: [f32; 2],
    pub size: [f32; 2],
    pub zoom: f32,
    pub tilt: f32,
    pub ppp: f32,
    pub lit: u32,
    /// How much of its width every line has.
    pub thin: f32,
    pub _pad: [f32; 3],
}

impl Uniforms {
    /// `inks` are the ink and the paper under it.
    pub fn new(
        painter: &egui::Painter,
        rect: egui::Rect,
        camera: &super::Camera,
        inks: [egui::Color32; 2],
        thin: f32,
    ) -> Self {
        let colour = |c: egui::Color32| c.to_array().map(|v| f32::from(v) / 255.0);
        let ppp = painter.ctx().pixels_per_point();
        let origin = camera.center - rect.size() / 2.0 / camera.zoom;
        Self {
            ink: colour(inks[0]),
            paper: colour(inks[1]),
            origin: origin.into(),
            size: (rect.size() * ppp).into(),
            zoom: camera.zoom * ppp,
            tilt: camera.tilt,
            ppp,
            lit: 0,
            thin,
            _pad: [0.0; 3],
        }
    }
}

struct InkGpu {
    /// What is in `buffer`: a new campaign brings its own.
    lines: Arc<Lines>,
    buffer: wgpu::Buffer,
    uniforms: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
    paper: wgpu::RenderPipeline,
    ink: wgpu::RenderPipeline,
}

/// Bytes of a point.
const STRIDE: u64 = std::mem::size_of::<Point>() as u64;

fn filled(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    usage: wgpu::BufferUsages,
    bytes: &[u8],
) -> wgpu::Buffer {
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("theatres"),
        size: bytes.len() as u64,
        usage: usage | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    queue.write_buffer(&buffer, 0, bytes);
    buffer
}

impl InkGpu {
    fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        target: wgpu::TextureFormat,
        callback: &InkCallback,
    ) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("theatres"),
            source: wgpu::ShaderSource::Wgsl(include_str!("theatres.wgsl").into()),
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("theatres"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let uniforms = filled(
            device,
            queue,
            wgpu::BufferUsages::UNIFORM,
            bytemuck::bytes_of(&callback.uniforms),
        );
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("theatres"),
            layout: &layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniforms.as_entire_binding(),
            }],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("theatres"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        // The same buffer four times, each a point further on.
        let slot = |attributes| {
            Some(wgpu::VertexBufferLayout {
                array_stride: STRIDE,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes,
            })
        };
        let before = wgpu::vertex_attr_array![0 => Float32x2];
        let head = wgpu::vertex_attr_array![1 => Float32x2, 2 => Uint32];
        let next = wgpu::vertex_attr_array![3 => Float32x2];
        let after = wgpu::vertex_attr_array![4 => Float32x2];
        let buffers = [slot(&before[..]), slot(&head), slot(&next), slot(&after)];
        let pipeline = |fragment| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("theatres"),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs_main"),
                    buffers: &buffers,
                    compilation_options: Default::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(fragment),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: target,
                        blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                    compilation_options: Default::default(),
                }),
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                multiview_mask: None,
                cache: None,
            })
        };
        Self {
            lines: Arc::clone(&callback.lines),
            buffer: filled(
                device,
                queue,
                wgpu::BufferUsages::VERTEX,
                bytemuck::cast_slice(&callback.lines.0),
            ),
            uniforms,
            bind_group,
            paper: pipeline("fs_paper"),
            ink: pipeline("fs_ink"),
        }
    }
}

/// One frame of the borders: the points `range` of `lines`.
pub struct InkCallback {
    pub lines: Arc<Lines>,
    pub range: Range<u32>,
    pub uniforms: Uniforms,
}

impl CallbackTrait for InkCallback {
    fn prepare(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        _screen: &ScreenDescriptor,
        _encoder: &mut wgpu::CommandEncoder,
        resources: &mut CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        match resources.get::<InkGpu>() {
            Some(gpu) if Arc::ptr_eq(&gpu.lines, &self.lines) => {
                queue.write_buffer(&gpu.uniforms, 0, bytemuck::bytes_of(&self.uniforms));
            }
            _ => {
                if let Some(target) = resources.get::<MapGpu>().map(|m| m.target) {
                    resources.insert(InkGpu::new(device, queue, target, self));
                }
            }
        }
        Vec::new()
    }

    fn paint(
        &self,
        _info: egui::PaintCallbackInfo,
        pass: &mut wgpu::RenderPass<'static>,
        resources: &CallbackResources,
    ) {
        let Some(gpu) = resources.get::<InkGpu>() else {
            return;
        };
        let Some(stretches) = self.range.end.checked_sub(self.range.start + 3) else {
            return;
        };
        pass.set_bind_group(0, &gpu.bind_group, &[]);
        for slot in 0..4 {
            let from = u64::from(self.range.start + slot) * STRIDE;
            pass.set_vertex_buffer(slot, gpu.buffer.slice(from..));
        }
        // All the paper first: no line covers another's ink where they meet.
        for pipeline in [&gpu.paper, &gpu.ink] {
            pass.set_pipeline(pipeline);
            pass.draw(0..6, 0..stretches);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_has_its_ends_twice_and_begins_no_stretch_at_the_last() {
        let mut lines = Lines::default();
        lines.add(
            &[1.0, 2.0, 3.0].map(|x| egui::pos2(x, 0.0)),
            [0, 4],
            Weight::Theatre,
        );
        let got: Vec<(f32, u32)> = lines.0.iter().map(|p| (p.at[0], p.mark)).collect();
        let mark = 1 | 5 << 8;
        assert_eq!(
            got,
            [(1.0, 0), (1.0, mark), (2.0, mark), (3.0, 0), (3.0, 0)]
        );
        // A stretch at instance `i` begins at the point `i + 1`: those before the last three.
        assert!(lines.0[lines.0.len() - 2..].iter().all(|p| p.mark == 0));
        lines.add(&[], [0, 1], Weight::Theatre);
        assert_eq!(lines.0.len(), 5);
    }
}
