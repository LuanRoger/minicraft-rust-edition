use bevy::{
    camera::{RenderTarget, visibility::RenderLayers},
    image::ImageSampler,
    prelude::*,
    render::render_resource::{Extent3d, TextureFormat, TextureUsages},
    window::PrimaryWindow,
};

const SIZE: UVec2 = UVec2::new(480, 270);

#[derive(Component)]
pub struct TerrainCamera;

#[derive(Resource, Default)]
pub struct FloorTarget {
    pub(super) image: Handle<Image>,
    camera: Option<Entity>,
    pub(super) size: UVec2,
}

pub(super) const FLOOR_LAYER: usize = 2;
pub(super) const FLOOR_PADDING: u32 = 4;

// Parent the source camera to the terrain camera so both see the same
// rounded transform, including the frame that crosses a chunk boundary.
pub fn fit_floor(
    mut commands: Commands,
    window: Single<&Window, With<PrimaryWindow>>,
    screen: Single<&Screen>,
    terrain: Single<Entity, With<TerrainCamera>>,
    mut floor: ResMut<FloorTarget>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<super::WaterMaterial>>,
) {
    let physical = window.physical_size().max(UVec2::ONE);
    let view = if screen.grid {
        grid_layout(physical).1
    } else {
        physical
    };
    let size = view + UVec2::splat(2 * FLOOR_PADDING);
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
        Projection::Orthographic(fit(size, false)),
        RenderTarget::Image(floor.image.clone().into()),
    ));
}

#[derive(Component)]
pub struct Screen {
    grid: bool,
}

#[derive(Component)]
pub(crate) struct Canvas;

fn pixel_grid_enabled(args: impl IntoIterator<Item = impl AsRef<std::ffi::OsStr>>) -> bool {
    !args.into_iter().any(|arg| arg.as_ref() == "--direct")
}

pub fn setup(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    #[cfg(feature = "debug-tools")] mut egui: ResMut<bevy_egui::EguiGlobalSettings>,
) {
    let grid = pixel_grid_enabled(std::env::args_os());
    let mut screen = commands.spawn((Camera2d, Msaa::Off, Screen { grid }));
    #[cfg(feature = "debug-tools")]
    {
        egui.auto_create_primary_context = false;
        screen.insert(bevy_egui::PrimaryEguiContext);
    }
    if !grid {
        screen.insert(TerrainCamera);
        return;
    }
    let layer = RenderLayers::layer(1);
    screen.insert((
        layer.clone(),
        Camera {
            clear_color: ClearColorConfig::Custom(Color::BLACK),
            ..default()
        },
    ));
    let mut target = Image::new_target_texture(SIZE.x, SIZE.y, TextureFormat::Bgra8UnormSrgb, None);
    target.sampler = ImageSampler::nearest();
    // Bevy copies the existing render target when its dimensions change.
    target.texture_descriptor.usage |= TextureUsages::COPY_SRC;
    target.asset_usage = bevy::asset::RenderAssetUsages::RENDER_WORLD;
    let handle = images.add(target);
    commands.spawn((
        Camera2d,
        TerrainCamera,
        Msaa::Off,
        Camera {
            order: -1,
            ..default()
        },
        RenderTarget::Image(handle.clone().into()),
    ));
    commands.spawn((Canvas, Sprite::from_image(handle), layer));
}

#[test]
fn pixel_grid_is_default_with_direct_fallback() {
    assert!(pixel_grid_enabled(["game"]));
    assert!(pixel_grid_enabled(["game", "--pixel-grid"]));
    assert!(!pixel_grid_enabled(["game", "--direct"]));
}

fn grid_layout(size: UVec2) -> (u32, UVec2) {
    let size = size.max(UVec2::ONE);
    let scale = (size / SIZE).min_element().max(1);
    let pixels = (size + UVec2::splat(scale - 1)) / scale;
    // Even target dimensions align world pixels to texel centers.
    (scale, pixels + pixels % 2)
}

fn fit(size: UVec2, grid: bool) -> OrthographicProjection {
    let size = size.max(UVec2::ONE);
    let scale = if grid { grid_layout(size).0 } else { 1 };
    // Use physical pixels independently of the logical window scale. On odd
    // surfaces the center must fall between pixels, even with mirrored UVs.
    OrthographicProjection {
        scaling_mode: bevy::camera::ScalingMode::Fixed {
            width: size.x as f32,
            height: size.y as f32,
        },
        viewport_origin: (size / 2).as_vec2() / size.as_vec2(),
        scale: 1. / scale as f32,
        ..OrthographicProjection::default_2d()
    }
}

pub fn fit_canvas(
    window: Single<&Window, With<PrimaryWindow>>,
    mut screen: Single<(&Screen, &mut Projection)>,
    mut canvas: Query<&mut Sprite, With<Canvas>>,
    mut images: ResMut<Assets<Image>>,
    mut last: Local<Option<UVec2>>,
) {
    let size = window.physical_size();
    if *last != Some(size) {
        *screen.1 = Projection::Orthographic(fit(size, screen.0.grid));
        if let Ok(mut sprite) = canvas.single_mut() {
            let (_, target) = grid_layout(size);
            if let Some(mut image) = images.get_mut(&sprite.image) {
                image.resize(Extent3d {
                    width: target.x,
                    height: target.y,
                    depth_or_array_layers: 1,
                });
                sprite.custom_size = Some(target.as_vec2());
            }
        }
        *last = Some(size);
    }
}

#[test]
fn floor_camera_tracks_grid_and_direct_resizes_without_accumulating_views() {
    let mut app = App::new();
    app.init_resource::<FloorTarget>()
        .init_resource::<Assets<Image>>()
        .init_resource::<Assets<super::WaterMaterial>>()
        .add_systems(Update, fit_floor);
    let window = app
        .world_mut()
        .spawn((Window::default(), PrimaryWindow))
        .id();
    let terrain = app
        .world_mut()
        .spawn((Camera2d, TerrainCamera, Screen { grid: true }))
        .id();
    let material = app
        .world_mut()
        .resource_mut::<Assets<super::WaterMaterial>>()
        .add(super::WaterMaterial {
            reflection: None,
            floor: default(),
            field: default(),
            tiles: default(),
            atlas: default(),
            surface: super::WaterSettings::default().uniform(),
        });
    let mut previous = None;
    for (grid, width, expected) in [(true, 1050, 534), (false, 1051, 1059), (true, 1050, 534)] {
        app.world_mut()
            .get_mut::<Window>(window)
            .unwrap()
            .resolution
            .set_physical_resolution(width, 730);
        app.world_mut().get_mut::<Screen>(terrain).unwrap().grid = grid;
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
fn integer_fit_uses_physical_pixels_even_at_fractional_dpi() {
    use bevy::camera::CameraProjection;
    let mut app = App::new();
    app.init_resource::<Assets<Image>>()
        .add_systems(Update, fit_canvas);
    let window = app
        .world_mut()
        .spawn((Window::default(), PrimaryWindow))
        .id();
    let camera = app
        .world_mut()
        .spawn((Camera2d, Screen { grid: true }))
        .id();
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
            assert_eq!(fit(size, false).scale, 1.);
            let (_, target) = grid_layout(size);
            let safe_size = size.max(UVec2::ONE);
            assert!((target * scale as u32).cmpge(safe_size).all());
            assert!(
                (target * scale as u32 - safe_size)
                    .cmplt(UVec2::splat(2 * scale as u32))
                    .all()
            );
            let images = app.world().resource::<Assets<Image>>();
            assert_eq!(images.get(&image).unwrap().size(), target);
            assert_eq!(
                app.world().get::<Sprite>(canvas).unwrap().custom_size,
                Some(target.as_vec2())
            );
        }
    }
}
