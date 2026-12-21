use criterion::{Criterion, Throughput, criterion_group, criterion_main};
use minicraft_rust_edition::world::{Settings, generate};
use std::hint::black_box;

fn generation(c: &mut Criterion) {
    let settings = Settings::default();
    let bare = Settings {
        vegetation: 0.0,
        ..settings
    };
    let mut group = c.benchmark_group("generation");
    group.throughput(Throughput::Elements(1));
    group.bench_function("origin_default", |b| {
        b.iter(|| black_box(generate(black_box(&settings), 0, 0).unwrap()));
    });

    // The initial streaming footprint at the origin, traversed in row order.
    group.throughput(Throughput::Elements(25));
    for (name, settings) in [("region_default", settings), ("region_no_vegetation", bare)] {
        group.bench_function(name, |b| {
            b.iter(|| {
                for y in -2..=2 {
                    for x in -2..=2 {
                        black_box(generate(black_box(&settings), x, y).unwrap());
                    }
                }
            });
        });
    }
    group.finish();
}

criterion_group!(benches, generation);
criterion_main!(benches);
