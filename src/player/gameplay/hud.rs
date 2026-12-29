//! Small editable pixel panels, composited by Bevy UI after the graded world.
use super::*;
use crate::rendering::presentation::Screen;
use bevy::ui::RelativeCursorPosition;
use bevy::{
    asset::RenderAssetUsages,
    image::ImageSampler,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};
use image::{Rgba, RgbaImage, imageops};

const INK: Rgba<u8> = Rgba([14, 21, 35, 240]);
const EDGE: Rgba<u8> = Rgba([89, 114, 142, 255]);
const SLOT: Rgba<u8> = Rgba([36, 55, 80, 255]);
const GOLD: Rgba<u8> = Rgba([255, 206, 106, 255]);
const TEXT: Rgba<u8> = Rgba([247, 250, 244, 255]);
const DIM: Rgba<u8> = Rgba([173, 201, 220, 255]);
const RED: Rgba<u8> = Rgba([255, 105, 92, 255]);

#[derive(Resource)]
pub(super) struct Art {
    font: RgbaImage,
    hud: RgbaImage,
    digits: RgbaImage,
    keys: RgbaImage,
    icons: [RgbaImage; 14],
    sprites: [Handle<Image>; 14],
}

fn texture(pixels: RgbaImage) -> Image {
    let mut result = Image::new(
        Extent3d {
            width: pixels.width(),
            height: pixels.height(),
            ..default()
        },
        TextureDimension::D2,
        pixels.into_raw(),
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    );
    result.sampler = ImageSampler::nearest();
    result
}

fn decode(bytes: &[u8]) -> RgbaImage {
    image::load_from_memory(bytes)
        .expect("embedded pixel art")
        .into_rgba8()
}

macro_rules! art {
    ($file:literal) => {
        decode(include_bytes!(concat!(
            "../../../resources/assets/textures/",
            $file,
            ".png"
        )))
    };
}

impl Art {
    pub(super) fn sprite(&self, item: Item) -> Sprite {
        Sprite::from_image(self.sprites[item as usize].clone())
    }

    fn text(&self, out: &mut RgbaImage, x: u32, y: u32, text: &str, tint: Rgba<u8>) {
        const CHARS: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789.,!?'\"-+=/\\%()<>:";
        for (i, c) in text.chars().enumerate() {
            if c == ' ' {
                continue;
            }
            let n = CHARS.find(c).expect("missing HUD glyph") as u32;
            for row in 0..8 {
                for col in 0..8 {
                    let p = self.font.get_pixel(n % 32 * 8 + col, n / 32 * 8 + row);
                    if p[3] != 0 {
                        // Preserve the remaster's grayscale highlights.
                        let mut color = tint;
                        for k in 0..3 {
                            color[k] = (u16::from(p[k]) * u16::from(tint[k]) / 255) as u8;
                        }
                        out.put_pixel(x + i as u32 * 8 + col, y + row, color);
                    }
                }
            }
        }
    }

    fn digit(&self, out: &mut RgbaImage, x: u32, y: u32, n: u8) {
        blit(out, &self.digits, (x, y), (u32::from(n) * 5, 5, 5, 7));
    }

    fn slot(&self, out: &mut RgbaImage, pos: (u32, u32), bag: &Bag, i: usize) {
        let (x, y) = pos;
        let size = if bag.open { 26 } else { 19 };
        let border = if bag.moving == Some(i) {
            DIM
        } else if bag.selected == i {
            GOLD
        } else {
            EDGE
        };
        fill(out, x, y, size, size, border);
        fill(
            out,
            x + 1,
            y + 1,
            size - 2,
            size - 2,
            if bag.selected == i {
                Rgba([85, 63, 46, 255])
            } else {
                SLOT
            },
        );
        let Some(stack) = bag.slots[i] else { return };
        let icon = &self.icons[stack.item as usize];
        if bag.open {
            imageops::overlay(
                out,
                &imageops::resize(icon, 16, 16, imageops::Nearest),
                (x + 5).into(),
                (y + 4).into(),
            );
        } else {
            imageops::overlay(out, icon, (x + 5).into(), (y + 4).into());
        }
        if stack.item.tool() {
            let width = size - 6;
            fill(out, x + 3, y + size - 5, width, 2, INK);
            let remaining = (width * u32::from(stack.uses)).div_ceil(u32::from(DURABILITY));
            fill(
                out,
                x + 3,
                y + size - 5,
                remaining,
                2,
                if stack.uses <= 5 { RED } else { GOLD },
            );
        } else {
            fill(out, x + size - 8, y + size - 9, 7, 8, INK);
            self.digit(out, x + size - 7, y + size - 9, stack.count);
        }
    }
}

fn fill(out: &mut RgbaImage, x: u32, y: u32, w: u32, h: u32, color: Rgba<u8>) {
    for j in y..y + h {
        for i in x..x + w {
            out.put_pixel(i, j, color);
        }
    }
}

fn blit(
    out: &mut RgbaImage,
    sheet: &RgbaImage,
    (x, y): (u32, u32),
    (u, v, w, h): (u32, u32, u32, u32),
) {
    imageops::overlay(
        out,
        &*imageops::crop_imm(sheet, u, v, w, h),
        x.into(),
        y.into(),
    );
}

fn panel(out: &mut RgbaImage, x: u32, y: u32, w: u32, h: u32) {
    fill(out, x + 2, y, w - 4, h, INK);
    fill(out, x, y + 2, w, h - 4, INK);
    fill(out, x + 2, y, w - 4, 1, EDGE);
}

#[test]
fn atlas_rectangles_keep_transparency_and_glyph_shading() {
    let font = art!("gui/font");
    let hud = art!("gui/hud");
    let digits = art!("gui/inventory_counter");
    let space = art!("gui/osk");
    assert_eq!(font.dimensions(), (256, 256));
    assert_eq!(hud.dimensions(), (88, 56));
    assert_eq!(digits.dimensions(), (56, 32));
    assert_eq!(space.dimensions(), (48, 28));
    let a = imageops::crop_imm(&font, 0, 0, 8, 8).to_image();
    assert!(a.pixels().any(|p| p[3] == 0));
    assert!(a.pixels().any(|p| p[3] == 255 && p[0] > 0 && p[0] < 255));
    for i in 0..10 {
        let glyph = imageops::crop_imm(&digits, 5 * i, 5, 5, 7).to_image();
        assert!(glyph.pixels().any(|p| p[3] == 255));
        assert!(glyph.pixels().any(|p| p[3] == 0));
    }
}

#[derive(Component, Clone, Copy)]
pub(super) enum Panel {
    Status,
    Belt,
    Pack,
    Message,
}

impl Panel {
    fn slot(self, i: usize) -> (u32, u32) {
        let i = i as u32;
        if matches!(self, Self::Belt) {
            (4 + 21 * i, 4)
        } else {
            (13 + 30 * (i % 6), 25 + 29 * (i / 6))
        }
    }

    fn size(self) -> (u32, u32) {
        match self {
            Self::Status => (90, 34),
            Self::Belt => (202, 27),
            Self::Pack => (202, 141),
            Self::Message => (256, 17),
        }
    }
}

pub(super) fn setup(
    mut commands: Commands,
    screen: Single<Entity, With<Screen>>,
    mut images: ResMut<Assets<Image>>,
) {
    let icons = [
        art!("item/iron_axe"),
        art!("item/iron_pickaxe"),
        art!("item/apple"),
        art!("item/wood"),
        art!("item/stone"),
        art!("item/cactus"),
        art!("item/oxeye_daisy"),
        art!("item/seed"),
        art!("item/iron_ore"),
        art!("item/gold_ore"),
        art!("item/gem"),
        art!("item/lapis"),
        art!("item/cloud_ore"),
        art!("item/obsidian"),
    ];
    let sprites = icons
        .each_ref()
        .map(|icon| images.add(texture(icon.clone())));
    commands.insert_resource(Art {
        font: art!("gui/font"),
        hud: art!("gui/hud"),
        digits: art!("gui/inventory_counter"),
        keys: art!("gui/osk"),
        icons,
        sprites,
    });
    for panel in [Panel::Status, Panel::Belt, Panel::Pack, Panel::Message] {
        let (w, h) = panel.size();
        commands.spawn((
            panel,
            RelativeCursorPosition::default(),
            UiTargetCamera(*screen),
            ImageNode::new(images.add(texture(RgbaImage::new(w, h)))),
            Node {
                position_type: PositionType::Absolute,
                ..default()
            },
        ));
    }
}

pub(super) fn pointer(
    mut game: ResMut<Game>,
    mouse: Res<ButtonInput<MouseButton>>,
    nodes: Query<(&Panel, &RelativeCursorPosition)>,
    #[cfg(feature = "debug-tools")] input: Res<bevy_egui::input::EguiWantsInput>,
) {
    #[cfg(feature = "debug-tools")]
    if input.wants_any_pointer_input() {
        return;
    }
    if !game.enabled || game.dead() || !mouse.just_pressed(MouseButton::Left) {
        return;
    }
    for (&kind, cursor) in &nodes {
        let Some(uv) = cursor.normalized.filter(|_| cursor.cursor_over()) else {
            continue;
        };
        let (w, h) = kind.size();
        let p = (uv + 0.5) * Vec2::new(w as f32, h as f32);
        let (count, size) = match kind {
            Panel::Pack => (12, 26.),
            Panel::Belt => (6, 19.),
            _ => continue,
        };
        if p.x >= 130. && matches!(kind, Panel::Belt) {
            game.bag.open = true;
            return;
        }
        for i in 0..count {
            let (x, y) = kind.slot(i);
            let d = p - Vec2::new(x as f32, y as f32);
            if d.min_element() >= 0. && d.max_element() < size {
                game.bag.selected = i;
                if game.bag.moving.is_some() {
                    game.bag.move_item();
                }
                return;
            }
        }
    }
}

#[derive(PartialEq)]
pub(super) struct View {
    region: (u32, usize),
    stats: [u8; 3],
    bag: Bag,
    message: &'static str,
    size: UVec2,
    scale: f32,
    enabled: bool,
}

fn bearing(offset: IVec2) -> &'static str {
    let [x, y] = offset.to_array();
    if x.abs() > 2 * y.abs() {
        return if x > 0 { "E" } else { "W" };
    }
    if y.abs() > 2 * x.abs() {
        return if y > 0 { "N" } else { "S" };
    }
    match (x.signum(), y.signum()) {
        (1, 1) => "NE",
        (1, -1) => "SE",
        (-1, 1) => "NW",
        (-1, -1) => "SW",
        _ => "F",
    }
}

pub(super) fn draw(
    game: Res<Game>,
    (player, stream): (Single<&Player>, Res<Stream>),
    art: Res<Art>,
    grid: crate::rendering::presentation::Grid,
    mut last: Local<Option<View>>,
    mut images: ResMut<Assets<Image>>,
    mut nodes: Query<(&Panel, &mut Node, &ImageNode)>,
) {
    let message = if game.dead() {
        "FAINTED"
    } else if game.stats.exhausted {
        "EXHAUSTED"
    } else if !game.notice.is_empty() {
        game.notice
    } else if let Some(stairs) = game.stairs {
        if stairs == Feature::StairsUp {
            "F  CLIMB UP"
        } else {
            "F  DESCEND"
        }
    } else if game.stats.hunger < 10. {
        "HUNGRY"
    } else if game
        .bag
        .held()
        .is_some_and(|s| s.item.tool() && s.uses == 0)
    {
        "SPACE TO REPAIR"
    } else {
        ""
    };
    let (size, scale) = grid.screen();
    let view = View {
        region: (stream.revision, stream.loaded.len()),
        stats: [
            game.stats.health,
            (game.stats.stamina / 10.).ceil() as u8,
            (game.stats.hunger / 10.).ceil() as u8,
        ],
        bag: game.bag,
        message,
        size,
        scale,
        enabled: game.enabled,
    };
    if last.as_ref() == Some(&view) {
        return;
    }
    let scale = (view.size.x / 480).min(view.size.y / 270).max(1);
    let logical = view.size / scale;
    let unit = |v: u32| px((v * scale) as f32 / view.scale);
    let bag = &view.bag;
    for (kind, mut node, image) in &mut nodes {
        if last.as_ref().is_some_and(|old| {
            old.enabled == view.enabled
                && old.size == view.size
                && old.scale == view.scale
                && match kind {
                    Panel::Message => old.message == message && old.bag.open == bag.open,
                    Panel::Status => old.stats == view.stats,
                    Panel::Pack => old.bag == *bag && old.region == view.region,
                    Panel::Belt => old.bag == *bag,
                }
        }) {
            continue;
        }
        let (w, h) = kind.size();
        let visible = match kind {
            Panel::Pack => bag.open,
            Panel::Belt => !bag.open,
            Panel::Message => !message.is_empty() && (!bag.open || message != Game::INTRO),
            Panel::Status => true,
        };
        if !view.enabled || !visible {
            node.display = Display::None;
            continue;
        }
        node.display = Display::Flex;
        let center = logical.x.saturating_sub(w) / 2;
        let bottom = logical.y.saturating_sub(h + 7);
        let (x, y) = match kind {
            Panel::Status => (7, 7),
            Panel::Belt => (center, bottom),
            Panel::Pack => (center, logical.y.saturating_sub(h) / 2),
            Panel::Message => (
                center,
                if bag.open {
                    bottom
                } else {
                    bottom.saturating_sub(31)
                },
            ),
        };
        node.width = unit(w);
        node.height = unit(h);
        node.left = unit(x);
        node.top = unit(y);
        let mut out = RgbaImage::new(w, h);
        match kind {
            Panel::Status => {
                panel(&mut out, 0, 0, w, h);
                for (row, n) in view.stats.iter().enumerate() {
                    for i in 0..10 {
                        blit(
                            &mut out,
                            &art.hud,
                            (5 + i * 8, 4 + row as u32 * 9),
                            (row as u32 * 8, if i < u32::from(*n) { 0 } else { 8 }, 8, 8),
                        );
                    }
                }
            }
            Panel::Belt => {
                panel(&mut out, 0, 0, w, h);
                for i in 0..6 {
                    art.slot(&mut out, kind.slot(i), bag, i);
                }
                let name = bag.held().map_or("HAND", |s| s.item.name());
                art.text(&mut out, 134, 5, name, GOLD);
                if let Some(stack) = bag.held().filter(|_| bag.selected >= 6) {
                    let detail = if stack.item.tool() {
                        format!("{}/{DURABILITY}", stack.uses)
                    } else {
                        format!("X{}", stack.count)
                    };
                    art.text(&mut out, 134, 15, &detail, DIM);
                } else {
                    art.text(&mut out, 134, 15, "E BAG", DIM);
                }
            }
            Panel::Message => {
                let start = (w - message.len() as u32 * 8) / 2;
                panel(&mut out, start - 6, 0, w - 2 * start + 12, h);
                art.text(&mut out, start, 5, message, GOLD);
            }
            Panel::Pack => {
                panel(&mut out, 0, 0, w, h);
                art.text(&mut out, 12, 9, "INVENTORY", TEXT);
                art.text(&mut out, 96, 9, "E EXIT", DIM);
                let used = bag.slots.iter().flatten().count();
                art.text(&mut out, 150, 9, &format!("{used:2}/12"), DIM);
                let feet = player.feet.round().as_ivec2();
                for (x, label, stairs) in [
                    (13, "UP", Feature::StairsUp),
                    (108, "DOWN", Feature::StairsDown),
                ] {
                    if let Some(p) = stream.nearest_stair(feet, stairs) {
                        let direction = bearing(p - feet.div_euclid(IVec2::splat(TILE)));
                        art.text(&mut out, x, 123, &format!("{label} {direction}"), GOLD);
                    }
                }
                for i in 0..12 {
                    art.slot(&mut out, kind.slot(i), bag, i);
                }
                let (name, detail) = match bag.held() {
                    None => ("EMPTY", String::new()),
                    Some(s) if s.item.tool() => (
                        s.item.name(),
                        format!(
                            "{}  {:2}/{DURABILITY}",
                            if s.item == Item::Axe { "CHOP" } else { "MINE" },
                            s.uses
                        ),
                    ),
                    Some(s) if s.item == Item::Apple => ("APPLE", "EAT +28 FOOD".into()),
                    Some(s) => (s.item.name(), format!("STACK {}/9", s.count)),
                };
                art.text(&mut out, 13, 87, name, GOLD);
                art.text(&mut out, 190 - detail.len() as u32 * 8, 87, &detail, TEXT);
                fill(&mut out, 12, 100, 178, 1, EDGE);
                if bag.moving.is_some() {
                    art.text(&mut out, 13, 109, "M PLACE    ESC CANCEL", GOLD);
                } else {
                    art.text(&mut out, 13, 109, "M MOVE  Q DROP", DIM);
                    blit(&mut out, &art.keys, (130, 111), (10, 22, 28, 4));
                    art.text(&mut out, 164, 109, "USE", DIM);
                }
            }
        }
        images.get_mut(&image.image).unwrap().data = Some(out.into_raw());
    }
    *last = Some(view);
}
