//! Draws a map on the GPU, on screen or into an image.

use crate::mesh::{self, BEHIND_SYMBOLS, Instance, Layer, MapMesh, Mesh, Part, Vertex};
use eframe::wgpu::{self, util::DeviceExt as _};
use map_core::view::View;
use std::ops::Range;
use std::sync::Arc;

pub const SAMPLES: u32 = 4;
/// Every target needs a stencil of this format, cleared to 0.
pub const STENCIL_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Stencil8;

/// How triangles use the stencil, which is 1 on land that no country has
/// claimed yet, 2 on land that one has, and 0 on water.
#[derive(Clone, Copy, PartialEq)]
enum Effect {
    /// Ignores it.
    Plain,
    Land,
    Water,
    /// Only on unclaimed land.
    Border,
    /// Colors and claims unclaimed land.
    Wash,
}

impl Effect {
    const ALL: [Effect; 5] = [
        Effect::Plain,
        Effect::Land,
        Effect::Water,
        Effect::Border,
        Effect::Wash,
    ];

    fn of(layer: Layer) -> Self {
        match layer {
            // Bridges and symbols that hide water are colored like land.
            Layer::Land | Layer::Bridges => Effect::Land,
            Layer::Lake | Layer::RiverWater => Effect::Water,
            Layer::CountryBorder => Effect::Border,
            Layer::CountryWash => Effect::Wash,
            _ => Effect::Plain,
        }
    }

    /// What the stencil is compared with or set to.
    fn reference(self) -> u32 {
        match self {
            Effect::Plain | Effect::Water => 0,
            Effect::Land | Effect::Border | Effect::Wash => 1,
        }
    }

    fn stencil(self) -> wgpu::StencilState {
        use wgpu::{CompareFunction::*, StencilOperation::*};
        let (compare, pass_op) = match self {
            Effect::Plain => (Always, Keep),
            Effect::Land | Effect::Water => (Always, Replace),
            Effect::Border => (Equal, Keep),
            Effect::Wash => (Equal, IncrementClamp),
        };
        let face = wgpu::StencilFaceState {
            compare,
            fail_op: Keep,
            depth_fail_op: Keep,
            pass_op,
        };
        wgpu::StencilState {
            front: face,
            back: face,
            read_mask: 0xff,
            write_mask: 0xff,
        }
    }
}

fn buffer(device: &wgpu::Device, contents: &[u8], usage: wgpu::BufferUsages) -> wgpu::Buffer {
    device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("map"),
        contents,
        usage,
    })
}

fn instance_buffer(device: &wgpu::Device, instances: &[Instance]) -> wgpu::Buffer {
    buffer(
        device,
        bytemuck::cast_slice(instances),
        wgpu::BufferUsages::VERTEX,
    )
}

#[derive(Clone)]
struct GpuMesh {
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
}

impl GpuMesh {
    fn new(device: &wgpu::Device, mesh: &Mesh) -> Self {
        let vertices = bytemuck::cast_slice(&mesh.vertices);
        let indices = bytemuck::cast_slice(&mesh.indices);
        Self {
            vertices: buffer(device, vertices, wgpu::BufferUsages::VERTEX),
            indices: buffer(device, indices, wgpu::BufferUsages::INDEX),
        }
    }
}

/// Part of a mesh, drawn once for each instance.
#[derive(Clone)]
struct Draw {
    mesh: GpuMesh,
    indices: Range<u32>,
    instances: wgpu::Buffer,
    instance_range: Range<u32>,
    effect: Effect,
}

/// A map's triangles on the GPU, in drawing order.
pub struct GpuMap(Vec<Draw>);

/// Keeps triangles that have not changed on the GPU.
pub struct GpuMeshes {
    sea: Draw,
    /// Every picture of a symbol, and which indices belong to each.
    pictures: GpuMesh,
    picture_indices: Vec<Range<u32>>,
    /// One instance, in place.
    once: wgpu::Buffer,
    parts: Vec<(Arc<Part>, GpuMesh)>,
}

impl GpuMeshes {
    pub fn new(device: &wgpu::Device) -> Self {
        let in_place = Instance {
            offset: [0.0; 2],
            size: [1.0; 2],
        };
        let once = instance_buffer(device, &[in_place]);
        let sea = mesh::sea();
        let (pictures, picture_indices) = crate::relief::pictures();
        Self {
            sea: Draw {
                mesh: GpuMesh::new(device, &sea),
                indices: 0..sea.indices.len() as u32,
                instances: once.clone(),
                instance_range: 0..1,
                effect: Effect::Plain,
            },
            pictures: GpuMesh::new(device, &pictures),
            picture_indices,
            once,
            parts: Vec::new(),
        }
    }

    /// Uploads what has changed.
    pub fn update(&mut self, device: &wgpu::Device, map: &MapMesh) -> Arc<GpuMap> {
        let old = std::mem::take(&mut self.parts);
        let uploaded: std::collections::HashMap<_, _> = old
            .iter()
            .map(|(part, mesh)| (Arc::as_ptr(part), mesh))
            .collect();
        self.parts = map
            .parts
            .iter()
            .filter(|part| !part.layers.is_empty())
            .map(|part| {
                let mesh = match uploaded.get(&Arc::as_ptr(part)) {
                    Some(&mesh) => mesh.clone(),
                    None => GpuMesh::new(device, &part.mesh),
                };
                (part.clone(), mesh)
            })
            .collect();

        let mut draws: Vec<(Layer, f32, Draw)> = Vec::new();
        for (index, (part, mesh)) in self.parts.iter().enumerate() {
            for (layer, indices) in &part.layers {
                let draw = Draw {
                    mesh: mesh.clone(),
                    indices: indices.clone(),
                    instances: self.once.clone(),
                    instance_range: 0..1,
                    effect: Effect::of(*layer),
                };
                let (layer, order) = match layer {
                    // Lower places are in front.
                    Layer::Places => (*layer, part.height()),
                    // The frontmost country is first to claim its land, right
                    // after drawing its border.
                    Layer::CountryBorder => (*layer, -2.0 * index as f32),
                    Layer::CountryWash => (Layer::CountryBorder, 1.0 - 2.0 * index as f32),
                    _ => (*layer, 0.0),
                };
                draws.push((layer, order, draw));
            }
        }
        draws.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
        let behind = draws.partition_point(|(layer, ..)| *layer <= BEHIND_SYMBOLS);
        let mut draws: Vec<Draw> = draws.into_iter().map(|(.., draw)| draw).collect();

        // Everything together, so that lower symbols are in front.
        let mut symbols: Vec<(usize, Instance)> =
            map.parts.iter().flat_map(|p| &p.symbols).copied().collect();
        symbols.sort_by(|a, b| a.1.offset[1].total_cmp(&b.1.offset[1]));
        if !symbols.is_empty() {
            let (pictures, instances): (Vec<usize>, Vec<Instance>) = symbols.into_iter().unzip();
            let instances = instance_buffer(device, &instances);
            // Neighbors with the same picture are drawn together.
            let mut start = 0;
            let runs = pictures.chunk_by(|a, b| a == b).map(|run| {
                let range = start..start + run.len() as u32;
                start = range.end;
                Draw {
                    mesh: self.pictures.clone(),
                    indices: self.picture_indices[run[0]].clone(),
                    instances: instances.clone(),
                    instance_range: range,
                    effect: Effect::Land,
                }
            });
            draws.splice(behind..behind, runs);
        }
        draws.insert(0, self.sea.clone());
        Arc::new(GpuMap(draws))
    }
}

const MULTIPLY: wgpu::BlendState = wgpu::BlendState {
    color: wgpu::BlendComponent {
        src_factor: wgpu::BlendFactor::Dst,
        dst_factor: wgpu::BlendFactor::Zero,
        operation: wgpu::BlendOperation::Add,
    },
    alpha: wgpu::BlendComponent::REPLACE,
};

/// Draws a map to one kind of target.
pub struct MapPainter {
    /// In the order of `Effect::ALL`.
    pipelines: Vec<wgpu::RenderPipeline>,
    uniforms: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
}

impl MapPainter {
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let module = device.create_shader_module(wgpu::include_wgsl!("map.wgsl"));
        let uniforms = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("map view"),
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("map"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("map"),
            layout: &layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniforms.as_entire_binding(),
            }],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("map"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = |effect: Effect| {
            let (fragment, blend) = match effect {
                Effect::Wash => ("fs_wash", Some(MULTIPLY)),
                _ => ("fs_main", None),
            };
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("map"),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some("vs_main"),
                    compilation_options: Default::default(),
                    buffers: &[
                        Some(wgpu::VertexBufferLayout {
                            array_stride: size_of::<Vertex>() as u64,
                            step_mode: wgpu::VertexStepMode::Vertex,
                            attributes: &wgpu::vertex_attr_array![0 => Float32x2, 1 => Unorm8x4],
                        }),
                        Some(wgpu::VertexBufferLayout {
                            array_stride: size_of::<Instance>() as u64,
                            step_mode: wgpu::VertexStepMode::Instance,
                            attributes: &wgpu::vertex_attr_array![2 => Float32x2, 3 => Float32x2],
                        }),
                    ],
                },
                primitive: Default::default(),
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: STENCIL_FORMAT,
                    depth_write_enabled: None,
                    depth_compare: None,
                    stencil: effect.stencil(),
                    bias: Default::default(),
                }),
                multisample: wgpu::MultisampleState {
                    count: SAMPLES,
                    ..Default::default()
                },
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some(fragment),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let pipelines = Effect::ALL.into_iter().map(pipeline).collect();
        Self {
            pipelines,
            uniforms,
            bind_group,
        }
    }

    /// Sets what the next submitted drawing shows, in a target of `pixels`.
    pub fn set_view(&self, queue: &wgpu::Queue, view: View, pixels: [u32; 2]) {
        let data = [
            view.center[0],
            view.center[1],
            view.scale * 2.0 / pixels[0] as f32,
            -view.scale * 2.0 / pixels[1] as f32,
        ];
        queue.write_buffer(&self.uniforms, 0, bytemuck::cast_slice(&data));
    }

    pub fn draw(&self, map: &GpuMap, pass: &mut wgpu::RenderPass<'_>) {
        pass.set_bind_group(0, &self.bind_group, &[]);
        let mut current = None;
        for draw in &map.0 {
            if current != Some(draw.effect) {
                current = Some(draw.effect);
                pass.set_pipeline(&self.pipelines[draw.effect as usize]);
                pass.set_stencil_reference(draw.effect.reference());
            }
            pass.set_vertex_buffer(0, draw.mesh.vertices.slice(..));
            pass.set_vertex_buffer(1, draw.instances.slice(..));
            pass.set_index_buffer(draw.mesh.indices.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(draw.indices.clone(), 0, draw.instance_range.clone());
        }
    }
}
