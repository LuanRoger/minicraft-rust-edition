use super::*;
use bevy_egui::{EguiContexts, egui};

#[derive(Default)]
pub(super) struct Controls {
    pub(super) disable: bool,
    pub(super) paused: bool,
    pub(super) step: bool,
    pub(super) micros: f32,
    ranges: bool,
    kind: usize,
    rank: u8,
}

pub(crate) fn panel(
    mut contexts: EguiContexts,
    mut open: Local<bool>,
    keys: Res<ButtonInput<KeyCode>>,
    mut game: ResMut<Game>,
    player: Single<&Player>,
    stream: Res<Stream>,
) {
    if !crate::debug::toggle(&keys, KeyCode::F9, &mut open) {
        return;
    }
    use Kind::*;
    let kinds = [
        Cow, Pig, Sheep, Zombie, Slime, Creeper, Skeleton, Snake, Knight,
    ];
    let objective = game.objective();
    let Game {
        wild: w,
        farm,
        encounter,
        progress,
        celebration,
        bag,
        stats,
        armor,
        ..
    } = &mut *game;
    let p = player.position();
    let active = w
        .mobs
        .iter()
        .filter(|m| w.view.active(m, player.feet))
        .count();
    let animals = w.mobs.iter().filter(|m| m.kind.passive()).count();
    let c = &mut w.controls;
    egui::Window::new("Entities & AI (F9)")
        .vscroll(true)
        .show(contexts.ctx_mut().unwrap(), |ui| {
            ui.collapsing("Bosses & Progression", |ui| {
                ui.label(format!("{progress:?} • {objective}"));
                ui.label(format!(
                    "HP {}/{} • Energy {:.0}/{} • Hunger {:.0}/100",
                    stats.health, HEARTS, stats.stamina, STAMINA, stats.hunger
                ));
                if let Some(piece) = armor {
                    ui.label(format!("{} • {} hits left", piece.item.name(), piece.uses));
                }
                if let Some(boss) = encounter {
                    ui.label(format!(
                        "{:?} {}/{} • {}",
                        boss.kind, boss.hp, boss.kind.health(), boss.hint()
                    ));
                    if ui.button("Start second phase").clicked() {
                        boss.hp = boss.hp.min(boss.kind.health() / 2);
                    }
                    if ui.button("End duel").clicked() {
                        *encounter = None;
                        w.shots.clear();
                    }
                } else {
                    ui.horizontal(|ui| {
                        if ui.button("Reset seals").clicked() {
                            *progress = bosses::Progress::Bound;
                            *celebration = 0.;
                        }
                        if ui.button("Open Sky").clicked() {
                            *progress = bosses::Progress::SkyOpen;
                            *celebration = 0.;
                        }
                    });
                    if ui.button("Add duel kit to free slots").clicked() {
                        for (item, n) in [
                            (Item::Ember, 1), (Item::Prism, 1), (Item::GemSword, 1),
                            (Item::GemBow, 1), (Item::Arrow, 60), (Item::GemArmor, 1),
                            (Item::Bread, 6),
                        ] {
                            bag.take(&mut Stack::new(item, n));
                        }
                    }
                }
            });
            ui.collapsing("Farm", |ui| {
                ui.label(farm.inspect(Game::facing(&player)));
                ui.label(format!(
                    "Livestock: {} here, {} away",
                    w.mobs.iter().filter(|m| m.care.id != 0).count(),
                    w.herd.len()
                ));
                if ui.button("Advance farm timers 60 s").clicked() {
                    farm.advance(60., false);
                }
            });
            ui.label(format!(
                "Animals {animals}/{}   Enemies {}/{}   Dormant {}",
                w.budgets[0],
                w.mobs.len() - animals,
                w.budgets[1],
                w.sleeping.len()
            ));
            ui.label(format!(
                "Active {active}/{}   Last update {:.1} µs",
                w.mobs.len(),
                c.micros
            ));
            ui.label(format!(
                "Checks {:.1}s / {:.1}s   View {}×{} + 32 px",
                (w.next[0] - w.elapsed).max(0.),
                (w.next[1] - w.elapsed).max(0.),
                w.view.half.x * 2,
                w.view.half.y * 2
            ));
            ui.checkbox(&mut c.disable, "Disable natural recruitment");
            ui.horizontal(|ui| {
                ui.checkbox(&mut c.paused, "Pause AI & arrows");
                if ui
                    .add_enabled(c.paused, egui::Button::new("Step 1/60 s"))
                    .clicked()
                {
                    c.step = true;
                }
            });
            ui.checkbox(&mut c.ranges, "Bodies, detection & shot paths");
            let mut spawned = false;
            ui.horizontal(|ui| {
                egui::ComboBox::from_id_salt("species")
                    .selected_text(format!("{:?}", kinds[c.kind]))
                    .show_ui(ui, |ui| {
                        for (i, k) in kinds.iter().enumerate() {
                            ui.selectable_value(
                                &mut c.kind,
                                i,
                                format!(
                                    "{k:?} ({})",
                                    w.mobs.iter().filter(|m| m.kind == *k).count()
                                ),
                            );
                        }
                    });
                ui.add(
                    egui::DragValue::new(&mut c.rank)
                        .range(0..=3)
                        .prefix("Rank "),
                );
                if ui
                    .add_enabled(
                        encounter.is_none() && w.mobs.len() < LIMIT,
                        egui::Button::new("Spawn"),
                    )
                    .clicked()
                {
                    let kind = kinds[c.kind];
                    for i in 0..48 {
                        let offset = DVec2::from_angle(i as f64 * 2.4) * (38. + f64::from(i));
                        let pos = p + offset.round().as_ivec2();
                        if fits_where(&stream, pos.as_dvec2(), |t| kind.walks(t) && !water(t))
                            == Some(true)
                            && w.mobs.iter().all(|m| m.pos.distance(pos.as_dvec2()) > 14.)
                        {
                            let home = pos.div_euclid(IVec2::splat(SITE * TILE));
                            let mut mob = Mob::new(
                                kind,
                                if kind.passive() { 0 } else { c.rank },
                                home,
                                pos,
                                hash(i),
                            );
                            mob.test = true;
                            w.mobs.push(mob);
                            spawned = true;
                            break;
                        }
                    }
                }
            });
            if ui.button("Remove test creatures").clicked() {
                w.mobs.retain(|m| !m.test);
                w.herd.retain(|(_,m)| !m.test);
                w.shots.retain(|s| !s.test);
            }
            if !w.mobs.is_empty() {
                // Selection travels with the creature through swap_remove.
                let mut selected = if spawned {
                    w.mobs.len() - 1
                } else {
                    w.mobs.iter().position(|m| m.inspected).unwrap_or(0)
                };
                ui.separator();
                egui::ComboBox::from_label("Inspect")
                    .selected_text(format!("#{selected} {:?}", w.mobs[selected].kind))
                    .show_ui(ui, |ui| {
                        for (i, m) in w.mobs.iter().enumerate() {
                            ui.selectable_value(
                                &mut selected,
                                i,
                                format!(
                                    "#{i} {:?} {:?} {}",
                                    m.kind,
                                    m.pixel(),
                                    if m.test { "test" } else { "" }
                                ),
                            );
                        }
                    });
                for (i, m) in w.mobs.iter_mut().enumerate() {
                    m.inspected = i == selected;
                }
                let m = &w.mobs[selected];
                if m.care.id != 0 {
                    ui.label(format!(
                        "Farm #{} • fed {:.0}s • adult in {:.0}s • breed in {:.0}s • fleece in {:.0}s",
                        m.care.id,
                        (m.care.fed_until - farm.now).max(0.),
                        (m.care.adult - farm.now).max(0.),
                        (m.care.ready - farm.now).max(0.),
                        (m.care.fleece - farm.now).max(0.)
                    ));
                }
                let state = if !w.view.active(m, player.feet) {
                    "Dormant"
                } else if m.fuse > 0. {
                    "Fuse"
                } else if m.hurt > 0. {
                    "Stunned"
                } else if m.pursuit > 0. {
                    if m.kind.passive() {
                        "Flee"
                    } else {
                        "Pursue player"
                    }
                } else if m.direction == DVec2::ZERO {
                    "Rest"
                } else {
                    "Wander"
                };
                ui.label(format!(
                    "{state}   HP {}   Rank {}   Water {}",
                    m.hp, m.rank, m.wet
                ));
                ui.label(format!(
                    "At {:?}   Home {:?}   Facing {:?}",
                    m.pixel(),
                    m.home,
                    m.facing
                ));
                ui.label(format!(
                    "Steer {:.2}   Frame {}   Hit in {:.2}s   Fuse {:.2}s",
                    m.direction,
                    m.frame() & 3,
                    m.attack.max(0.),
                    m.fuse.max(0.)
                ));
            }
            ui.separator();
            ui.label(format!("Arrows: {}", w.shots.len()));
            for s in &w.shots {
                ui.label(format!(
                    "{:.0} v {:.0} h {:.1} {:.2}s",
                    s.pos,
                    s.direction * s.speed,
                    s.height(),
                    s.remaining
                ));
            }
        });
}

pub(crate) fn ranges(game: Res<Game>, stream: Res<Stream>, mut gizmos: Gizmos) {
    let w = &game.wild;
    if !w.controls.ranges || !game.enabled {
        return;
    }
    let origin = stream.origin_pixels();
    let cyan = Color::srgb(0., 1., 1.);
    for m in &w.mobs {
        let p = (m.pixel() - origin).as_vec2();
        gizmos.rect_2d(p, Vec2::new(7., 5.), cyan);
        if m.inspected {
            gizmos.circle_2d(p, if m.kind.passive() { 48. } else { 158. }, cyan);
            gizmos.line_2d(p, p + m.direction.as_vec2() * 20., Color::WHITE);
        }
    }
    for s in &w.shots {
        let p = (s.pos - origin.as_dvec2()).as_vec2();
        gizmos.line_2d(p, p + (s.direction * s.speed * s.remaining).as_vec2(), cyan);
    }
}
