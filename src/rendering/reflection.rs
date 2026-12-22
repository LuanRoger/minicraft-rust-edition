use super::{
    TerrainCamera, WaterMaterial, WaterSettings,
    presentation::{FLOOR_PADDING, FloorTarget},
};
use crate::{
    streaming::RADIUS,
    world::{Chunk, Plant, SIDE, Terrain},
};
use bevy::{
    asset::RenderAssetUsages,
    prelude::*,
    render::{
        Extract, ExtractSchedule, Render, RenderApp, RenderSystems,
        diagnostic::{DiagnosticsRecorder, RecordDiagnostics},
        render_asset::RenderAssets,
        render_resource::*,
        renderer::{RenderDevice, RenderQueue},
        texture::GpuImage,
    },
};
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum Mode {
    Off = 0,
    Environment = 1,
    Hardware = 2,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Options {
    pub mode: Mode,
    pub divisor: u32,
    pub distance: f32,
    pub angle: f32,
    pub elevation: f32,
    pub strength: f32,
    pub preview: u32,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            mode: Mode::Environment,
            divisor: 2,
            distance: 16.,
            angle: 90.,
            elevation: 20.,
            strength: 0.8,
            preview: 0,
        }
    }
}

impl Options {
    pub fn effective(self, supported: bool) -> Mode {
        if self.mode == Mode::Hardware && !supported {
            Mode::Environment
        } else {
            self.mode
        }
    }

    pub(super) fn incident(self) -> Vec4 {
        let (sin, cos) = self.elevation.to_radians().sin_cos();
        (Vec2::from_angle(self.angle.to_radians()) * cos)
            .extend(-sin)
            .extend(self.distance * 16.)
    }

    pub(super) fn uniform(self) -> Vec4 {
        Vec4::new(
            self.mode as u32 as f32,
            self.divisor as f32,
            self.preview as f32,
            self.strength,
        )
    }
}

const SPAN: i32 = 2 * RADIUS + 1;
const WORDS: usize = (SIDE * SIDE / 32) as usize;
// The shader uses a fixed row stride and a 16-pixel tile.
const _: () = assert!(SPAN * SIDE == 320 && SIDE == 64 && super::TILE_SIZE == 16);

// High four bits of the instance custom index, shared with reflection.wgsl.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
enum Kind {
    Tree = 1,
    Rock = 2,
    Bank = 3,
}

#[derive(Component)]
pub struct Shore {
    chunk: IVec2,
    objects: Vec<Proxy>,
    wet: [u32; WORDS],
}

impl Shore {
    pub fn new(data: &Chunk, chunk: IVec2) -> Self {
        let mut shore = Self {
            chunk,
            objects: Vec::new(),
            wet: [0; WORDS],
        };
        for y in 0..SIDE {
            for x in 0..SIDE {
                let tile = data.tile(x, y);
                let adjacent = |test: fn(Terrain) -> bool| {
                    [(-1, 0), (1, 0), (0, -1), (0, 1)]
                        .into_iter()
                        .any(|(dx, dy)| test(data.tile(x + dx, y + dy).terrain))
                };
                let tall = matches!(
                    tile.plant,
                    Some(Plant::Oak | Plant::Birch | Plant::Spruce | Plant::Cactus)
                );
                let kind = match tile.terrain {
                    Terrain::ShallowWater | Terrain::DeepWater => {
                        let bit = (y * SIDE + x) as usize;
                        shore.wet[bit / 32] |= 1 << (bit % 32);
                        continue;
                    }
                    _ if tall => Kind::Tree,
                    Terrain::Rock if adjacent(|t| t != Terrain::Rock) => Kind::Rock,
                    _ if adjacent(|t| matches!(t, Terrain::ShallowWater | Terrain::DeepWater)) => {
                        Kind::Bank
                    }
                    _ => continue,
                };
                shore.objects.push(Proxy {
                    tile: chunk * SIDE + IVec2::new(x, y),
                    kind,
                });
            }
        }
        shore
    }
}

#[derive(Resource, Default, Clone)]
pub struct Frame {
    pub(super) target: Option<Handle<Image>>,
    size: UVec2,
    scene: Arc<Scene>,
    params: Params,
    pub supported: bool,
}

impl Frame {
    #[cfg(feature = "debug-tools")]
    pub fn count(&self) -> usize {
        self.scene.objects.len()
    }
}

pub(super) fn install(app: &mut App) {
    app.init_resource::<Frame>()
        .add_systems(Startup, configure)
        .add_systems(PostUpdate, update);
    if let Some(render) = app.get_sub_app_mut(RenderApp) {
        render
            .add_systems(ExtractSchedule, extract)
            .add_systems(Render, dispatch.in_set(RenderSystems::PrepareBindGroups));
    }
}

fn configure(
    device: Res<RenderDevice>,
    mut frame: ResMut<Frame>,
    mut settings: ResMut<WaterSettings>,
) {
    frame.supported = device
        .features()
        .contains(WgpuFeatures::EXPERIMENTAL_RAY_QUERY);
    for arg in std::env::args_os() {
        if arg == "--ray-query" {
            settings.reflections.mode = Mode::Hardware;
        }
        if arg == "--no-reflections" {
            settings.reflections.mode = Mode::Off;
        }
    }
    info!(
        "Water reflections: {:?}, device ray query: {}",
        settings.reflections.effective(frame.supported),
        frame.supported
    );
}

#[derive(Default)]
struct Region {
    entities: Vec<Entity>,
    center: IVec2,
}

fn update(
    mut frame: ResMut<Frame>,
    (settings, time, floor): (Res<WaterSettings>, Res<Time>, Res<FloorTarget>),
    camera: Single<&Transform, With<TerrainCamera>>,
    chunks: Query<(Entity, Ref<Shore>)>,
    mut region: Local<Region>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<WaterMaterial>>,
) {
    let options = settings.reflections;
    let hardware = options.effective(frame.supported) == Mode::Hardware;
    let view = floor.size - UVec2::splat(FLOOR_PADDING * 2);
    // Reserve room for a partial group at either side of the viewport.
    let size = if hardware {
        view.map(|n| (n + options.divisor - 1).div_ceil(options.divisor))
    } else {
        UVec2::ZERO
    };
    if size != frame.size {
        frame.size = size;
        frame.target = hardware.then(|| {
            let mut image = Image::new_uninit(
                Extent3d {
                    width: size.x,
                    height: size.y,
                    depth_or_array_layers: 1,
                },
                TextureDimension::D2,
                TextureFormat::Rgba8Unorm,
                RenderAssetUsages::RENDER_WORLD,
            );
            image.texture_descriptor.usage =
                TextureUsages::TEXTURE_BINDING | TextureUsages::STORAGE_BINDING;
            images.add(image)
        });
        for (_, material) in materials.iter_mut() {
            material.reflection = frame.target.clone();
        }
        if !hardware {
            frame.scene = default();
            region.entities.clear();
        }
    }
    if !hardware {
        return;
    }
    let camera = camera.translation.truncate().as_ivec2();
    let center = camera.div_euclid(IVec2::splat(super::CHUNK_SIZE as i32));
    let corner = center - IVec2::splat(RADIUS);
    // Include the whole camera chunk plus a viewport and ray-length margin.
    // Crossing a pixel or changing the view angle doesn't invalidate the TLAS.
    let radius = ((view.max_element() as f32 * 0.5 + options.distance * 16. + 16.)
        / super::CHUNK_SIZE)
        .ceil() as i32;
    let nearby = || {
        chunks
            .iter()
            .filter(|(_, shore)| (shore.chunk - center).abs().max_element() <= radius)
    };
    let entities = nearby().map(|(id, _)| id);
    if frame.scene.mask.is_empty()
        || region.center != center
        || !region.entities.iter().copied().eq(entities)
        || nearby().any(|(_, s)| s.is_changed())
    {
        region.center = center;
        region.entities.clear();
        let mut scene = Scene {
            mask: vec![0; WORDS * (SPAN * SPAN) as usize],
            objects: Vec::new(),
        };
        for (id, shore) in nearby() {
            region.entities.push(id);
            let pos = shore.chunk - corner;
            if pos.min_element() < 0 || pos.max_element() >= SPAN {
                continue;
            }
            for (y, row) in shore.wet.as_chunks::<2>().0.iter().enumerate() {
                let start = ((pos.y * SIDE + y as i32) * SPAN + pos.x) as usize * 2;
                scene.mask[start..start + 2].copy_from_slice(row);
            }
            scene.objects.extend_from_slice(&shore.objects);
        }
        frame.scene = Arc::new(scene);
    }
    let s = settings.uniform();
    let mut t = (time.elapsed_secs_wrapped() * s.clock.x + s.clock.y) % 3600.;
    if s.time_steps > 0. {
        t = (t * s.time_steps).floor() / s.time_steps;
    }
    let first = (camera - (view / 2).as_ivec2()).div_euclid(IVec2::splat(options.divisor as i32));
    frame.params = Params {
        waves: s.waves,
        motion: Vec4::new(t, s.drift, s.variation, options.divisor as f32),
        view: options.incident(),
        origin: IVec4::new(first.x, first.y, corner.x * SIDE, corner.y * SIDE),
    };
}

fn extract(mut commands: Commands, frame: Extract<Res<Frame>>) {
    commands.insert_resource(frame.as_ref().clone());
}

fn dispatch(
    frame: Res<Frame>,
    device: Res<RenderDevice>,
    queue: Res<RenderQueue>,
    images: Res<RenderAssets<GpuImage>>,
    mut tracer: Local<Option<Tracer>>,
    diagnostics: Option<Res<DiagnosticsRecorder>>,
) {
    let Some(target) = &frame.target else {
        *tracer = None;
        return;
    };
    let Some(image) = images.get(target) else {
        return;
    };
    let diagnostics = diagnostics.as_deref();
    let mut encoder = device.wgpu_device().create_command_encoder(&default());
    let tracer = tracer.get_or_insert_with(|| {
        let span = diagnostics.time_span(&mut encoder, "water_blas");
        let tracer = Tracer::new(&device, &mut encoder);
        span.end(&mut encoder);
        tracer
    });
    if !tracer
        .current
        .as_ref()
        .is_some_and(|(old, ..)| Arc::ptr_eq(old, &frame.scene))
    {
        let span = diagnostics.time_span(&mut encoder, "water_tlas");
        tracer.prepare(&device, &mut encoder, &frame.scene);
        span.end(&mut encoder);
    }
    let span = diagnostics.time_span(&mut encoder, "water_trace");
    tracer.trace(
        &device,
        &queue,
        &mut encoder,
        &frame.params,
        &image.texture_view,
        frame.size,
    );
    span.end(&mut encoder);
    queue.submit([encoder.finish()]);
}

#[derive(Clone, Copy, ShaderType, Default)]
struct Params {
    waves: [Vec4; 3],
    motion: Vec4,
    view: Vec4,
    origin: IVec4,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Proxy {
    tile: IVec2,
    kind: Kind,
}

#[derive(Default)]
struct Scene {
    objects: Vec<Proxy>,
    mask: Vec<u32>,
}

// Two crossed opaque silhouettes per object. For trees, each plane starts
// with two trunk triangles followed by the asymmetric crown.
fn vertices(tree: bool) -> Vec<u8> {
    let mut bytes = Vec::new();
    for rotated in [false, true] {
        let mut quad = |points: [[f32; 2]; 4]| {
            for i in [0, 1, 2, 0, 2, 3] {
                let [x, z] = points[i];
                let vertex = if rotated { [0., x, z] } else { [x, 0., z] };
                bytes.extend(vertex.into_iter().flat_map(f32::to_ne_bytes));
            }
        };
        if tree {
            quad([[-0.15, 0.], [0.15, 0.], [0.15, 0.5], [-0.15, 0.5]]);
            quad([[-1., 0.32], [0.88, 0.32], [0.55, 0.82], [-0.38, 1.]]);
        } else {
            quad([[-1., 0.], [1., 0.], [0.85, 0.85], [-0.72, 1.]]);
        }
    }
    bytes
}

struct Tracer {
    shapes: [Blas; 2],
    pipeline: ComputePipeline,
    params: Buffer,
    current: Option<(Arc<Scene>, Tlas, Buffer)>,
}

impl Tracer {
    fn new(device: &RenderDevice, encoder: &mut CommandEncoder) -> Self {
        let raw = device.wgpu_device();
        let shapes = [false, true].map(|tree| {
            let data = vertices(tree);
            let buffer = device.create_buffer_with_data(&BufferInitDescriptor {
                label: Some("shore vertices"),
                contents: &data,
                usage: BufferUsages::BLAS_INPUT,
            });
            let size = BlasTriangleGeometrySizeDescriptor {
                vertex_format: VertexFormat::Float32x3,
                vertex_count: data.len() as u32 / 12,
                index_format: None,
                index_count: None,
                flags: AccelerationStructureGeometryFlags::OPAQUE,
            };
            let blas = raw.create_blas(
                &CreateBlasDescriptor {
                    label: Some("shore BLAS"),
                    flags: AccelerationStructureFlags::empty(),
                    update_mode: AccelerationStructureUpdateMode::Build,
                },
                BlasGeometrySizeDescriptors::Triangles {
                    descriptors: vec![size.clone()],
                },
            );
            encoder.build_acceleration_structures(
                [&BlasBuildEntry {
                    blas: &blas,
                    geometry: BlasGeometries::TriangleGeometries(vec![BlasTriangleGeometry {
                        size: &size,
                        vertex_buffer: &buffer,
                        first_vertex: 0,
                        vertex_stride: 12,
                        index_buffer: None,
                        first_index: None,
                        transform_buffer: None,
                        transform_buffer_offset: None,
                    }]),
                }],
                [],
            );
            blas
        });
        let shader = raw.create_shader_module(ShaderModuleDescriptor {
            label: Some("water ray query"),
            source: ShaderSource::Wgsl(
                concat!(
                    "enable wgpu_ray_query;\n",
                    include_str!("waves.wesl"),
                    include_str!("reflection.wgsl")
                )
                .into(),
            ),
        });
        let pipeline = raw
            .create_compute_pipeline(&RawComputePipelineDescriptor {
                label: Some("water reflection"),
                layout: None,
                module: &shader,
                entry_point: Some("trace"),
                compilation_options: default(),
                cache: None,
            })
            .into();
        let params = device.create_buffer(&BufferDescriptor {
            label: Some("water ray parameters"),
            size: Params::min_size().get(),
            usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self {
            shapes,
            pipeline,
            params,
            current: None,
        }
    }

    fn prepare(&mut self, device: &RenderDevice, encoder: &mut CommandEncoder, scene: &Arc<Scene>) {
        let mut tlas = device.wgpu_device().create_tlas(&CreateTlasDescriptor {
            label: Some("shore TLAS"),
            max_instances: scene.objects.len().max(1) as u32,
            flags: AccelerationStructureFlags::empty(),
            update_mode: AccelerationStructureUpdateMode::Build,
        });
        for (index, proxy) in scene.objects.iter().enumerate() {
            let [x, y] = (proxy.tile.as_vec2() * 16. + 8.).to_array();
            let (width, height) = match proxy.kind {
                Kind::Tree => (10., 44.),
                Kind::Rock => (9., 19.),
                Kind::Bank => (8., 4.),
            };
            // 24-bit custom index: material and two signed tile residues.
            let tile = proxy.tile;
            let id = ((proxy.kind as u32) << 20)
                | ((tile.x as u32 & 1023) << 10)
                | (tile.y as u32 & 1023);
            tlas[index] = Some(TlasInstance::new(
                &self.shapes[usize::from(proxy.kind == Kind::Tree)],
                [width, 0., 0., x, 0., width, 0., y, 0., 0., height, 0.],
                id,
                255,
            ));
        }
        encoder.build_acceleration_structures([], [&tlas]);
        let mask = device.create_buffer_with_data(&BufferInitDescriptor {
            label: Some("resident water bits"),
            contents: &scene
                .mask
                .iter()
                .copied()
                .flat_map(u32::to_ne_bytes)
                .collect::<Vec<_>>(),
            usage: BufferUsages::STORAGE,
        });
        self.current = Some((scene.clone(), tlas, mask));
    }

    fn trace(
        &self,
        device: &RenderDevice,
        queue: &RenderQueue,
        encoder: &mut CommandEncoder,
        params: &Params,
        target: &WgpuTextureView,
        size: UVec2,
    ) {
        let (_, tlas, mask) = self.current.as_ref().unwrap();
        let mut data = encase::UniformBuffer::new(Vec::new());
        data.write(params).unwrap();
        queue.write_buffer(&self.params, 0, &data.into_inner());
        let bindings = device
            .wgpu_device()
            .create_bind_group(&BindGroupDescriptor {
                label: Some("water reflections"),
                layout: &self.pipeline.get_bind_group_layout(0),
                entries: &[
                    BindGroupEntry {
                        binding: 0,
                        resource: tlas.as_binding(),
                    },
                    BindGroupEntry {
                        binding: 1,
                        resource: BindingResource::TextureView(target),
                    },
                    BindGroupEntry {
                        binding: 2,
                        resource: self.params.as_entire_binding(),
                    },
                    BindGroupEntry {
                        binding: 3,
                        resource: mask.as_entire_binding(),
                    },
                ],
            });
        let mut pass = encoder.begin_compute_pass(&ComputePassDescriptor::default());
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &bindings, &[]);
        pass.dispatch_workgroups(size.x.div_ceil(8), size.y.div_ceil(8), 1);
    }
}

#[cfg(test)]
mod tests;
