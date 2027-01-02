use bevy::{
    camera::{RenderTarget, visibility::RenderLayers},
    image::ImageSampler,
    prelude::*,
    render::render_resource::{Extent3d, TextureFormat, TextureUsages},
    window::PrimaryWindow,
};

const SIZE: UVec2 = UVec2::new(480, 270);
// One extra world pixel on each side keeps the shifted title canvas covered.
const CANVAS_PADDING: UVec2 = UVec2::new(2, 0);

#[derive(Resource, Default)]
pub(crate) struct Zoom(pub i32);

#[derive(bevy::ecs::system::SystemParam)]
pub(crate) struct Grid<'w, 's> {
    window: Single<'w, 's, &'static Window, With<PrimaryWindow>>,
    zoom: Res<'w, Zoom>,
    #[cfg(feature = "debug-tools")]
    capture: Option<Res<'w, crate::debug::capture::Capture>>,
}

impl Grid<'_, '_> {
    pub(crate) fn screen(&self) -> (UVec2, f32) {
        #[cfg(feature = "debug-tools")]
        if let Some(size) = self.capture.as_ref().and_then(|c| c.1) {
            return (size, 1.);
        }
        (self.window.physical_size(), self.window.scale_factor())
    }

    pub(crate) fn layout(&self) -> (f32, UVec2) {
        let layout = grid_layout(self.screen().0, self.zoom.0);
        #[cfg(feature = "debug-tools")]
        if self.capture.as_ref().is_some_and(|c| c.1.is_none()) {
            return (layout.0, SIZE);
        }
        layout
    }
}

#[derive(Component)]
pub struct TerrainCamera;

/// World boundary at the lower-left of an even logical canvas. Keep the
/// subtraction integral so adjacent cells remain distinct beyond 2^24.
pub(crate) fn view_origin(camera: IVec2, size: UVec2) -> IVec2 {
    camera - (size / 2).as_ivec2()
}

#[test]
fn signed_view_origins_preserve_pixel_offsets() {
    for x in [-1_024, 1_024, -1_024_000_000, 1_024_000_000] {
        let center = IVec2::new(x - 26, -1024);
        let origin = view_origin(center, SIZE);
        assert_eq!(origin, IVec2::new(x - 266, -1159));
        assert_eq!(
            view_origin(center + IVec2::X * 53, SIZE) - origin,
            IVec2::X * 53
        );
    }
}

#[derive(Resource, Default)]
pub struct FloorTarget {
    pub(super) image: Handle<Image>,
    camera: Option<Entity>,
    pub(crate) size: UVec2,
}

pub(super) const FLOOR_LAYER: usize = 2;
pub(crate) const FLOOR_PADDING: u32 = 4;

// Parent the source camera to the terrain camera so both see the same
// rounded transform, including the frame that crosses a chunk boundary.
pub fn fit_floor(
    grid: Grid,
    mut commands: Commands,
    terrain: Single<Entity, With<TerrainCamera>>,
    mut floor: ResMut<FloorTarget>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<super::WaterMaterial>>,
) {
    let (_, view) = grid.layout();
    let size = view + CANVAS_PADDING + UVec2::splat(2 * FLOOR_PADDING);
    if size == floor.size {
        return;
    }
    let mut image = Image::new_target_texture(size.x, size.y, TextureFormat::Bgra8UnormSrgb, None);
    image.sampler = ImageSampler::nearest();
    image.asset_usage = bevy::asset::RenderAssetUsages::RENDER_WORLD;
    // New handle forces existing material bind groups to follow the resize.
    floor.image = images.add(image);
    floor.size = size;
    for (_, material) in materials.iter_mut() {
        material.floor = floor.image.clone();
    }
    let camera = *floor.camera.get_or_insert_with(|| {
        commands
            .spawn((
                Camera2d,
                Camera {
                    order: -2,
                    clear_color: ClearColorConfig::Custom(Color::NONE),
                    ..default()
                },
                Msaa::Off,
                RenderLayers::layer(FLOOR_LAYER),
                ChildOf(*terrain),
            ))
            .id()
    });
    commands.entity(camera).insert((
        Projection::Orthographic(fit(size, 1.)),
        RenderTarget::Image(floor.image.clone().into()),
    ));
}

#[derive(Component)]
pub struct Screen;

#[derive(Component)]
pub(crate) struct Canvas;

pub fn setup(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    #[cfg(feature = "debug-tools")] mut egui: ResMut<bevy_egui::EguiGlobalSettings>,
    #[cfg(feature = "debug-tools")] capture: Option<Res<crate::debug::capture::Capture>>,
) {
    let layer = RenderLayers::layer(1);
    let screen = commands
        .spawn((
            Camera2d,
            Msaa::Off,
            Screen,
            layer.clone(),
            Camera {
                clear_color: ClearColorConfig::Custom(Color::BLACK),
                ..default()
            },
        ))
        .id();
    #[cfg(feature = "debug-tools")]
    {
        egui.auto_create_primary_context = false;
        commands
            .entity(screen)
            .insert(bevy_egui::PrimaryEguiContext);
        if let Some(size) = capture.and_then(|c| c.1) {
            // bevy_egui's SDR pass targets RGBA8 when drawing to an image.
            let mut image =
                Image::new_target_texture(size.x, size.y, TextureFormat::Rgba8UnormSrgb, None);
            image.texture_descriptor.usage |= TextureUsages::COPY_SRC;
            commands
                .entity(screen)
                .insert(RenderTarget::Image(images.add(image).into()));
        }
    }
    #[cfg(not(feature = "debug-tools"))]
    let _ = screen;
    let size = SIZE + CANVAS_PADDING;
    let mut target = Image::new_target_texture(size.x, size.y, TextureFormat::Bgra8UnormSrgb, None);
    target.sampler = ImageSampler::nearest();
    // Bevy copies the existing render target when its dimensions change.
    target.texture_descriptor.usage |= TextureUsages::COPY_SRC;
    target.asset_usage = bevy::asset::RenderAssetUsages::RENDER_WORLD;
    let handle = images.add(target);
    commands.spawn((
        Camera2d,
        TerrainCamera,
        bevy::camera::Hdr,
        bevy::render::view::ColorGrading::default(),
        bevy::render::view::DebandDither::Disabled,
        bevy::core_pipeline::tonemapping::Tonemapping::Linear,
        Msaa::Off,
        Camera {
            order: -1,
            ..default()
        },
        RenderTarget::Image(handle.clone().into()),
    ));
    commands.spawn((Canvas, Sprite::from_image(handle), layer));
}

fn grid_layout(size: UVec2, zoom: i32) -> (f32, UVec2) {
    let size = size.max(UVec2::ONE);
    let base = (size / SIZE).min_element().max(1);
    let scale = if zoom < 0 && base == 1 && size.max_element() <= 1536 {
        0.5
    } else {
        (base as i32 + zoom).max(1) as f32
    };
    let pixels = (size.as_vec2() / scale).ceil().as_uvec2();
    // Even target dimensions align world pixels to texel centers.
    (scale, pixels + pixels % 2)
}

fn fit(size: UVec2, scale: f32) -> OrthographicProjection {
    let size = size.max(UVec2::ONE);
    // Use physical pixels independently of the logical window scale. On odd
    // surfaces the center must fall between pixels, even with mirrored UVs.
    OrthographicProjection {
        scaling_mode: bevy::camera::ScalingMode::Fixed {
            width: size.x as f32,
            height: size.y as f32,
        },
        viewport_origin: (size / 2).as_vec2() / size.as_vec2(),
        scale: 1. / scale,
        ..OrthographicProjection::default_2d()
    }
}

pub fn fit_canvas(
    grid: Grid,
    mut lighting: ResMut<crate::lighting::Lighting>,
    mut screen: Single<&mut Projection, With<Screen>>,
    mut canvas: Query<&mut Sprite, With<Canvas>>,
    mut images: ResMut<Assets<Image>>,
    mut last: Local<Option<UVec2>>,
) {
    let size = grid.screen().0;
    if *last != Some(size) || grid.zoom.is_changed() {
        let (scale, view) = grid.layout();
        let target = view + CANVAS_PADDING;
        lighting.detail_limit = if scale < grid_layout(size, 0).0 {
            22.
        } else {
            44.
        };
        **screen = Projection::Orthographic(fit(size, scale));
        if let Ok(mut sprite) = canvas.single_mut()
            && let Some(mut image) = images.get_mut(&sprite.image)
        {
            image.resize(Extent3d {
                width: target.x,
                height: target.y,
                depth_or_array_layers: 1,
            });
            sprite.custom_size = Some(target.as_vec2());
        }
        *last = Some(size);
    }
}

#[test]
fn floor_camera_tracks_grid_resizes_without_accumulating_views() {
    let mut app = App::new();
    app.init_resource::<Zoom>()
        .init_resource::<FloorTarget>()
        .init_resource::<Assets<Image>>()
        .init_resource::<Assets<super::WaterMaterial>>()
        .add_systems(Update, fit_floor);
    let window = app
        .world_mut()
        .spawn((Window::default(), PrimaryWindow))
        .id();
    let terrain = app.world_mut().spawn((Camera2d, TerrainCamera)).id();
    let material = app
        .world_mut()
        .resource_mut::<Assets<super::WaterMaterial>>()
        .add(super::WaterMaterial {
            ripples: None,
            indirect: None,
            shadow: None,
            light: default(),
            reflection: None,
            floor: default(),
            field: default(),
            tiles: default(),
            atlas: default(),
            surface: super::WaterSettings::default().uniform(),
        });
    let mut previous = None;
    for (width, expected) in [(1050, 536), (803, 814), (1050, 536)] {
        app.world_mut()
            .get_mut::<Window>(window)
            .unwrap()
            .resolution
            .set_physical_resolution(width, 730);
        app.update();
        let world = app.world();
        let floor = world.resource::<FloorTarget>();
        let camera = floor.camera.unwrap();
        assert_eq!(
            world
                .resource::<Assets<super::WaterMaterial>>()
                .get(&material)
                .unwrap()
                .floor,
            floor.image
        );
        assert_eq!(world.get::<ChildOf>(camera).unwrap().parent(), terrain);
        assert_eq!(world.get::<Camera>(camera).unwrap().order, -2);
        assert_eq!(
            world
                .resource::<Assets<Image>>()
                .get(&floor.image)
                .unwrap()
                .width(),
            expected
        );
        if let Some((old_camera, old_image)) = previous {
            assert_eq!(camera, old_camera);
            assert_ne!(floor.image.id(), old_image);
        }
        previous = Some((camera, floor.image.id()));
    }
}

#[test]
fn zoom_resizes_the_logical_canvas_without_a_window_resize() {
    let mut app = App::new();
    app.init_resource::<Zoom>()
        .init_resource::<crate::lighting::Lighting>()
        .init_resource::<Assets<Image>>()
        .add_systems(Update, fit_canvas);
    let mut window = Window::default();
    window.resolution.set_physical_resolution(960, 540);
    app.world_mut().spawn((window, PrimaryWindow));
    app.world_mut().spawn((Camera2d, Screen));
    let image = app
        .world_mut()
        .resource_mut::<Assets<Image>>()
        .add(Image::default());
    let id = app
        .world_mut()
        .spawn((Canvas, Sprite::from_image(image)))
        .id();
    for (level, width, rank) in [
        (0, 482., 44.),
        (-1, 962., 22.),
        (1, 322., 44.),
        (0, 482., 44.),
    ] {
        app.world_mut().resource_mut::<Zoom>().0 = level;
        app.update();
        assert_eq!(
            app.world()
                .get::<Sprite>(id)
                .unwrap()
                .custom_size
                .unwrap()
                .x,
            width
        );
        assert_eq!(
            app.world()
                .resource::<crate::lighting::Lighting>()
                .detail_limit,
            rank
        );
    }
}

#[test]
fn integer_fit_uses_physical_pixels_even_at_fractional_dpi() {
    use bevy::camera::CameraProjection;
    let mut app = App::new();
    app.init_resource::<Zoom>()
        .init_resource::<crate::lighting::Lighting>()
        .init_resource::<Assets<Image>>()
        .add_systems(Update, fit_canvas);
    let window = app
        .world_mut()
        .spawn((Window::default(), PrimaryWindow))
        .id();
    let camera = app.world_mut().spawn((Camera2d, Screen)).id();
    let image = app
        .world_mut()
        .resource_mut::<Assets<Image>>()
        .add(Image::new_target_texture(
            SIZE.x,
            SIZE.y,
            TextureFormat::Bgra8UnormSrgb,
            None,
        ));
    let canvas = app
        .world_mut()
        .spawn((Canvas, Sprite::from_image(image.clone())))
        .id();
    for dpi in [1., 1.25, 2.] {
        for (size, scale) in [
            (UVec2::ZERO, 1.),
            (SIZE - 1, 1.),
            (SIZE * 2 + 1, 2.),
            (UVec2::new(1920, 1080), 4.),
        ] {
            {
                let mut w = app.world_mut().get_mut::<Window>(window).unwrap();
                w.resolution.set_scale_factor_override(Some(dpi));
                w.resolution.set_physical_resolution(size.x, size.y);
            }
            app.update();
            let Projection::Orthographic(mut t) =
                app.world().get::<Projection>(camera).unwrap().clone()
            else {
                panic!("expected an orthographic screen camera");
            };
            t.update(size.x as f32 / dpi, size.y as f32 / dpi);
            assert_eq!(t.scale * scale, 1.);
            assert_eq!((t.area.min * scale).round(), -(size / 2).as_vec2());
            let (_, target) = grid_layout(size, 0);
            let safe_size = size.max(UVec2::ONE);
            assert!((target * scale as u32).cmpge(safe_size).all());
            assert!(
                (target * scale as u32 - safe_size)
                    .cmplt(UVec2::splat(2 * scale as u32))
                    .all()
            );
            let images = app.world().resource::<Assets<Image>>();
            let target = target + CANVAS_PADDING;
            assert_eq!(images.get(&image).unwrap().size(), target);
            assert_eq!(
                app.world().get::<Sprite>(canvas).unwrap().custom_size,
                Some(target.as_vec2())
            );
        }
    }
}
