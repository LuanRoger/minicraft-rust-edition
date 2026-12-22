use super::{Chunk, SIDE, Terrain, wet};

pub(super) const RADIUS: i32 = 4;
const HALO: i32 = RADIUS + 1;
const WIDTH: i32 = SIDE + 2 * HALO;

fn index(x: i32, y: i32) -> usize {
    ((y + HALO) * WIDTH + x + HALO) as usize
}

// Squared distance in half tiles to the nearest point of a unit tile.
fn squared(offset: i32) -> i32 {
    (2 * offset.abs() - 1).max(0).pow(2)
}

pub(super) fn fill(data: &mut [u8], chunk: &Chunk, neighbor: impl Fn(i16, i16) -> Terrain) {
    let mut land = vec![false; (WIDTH * WIDTH) as usize];
    for y in -HALO..SIDE + HALO {
        for x in -HALO..SIDE + HALO {
            let terrain = if (-1..=SIDE).contains(&x) && (-1..=SIDE).contains(&y) {
                chunk.tile(x, y).terrain
            } else {
                neighbor(x as i16, y as i16)
            };
            land[index(x, y)] = !wet(terrain);
        }
    }
    transform(&land, data);
}

fn transform(land: &[bool], data: &mut [u8]) {
    // Separable bounded Euclidean transform. The nearest dry square in each
    // row minimizes the horizontal term regardless of the vertical offset.
    const LIMIT: i32 = (2 * RADIUS).pow(2);
    let mut horizontal = vec![LIMIT as u8; land.len()];
    for y in -HALO..SIDE + HALO {
        for x in -1..=SIDE {
            for dx in 0..=RADIUS {
                if land[index(x - dx, y)] || land[index(x + dx, y)] {
                    horizontal[index(x, y)] = squared(dx) as u8;
                    break;
                }
            }
        }
    }
    // The shader refines the first half tile using these exact neighbors.
    const OFFSETS: [(i32, i32); 8] = [
        (-1, 0),
        (1, 0),
        (0, -1),
        (0, 1),
        (-1, -1),
        (1, -1),
        (-1, 1),
        (1, 1),
    ];
    for y in -1..=SIDE {
        for x in -1..=SIDE {
            if land[index(x, y)] {
                continue;
            }
            let mut best = LIMIT;
            for dy in -RADIUS..=RADIUS {
                best = best.min(i32::from(horizontal[index(x, y + dy)]) + squared(dy));
            }
            let offset = (4 * ((y + 1) * (SIDE + 2) + x + 1)) as usize;
            data[offset + 2] = ((best as f32).sqrt() * (255. / (2 * RADIUS) as f32)).round() as u8;
            if best <= 2 {
                for (bit, (dx, dy)) in OFFSETS.into_iter().enumerate() {
                    data[offset + 3] |= u8::from(land[index(x + dx, y + dy)]) << bit;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neighbor_bits_preserve_channels_diagonals_and_concave_banks() {
        let mut land = vec![false; (WIDTH * WIDTH) as usize];
        for (x, y) in [(-1, 0), (1, 0), (1, 1), (0, 1)] {
            land[index(x, y)] = true;
        }
        let mut data = vec![0; (4 * (SIDE + 2).pow(2)) as usize];
        transform(&land, &mut data);
        let mask = |x, y| data[(4 * ((y + 1) * (SIDE + 2) + x + 1) + 3) as usize];
        assert_eq!(mask(0, 0), 0b1000_1011);
        assert_eq!(mask(0, -1), 0b1100_0000);
        assert_eq!(mask(2, 2), 0b0001_0000);
        assert_eq!(mask(2, 1), 0b0001_0001);
    }

    #[test]
    fn bounded_transform_matches_dry_squares_including_the_outer_halo() {
        for dry in [
            &[][..],
            &[(0, 0)][..],
            &[(-HALO, -1), (SIDE + RADIUS, SIDE)][..],
            &[(-1, 0), (1, 0), (1, 1), (0, 1)][..],
        ] {
            let mut land = vec![false; (WIDTH * WIDTH) as usize];
            for &(x, y) in dry {
                land[index(x, y)] = true;
            }
            let mut data = vec![0; (4 * (SIDE + 2).pow(2)) as usize];
            transform(&land, &mut data);
            for y in -1..=SIDE {
                for x in -1..=SIDE {
                    let expected = dry
                        .iter()
                        .map(|&(i, j)| {
                            let dx = ((x - i).abs() as f32 - 0.5).max(0.);
                            let dy = ((y - j).abs() as f32 - 0.5).max(0.);
                            dx.hypot(dy)
                        })
                        .fold(RADIUS as f32, f32::min);
                    let offset = (4 * ((y + 1) * (SIDE + 2) + x + 1)) as usize;
                    let distance = f32::from(data[offset + 2]) * RADIUS as f32 / 255.;
                    assert!((distance - expected).abs() < 0.008);
                }
            }
        }
    }
}
