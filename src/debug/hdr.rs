//! Inspect the same HDR input that Bevy just tone mapped on the world camera.
use crate::{
    lighting::{HdrView, Lighting},
    rendering::particles::ParticleView,
};
use bevy::{
    core_pipeline::{Core2d, Core2dSystems, tonemapping::tonemapping},
    prelude::*,
    render::{
        RenderApp,
        render_resource::*,
        renderer::{RenderContext, ViewQuery},
        view::ViewTarget,
    },
};

pub(super) fn install(app: &mut App) {
    app.sub_app_mut(RenderApp)
        .init_resource::<Source>()
        .add_systems(
            Core2d,
            (
                // Core2d chains its sets weakly. Both systems read ViewTarget,
                // but tone mapping swaps its two attachments internally.
                remember
                    .in_set(Core2dSystems::EarlyPostProcess)
                    .before(tonemapping),
                inspect
                    .in_set(Core2dSystems::PostProcess)
                    .after(tonemapping),
            ),
        );
}

#[derive(Resource, Default)]
struct Source(Option<TextureViewId>);

fn remember(
    view: ViewQuery<&ViewTarget, With<ParticleView>>,
    light: Res<Lighting>,
    mut source: ResMut<Source>,
) {
    if light.hdr_view != HdrView::Off {
        source.0 = Some(view.into_inner().main_texture_view().id());
    }
}

fn inspect(
    view: ViewQuery<&ViewTarget, With<ParticleView>>,
    light: Res<Lighting>,
    source: Res<Source>,
    mut context: RenderContext,
    mut pipeline: Local<Option<RenderPipeline>>,
) {
    let target = view.into_inner();
    // No swap means the native pipeline is still compiling. Never sample the
    // active attachment, or swap it ourselves and lose the native result.
    if light.hdr_view == HdrView::Off
        || target.main_texture_format() != TextureFormat::Rgba16Float
        || source.0 != Some(target.main_texture_other_view().id())
    {
        return;
    }
    let raw = context.render_device().wgpu_device();
    let pipeline = pipeline.get_or_insert_with(|| {
        let shader = raw.create_shader_module(ShaderModuleDescriptor {
            label: Some("HDR inspection"),
            source: ShaderSource::Wgsl(include_str!("../shaders/hdr_debug.wgsl").into()),
        });
        raw.create_render_pipeline(&RawRenderPipelineDescriptor {
            label: Some("HDR inspection"),
            layout: None,
            vertex: RawVertexState {
                module: &shader,
                entry_point: Some("vertex"),
                buffers: &[],
                compilation_options: default(),
            },
            fragment: Some(RawFragmentState {
                module: &shader,
                entry_point: Some("fragment"),
                targets: &[Some(TextureFormat::Rgba16Float.into())],
                compilation_options: default(),
            }),
            primitive: default(),
            depth_stencil: None,
            multisample: default(),
            multiview_mask: None,
            cache: None,
        })
        .into()
    });
    let bindings = raw.create_bind_group(&BindGroupDescriptor {
        label: Some("HDR source"),
        layout: &pipeline.get_bind_group_layout(0),
        entries: &[BindGroupEntry {
            binding: 0,
            resource: BindingResource::TextureView(target.main_texture_other_view()),
        }],
    });
    let mut pass = context
        .command_encoder()
        .begin_render_pass(&RenderPassDescriptor {
            label: Some("HDR inspection"),
            color_attachments: &[Some(RenderPassColorAttachment {
                view: target.main_texture_view(),
                depth_slice: None,
                resolve_target: None,
                ops: Operations {
                    load: LoadOp::Load,
                    store: StoreOp::Store,
                },
            })],
            ..default()
        });
    let mode = light.hdr_view as u32;
    pass.set_pipeline(pipeline);
    pass.set_bind_group(0, &bindings, &[]);
    pass.draw(0..3, mode..mode + 1);
}
