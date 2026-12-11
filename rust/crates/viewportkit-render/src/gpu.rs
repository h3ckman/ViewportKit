// SPDX-License-Identifier: MPL-2.0
//! The device, the scene's buffers, and the targets frames are drawn into.

use std::fmt;
use std::sync::{Arc, Mutex};

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3, Vec4};
use wgpu::util::DeviceExt;

use crate::geometry::{self, ColoredVertex, LitVertex};

/// Why something couldn't be done.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    /// No GPU, or one without what the renderer needs.
    Unavailable(String),
    /// The arguments don't describe a valid mesh, object or frame.
    InvalidArgument(String),
    /// More GPU memory than the device allows or has.
    OutOfMemory(String),
    /// The surface went away (the window closed or the app went to the background).
    SurfaceLost(String),
    /// Anything else the GPU reported.
    Gpu(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Unavailable(m) => write!(f, "GPU unavailable: {m}"),
            Error::InvalidArgument(m) => write!(f, "invalid argument: {m}"),
            Error::OutOfMemory(m) => write!(f, "out of GPU memory: {m}"),
            Error::SurfaceLost(m) => write!(f, "surface lost: {m}"),
            Error::Gpu(m) => write!(f, "GPU error: {m}"),
        }
    }
}

impl std::error::Error for Error {}

/// What one frame draws from: the platform camera's matrices.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FrameInput {
    /// World to camera, column-major. Rigid.
    pub view: [f32; 16],
    /// Camera to clip, column-major, depth 0…1.
    pub projection: [f32; 16],
    /// Linear sRGB.
    pub background: [f32; 4],
}

impl Default for FrameInput {
    fn default() -> FrameInput {
        FrameInput {
            view: Mat4::IDENTITY.to_cols_array(),
            projection: Mat4::IDENTITY.to_cols_array(),
            background: [0.08, 0.08, 0.09, 1.0],
        }
    }
}

/// What's under a point: an object's id (as [`Scene::add_mesh`] returned it) and the
/// surface point hit, in millimetres.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pick {
    pub object: u32,
    pub point: [f32; 3],
}

/// The shapes handles are drawn with, each of unit size about the origin.
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HandleShape {
    /// Along +X, from −0.5 to 0.5.
    Arrow = 0,
    /// Radius 1 in the XY plane.
    Ring = 1,
    /// Radius 0.5.
    Sphere = 2,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
struct FrameUniforms {
    view_projection: [[f32; 4]; 4],
    eye: [f32; 4],
    light: [f32; 4],
    volume_min: [f32; 4],
    volume_max: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
struct ObjectUniforms {
    model: [[f32; 4]; 4],
    normal: [[f32; 4]; 4],
    color: [f32; 4],
    flags: u32,
    id: u32,
    pad: [u32; 2],
}

/// Dynamic uniform offsets must be multiples of 256 on every backend.
const OBJECT_STRIDE: u64 = 256;
const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
const PICK_ID_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::R32Uint;
const PICK_POINT_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba32Float;
const SAMPLE_COUNT: u32 = 4;

struct Pipelines {
    format: wgpu::TextureFormat,
    samples: u32,
    flat: wgpu::RenderPipeline,
    smooth: wgpu::RenderPipeline,
    plate: wgpu::RenderPipeline,
    lines: wgpu::RenderPipeline,
    handles: wgpu::RenderPipeline,
}

struct HandleMesh {
    buffer: wgpu::Buffer,
    count: u32,
}

/// The device, the queue and what every view shares.
pub struct Context {
    pub(crate) instance: wgpu::Instance,
    adapter: wgpu::Adapter,
    device: wgpu::Device,
    queue: wgpu::Queue,
    frame_layout: wgpu::BindGroupLayout,
    object_layout: wgpu::BindGroupLayout,
    pipeline_layout: wgpu::PipelineLayout,
    module: wgpu::ShaderModule,
    pipelines: Mutex<Vec<Arc<Pipelines>>>,
    pick: wgpu::RenderPipeline,
    handle_meshes: [HandleMesh; 3],
}

impl fmt::Debug for Context {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Context")
            .field("adapter", &self.adapter.get_info().name)
            .finish_non_exhaustive()
    }
}

impl Context {
    /// Finds a GPU and sets it up (tens of milliseconds: off the main thread).
    pub fn new_blocking() -> Result<Context, Error> {
        pollster::block_on(Context::new())
    }

    pub async fn new() -> Result<Context, Error> {
        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor::from_env_or_default());
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                force_fallback_adapter: false,
                compatible_surface: None,
            })
            .await
            .map_err(|e| Error::Unavailable(e.to_string()))?;
        let supported = adapter.limits();
        let limits = wgpu::Limits {
            max_buffer_size: supported.max_buffer_size,
            ..wgpu::Limits::downlevel_defaults().using_resolution(supported.clone())
        };
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                label: Some("ViewportKit"),
                required_features: wgpu::Features::empty(),
                required_limits: limits,
                memory_hints: wgpu::MemoryHints::MemoryUsage,
                trace: wgpu::Trace::Off,
            })
            .await
            .map_err(|e| Error::Unavailable(e.to_string()))?;
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("plate.wgsl"),
            source: wgpu::ShaderSource::Wgsl(crate::SHADER_SOURCE.into()),
        });
        let uniform = |dynamic| wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: dynamic,
                min_binding_size: None,
            },
            count: None,
        };
        let frame_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("frame"),
            entries: &[uniform(false)],
        });
        let object_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("object"),
            entries: &[uniform(true)],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("plate"),
            bind_group_layouts: &[&frame_layout, &object_layout],
            push_constant_ranges: &[],
        });
        let pick = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("pick"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("flat_vertex"),
                compilation_options: Default::default(),
                buffers: &[POSITION_LAYOUT],
            },
            primitive: wgpu::PrimitiveState {
                cull_mode: None,
                ..Default::default()
            },
            depth_stencil: Some(depth_state(true, wgpu::CompareFunction::Less)),
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("pick_fragment"),
                compilation_options: Default::default(),
                targets: &[
                    Some(wgpu::ColorTargetState {
                        format: PICK_ID_FORMAT,
                        blend: None,
                        write_mask: wgpu::ColorWrites::ALL,
                    }),
                    Some(wgpu::ColorTargetState {
                        format: PICK_POINT_FORMAT,
                        blend: None,
                        write_mask: wgpu::ColorWrites::ALL,
                    }),
                ],
            }),
            multiview: None,
            cache: None,
        });
        let handle_mesh = |label, vertices: Vec<LitVertex>| HandleMesh {
            buffer: device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some(label),
                contents: bytemuck::cast_slice(&vertices),
                usage: wgpu::BufferUsages::VERTEX,
            }),
            count: vertices.len() as u32,
        };
        let handle_meshes = [
            handle_mesh("arrow", geometry::arrow()),
            handle_mesh("ring", geometry::ring()),
            handle_mesh("sphere", geometry::sphere()),
        ];
        Ok(Context {
            instance,
            adapter,
            device,
            queue,
            frame_layout,
            object_layout,
            pipeline_layout,
            module,
            pipelines: Mutex::new(Vec::new()),
            pick,
            handle_meshes,
        })
    }

    /// The GPU and API, such as "Apple M3 Max (Metal)".
    pub fn adapter_description(&self) -> String {
        let info = self.adapter.get_info();
        format!("{} ({:?})", info.name, info.backend)
    }

    pub fn wait_idle(&self) -> Result<(), Error> {
        self.device
            .poll(wgpu::PollType::Wait)
            .map(|_| ())
            .map_err(|e| Error::Gpu(e.to_string()))
    }

    fn sample_count(&self, format: wgpu::TextureFormat) -> u32 {
        let color = self.adapter.get_texture_format_features(format).flags;
        let depth = self.adapter.get_texture_format_features(DEPTH_FORMAT).flags;
        if color.sample_count_supported(SAMPLE_COUNT) && depth.sample_count_supported(SAMPLE_COUNT)
        {
            SAMPLE_COUNT
        } else {
            1
        }
    }

    fn pipelines(&self, format: wgpu::TextureFormat, samples: u32) -> Arc<Pipelines> {
        let mut cache = self.pipelines.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(found) = cache
            .iter()
            .find(|p| p.format == format && p.samples == samples)
        {
            return found.clone();
        }
        let make = |label: &str,
                    vertex: &str,
                    fragment: &str,
                    topology,
                    buffers: &[wgpu::VertexBufferLayout<'_>],
                    depth: wgpu::DepthStencilState| {
            self.device
                .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                    label: Some(label),
                    layout: Some(&self.pipeline_layout),
                    vertex: wgpu::VertexState {
                        module: &self.module,
                        entry_point: Some(vertex),
                        compilation_options: Default::default(),
                        buffers,
                    },
                    primitive: wgpu::PrimitiveState {
                        topology,
                        cull_mode: None,
                        ..Default::default()
                    },
                    depth_stencil: Some(depth),
                    multisample: wgpu::MultisampleState {
                        count: samples,
                        ..Default::default()
                    },
                    fragment: Some(wgpu::FragmentState {
                        module: &self.module,
                        entry_point: Some(fragment),
                        compilation_options: Default::default(),
                        targets: &[Some(wgpu::ColorTargetState {
                            format,
                            blend: None,
                            write_mask: wgpu::ColorWrites::ALL,
                        })],
                    }),
                    multiview: None,
                    cache: None,
                })
        };
        let triangles = wgpu::PrimitiveTopology::TriangleList;
        let normal_layout = wgpu::VertexBufferLayout {
            array_stride: 12,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &NORMAL_ATTRIBUTES,
        };
        let normal_layout = [POSITION_LAYOUT, normal_layout];
        let colored = [wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<ColoredVertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &COLORED_ATTRIBUTES,
        }];
        let lit = [wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<LitVertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &LIT_ATTRIBUTES,
        }];
        let less = || depth_state(true, wgpu::CompareFunction::Less);
        let pipelines = Arc::new(Pipelines {
            format,
            samples,
            flat: make(
                "flat meshes",
                "flat_vertex",
                "flat_fragment",
                triangles,
                &[POSITION_LAYOUT],
                less(),
            ),
            smooth: make(
                "smooth meshes",
                "smooth_vertex",
                "smooth_fragment",
                triangles,
                &normal_layout,
                less(),
            ),
            plate: make(
                "plate",
                "colored_vertex",
                "colored_fragment",
                triangles,
                &colored,
                less(),
            ),
            lines: make(
                "grid",
                "colored_vertex",
                "colored_fragment",
                wgpu::PrimitiveTopology::LineList,
                &colored,
                less(),
            ),
            // Handles show through what's in front of them, and on top of everything.
            handles: make(
                "handles",
                "smooth_vertex",
                "handle_fragment",
                triangles,
                &lit,
                depth_state(false, wgpu::CompareFunction::Always),
            ),
        });
        cache.push(pipelines.clone());
        pipelines
    }

    /// Runs `body`, turning the GPU errors it causes into an [`Error`].
    fn checked<T>(&self, body: impl FnOnce() -> T) -> Result<T, Error> {
        self.device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let value = body();
        let validation = self.device.pop_error_scope();
        let memory = self.device.pop_error_scope();
        if let Some(error) = pollster::block_on(memory) {
            return Err(Error::OutOfMemory(error.to_string()));
        }
        if let Some(error) = pollster::block_on(validation) {
            return Err(Error::Gpu(error.to_string()));
        }
        Ok(value)
    }
}

const POSITION_ATTRIBUTES: [wgpu::VertexAttribute; 1] = wgpu::vertex_attr_array![0 => Float32x3];
const NORMAL_ATTRIBUTES: [wgpu::VertexAttribute; 1] = wgpu::vertex_attr_array![1 => Float32x3];
const COLORED_ATTRIBUTES: [wgpu::VertexAttribute; 2] =
    wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x4];
const LIT_ATTRIBUTES: [wgpu::VertexAttribute; 2] =
    wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3];
const POSITION_LAYOUT: wgpu::VertexBufferLayout<'static> = wgpu::VertexBufferLayout {
    array_stride: 12,
    step_mode: wgpu::VertexStepMode::Vertex,
    attributes: &POSITION_ATTRIBUTES,
};

fn depth_state(write: bool, compare: wgpu::CompareFunction) -> wgpu::DepthStencilState {
    wgpu::DepthStencilState {
        format: DEPTH_FORMAT,
        depth_write_enabled: write,
        depth_compare: compare,
        stencil: Default::default(),
        bias: Default::default(),
    }
}

/// One mesh's buffers: positions (12 bytes a vertex), optional normals, 32-bit indices.
struct Mesh {
    positions: wgpu::Buffer,
    normals: Option<wgpu::Buffer>,
    indices: wgpu::Buffer,
    index_count: u32,
    local_min: Vec3,
    local_max: Vec3,
}

struct Object {
    mesh: Mesh,
    transform: Mat4,
    color: [f32; 4],
    flags: u32,
}

struct Handle {
    shape: HandleShape,
    transform: Mat4,
    color: [f32; 4],
}

struct BedBuffers {
    plate: wgpu::Buffer,
    plate_count: u32,
    lines: wgpu::Buffer,
    line_count: u32,
}

/// What's drawn: objects, the bed and the handles. Ids start at 1; 0 is nothing.
pub struct Scene {
    objects: Vec<Option<Object>>,
    handles: Vec<Handle>,
    bed: Option<BedBuffers>,
    volume: Option<(Vec3, Vec3)>,
}

impl fmt::Debug for Scene {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Scene")
            .field("objects", &self.objects.iter().flatten().count())
            .finish_non_exhaustive()
    }
}

impl Default for Scene {
    fn default() -> Scene {
        Scene::new()
    }
}

impl Scene {
    pub fn new() -> Scene {
        Scene {
            objects: Vec::new(),
            handles: Vec::new(),
            bed: None,
            volume: None,
        }
    }

    /// Uploads a mesh and returns its object's id. `positions` and `normals` hold one vertex
    /// every `stride` floats (3, or 4 for Swift's `SIMD3<Float>`), read in place and packed
    /// to 12 bytes on the GPU. Without normals the mesh is shaded flat.
    pub fn add_mesh(
        &mut self,
        context: &Context,
        positions: &[f32],
        normals: Option<&[f32]>,
        stride: usize,
        indices: &[u32],
    ) -> Result<u32, Error> {
        if stride < 3 || positions.len() % stride != 0 {
            return Err(Error::InvalidArgument(
                "positions must be whole vertices of at least three floats".into(),
            ));
        }
        let vertex_count = positions.len() / stride;
        if indices.len() % 3 != 0 || indices.iter().any(|&i| i as usize >= vertex_count) {
            return Err(Error::InvalidArgument(
                "indices must be whole triangles of vertices that exist".into(),
            ));
        }
        if normals.is_some_and(|n| n.len() != positions.len()) {
            return Err(Error::InvalidArgument("one normal per vertex".into()));
        }
        let pack = |values: &[f32]| -> Vec<f32> {
            if stride == 3 {
                return values.to_vec();
            }
            let mut packed = Vec::with_capacity(vertex_count * 3);
            for v in values.chunks_exact(stride) {
                packed.extend_from_slice(&v[..3]);
            }
            packed
        };
        let packed = pack(positions);
        let (mut local_min, mut local_max) =
            (Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY));
        for p in packed.chunks_exact(3) {
            let p = Vec3::new(p[0], p[1], p[2]);
            if p.is_finite() {
                local_min = local_min.min(p);
                local_max = local_max.max(p);
            }
        }
        let mesh = context.checked(|| {
            let vertex = |label, data: &[f32]| {
                context
                    .device
                    .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                        label: Some(label),
                        contents: bytemuck::cast_slice(data),
                        usage: wgpu::BufferUsages::VERTEX,
                    })
            };
            Mesh {
                positions: vertex("positions", &packed),
                normals: normals.map(|n| vertex("normals", &pack(n))),
                indices: context
                    .device
                    .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                        label: Some("indices"),
                        contents: bytemuck::cast_slice(indices),
                        usage: wgpu::BufferUsages::INDEX,
                    }),
                index_count: indices.len() as u32,
                local_min,
                local_max,
            }
        })?;
        self.objects.push(Some(Object {
            mesh,
            transform: Mat4::IDENTITY,
            color: [0.55, 0.62, 0.72, 1.0],
            flags: 0,
        }));
        Ok(self.objects.len() as u32)
    }

    pub fn remove(&mut self, id: u32) {
        if let Some(slot) = id
            .checked_sub(1)
            .and_then(|i| self.objects.get_mut(i as usize))
        {
            *slot = None;
        }
    }

    /// Places an object (column-major model matrix), colours it (linear RGBA) and sets its
    /// [`crate::flags`].
    pub fn set_object(
        &mut self,
        id: u32,
        transform: &[f32; 16],
        color: [f32; 4],
        flags: u32,
    ) -> Result<(), Error> {
        let object = id
            .checked_sub(1)
            .and_then(|i| self.objects.get_mut(i as usize))
            .and_then(Option::as_mut)
            .ok_or_else(|| Error::InvalidArgument(format!("no object {id}")))?;
        object.transform = Mat4::from_cols_array(transform);
        object.color = color;
        object.flags = flags;
        Ok(())
    }

    /// Whether any corner of an object's box, as placed, lies outside the build volume. The
    /// box is the mesh's own, so a turned object can be reported outside a little early.
    pub fn is_outside_volume(&self, id: u32) -> bool {
        let (Some((min, max)), Some(Some(object))) = (
            self.volume,
            id.checked_sub(1).and_then(|i| self.objects.get(i as usize)),
        ) else {
            return false;
        };
        let (a, b) = (object.mesh.local_min, object.mesh.local_max);
        (0..8).any(|k| {
            let corner = Vec3::new(
                if k & 1 == 0 { a.x } else { b.x },
                if k & 2 == 0 { a.y } else { b.y },
                if k & 4 == 0 { a.z } else { b.z },
            );
            let p = object.transform.transform_point3(corner);
            p.cmplt(min - 0.01).any() || p.cmpgt(max + 0.01).any()
        })
    }

    /// The bed: a plate of `size` x and y from the origin, a grid every `grid_step` mm, and a
    /// build volume `size.z` tall whose outside is tinted. A zero size removes it.
    pub fn set_bed(&mut self, context: &Context, size: [f32; 3], grid_step: f32) {
        if size[0] <= 0.0 || size[1] <= 0.0 {
            self.bed = None;
            self.volume = None;
            return;
        }
        let size = Vec3::from_array(size);
        let bed = geometry::bed(
            size,
            grid_step,
            [0.16, 0.17, 0.19, 1.0],
            [0.26, 0.27, 0.30, 1.0],
            [0.35, 0.37, 0.42, 1.0],
        );
        let buffer = |label, data: &[ColoredVertex]| {
            context
                .device
                .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some(label),
                    contents: bytemuck::cast_slice(data),
                    usage: wgpu::BufferUsages::VERTEX,
                })
        };
        self.bed = Some(BedBuffers {
            plate: buffer("plate", &bed.plate),
            plate_count: bed.plate.len() as u32,
            lines: buffer("grid", &bed.lines),
            line_count: bed.lines.len() as u32,
        });
        self.volume = (size.z > 0.0).then_some((Vec3::new(0.0, 0.0, -0.5), size));
    }

    /// The handles to draw this frame: each a shape placed by a column-major matrix, unlit.
    pub fn set_handles(&mut self, handles: &[(HandleShape, [f32; 16], [f32; 4])]) {
        self.handles = handles
            .iter()
            .map(|&(shape, m, color)| Handle {
                shape,
                transform: Mat4::from_cols_array(&m),
                color,
            })
            .collect();
    }

    /// Bytes of mesh data on the GPU.
    pub fn gpu_bytes(&self) -> u64 {
        self.objects
            .iter()
            .flatten()
            .map(|o| {
                o.mesh.positions.size()
                    + o.mesh.indices.size()
                    + o.mesh.normals.as_ref().map_or(0, |n| n.size())
            })
            .sum()
    }

    fn object_uniforms(&self) -> Vec<u8> {
        let slots = self.objects.len() + self.handles.len();
        let mut bytes = vec![0u8; slots.max(1) * OBJECT_STRIDE as usize];
        let mut write = |slot: usize, transform: Mat4, color: [f32; 4], flags: u32, id: u32| {
            let uniforms = ObjectUniforms {
                model: transform.to_cols_array_2d(),
                normal: transform.inverse().transpose().to_cols_array_2d(),
                color,
                flags,
                id,
                pad: [0; 2],
            };
            let at = slot * OBJECT_STRIDE as usize;
            bytes[at..at + std::mem::size_of::<ObjectUniforms>()]
                .copy_from_slice(bytemuck::bytes_of(&uniforms));
        };
        for (i, object) in self.objects.iter().enumerate() {
            if let Some(o) = object {
                write(i, o.transform, o.color, o.flags, i as u32 + 1);
            }
        }
        for (k, handle) in self.handles.iter().enumerate() {
            write(self.objects.len() + k, handle.transform, handle.color, 0, 0);
        }
        bytes
    }
}

enum Output {
    Surface {
        surface: wgpu::Surface<'static>,
        config: wgpu::SurfaceConfiguration,
    },
    Offscreen {
        texture: wgpu::Texture,
    },
}

/// Uniform buffers and bind groups for one pass, grown as objects are added.
struct Uniforms {
    frame: wgpu::Buffer,
    frame_group: wgpu::BindGroup,
    objects: wgpu::Buffer,
    object_group: wgpu::BindGroup,
}

impl Uniforms {
    fn new(context: &Context, object_bytes: u64) -> Uniforms {
        let buffer = |label, size| {
            context.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let frame = buffer("frame", std::mem::size_of::<FrameUniforms>() as u64);
        let objects = buffer("objects", object_bytes.max(OBJECT_STRIDE));
        let frame_group = context
            .device
            .create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("frame"),
                layout: &context.frame_layout,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: frame.as_entire_binding(),
                }],
            });
        let object_group = context
            .device
            .create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("objects"),
                layout: &context.object_layout,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                        buffer: &objects,
                        offset: 0,
                        size: wgpu::BufferSize::new(std::mem::size_of::<ObjectUniforms>() as u64),
                    }),
                }],
            });
        Uniforms {
            frame,
            frame_group,
            objects,
            object_group,
        }
    }

    fn write(&mut self, context: &Context, frame: &FrameUniforms, objects: &[u8]) {
        if (objects.len() as u64) > self.objects.size() {
            *self = Uniforms::new(context, (objects.len() as u64).next_power_of_two());
        }
        context
            .queue
            .write_buffer(&self.frame, 0, bytemuck::bytes_of(frame));
        context.queue.write_buffer(&self.objects, 0, objects);
    }
}

/// The 1×1 targets picking draws into, and the buffer they're read back through.
struct PickTargets {
    id: wgpu::Texture,
    point: wgpu::Texture,
    depth: wgpu::TextureView,
    readback: wgpu::Buffer,
    uniforms: Uniforms,
}

/// Where frames go. Each target keeps its own uniforms, so several views can draw one scene.
pub struct Target {
    output: Output,
    format: wgpu::TextureFormat,
    width: u32,
    height: u32,
    samples: u32,
    pipelines: Arc<Pipelines>,
    multisampled: Option<wgpu::TextureView>,
    depth: wgpu::TextureView,
    uniforms: Uniforms,
    pick: Option<PickTargets>,
}

impl fmt::Debug for Target {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Target")
            .field("width", &self.width)
            .field("height", &self.height)
            .finish_non_exhaustive()
    }
}

impl Target {
    /// Draws into a `CAMetalLayer` that the caller keeps alive as long as the target.
    ///
    /// # Safety
    /// `layer` must point to a `CAMetalLayer`.
    #[cfg(target_vendor = "apple")]
    pub unsafe fn from_metal_layer(
        context: &Context,
        layer: *mut std::ffi::c_void,
        width: u32,
        height: u32,
    ) -> Result<Target, Error> {
        if layer.is_null() {
            return Err(Error::InvalidArgument("no layer".into()));
        }
        // SAFETY: the caller promises a live CAMetalLayer.
        let surface = unsafe {
            context
                .instance
                .create_surface_unsafe(wgpu::SurfaceTargetUnsafe::CoreAnimationLayer(layer))
        }
        .map_err(|e| Error::Unavailable(e.to_string()))?;
        Target::from_surface(context, surface, width, height)
    }

    /// Draws into a surface made by the caller (an `ANativeWindow`, a `<canvas>`, a window).
    pub fn from_surface(
        context: &Context,
        surface: wgpu::Surface<'static>,
        width: u32,
        height: u32,
    ) -> Result<Target, Error> {
        let capabilities = surface.get_capabilities(&context.adapter);
        let format = capabilities
            .formats
            .iter()
            .copied()
            .find(|f| f.is_srgb())
            .or_else(|| capabilities.formats.first().copied())
            .ok_or_else(|| Error::Unavailable("the surface offers no format".into()))?;
        let view_format = format.add_srgb_suffix();
        let alpha_mode = if capabilities
            .alpha_modes
            .contains(&wgpu::CompositeAlphaMode::Opaque)
        {
            wgpu::CompositeAlphaMode::Opaque
        } else {
            capabilities
                .alpha_modes
                .first()
                .copied()
                .unwrap_or(wgpu::CompositeAlphaMode::Auto)
        };
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            width: width.max(1),
            height: height.max(1),
            present_mode: wgpu::PresentMode::Fifo,
            desired_maximum_frame_latency: 2,
            alpha_mode,
            view_formats: if view_format == format {
                vec![]
            } else {
                vec![view_format]
            },
        };
        context.checked(|| surface.configure(&context.device, &config))?;
        Ok(Target::with_output(
            context,
            Output::Surface { surface, config },
            view_format,
            width,
            height,
        ))
    }

    /// Draws into a texture that [`Target::read_pixels`] reads back.
    pub fn offscreen(context: &Context, width: u32, height: u32) -> Result<Target, Error> {
        let format = wgpu::TextureFormat::Rgba8UnormSrgb;
        let texture = context.checked(|| offscreen_texture(context, format, width, height))?;
        Ok(Target::with_output(
            context,
            Output::Offscreen { texture },
            format,
            width,
            height,
        ))
    }

    fn with_output(
        context: &Context,
        output: Output,
        format: wgpu::TextureFormat,
        width: u32,
        height: u32,
    ) -> Target {
        let samples = context.sample_count(format);
        let (width, height) = (width.max(1), height.max(1));
        let (multisampled, depth) = attachments(context, format, samples, width, height);
        Target {
            output,
            format,
            width,
            height,
            samples,
            pipelines: context.pipelines(format, samples),
            multisampled,
            depth,
            uniforms: Uniforms::new(context, OBJECT_STRIDE * 16),
            pick: None,
        }
    }

    pub fn size(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    pub fn resize(&mut self, context: &Context, width: u32, height: u32) -> Result<(), Error> {
        let (width, height) = (width.max(1), height.max(1));
        if (width, height) == (self.width, self.height) {
            return Ok(());
        }
        match &mut self.output {
            Output::Surface { surface, config } => {
                config.width = width;
                config.height = height;
                context.checked(|| surface.configure(&context.device, config))?;
            }
            Output::Offscreen { texture } => {
                *texture =
                    context.checked(|| offscreen_texture(context, self.format, width, height))?;
            }
        }
        (self.multisampled, self.depth) =
            attachments(context, self.format, self.samples, width, height);
        self.width = width;
        self.height = height;
        Ok(())
    }

    /// Draws one frame and, for a surface, presents it.
    pub fn draw(
        &mut self,
        context: &Context,
        scene: &Scene,
        frame: &FrameInput,
    ) -> Result<(), Error> {
        let surface_texture = match &mut self.output {
            Output::Surface { surface, config } => match surface.get_current_texture() {
                Ok(texture) => Some(texture),
                Err(wgpu::SurfaceError::Timeout) => return Ok(()),
                Err(wgpu::SurfaceError::Outdated | wgpu::SurfaceError::Lost) => {
                    surface.configure(&context.device, config);
                    Some(
                        surface
                            .get_current_texture()
                            .map_err(|e| Error::SurfaceLost(e.to_string()))?,
                    )
                }
                Err(e) => return Err(Error::SurfaceLost(e.to_string())),
            },
            Output::Offscreen { .. } => None,
        };
        let view = match (&surface_texture, &self.output) {
            (Some(texture), _) => texture.texture.create_view(&wgpu::TextureViewDescriptor {
                format: Some(self.format),
                ..Default::default()
            }),
            (None, Output::Offscreen { texture }) => texture.create_view(&Default::default()),
            (None, Output::Surface { .. }) => {
                unreachable!("a surface target always has a texture here")
            }
        };
        self.uniforms.write(
            context,
            &frame_uniforms(frame, scene, Mat4::IDENTITY),
            &scene.object_uniforms(),
        );

        let mut encoder = context
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("frame"),
            });
        {
            let b = frame.background;
            let (attachment, resolve) = match &self.multisampled {
                Some(multisampled) => (multisampled, Some(&view)),
                None => (&view, None),
            };
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("plate"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: attachment,
                    depth_slice: None,
                    resolve_target: resolve,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: b[0] as f64,
                            g: b[1] as f64,
                            b: b[2] as f64,
                            a: 1.0,
                        }),
                        store: if resolve.is_some() {
                            wgpu::StoreOp::Discard
                        } else {
                            wgpu::StoreOp::Store
                        },
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.depth,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Discard,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            let p = &self.pipelines;
            pass.set_bind_group(0, &self.uniforms.frame_group, &[]);
            pass.set_bind_group(1, &self.uniforms.object_group, &[0]);
            if let Some(bed) = &scene.bed {
                pass.set_pipeline(&p.plate);
                pass.set_vertex_buffer(0, bed.plate.slice(..));
                pass.draw(0..bed.plate_count, 0..1);
                pass.set_pipeline(&p.lines);
                pass.set_vertex_buffer(0, bed.lines.slice(..));
                pass.draw(0..bed.line_count, 0..1);
            }
            for (i, object) in scene.objects.iter().enumerate() {
                let Some(o) = object else { continue };
                if o.flags & crate::flags::HIDDEN != 0 {
                    continue;
                }
                pass.set_bind_group(
                    1,
                    &self.uniforms.object_group,
                    &[(i as u64 * OBJECT_STRIDE) as u32],
                );
                pass.set_vertex_buffer(0, o.mesh.positions.slice(..));
                if let Some(normals) = &o.mesh.normals {
                    pass.set_pipeline(&p.smooth);
                    pass.set_vertex_buffer(1, normals.slice(..));
                } else {
                    pass.set_pipeline(&p.flat);
                }
                pass.set_index_buffer(o.mesh.indices.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..o.mesh.index_count, 0, 0..1);
            }
            if !scene.handles.is_empty() {
                pass.set_pipeline(&p.handles);
                for (k, handle) in scene.handles.iter().enumerate() {
                    let slot = scene.objects.len() + k;
                    let mesh = &context.handle_meshes[handle.shape as usize];
                    pass.set_bind_group(
                        1,
                        &self.uniforms.object_group,
                        &[(slot as u64 * OBJECT_STRIDE) as u32],
                    );
                    pass.set_vertex_buffer(0, mesh.buffer.slice(..));
                    pass.draw(0..mesh.count, 0..1);
                }
            }
        }
        context.queue.submit([encoder.finish()]);
        if let Some(texture) = surface_texture {
            texture.present();
        }
        Ok(())
    }

    /// The object under pixel (`x`, `y`) of this target (origin top-left) and the surface
    /// point there, by drawing object ids into one pixel. Handles aren't picked: their touch
    /// targets are larger than their shapes, which the platform's hit test knows.
    pub fn pick(
        &mut self,
        context: &Context,
        scene: &Scene,
        frame: &FrameInput,
        x: f32,
        y: f32,
    ) -> Result<Option<Pick>, Error> {
        let (w, h) = (self.width as f32, self.height as f32);
        if !(0.0..w).contains(&x) || !(0.0..h).contains(&y) {
            return Ok(None);
        }
        // Scales and shifts clip space so the pixel under the point fills the 1×1 target.
        let cx = 2.0 * (x.floor() + 0.5) / w - 1.0;
        let cy = 1.0 - 2.0 * (y.floor() + 0.5) / h;
        let narrow = Mat4::from_cols(
            Vec4::new(w, 0.0, 0.0, 0.0),
            Vec4::new(0.0, h, 0.0, 0.0),
            Vec4::new(0.0, 0.0, 1.0, 0.0),
            Vec4::new(-cx * w, -cy * h, 0.0, 1.0),
        );
        let pick = self.pick.get_or_insert_with(|| pick_targets(context));
        pick.uniforms.write(
            context,
            &frame_uniforms(frame, scene, narrow),
            &scene.object_uniforms(),
        );
        let id_view = pick.id.create_view(&Default::default());
        let point_view = pick.point.create_view(&Default::default());
        let mut encoder = context
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("pick"),
            });
        {
            let clear = |view| {
                Some(wgpu::RenderPassColorAttachment {
                    view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        store: wgpu::StoreOp::Store,
                    },
                })
            };
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("pick"),
                color_attachments: &[clear(&id_view), clear(&point_view)],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &pick.depth,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Discard,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            pass.set_pipeline(&context.pick);
            pass.set_bind_group(0, &pick.uniforms.frame_group, &[]);
            for (i, object) in scene.objects.iter().enumerate() {
                let Some(o) = object else { continue };
                if o.flags & crate::flags::HIDDEN != 0 {
                    continue;
                }
                pass.set_bind_group(
                    1,
                    &pick.uniforms.object_group,
                    &[(i as u64 * OBJECT_STRIDE) as u32],
                );
                pass.set_vertex_buffer(0, o.mesh.positions.slice(..));
                pass.set_index_buffer(o.mesh.indices.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..o.mesh.index_count, 0, 0..1);
            }
        }
        let copy = |offset| wgpu::TexelCopyBufferInfo {
            buffer: &pick.readback,
            layout: wgpu::TexelCopyBufferLayout {
                offset,
                bytes_per_row: Some(256),
                rows_per_image: None,
            },
        };
        let one = wgpu::Extent3d {
            width: 1,
            height: 1,
            depth_or_array_layers: 1,
        };
        encoder.copy_texture_to_buffer(pick.id.as_image_copy(), copy(0), one);
        encoder.copy_texture_to_buffer(pick.point.as_image_copy(), copy(256), one);
        context.queue.submit([encoder.finish()]);
        let slice = pick.readback.slice(..);
        let (sender, receiver) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |result| {
            let _ = sender.send(result);
        });
        context.wait_idle()?;
        receiver
            .recv()
            .map_err(|e| Error::Gpu(e.to_string()))?
            .map_err(|e| Error::Gpu(e.to_string()))?;
        let result = {
            let bytes = slice.get_mapped_range();
            let id: u32 = bytemuck::pod_read_unaligned(&bytes[0..4]);
            let point: [f32; 4] = bytemuck::pod_read_unaligned(&bytes[256..272]);
            (id != 0).then_some(Pick {
                object: id,
                point: [point[0], point[1], point[2]],
            })
        };
        pick.readback.unmap();
        Ok(result)
    }

    /// An offscreen target's pixels: RGBA8, sRGB, rows top to bottom.
    pub fn read_pixels(&self, context: &Context) -> Result<Vec<u8>, Error> {
        let Output::Offscreen { texture } = &self.output else {
            return Err(Error::InvalidArgument(
                "only offscreen targets can be read back".into(),
            ));
        };
        let row = self.width * 4;
        let padded =
            row.div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT) * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
        let buffer = context.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("read back"),
            size: u64::from(padded) * u64::from(self.height),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = context.device.create_command_encoder(&Default::default());
        encoder.copy_texture_to_buffer(
            texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded),
                    rows_per_image: None,
                },
            },
            wgpu::Extent3d {
                width: self.width,
                height: self.height,
                depth_or_array_layers: 1,
            },
        );
        context.queue.submit([encoder.finish()]);
        let slice = buffer.slice(..);
        let (sender, receiver) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |result| {
            let _ = sender.send(result);
        });
        context.wait_idle()?;
        receiver
            .recv()
            .map_err(|e| Error::Gpu(e.to_string()))?
            .map_err(|e| Error::Gpu(e.to_string()))?;
        let mapped = slice.get_mapped_range();
        let mut pixels = Vec::with_capacity((row * self.height) as usize);
        for line in mapped.chunks(padded as usize) {
            pixels.extend_from_slice(&line[..row as usize]);
        }
        drop(mapped);
        buffer.unmap();
        Ok(pixels)
    }
}

fn frame_uniforms(frame: &FrameInput, scene: &Scene, narrow: Mat4) -> FrameUniforms {
    let view = Mat4::from_cols_array(&frame.view);
    let projection = Mat4::from_cols_array(&frame.projection);
    let camera = view.inverse();
    let eye = camera.w_axis.truncate();
    let back = camera.z_axis.truncate();
    let right = camera.x_axis.truncate();
    // A key light above, behind and a little right of the viewer, so the lit side faces them.
    let light = (back + right * 0.3 + Vec3::Z * 1.2).normalize();
    let (min, max, on) = scene
        .volume
        .map_or((Vec3::ZERO, Vec3::ZERO, 0.0), |(a, b)| (a, b, 1.0));
    FrameUniforms {
        view_projection: (narrow * projection * view).to_cols_array_2d(),
        eye: eye.extend(1.0).to_array(),
        light: light.extend(0.0).to_array(),
        volume_min: min.extend(on).to_array(),
        volume_max: max.extend(on).to_array(),
    }
}

fn pick_targets(context: &Context) -> PickTargets {
    let texture = |label, format| {
        context.device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        })
    };
    PickTargets {
        id: texture("pick ids", PICK_ID_FORMAT),
        point: texture("pick points", PICK_POINT_FORMAT),
        depth: texture("pick depth", DEPTH_FORMAT).create_view(&Default::default()),
        readback: context.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("pick read back"),
            size: 512,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        }),
        uniforms: Uniforms::new(context, OBJECT_STRIDE * 16),
    }
}

fn offscreen_texture(
    context: &Context,
    format: wgpu::TextureFormat,
    width: u32,
    height: u32,
) -> wgpu::Texture {
    context.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("offscreen"),
        size: wgpu::Extent3d {
            width: width.max(1),
            height: height.max(1),
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    })
}

fn attachments(
    context: &Context,
    format: wgpu::TextureFormat,
    samples: u32,
    width: u32,
    height: u32,
) -> (Option<wgpu::TextureView>, wgpu::TextureView) {
    let texture = |label, format, samples| {
        context
            .device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: samples,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            })
            .create_view(&Default::default())
    };
    let multisampled = (samples > 1).then(|| texture("multisampled colour", format, samples));
    (multisampled, texture("depth", DEPTH_FORMAT, samples))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uniform_layouts_match_the_shader() {
        assert_eq!(std::mem::size_of::<FrameUniforms>(), 128);
        assert_eq!(std::mem::size_of::<ObjectUniforms>(), 160);
        assert!(std::mem::size_of::<ObjectUniforms>() as u64 <= OBJECT_STRIDE);
    }
}
