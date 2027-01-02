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
use input::Device;

pub(super) const INK: Rgba<u8> = Rgba([14, 21, 35, 240]);
pub(super) const EDGE: Rgba<u8> = Rgba([89, 114, 142, 255]);
pub(super) const SLOT: Rgba<u8> = Rgba([36, 55, 80, 255]);
pub(super) const GOLD: Rgba<u8> = Rgba([255, 206, 106, 255]);
pub(super) const TEXT: Rgba<u8> = Rgba([247, 250, 244, 255]);
pub(super) const DIM: Rgba<u8> = Rgba([173, 201, 220, 255]);
pub(super) const RED: Rgba<u8> = Rgba([255, 105, 92, 255]);
pub(super) const GREEN: Rgba<u8> = Rgba([126, 229, 163, 255]);
const GLYPHS: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789.,!?'\"-+=/\\%()<>:";

#[derive(Resource)]
pub(super) struct Art {
    font: RgbaImage,
    hud: RgbaImage,
    digits: RgbaImage,
    floating: Handle<Image>,
    keys: RgbaImage,
    pad: RgbaImage,
    pub(super) device: Device,
    icons: Vec<RgbaImage>,
    sprites: Vec<Handle<Image>>,
}

pub(super) fn texture(pixels: RgbaImage) -> Image {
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

pub(super) fn decode(bytes: &[u8]) -> RgbaImage {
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
    pub(super) fn number(&self, digit: u8) -> Sprite {
        let x = f32::from(digit) * 10.;
        Sprite {
            image: self.floating.clone(),
            rect: Some(Rect::new(x, 0., x + 10., 10.)),
            ..default()
        }
    }

    fn damage_digits(&self) -> RgbaImage {
        let mut image = RgbaImage::new(100, 10);
        for i in 0..10 {
            let digit = i.to_string();
            self.letters(&mut image, i * 10 + 2, 2, &digit, INK);
            self.letters(&mut image, i * 10 + 1, 1, &digit, RED);
        }
        image
    }

    fn boss_bar(&self, out: &mut RgbaImage, hp: u8) {
        blit(out, &self.hud, (0, 0), (0, 32, 88, 8));
        let width = (84 * u32::from(hp)).div_ceil(u32::from(bosses::HEALTH));
        blit(out, &self.hud, (2, 0), (2, 40, width, 8));
    }

    pub(super) fn loading_bar(
        &self,
        out: &mut RgbaImage,
        x: u32,
        y: u32,
        done: usize,
        total: usize,
    ) {
        blit(out, &self.hud, (x, y), (0, 32, 88, 8));
        let width = done
            .min(total)
            .saturating_mul(84)
            .checked_div(total)
            .unwrap_or(0) as u32;
        blit(out, &self.hud, (x + 2, y), (2, 40, width, 8));
    }

    fn menu(&self, out: &mut RgbaImage, view: &View) {
        let feedback = match view.message.as_str() {
            "MOVED" | "CRAFTED" => GREEN,
            _ => RED,
        };
        match view.menu.unwrap() {
            Menu::Storage { storing, .. } => {
                panel(out, 0, 0, 344, 228);
                fill(out, 2, 1, 340, 226, Rgba([14, 21, 35, 252]));
                let chest = view.chest.unwrap();
                self.grid(out, view.bag, 23, storing, "PACK");
                self.grid(out, chest, 193, !storing, "CHEST");
                fill(out, 171, 8, 1, 147, EDGE);
                self.text(out, 23, 118, "[Switch] SIDE", DIM);
                self.text(out, 23, 134, "[Cancel] CLOSE", DIM);
                self.text(out, 23, 147, &view.message, feedback);
                fill(out, 12, 161, 320, 1, EDGE);
                let held = if storing {
                    view.bag.held()
                } else {
                    chest.held()
                };
                self.text(out, 12, 168, &description(held, self.device), GOLD);
                self.text(
                    out,
                    12,
                    184,
                    "[Confirm] STACK  [Single] ONE  [Half] HALF  [Sort] SORT",
                    TEXT,
                );
                self.text(
                    out,
                    12,
                    200,
                    "[Matching] DEPOSIT MATCHING   [Deposit] DEPOSIT ALL",
                    DIM,
                );
                self.text(out, 12, 212, "DEPOSITS KEEP HOTBAR AND TOOLS", DIM);
            }
            Menu::Craft(book) => {
                panel(out, 0, 0, 344, 182);
                fill(out, 2, 1, 340, 180, Rgba([14, 21, 35, 252]));
                fill(out, 10, 23, 324, 1, EDGE);
                fill(out, 10, 145, 324, 1, EDGE);
                let recipe = book.current();
                let count = book.recipes().count();
                let title = book.station.map_or("CRAFTING", Item::name);
                self.text(out, 12, 9, title, GOLD);
                let category = book
                    .category
                    .map_or_else(|| "ALL".to_owned(), |c| format!("{c:?}").to_uppercase());
                self.text(out, 129, 9, &format!("[Switch]  {category}"), DIM);
                self.text(
                    out,
                    288,
                    9,
                    &format!("{:2}/{count:2}", book.selected + 1),
                    TEXT,
                );
                fill(out, 143, 30, 1, 107, EDGE);
                let start = book.selected.saturating_sub(3).min(count.saturating_sub(7));
                for (i, r) in book.recipes().enumerate().skip(start).take(7) {
                    let y = 32 + (i - start) as u32 * 16;
                    let item = r.output.0;
                    let (status, color) = if !book.available(r) {
                        ("-", DIM)
                    } else if !r.unlocked(view.seen) {
                        ("?", EDGE)
                    } else if r.max(view.bag, view.seen) == 0 {
                        ("-", RED)
                    } else {
                        ("+", GREEN)
                    };
                    let active = i == book.selected;
                    if active {
                        fill(out, 9, y - 3, 126, 14, SLOT);
                        fill(out, 9, y - 3, 2, 14, GOLD);
                    }
                    imageops::overlay(out, &self.icons[item as usize], 17, y.into());
                    self.text(
                        out,
                        32,
                        y,
                        item.name(),
                        if active {
                            GOLD
                        } else if status == "?" {
                            EDGE
                        } else {
                            TEXT
                        },
                    );
                    self.text(out, 117, y, status, color);
                }
                let (item, n) = recipe.output;
                let icon = imageops::resize(&self.icons[item as usize], 24, 24, imageops::Nearest);
                imageops::overlay(out, &icon, 155, 30);
                self.text(
                    out,
                    187,
                    31,
                    &format!("{} X{}", item.name(), u32::from(n) * u32::from(book.times)),
                    TEXT,
                );
                let label = match item {
                    Item::Plank => "FLOOR OR PARTS".into(),
                    Item::Torch | Item::Lantern => "LOCAL LIGHT".into(),
                    Item::Chest => "36 SLOTS".into(),
                    _ if item.hoe() => format!("[Use] TILL {} USES", item.durability()),
                    Item::Can => "[Use] WATER/REFILL".into(),
                    Item::Shears => "[Use] SHEAR SHEEP".into(),
                    Item::Rod | Item::IronRod => "[Use] CAST / REEL".into(),
                    Item::Composter => "[Interact] MAKE FERTILIZER".into(),
                    Item::Fertilizer => "[Interact] SPEED UP GROWTH".into(),
                    Item::Bed | Item::BlueBed => "REST AT NIGHT".into(),
                    _ if item.food() > 0 => format!("+{} FOOD", item.food()),
                    _ if item.station() => "CRAFT STATION".into(),
                    _ if item.armor() => {
                        format!("BLOCK {}   {} HITS", item.power(), item.durability())
                    }
                    _ if item.sword() || item.bow() => {
                        format!("DMG {}   {} USES", item.power(), item.durability())
                    }
                    Item::WoodPick => "STONE ONLY".into(),
                    _ if item.shovel() => "[Use] DIG SOIL".into(),
                    Item::Pick => "STONE AND IRON".into(),
                    Item::IronPick | Item::GoldPick => "GOLD LAPIS GEM".into(),
                    Item::GemPick => "OBSIDIAN SKY ORE".into(),
                    _ if item.tool() => {
                        format!("{} USES  X{} POWER", item.durability(), item.power())
                    }
                    _ if item.structure().is_some() => "BUILD".into(),
                    _ => "MATERIAL".into(),
                };
                self.text(out, 187, 45, world_hint(&label, self.device), DIM);
                for (i, &(part, n)) in recipe.inputs.iter().enumerate() {
                    let y = 67 + i as u32 * 14;
                    let have = view.bag.count(part);
                    let need = u32::from(n) * u32::from(book.times);
                    imageops::overlay(out, &self.icons[part as usize], 156, y.into());
                    self.text(out, 172, y, part.name(), DIM);
                    self.text(
                        out,
                        262,
                        y,
                        &format!("{have:4}/{need}"),
                        if u32::from(have) >= need { GREEN } else { RED },
                    );
                }
                let max = if book.available(recipe) {
                    recipe.max(view.bag, view.seen)
                } else {
                    0
                };
                self.text(
                    out,
                    156,
                    115,
                    &format!("< {} >     MAX {max}", book.times),
                    GOLD,
                );
                if !book.available(recipe) {
                    self.text(
                        out,
                        156,
                        129,
                        &format!("NEAR {}", recipe.station.unwrap().name()),
                        GOLD,
                    );
                } else if !view.message.is_empty() {
                    self.text(out, 156, 129, &view.message, feedback);
                } else if !recipe.unlocked(view.seen) {
                    self.text(
                        out,
                        156,
                        129,
                        &format!("FIND {}", recipe.discover.unwrap().name()),
                        GOLD,
                    );
                } else if let Err(reason) = recipe.craft(view.bag, book.times, view.seen) {
                    self.text(out, 156, 129, reason, RED);
                } else {
                    self.text(out, 156, 129, "READY", GREEN);
                }
                self.text(
                    out,
                    12,
                    153,
                    "[Up] [Down] RECIPE   [Left] [Right] QUANTITY   [Maximum] MAX",
                    DIM,
                );
                self.text(out, 12, 169, "[Confirm] CRAFT", TEXT);
                self.text(out, 236, 169, "[Cancel] CLOSE", TEXT);
            }
        }
    }

    fn pause(&self, out: &mut RgbaImage, view: &View) {
        let height = out.height();
        let width = out.width();
        panel(out, 0, 0, width, height);
        fill(out, 2, 1, width - 4, height - 2, Rgba([14, 21, 35, 252]));
        if view.pause.error_visible {
            self.text(out, 12, 10, "ERROR", RED);
            fill(out, 10, 23, width - 20, 1, EDGE);
            let lines = wrap_text(&view.pause.feedback, 40, usize::MAX);
            let count = lines.len().div_ceil(7).max(1);
            let page = view.pause.error_page.min(count - 1);
            for (i, line) in lines.iter().skip(page * 7).take(7).enumerate() {
                self.text(out, 12, 31 + i as u32 * 14, line, TEXT);
            }
            if count > 1 {
                self.text(
                    out,
                    12,
                    height - 18,
                    "[Left] [Right] PAGE  [Cancel] BACK",
                    DIM,
                );
                let counter = format!("{}/{}", page + 1, count);
                self.text(
                    out,
                    width - 12 - counter.len() as u32 * 8,
                    height - 18,
                    &counter,
                    GOLD,
                );
            } else {
                self.text(out, 12, height - 18, "[Cancel] BACK", DIM);
            }
            return;
        }
        if view.pause.help {
            let pages = super::text::pages(super::text::HELP, self.device, 320, 11);
            let page = view.pause.help_page.min(pages.len() - 1);
            super::text::draw(self, out, &pages[page], 12, 12);
            self.text(out, 12, 207, "[Left] [Right] PAGE  [Cancel] BACK", DIM);
            self.text(
                out,
                294,
                207,
                &format!("{}/{}", page + 1, pages.len()),
                GOLD,
            );
            return;
        }
        if view.pause.settings {
            let (heading, labels) = view.pause.settings_menu.labels(
                view.pause.preferences,
                view.pause.reflection_supported,
                view.pause.gi_supported,
                view.pause.particle_capacity,
                &view.pause.display_test,
            );
            self.text(out, 12, 9, heading, GOLD);
            fill(out, 10, 23, width - 20, 1, EDGE);
            for (i, label) in labels.iter().enumerate() {
                let y = 32 + i as u32 * 16;
                let active = view.pause.display_test.pending.is_none()
                    && i == view.pause.settings_menu.selected;
                if active {
                    fill(out, 9, y - 3, width - 18, 14, SLOT);
                    fill(out, 9, y - 3, 2, 14, GOLD);
                }
                self.text(out, 20, y, label, if active { GOLD } else { TEXT });
                if active && view.pause.settings_menu.adjustable() {
                    self.text(out, width - 32, y, "< >", DIM);
                }
            }
            return;
        }
        self.text(out, 12, 9, "PAUSED", GOLD);
        fill(out, 10, 23, 260, 1, EDGE);
        for (i, label) in super::pause::LABELS.iter().enumerate() {
            let y = 32 + i as u32 * 16;
            let active = i == view.pause.selected;
            let disabled = view.pause.error.is_some() && (i == 1 || i == 4);
            if active {
                fill(out, 9, y - 3, 160, 14, SLOT);
                fill(out, 9, y - 3, 2, 14, GOLD);
            }
            let tint = if disabled {
                RED
            } else if active {
                GOLD
            } else {
                TEXT
            };
            self.text(out, 20, y, label, tint);
        }
        if !view.pause.feedback.is_empty() || view.pause.error.is_some() {
            fill(out, 10, 110, 260, 1, EDGE);
        }
        if !view.pause.feedback.is_empty() {
            let tint = if view.pause.ok { GREEN } else { RED };
            for (i, line) in wrap_text(&view.pause.feedback, 32, 3).iter().enumerate() {
                self.text(out, 12, 119 + i as u32 * 12, line, tint);
            }
        } else if view.pause.error.is_some() {
            self.text(out, 12, 119, "SAVING DISABLED", RED);
        }
        self.text(
            out,
            12,
            height - 18,
            "[Confirm] SELECT   [Cancel] RESUME",
            TEXT,
        );
    }

    pub(super) fn sprite(&self, item: Item) -> Sprite {
        Sprite::from_image(self.sprites[item as usize].clone())
    }

    pub(super) fn icon_mask(&self, item: Item, flip: bool) -> IVec2 {
        debug_assert_eq!(self.icons[item as usize].dimensions(), (8, 8));
        let mut bits = 0u64;
        for (x, y, p) in self.icons[item as usize].enumerate_pixels() {
            let x = if flip { 7 - x } else { x };
            bits |= u64::from(p[3] != 0) << (8 * y + x);
        }
        ivec2(bits as i32, (bits >> 32) as i32)
    }

    // Measurement and drawing use the same advances. Only changed panels run this.
    pub(super) fn layout(
        &self,
        mut text: &str,
        mut emit: impl FnMut(u32, &str, Option<u32>),
    ) -> u32 {
        let mut x = 0;
        while let Some((before, rest)) = text.split_once('[') {
            emit(x, before, None);
            x += before.len() as u32 * 8;
            let (tag, after) = rest.split_once(']').unwrap();
            let (label, column) = input::prompt(tag);
            if self.device == Device::Keyboard {
                emit(x, label, None);
                x += label.len() as u32 * 8;
            } else {
                emit(x, "", Some(column));
                x += 16;
            }
            text = after;
        }
        emit(x, text, None);
        x + text.len() as u32 * 8
    }

    pub(super) fn text(&self, out: &mut RgbaImage, x: u32, y: u32, text: &str, tint: Rgba<u8>) {
        self.layout(text, |offset, letters, glyph| {
            if let Some(column) = glyph {
                let row = u32::from(self.device == Device::PlayStation);
                blit(
                    out,
                    &self.pad,
                    (x + offset, y - 4),
                    (column * 16, row * 16, 16, 16),
                );
            } else {
                self.letters(out, x + offset, y, letters, tint);
            }
        });
    }

    fn letters(&self, out: &mut RgbaImage, x: u32, y: u32, text: &str, tint: Rgba<u8>) {
        for (i, c) in text.chars().enumerate() {
            if c == ' ' {
                continue;
            }
            let n = GLYPHS.find(c).expect("missing HUD glyph") as u32;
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

    fn grid<const N: usize>(
        &self,
        out: &mut RgbaImage,
        mut bag: items::Inventory<N>,
        x: u32,
        active: bool,
        title: &str,
    ) {
        self.text(out, x, 9, title, if active { GOLD } else { DIM });
        self.text(
            out,
            x + 86,
            9,
            &format!("{:2}/{N}", bag.slots.iter().flatten().count()),
            DIM,
        );
        if !active {
            bag.selected = N;
        }
        for i in 0..N {
            self.slot(
                out,
                (x + 22 * (i as u32 % 6), 24 + 22 * (i as u32 / 6)),
                &bag,
                i,
            );
        }
    }

    fn slot<const N: usize>(
        &self,
        out: &mut RgbaImage,
        pos: (u32, u32),
        bag: &items::Inventory<N>,
        i: usize,
    ) {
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
            let remaining =
                (width * u32::from(stack.uses)).div_ceil(u32::from(stack.item.durability()));
            fill(
                out,
                x + 3,
                y + size - 5,
                remaining,
                2,
                if stack.uses <= 5 { RED } else { GOLD },
            );
        } else {
            let extra = if stack.count >= 10 { 5 } else { 0 };
            fill(out, x + size - 8 - extra, y + size - 9, 7 + extra, 8, INK);
            if extra > 0 {
                self.digit(out, x + size - 12, y + size - 9, stack.count / 10);
            }
            self.digit(out, x + size - 7, y + size - 9, stack.count % 10);
        }
    }
}

// In menus the face buttons perform transactions, so describe the item's world use.
fn world_hint(label: &str, device: Device) -> &str {
    if device == Device::Keyboard {
        return label;
    }
    label
        .strip_prefix("[Use] ")
        .or_else(|| label.strip_prefix("[Interact] "))
        .unwrap_or(label)
}

fn description(held: Option<Stack>, device: Device) -> String {
    let Some(s) = held else { return "EMPTY".into() };
    let item = s.item;
    let name = item.name();
    if item.tool() {
        let action = if item.armor() {
            "WEAR"
        } else if item.bow() {
            "FIRE"
        } else if item.sword() {
            "HIT"
        } else if item.hoe() {
            "TILL"
        } else if matches!(item, Item::Rod | Item::IronRod) {
            "FISH"
        } else if item == Item::Can {
            "WATER"
        } else if item == Item::Shears {
            "SHEAR"
        } else if item.shovel() {
            "DIG"
        } else if matches!(
            item,
            Item::WoodAxe | Item::Axe | Item::IronAxe | Item::GoldAxe
        ) {
            "CHOP"
        } else {
            "MINE"
        };
        return format!(
            "{name} {action} X{}  {}/{}",
            item.power(),
            s.uses,
            item.durability()
        );
    }
    let hint = match item {
        Item::Carrot | Item::Potato | Item::Tomato if device != Device::Keyboard => {
            "PLANT OR EAT".into()
        }
        Item::Seeds | Item::Acorn | Item::Cactus | Item::Flower => "[Interact] PLANT".into(),
        Item::Fertilizer => "[Interact] FERTILIZE".into(),
        Item::Wheat => "[Interact] FEED".into(),
        Item::Carrot | Item::Potato | Item::Tomato => "[Interact] PLANT/[Use] EAT".into(),
        _ if item.food() > 0 => format!("EAT +{} FOOD", item.food()),
        Item::Bed | Item::BlueBed => "BED / REST".into(),
        Item::Chest => "36 SLOTS".into(),
        Item::Torch | Item::Lantern => "PLACE LIGHT".into(),
        Item::Plank => "FLOOR / CRAFT".into(),
        _ if item.station() => "STATION".into(),
        _ if item.structure().is_some() => "BUILD".into(),
        _ => "MATERIAL".into(),
    };
    format!(
        "{name} {}/{}  {}",
        s.count,
        item.limit(),
        world_hint(&hint, device)
    )
}

pub(super) fn fill(out: &mut RgbaImage, x: u32, y: u32, w: u32, h: u32, color: Rgba<u8>) {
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

pub(super) fn panel(out: &mut RgbaImage, x: u32, y: u32, w: u32, h: u32) {
    fill(out, x + 2, y, w - 4, h, INK);
    fill(out, x, y + 2, w, h - 4, INK);
    fill(out, x + 2, y, w - 4, 1, EDGE);
}

pub(super) fn safe_text(text: &str) -> String {
    text.chars()
        .map(|c| {
            let c = c.to_ascii_uppercase();
            if c == ' ' || GLYPHS.contains(c) {
                c
            } else if c == '_' {
                ' '
            } else {
                '?'
            }
        })
        .collect()
}

pub(super) fn wrap_text(text: &str, width: usize, max_lines: usize) -> Vec<String> {
    let text = safe_text(text);
    let mut lines = Vec::new();
    let mut line = String::new();
    for word in text.split_whitespace() {
        let mut word = word;
        while !word.is_empty() {
            let room = width.saturating_sub(line.len() + usize::from(!line.is_empty()));
            if word.len() <= room {
                if !line.is_empty() {
                    line.push(' ');
                }
                line.push_str(word);
                word = "";
            } else if !line.is_empty() {
                lines.push(std::mem::take(&mut line));
            } else {
                let (head, tail) = word.split_at(room.max(1).min(word.len()));
                line.push_str(head);
                word = tail;
            }
            if lines.len() == max_lines {
                if let Some(last) = lines.last_mut()
                    && last.len() >= width
                {
                    last.truncate(width - 3);
                    last.push_str("...");
                }
                return lines;
            }
        }
        if lines.len() == max_lines {
            break;
        }
    }
    if !line.is_empty() && lines.len() < max_lines {
        lines.push(line);
    }
    lines
}

#[cfg(test)]
fn test_art() -> Art {
    Art {
        font: art!("gui/font"),
        pad: art!("gui/gamepad/atlas"),
        device: Device::Keyboard,
        hud: art!("gui/hud"),
        digits: default(),
        floating: default(),
        keys: default(),
        icons: default(),
        sprites: default(),
    }
}

#[test]
fn device_prompts_select_the_supplied_sprite_and_advance_one_cell() {
    let mut art = test_art();
    assert_eq!(art.pad.dimensions(), (304, 32));
    assert_eq!(
        art.layout("[Travel] UP", |_, _, _| {}),
        8 * "F UP".len() as u32
    );
    for (device, tag, icon) in [
        (Device::Xbox, "[Interact]", art!("gui/gamepad/xbox/south")),
        (Device::Xbox, "[Craft]", art!("gui/gamepad/xbox/west")),
        (Device::Xbox, "[Bag]", art!("gui/gamepad/xbox/north")),
        (
            Device::PlayStation,
            "[Remove]",
            art!("gui/gamepad/playstation/right_click"),
        ),
        (
            Device::PlayStation,
            "[Use]",
            art!("gui/gamepad/playstation/right_trigger"),
        ),
        (
            Device::PlayStation,
            "[Single]",
            art!("gui/gamepad/playstation/west"),
        ),
        (
            Device::Xbox,
            "[Switch]",
            art!("gui/gamepad/xbox/right_bumper"),
        ),
        (Device::Xbox, "[Maximum]", art!("gui/gamepad/xbox/north")),
        (
            Device::PlayStation,
            "[Cancel]",
            art!("gui/gamepad/playstation/east"),
        ),
    ] {
        art.device = device;
        let mut out = RgbaImage::new(16, 16);
        assert_eq!(art.layout(tag, |_, _, _| {}), 16);
        art.text(&mut out, 0, 4, tag, DIM);
        assert!(
            out.pixels()
                .zip(icon.pixels())
                .all(|(a, b)| a == b || a[3] == 0 && b[3] == 0)
        );
    }
}

#[test]
fn boss_fill_preserves_caps_and_damage_uses_red_hud_letters() {
    let art = test_art();
    let mut bar = RgbaImage::new(88, 8);
    for (hp, width) in [(0, 0), (bosses::HEALTH / 2, 42), (bosses::HEALTH, 84)] {
        art.boss_bar(&mut bar, hp);
        for x in 0..88 {
            let row = if (2..2 + width).contains(&x) { 40 } else { 32 };
            assert_eq!(bar[(x, 4)], art.hud[(x, row + 4)]);
        }
    }
    let digits = art.damage_digits();
    let mut expected = RgbaImage::new(80, 8);
    art.text(&mut expected, 0, 0, "0123456789", RED);
    for (x, y, pixel) in expected.enumerate_pixels() {
        if pixel[3] != 0 {
            assert_eq!(digits[(x / 8 * 10 + x % 8 + 1, y + 1)], *pixel);
        }
    }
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
    Boss,
    Belt,
    Pack,
    Message,
    Menu,
    Pause,
}

impl Panel {
    fn slot(self, i: usize) -> (u32, u32) {
        let i = i as u32;
        if matches!(self, Self::Belt) {
            (4 + 21 * i, 4)
        } else {
            (44 + 31 * (i % 6), 25 + 29 * (i / 6))
        }
    }

    fn size(self) -> (u32, u32) {
        match self {
            Self::Boss => (88, 8),
            Self::Status => (170, 46),
            Self::Belt => (220, 27),
            Self::Pack => (268, 216),
            Self::Message => (352, 17),
            Self::Menu => (344, 228),
            Self::Pause => (280, 176),
        }
    }
}

pub(super) fn setup(
    mut commands: Commands,
    screen: Single<Entity, With<Screen>>,
    mut images: ResMut<Assets<Image>>,
) {
    let icons: Vec<_> = Item::ALL.iter().map(|item| decode(item.icon())).collect();
    debug_assert!(
        Item::ALL
            .iter()
            .all(|i| 134 + i.name().len() as u32 * 8 + 6 <= Panel::Belt.size().0)
    );
    let sprites = icons
        .iter()
        .map(|icon| images.add(texture(icon.clone())))
        .collect();
    let digits = art!("gui/inventory_counter");
    let mut art = Art {
        font: art!("gui/font"),
        hud: art!("gui/hud"),
        floating: default(),
        digits,
        keys: art!("gui/osk"),
        pad: art!("gui/gamepad/atlas"),
        device: default(),
        icons,
        sprites,
    };
    art.floating = images.add(texture(art.damage_digits()));
    commands.insert_resource(art);
    for panel in [
        Panel::Status,
        Panel::Boss,
        Panel::Belt,
        Panel::Pack,
        Panel::Message,
        Panel::Menu,
        Panel::Pause,
    ] {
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
    controls: Res<Controls>,
    mouse: Res<ButtonInput<MouseButton>>,
    nodes: Query<(&Panel, &RelativeCursorPosition)>,
    #[cfg(feature = "debug-tools")] input: Res<bevy_egui::input::EguiWantsInput>,
) {
    #[cfg(feature = "debug-tools")]
    if input.wants_any_pointer_input() {
        return;
    }
    if controls.paused
        || !game.enabled
        || game.dead()
        || game.menu.is_some()
        || !mouse.just_pressed(MouseButton::Left)
    {
        return;
    }
    for (&kind, cursor) in &nodes {
        let Some(uv) = cursor.normalized.filter(|_| cursor.cursor_over()) else {
            continue;
        };
        let (w, h) = kind.size();
        let p = (uv + 0.5) * Vec2::new(w as f32, h as f32);
        let (count, size) = match kind {
            Panel::Pack => (items::SLOTS, 26.),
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
struct PauseView {
    selected: usize,
    feedback: String,
    ok: bool,
    error: Option<String>,
    settings: bool,
    help: bool,
    help_page: usize,
    error_visible: bool,
    error_page: usize,
    settings_menu: super::settings_menu::Menu,
    preferences: crate::settings::Preferences,
    reflection_supported: bool,
    gi_supported: bool,
    particle_capacity: u32,
    display_test: crate::settings::DisplayTest,
}

#[derive(PartialEq)]
pub(super) struct View {
    device: Device,
    paused: bool,
    pause: PauseView,
    armor: Option<Stack>,
    menu: Option<Menu>,
    chest: Option<items::Chest>,
    seen: u128,
    region: (u32, usize),
    stats: [u8; 3],
    guard: u8,
    broken: Option<Item>,
    bag: Bag,
    message: String,
    boss: Option<u8>,
    size: UVec2,
    scale: f32,
    hud_scale: u8,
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

#[allow(clippy::too_many_arguments)]
pub(super) fn draw(
    game: Res<Game>,
    (player, stream): (Single<&Player>, Res<Stream>),
    (mut art, controls): (ResMut<Art>, Res<Controls>),
    pause_menu: Res<super::pause::PauseMenu>,
    settings: Res<crate::settings::Store>,
    display_test: Res<crate::settings::DisplayTest>,
    reflection: Option<Res<crate::rendering::reflection::Frame>>,
    gi: Option<Res<crate::lighting::gi::Frame>>,
    particles: Option<Res<crate::rendering::particles::Settings>>,
    grid: crate::rendering::presentation::Grid,
    mut last: Local<Option<View>>,
    mut images: ResMut<Assets<Image>>,
    mut nodes: Query<(&Panel, &mut Node, &ImageNode)>,
) {
    let message = if controls.paused {
        String::new()
    } else if pause_menu.feedback_time > 0. && pause_menu.ok && !pause_menu.feedback.is_empty() {
        pause_menu.feedback.clone()
    } else if game.menu.is_some() || game.dead() || game.bag.open || !game.notice.is_empty() {
        game.notice.to_owned()
    } else if game.stats.exhausted {
        "EXHAUSTED".to_owned()
    } else if game
        .bag
        .held()
        .is_some_and(|s| s.item == Item::Can && s.uses == 0)
    {
        "[Use] REFILL AT WATER".to_owned()
    } else if game.bag.held().is_some_and(|s| s.item.armor()) {
        "[Use] WEAR  [Unequip] REMOVE".to_owned()
    } else if let Some(stairs) = game.stairs {
        if stairs == Feature::StairsUp {
            "[Travel]  CLIMB UP".to_owned()
        } else {
            "[Travel]  DESCEND".to_owned()
        }
    } else if game.stats.hunger < 10. {
        "HUNGRY".to_owned()
    } else {
        game.hint.to_owned()
    };
    let (size, scale) = grid.screen();
    let view = View {
        device: controls.device,
        paused: controls.paused,
        pause: PauseView {
            selected: pause_menu.selected,
            feedback: if pause_menu.feedback_time > 0. {
                pause_menu.feedback.clone()
            } else {
                String::new()
            },
            ok: pause_menu.ok,
            error: pause_menu.load_error.clone(),
            settings: pause_menu.settings,
            help: pause_menu.help,
            help_page: pause_menu.help_page,
            error_visible: pause_menu.error_visible,
            error_page: pause_menu.error_page,
            settings_menu: pause_menu.settings_menu.clone(),
            preferences: settings.preferences,
            reflection_supported: reflection.as_ref().is_some_and(|frame| frame.supported),
            gi_supported: gi.as_ref().is_some_and(|frame| frame.supported),
            particle_capacity: particles.as_ref().map_or(0, |p| p.effective_capacity()),
            display_test: *display_test,
        },
        armor: game.armor,
        menu: game.menu,
        seen: game.seen,
        chest: game.storage(),
        region: (stream.revision, stream.loaded.len()),
        stats: [
            game.stats.health,
            (game.stats.stamina * 20. / STAMINA).ceil() as u8,
            (game.stats.hunger / 5.).ceil() as u8,
        ],
        guard: game.grace.ceil() as u8,
        broken: game.broken.map(|(item, _)| item),
        bag: game.bag,
        message: message.clone(),
        boss: game.encounter.filter(|b| b.engaged).map(|b| b.hp),
        size,
        scale,
        hud_scale: settings.preferences.display.hud_scale,
        enabled: game.enabled,
    };
    if last.as_ref() == Some(&view) {
        return;
    }
    if art.device != view.device {
        art.device = view.device;
    }
    let base_scale = (view.size.x / 480).min(view.size.y / 270).max(1);
    let bag = &view.bag;
    for (kind, mut node, image) in &mut nodes {
        if last.as_ref().is_some_and(|old| {
            old.enabled == view.enabled
                && old.device == view.device
                && old.paused == view.paused
                && old.menu == view.menu
                && old.size == view.size
                && old.scale == view.scale
                && old.hud_scale == view.hud_scale
                && match kind {
                    Panel::Message => old.message == message && old.bag.open == bag.open,
                    Panel::Boss => old.boss == view.boss && old.bag.open == bag.open,
                    Panel::Status => {
                        old.stats == view.stats
                            && old.guard == view.guard
                            && old.bag.open == bag.open
                            && old.armor == view.armor
                    }
                    Panel::Pack => {
                        old.bag == *bag && old.region == view.region && old.armor == view.armor
                    }
                    Panel::Belt => old.bag == *bag && old.broken == view.broken,
                    Panel::Menu => {
                        old.chest == view.chest
                            && old.bag == *bag
                            && old.seen == view.seen
                            && old.message == message
                    }
                    Panel::Pause => old.pause == view.pause,
                }
        }) {
            continue;
        }
        let (w, h) = if matches!(kind, Panel::Pause) && view.pause.error_visible {
            let lines = wrap_text(&view.pause.feedback, 40, usize::MAX);
            let count = lines.len().div_ceil(7).max(1);
            let page = view.pause.error_page.min(count - 1);
            let visible = lines.len().saturating_sub(page * 7).clamp(1, 7);
            (344, 52 + visible as u32 * 14)
        } else if matches!(kind, Panel::Pause) && view.pause.help {
            (344, 228)
        } else if matches!(kind, Panel::Pause) && view.pause.settings {
            let rows = view
                .pause
                .settings_menu
                .labels(
                    view.pause.preferences,
                    view.pause.reflection_supported,
                    view.pause.gi_supported,
                    view.pause.particle_capacity,
                    &view.pause.display_test,
                )
                .1
                .len();
            (344, 40 + rows as u32 * 16)
        } else if matches!(kind, Panel::Pause) {
            let notice = !view.pause.feedback.is_empty() || view.pause.error.is_some();
            (280, if notice { 176 } else { 132 })
        } else {
            kind.size()
        };
        let visible = if controls.paused {
            matches!(kind, Panel::Pause)
        } else {
            match kind {
                Panel::Pack => bag.open,
                Panel::Menu => view.menu.is_some(),
                Panel::Belt => !bag.open && game.menu.is_none(),
                Panel::Message => game.menu.is_none() && !message.is_empty(),
                Panel::Boss => view.boss.is_some() && view.menu.is_none() && !bag.open,
                Panel::Status => view.menu.is_none() && !bag.open,
                Panel::Pause => false,
            }
        };
        if !view.enabled || !visible {
            node.display = Display::None;
            continue;
        }
        node.display = Display::Flex;
        let scale = if matches!(
            kind,
            Panel::Status | Panel::Belt | Panel::Boss | Panel::Message
        ) {
            (base_scale * u32::from(view.hud_scale))
                .min((view.size.x / 280).min(view.size.y / 120).max(1))
        } else {
            base_scale
        };
        let logical = view.size / scale;
        let unit = |v: u32| px((v * scale) as f32 / view.scale);
        let center = logical.x.saturating_sub(w) / 2;
        let bottom = logical.y.saturating_sub(h + 7);
        let (x, y) = match kind {
            Panel::Boss => (
                center,
                if center < 14 + Panel::Status.size().0 {
                    14 + Panel::Status.size().1
                } else {
                    7
                },
            ),
            Panel::Status => (7, 7),
            Panel::Belt => (center, bottom),
            Panel::Pack | Panel::Menu | Panel::Pause => (center, logical.y.saturating_sub(h) / 2),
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
            Panel::Menu => art.menu(&mut out, &view),
            Panel::Pause => art.pause(&mut out, &view),
            Panel::Boss => art.boss_bar(&mut out, view.boss.unwrap()),
            Panel::Status => {
                let details = view.guard > 0 || view.armor.is_some();
                panel(&mut out, 0, 0, w, if details { h } else { 34 });
                if view.guard > 0 {
                    art.text(&mut out, 89, 34, &format!("GUARD {}", view.guard), GOLD);
                }
                if let Some(stack) = view.armor {
                    imageops::overlay(&mut out, &art.icons[stack.item as usize], 5, 34);
                    let remaining = 68 * u32::from(stack.uses) / u32::from(stack.item.durability());
                    fill(&mut out, 17, 37, 68, 3, EDGE);
                    fill(
                        &mut out,
                        17,
                        37,
                        remaining,
                        3,
                        if stack.uses > 4 { DIM } else { RED },
                    );
                }
                for (row, n) in view.stats.iter().enumerate() {
                    for i in 0..20 {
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
                let item = view.broken.or_else(|| bag.held().map(|s| s.item));
                art.text(&mut out, 134, 5, item.map_or("HAND", Item::name), GOLD);
                if view.broken.is_some() {
                    art.text(&mut out, 134, 15, "BROKE", RED);
                } else if bag.held().is_some_and(|s| s.item.bow()) {
                    art.text(
                        &mut out,
                        134,
                        15,
                        &format!("AMMO {}", bag.count(Item::Arrow)),
                        DIM,
                    );
                } else if let Some(stack) = bag.held().filter(|_| bag.selected >= 6) {
                    let detail = if stack.item.tool() {
                        format!("{}/{}", stack.uses, stack.item.durability())
                    } else {
                        format!("X{}", stack.count)
                    };
                    art.text(&mut out, 134, 15, &detail, DIM);
                } else {
                    art.text(&mut out, 134, 15, "[Bag] BAG", DIM);
                }
            }
            Panel::Message => {
                let start = w.saturating_sub(art.layout(&message, |_, _, _| {})) / 2;
                let margin = start.saturating_sub(6);
                panel(&mut out, margin, 0, w - 2 * margin, h);
                art.text(&mut out, start, 5, &message, GOLD);
            }
            Panel::Pack => {
                panel(&mut out, 0, 0, w, h);
                fill(&mut out, 2, 1, w - 4, h - 2, Rgba([14, 21, 35, 252]));
                art.text(&mut out, 12, 9, "INVENTORY", TEXT);
                if view.device == Device::Keyboard {
                    art.text(&mut out, 96, 9, "[Bag] EXIT", DIM);
                } else if bag.moving.is_none() {
                    art.text(&mut out, 90, 9, "[Confirm] PICK [Cancel] EXIT", DIM);
                }
                let used = bag.slots.iter().flatten().count();
                art.text(&mut out, 214, 9, &format!("{used:2}/24"), DIM);
                let feet = player.feet.round().as_ivec2();
                for (x, label, stairs) in [
                    (13, "UP", Feature::StairsUp),
                    (108, "DOWN", Feature::StairsDown),
                ] {
                    if let Some(p) = stream.nearest_stair(feet, stairs) {
                        let direction = bearing(p - feet.div_euclid(IVec2::splat(TILE)));
                        art.text(&mut out, x, 200, &format!("{label} {direction}"), GOLD);
                    }
                }
                for i in 0..items::SLOTS {
                    art.slot(&mut out, kind.slot(i), bag, i);
                }
                art.text(
                    &mut out,
                    12,
                    145,
                    &description(bag.held(), view.device),
                    GOLD,
                );
                fill(&mut out, 12, 158, 244, 1, EDGE);
                if bag.moving.is_some() {
                    art.text(
                        &mut out,
                        12,
                        166,
                        "[MoveItem] PLACE    [Cancel] CANCEL",
                        GOLD,
                    );
                } else {
                    if view.device == Device::Keyboard {
                        art.text(
                            &mut out,
                            12,
                            166,
                            "[MoveItem] MOVE  [DropItem] DROP  [Half] HALF  [Sort] SORT",
                            DIM,
                        );
                        blit(&mut out, &art.keys, (12, 183), (10, 22, 28, 4));
                    } else {
                        art.text(
                            &mut out,
                            12,
                            166,
                            "[MoveItem] MOVE [DropItem] DROP [Half] HALF [Sort] SORT",
                            DIM,
                        );
                        art.text(&mut out, 12, 182, "[Use]", DIM);
                    }
                    if let Some(s) = view.armor {
                        art.text(
                            &mut out,
                            46,
                            181,
                            &format!("USE  [Unequip] {} {}", s.item.name(), s.uses),
                            GOLD,
                        );
                    } else {
                        art.text(&mut out, 46, 181, "USE    SORT KEEPS HOTBAR", DIM);
                    }
                }
            }
        }
        let mut image = images.get_mut(&image.image).unwrap();
        if image.width() != w || image.height() != h {
            image.resize(Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            });
        }
        image.data = Some(out.into_raw());
    }
    *last = Some(view);
}
