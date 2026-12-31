//! GPU side of the map: textures, pipeline and the egui paint callback.

use bytemuck::{Pod, Zeroable};
use egui_wgpu::wgpu;
use egui_wgpu::{CallbackResources, CallbackTrait, ScreenDescriptor};

use super::{MapData, cities, heights, vector};

/// Province ids per row in the palette and owner tables.
pub const TABLE_WIDTH: u32 = 256;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
pub struct Uniforms {
    pub view_origin: [f32; 2],
    pub view_size: [f32; 2],
    pub map_size: [f32; 2],
    pub texel_per_px: f32,
    pub time: f32,
    pub hovered: u32,
    pub selected: u32,
    pub dim: f32,
    /// Terrain shading strength, 0 to 1.
    pub relief: f32,
    /// How far country colours are softened toward paper (political map) or not (map modes).
    pub pastel: f32,
    /// 1 when the provinces and the borders are drawn as vectors ([`vector`]).
    pub vector: u32,
    /// How much of the ground shows through the country colours up close, 0 to 1.
    pub ground: f32,
    /// Radians the sheet leans away from the viewer.
    pub tilt: f32,
    /// The table's wood, grain, felt and thread ([`super::table::materials`]).
    pub table_colors: [[f32; 4]; 4],
    /// 1 when the table lies around the map.
    pub table: f32,
    /// How much the folds of the sheet show, 0 to 1.
    pub fold: f32,
    /// Id of the state whose border is lit, 0 for none.
    pub selected_state: u32,
    /// 1 leaves out the hatching of the colonies and the borders of the provinces.
    pub plain: u32,
    /// Texels around that state: least x and y, greatest x and y.
    pub lit_box: [f32; 4],
    /// The pixel of the screen at the top-left corner of the map.
    pub corner: [f32; 2],
    /// 0 for the map without `close.wgsl`, 1 for all of it but the finest, 2 for all.
    pub quality: u32,
    /// Texels from the coast within which the water knows how far it is.
    pub shore: f32,
}

/// The shader of the map: `close.wgsl` only makes sense joined to `map.wgsl`.
const SHADER: &str = concat!(include_str!("map.wgsl"), include_str!("close.wgsl"));

// DIAG: read at run time while the look is being settled.
fn shader_text() -> String {
    match std::env::var("BF_SHADERS") {
        Ok(d) => ["map.wgsl", "close.wgsl"]
            .map(|f| std::fs::read_to_string(format!("{d}/{f}")).unwrap())
            .concat(),
        Err(_) => SHADER.to_owned(),
    }
}

/// The map as last drawn, but for what moves on the water: drawn again only when something else
/// on it changes.
#[derive(Default)]
struct Still {
    size: [u32; 2],
    picture: Option<(wgpu::TextureView, wgpu::BindGroup)>,
    /// What the last frame showed, and whether the picture is of it.
    of: Option<(Uniforms, u64)>,
    ready: bool,
}

/// Lives in egui-wgpu's callback resources for the whole session.
pub struct MapGpu {
    /// What the map draws to, for who draws over it.
    pub target: wgpu::TextureFormat,
    pipeline: wgpu::RenderPipeline,
    /// Draws the picture of [`Still`], and lays it on the screen with its water.
    to_still: wgpu::RenderPipeline,
    from_still: wgpu::RenderPipeline,
    still_layout: wgpu::BindGroupLayout,
    still: Still,
    bind_group: wgpu::BindGroup,
    uniforms: wgpu::Buffer,
    palette: wgpu::Texture,
    /// Version of the palette last written to `palette`.
    palette_version: u64,
    table_rows: u32,
    provinces: usize,
    near_layout: wgpu::BindGroupLayout,
    /// Bound while the map is far.
    no_near: wgpu::BindGroup,
    near: Option<vector::VectorGpu>,
    cities: cities::CitiesGpu,
}

impl MapGpu {
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        target: wgpu::TextureFormat,
        data: &MapData,
        vector: Option<vector::Buffers>,
    ) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("map"),
            source: wgpu::ShaderSource::Wgsl(shader_text().into()),
        });

        let ids = upload(
            device,
            queue,
            "map ids",
            data.width,
            data.height,
            wgpu::TextureFormat::R16Uint,
            bytemuck::cast_slice(&data.ids),
            2,
        );
        let table_rows = (data.province_count + 1).div_ceil(TABLE_WIDTH);
        let palette = upload(
            device,
            queue,
            "map palette",
            TABLE_WIDTH,
            table_rows + 1,
            wgpu::TextureFormat::Rgba8Unorm,
            &vec![0u8; (TABLE_WIDTH * (table_rows + 1) * 4) as usize],
            4,
        );
        // Per province: owner index in bits 0-14, colony flag in bit 15, state id in 16-31.
        let mut owner_table = vec![0u32; (TABLE_WIDTH * table_rows) as usize];
        for (i, owner) in data.owner_of.iter().enumerate() {
            let colony = if data.colony_of[i] { 0x8000 } else { 0 };
            let state = u32::from(data.state_of[i]) << 16;
            owner_table[i] = u32::from(*owner & 0x7FFF) | colony | state;
        }
        let owners = upload(
            device,
            queue,
            "map owners",
            TABLE_WIDTH,
            table_rows,
            wgpu::TextureFormat::R32Uint,
            bytemuck::cast_slice(&owner_table),
            4,
        );
        let fields = upload(
            device,
            queue,
            "map fields",
            data.field_width,
            data.field_height,
            wgpu::TextureFormat::Rg8Unorm,
            &data.fields,
            2,
        );
        let relief = upload(
            device,
            queue,
            "map relief",
            data.relief.width,
            data.relief.height,
            wgpu::TextureFormat::R8Unorm,
            &data.relief.pixels,
            1,
        );
        let ground = upload(
            device,
            queue,
            "map ground",
            data.ground.width,
            data.ground.height,
            wgpu::TextureFormat::Rgba8Unorm,
            &data.ground.colour,
            4,
        );
        let cover = upload(
            device,
            queue,
            "map cover",
            data.ground.width,
            data.ground.height,
            wgpu::TextureFormat::Rg8Unorm,
            &data.ground.cover,
            2,
        );
        let (forest_size, forest): ((u32, u32), &[u8]) = match &data.forest {
            Some(f) => ((data.width, data.height), &f.0),
            None => ((1, 1), &[0]),
        };
        let forest = upload(
            device,
            queue,
            "map forest",
            forest_size.0,
            forest_size.1,
            wgpu::TextureFormat::R8Unorm,
            forest,
            1,
        );
        let heights = |label, grid: &heights::Grid| {
            upload(
                device,
                queue,
                label,
                grid.width,
                grid.height,
                wgpu::TextureFormat::R16Float,
                bytemuck::cast_slice(&grid.cells),
                2,
            )
        };
        let fine = heights("map heights", &data.heights.fine);
        let broad = heights("map heights, spread", &data.heights.broad);
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("map fields"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let uniforms = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("map uniforms"),
            size: std::mem::size_of::<Uniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let tex = |binding, sample_type| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type,
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("map"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                tex(1, wgpu::TextureSampleType::Uint),
                tex(2, wgpu::TextureSampleType::Float { filterable: false }),
                tex(3, wgpu::TextureSampleType::Uint),
                tex(4, wgpu::TextureSampleType::Float { filterable: true }),
                wgpu::BindGroupLayoutEntry {
                    binding: 5,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                tex(6, wgpu::TextureSampleType::Float { filterable: true }),
                tex(7, wgpu::TextureSampleType::Float { filterable: true }),
                tex(8, wgpu::TextureSampleType::Float { filterable: true }),
                tex(9, wgpu::TextureSampleType::Float { filterable: true }),
                tex(10, wgpu::TextureSampleType::Float { filterable: true }),
                tex(11, wgpu::TextureSampleType::Float { filterable: true }),
            ],
        });
        let view = |t: &wgpu::Texture| t.create_view(&wgpu::TextureViewDescriptor::default());
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("map"),
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: uniforms.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&view(&ids)),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&view(&palette)),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(&view(&owners)),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::TextureView(&view(&fields)),
                },
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 6,
                    resource: wgpu::BindingResource::TextureView(&view(&relief)),
                },
                wgpu::BindGroupEntry {
                    binding: 7,
                    resource: wgpu::BindingResource::TextureView(&view(&ground)),
                },
                wgpu::BindGroupEntry {
                    binding: 8,
                    resource: wgpu::BindingResource::TextureView(&view(&cover)),
                },
                wgpu::BindGroupEntry {
                    binding: 9,
                    resource: wgpu::BindingResource::TextureView(&view(&forest)),
                },
                wgpu::BindGroupEntry {
                    binding: 10,
                    resource: wgpu::BindingResource::TextureView(&view(&fine)),
                },
                wgpu::BindGroupEntry {
                    binding: 11,
                    resource: wgpu::BindingResource::TextureView(&view(&broad)),
                },
            ],
        });
        let near_layout = vector::targets_layout(device);
        let still_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("map, still"),
            entries: &[tex(0, wgpu::TextureSampleType::Float { filterable: false })],
        });
        let draws = |label, entry, layouts: &[_]| {
            let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some(label),
                bind_group_layouts: layouts,
                immediate_size: 0,
            });
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs_main"),
                    buffers: &[],
                    compilation_options: Default::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(entry),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: target,
                        blend: None,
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
        let near = [Some(&layout), Some(&near_layout)];
        let pipeline = draws("map", "fs_main", &near);
        let to_still = draws("map, to still", "fs_still", &near);
        let from_still = draws(
            "map, from still",
            "fs_over_still",
            &[Some(&layout), Some(&near_layout), Some(&still_layout)],
        );

        let gpu = Self {
            target,
            pipeline,
            to_still,
            from_still,
            still_layout,
            still: Still::default(),
            bind_group,
            uniforms,
            palette,
            palette_version: 0,
            table_rows,
            provinces: data.province_count as usize + 1,
            no_near: vector::empty_targets(device, &near_layout),
            near: vector.map(|b| vector::VectorGpu::new(device, b, &view(&owners))),
            cities: cities::CitiesGpu::new(device, target, &near_layout),
            near_layout,
        };
        gpu.set_palette(queue, &data.palette);
        gpu
    }

    /// Has the picture of the map ready when this frame shows what the last one did, so that a map
    /// at rest is drawn once.
    fn rest(
        &mut self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        uniforms: &Uniforms,
        palette_version: u64,
        size: [u32; 2],
    ) {
        let now = Uniforms {
            time: 0.0,
            ..*uniforms
        };
        let same = self.still.of.is_some_and(|(before, palette)| {
            palette == palette_version
                && bytemuck::bytes_of(&before) == bytemuck::bytes_of(&now)
                && self.still.size == size
        });
        self.still.of = Some((now, palette_version));
        if !same {
            self.still.ready = false;
            if self.still.size != size {
                self.still.picture = None;
                self.still.size = size;
            }
            return;
        }
        if self.still.ready {
            return;
        }
        let (view, _) = self.still.picture.get_or_insert_with(|| {
            let view = device
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some("map, still"),
                    size: wgpu::Extent3d {
                        width: size[0],
                        height: size[1],
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: self.target,
                    usage: wgpu::TextureUsages::TEXTURE_BINDING
                        | wgpu::TextureUsages::RENDER_ATTACHMENT,
                    view_formats: &[],
                })
                .create_view(&wgpu::TextureViewDescriptor::default());
            let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("map, still"),
                layout: &self.still_layout,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&view),
                }],
            });
            (view, group)
        });
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("map, to still"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(&self.to_still);
        pass.set_bind_group(0, &self.bind_group, &[]);
        let near = self.near.as_ref().and_then(vector::VectorGpu::bind_group);
        pass.set_bind_group(1, near.unwrap_or(&self.no_near), &[]);
        pass.draw(0..3, 0..1);
        self.still.ready = true;
    }

    /// The vector geometry, for the next [`MapGpu::new`]: owners change, borders do not.
    pub fn vector(&self) -> Option<vector::Buffers> {
        self.near.as_ref().map(|n| n.buffers.clone())
    }

    /// Replaces the colour of every province (map modes change only this table). The colours past
    /// the provinces are those of the stripes (`lens::occupied_stripes`), in a row of their own at the end.
    pub fn set_palette(&self, queue: &wgpu::Queue, colors: &[[u8; 4]]) {
        let rows = self.table_rows + 1;
        let mut table = vec![0u8; (TABLE_WIDTH * rows * 4) as usize];
        let stripes = (TABLE_WIDTH * self.table_rows) as usize;
        for (i, c) in colors.iter().enumerate() {
            let i = match i.checked_sub(self.provinces) {
                Some(k) if k < TABLE_WIDTH as usize => stripes + k,
                Some(_) => break,
                None => i,
            };
            table[i * 4..i * 4 + 4].copy_from_slice(c);
        }
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &self.palette,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &table,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(TABLE_WIDTH * 4),
                rows_per_image: Some(rows),
            },
            wgpu::Extent3d {
                width: TABLE_WIDTH,
                height: rows,
                depth_or_array_layers: 1,
            },
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn upload(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    label: &str,
    width: u32,
    height: u32,
    format: wgpu::TextureFormat,
    bytes: &[u8],
    bytes_per_texel: u32,
) -> wgpu::Texture {
    let size = wgpu::Extent3d {
        width,
        height,
        depth_or_array_layers: 1,
    };
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture: &texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        bytes,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(width * bytes_per_texel),
            rows_per_image: Some(height),
        },
        size,
    );
    texture
}

/// One frame's draw of the map.
pub struct MapCallback {
    pub uniforms: Uniforms,
    /// Province colours and their version; uploaded when the version is new.
    pub palette: std::sync::Arc<Vec<[u8; 4]>>,
    pub palette_version: u64,
    /// The map on screen, in pixels.
    pub size: [u32; 2],
    /// The part of the map in view, in texels: with the sheet leaning, more than
    /// `uniforms.view_size`.
    pub sight: egui::Rect,
    pub cities: cities::Scene,
}

impl CallbackTrait for MapCallback {
    fn prepare(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        _screen: &ScreenDescriptor,
        encoder: &mut wgpu::CommandEncoder,
        resources: &mut CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        if let Some(gpu) = resources.get_mut::<MapGpu>() {
            let mut uniforms = self.uniforms;
            match &mut gpu.near {
                Some(near) if uniforms.vector == 1 => near.prepare(
                    device,
                    queue,
                    encoder,
                    &gpu.near_layout,
                    &uniforms,
                    self.sight,
                    self.size,
                ),
                _ => uniforms.vector = 0,
            }
            if let Some(near) = gpu.near.as_ref().and_then(vector::VectorGpu::bind_group) {
                gpu.cities.prepare(
                    device,
                    queue,
                    encoder,
                    near,
                    &uniforms,
                    self.sight,
                    self.size,
                    &self.cities,
                );
            }
            queue.write_buffer(&gpu.uniforms, 0, bytemuck::bytes_of(&uniforms));
            if gpu.palette_version != self.palette_version {
                gpu.set_palette(queue, &self.palette);
                gpu.palette_version = self.palette_version;
            }
            gpu.rest(device, encoder, &uniforms, self.palette_version, self.size);
        }
        Vec::new()
    }

    fn paint(
        &self,
        _info: egui::PaintCallbackInfo,
        pass: &mut wgpu::RenderPass<'static>,
        resources: &CallbackResources,
    ) {
        if let Some(gpu) = resources.get::<MapGpu>() {
            let still = gpu.still.picture.as_ref().filter(|_| gpu.still.ready);
            if let Some((_, picture)) = still {
                pass.set_pipeline(&gpu.from_still);
                pass.set_bind_group(2, picture, &[]);
            } else {
                pass.set_pipeline(&gpu.pipeline);
            }
            pass.set_bind_group(0, &gpu.bind_group, &[]);
            let near = gpu.near.as_ref().and_then(vector::VectorGpu::bind_group);
            pass.set_bind_group(1, near.unwrap_or(&gpu.no_near), &[]);
            pass.draw(0..3, 0..1);
            if self.cities.shown > 0.0 {
                gpu.cities.paint(pass);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::wgpu::naga;

    /// A mistake in a shader shows here, without a GPU and before any print.
    #[test]
    fn shaders_are_valid() {
        for (name, source) in [
            ("map.wgsl with close.wgsl", super::SHADER),
            ("vector.wgsl", include_str!("vector.wgsl")),
            ("city.wgsl", include_str!("city.wgsl")),
            ("theatres.wgsl", include_str!("theatres.wgsl")),
        ] {
            let module = naga::front::wgsl::parse_str(source)
                .unwrap_or_else(|e| panic!("{name}: {}", e.emit_to_string(source)));
            naga::valid::Validator::new(
                naga::valid::ValidationFlags::all(),
                naga::valid::Capabilities::empty(),
            )
            .validate(&module)
            .unwrap_or_else(|e| panic!("{name}: {}", e.emit_to_string(source)));
        }
    }
}
