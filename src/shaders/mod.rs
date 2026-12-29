//! Embedded material entry points and their shared WESL libraries.
use bevy::{
    asset::{AssetPath, embedded_asset, embedded_path},
    prelude::App,
    shader::ShaderRef,
};

pub(crate) fn install_lighting(app: &mut App) {
    embedded_asset!(app, "terrain.wesl");
    embedded_asset!(app, "player.wesl");
    bevy::shader::load_shader_library!(app, "lighting.wesl");
    bevy::shader::load_shader_library!(app, "lighting/clouds.wesl");
    bevy::shader::load_shader_library!(app, "lighting/gust.wesl");
    bevy::shader::load_shader_library!(app, "lighting/soil.wesl");
    bevy::shader::load_shader_library!(app, "lighting/mist.wesl");
    bevy::shader::load_shader_library!(app, "environments.wesl");
}

pub(crate) fn install_water(app: &mut App) {
    embedded_asset!(app, "water/surface.wesl");
    embedded_asset!(app, "water/floor.wesl");
    bevy::shader::load_shader_library!(app, "water/waves.wesl");
}

pub(crate) fn terrain() -> ShaderRef {
    ShaderRef::Path(
        AssetPath::from_path_buf(embedded_path!("terrain.wesl")).with_source("embedded"),
    )
}

pub(crate) fn player() -> ShaderRef {
    ShaderRef::Path(AssetPath::from_path_buf(embedded_path!("player.wesl")).with_source("embedded"))
}

pub(crate) fn floor() -> ShaderRef {
    ShaderRef::Path(
        AssetPath::from_path_buf(embedded_path!("water/floor.wesl")).with_source("embedded"),
    )
}

pub(crate) fn water() -> ShaderRef {
    ShaderRef::Path(
        AssetPath::from_path_buf(embedded_path!("water/surface.wesl")).with_source("embedded"),
    )
}

pub(crate) const CASCADES: &str = include_str!("lighting/cascades.wgsl");
pub(crate) const REFLECTION: &str = concat!(
    "enable wgpu_ray_query;\n",
    include_str!("water/waves.wesl"),
    include_str!("water/reflection.wgsl")
);
pub(crate) const SHADOWS: &str = concat!(
    include_str!("lighting/gust.wesl"),
    include_str!("shadows/params.wgsl"),
    include_str!("shadows/projected.wgsl")
);
