use super::*;
use crate::world;

#[test]
fn felling_a_tree_retires_its_emitter_and_impact_surface() {
    let settings = world::Settings::default();
    let mut chunk = world::generate(&settings, 0, 0).unwrap();
    let build = |chunk: &Chunk| {
        Sites::new(chunk, IVec2::ZERO, settings.seed, 0)
            .with_occluders(IVec2::ZERO, &crate::rendering::tile_image(chunk, false))
    };
    let before = build(&chunk);
    let tree = before.records.iter().find(|s| s.style == 0).unwrap();
    let p = tree.tile;
    assert!(chunk.clear_resource(p.x, p.y));
    let after = build(&chunk);
    let offset = 8 + (p.y * SIDE + p.x) as usize * 4;
    assert_ne!(before.surface[offset + 1], 0);
    assert_eq!(after.surface[offset + 1..offset + 4], [0, 0, 0]);
    assert!(after.records.iter().all(|s| s.id != tree.id));
    assert_ne!(after.occluders, before.occluders);
}

#[test]
fn sites_are_stable_bounded_and_classified_at_signed_coordinates() {
    let settings = world::Settings::default();
    let position = IVec2::new(-5, 5);
    let chunk = world::generate(&settings, position.x, position.y).unwrap();
    let sites = Sites::new(&chunk, position, settings.seed, 7);
    let again = Sites::new(&chunk, position, settings.seed, 7);
    assert_eq!(sites.records, again.records);
    assert!(sites.records.len() <= PAGE);
    let mut found = [false; STYLES];
    for site in sites.records.iter() {
        let p = site.tile - position * SIDE;
        let tile = chunk.tile(p.x, p.y);
        assert!(site.tile.x < 0 && site.tile.y >= 0);
        found[site.style] = true;
        match site.style {
            0 => assert!(matches!(
                tile.plant(),
                Some(Plant::Oak | Plant::Birch | Plant::Spruce)
            )),
            1 => {
                assert!(tile.plant().is_some() || tile.terrain == Terrain::Sand);
                assert_eq!(site.dust, tile.terrain == Terrain::Sand);
            }
            2 => {
                assert!(matches!(tile.terrain, Terrain::Grass | Terrain::Sand));
                assert!(
                    tile.plant().is_some()
                        || [(-1, 0), (1, 0), (0, -1), (0, 1)]
                            .into_iter()
                            .any(|(dx, dy)| matches!(
                                chunk.tile(p.x + dx, p.y + dy).terrain,
                                Terrain::ShallowWater | Terrain::DeepWater
                            ))
                );
            }
            _ => unreachable!(),
        }
    }
    assert!(found[0] && found[1]);
    let id = identity(position, 42, 7, 0, 0);
    for other in [
        identity(-position, 42, 7, 0, 0),
        identity(position, -42, 7, 0, 0),
        identity(position, 42, 8, 0, 0),
        identity(position, 42, 7, 1, 0),
        identity(position, 42, 7, 0, 1),
    ] {
        assert_ne!(id, other);
    }
}

#[test]
fn signed_pages_stagger_requests_and_retire_without_warmup_bursts() {
    let settings = world::Settings::default();
    let mut chunks = vec![];
    for y in -RADIUS..=RADIUS {
        for x in -RADIUS..=RADIUS {
            let chunk = world::generate(&settings, x, y).unwrap();
            chunks.push(Sites::new(&chunk, IVec2::new(x, y), settings.seed, 1));
        }
    }
    let pages = Pages::collect(chunks.iter(), 1);
    assert!(pages.0.iter().all(Option::is_some));
    let reverse = Pages::collect(chunks.iter().rev(), 1);
    let region = Rect::new(-512., -512., 512., 512.);
    let schedule = |pages: &Pages, sun| {
        let mut requests = vec![];
        for tick in 0..PERIOD {
            pages.requests(tick, region, sun, [1.; 4], |style, index| {
                let i = index as usize;
                let site = pages.0[i / PAGE].as_ref().unwrap()[i % PAGE];
                assert_eq!(site.phase(), tick);
                assert!(region.contains(site.center()));
                requests.push((tick, style, index));
            });
        }
        requests
    };
    let day = schedule(&pages, 1.);
    let night = schedule(&pages, -1.);
    assert_eq!(day, schedule(&reverse, 1.));
    assert!(!day.is_empty());
    assert!(day.first().unwrap().0 < day.last().unwrap().0);
    assert!(day.iter().all(|&(_, style, _)| style != 2));
    assert!(night.iter().any(|&(_, style, _)| style == 2));
    assert!(schedule(&Pages::collect(chunks.iter(), 2), 1.).is_empty());
    let retired = Pages::collect(chunks.iter().filter(|s| s.page != 0), 1);
    assert!(
        schedule(&retired, 1.)
            .iter()
            .all(|&(_, _, index)| index as usize >= PAGE)
    );
}

#[test]
fn emission_bounds_hold_at_chunk_edges_and_keep_travel_margin() {
    let mut region = ParticleEmission::default();
    let size = Vec2::new(1024., 768.);
    let first = region.bounds(Vec2::ZERO, size);
    assert_eq!(first, region.bounds(Vec2::new(-64., 0.), size));
    assert!(first.contains(Vec2::new(-64. - 512. - GUARD, 0.)));
    let moved = region.bounds(Vec2::new(-65., 0.), size);
    assert_eq!(moved.center(), Vec2::new(-65., 0.));
}
