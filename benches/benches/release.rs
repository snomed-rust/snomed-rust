//! Load six generated RF2 files and build a current snapshot from each
//! release view (spec/02, spec/15 rule 9 and spec/rust-bench.md rule 2).
#![forbid(unsafe_code)]

use std::hint::black_box;
use std::path::{Path, PathBuf};

use criterion::{criterion_group, criterion_main, BatchSize, Criterion};
use snomed_fake::{generate, FakeOptions};
use snomed_rf2::release_type::ReleaseType;
use snomed_store::{LoadReport, SnapshotStoreBuilder};

struct FixtureDir(PathBuf);

impl FixtureDir {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!("snomed-bench-{}", std::process::id()));
        std::fs::create_dir(&path).expect("create a fresh fixture directory");
        Self(path)
    }
}

impl Drop for FixtureDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn check_files(report: LoadReport) {
    assert!(report.skipped.is_empty(), "{:?}", report.skipped);
    assert_eq!(report.loaded.len(), 6);
}

fn snapshot_builder(dir: &Path) -> SnapshotStoreBuilder {
    let mut builder = SnapshotStoreBuilder::new();
    check_files(
        builder
            .load_release_dir(dir, ReleaseType::Snapshot)
            .unwrap(),
    );
    builder
}

fn bench_release(c: &mut Criterion) {
    use ReleaseType::{Delta, Full, Snapshot};

    let dir = FixtureDir::new();
    let previous = dir.0.join("previous");
    let current = dir.0.join("current");
    let mut options = FakeOptions {
        concepts: 1500,
        seed: 71,
        releases: 3,
        ..FakeOptions::default()
    };
    generate(&options)
        .unwrap()
        .write_snapshot(&previous)
        .unwrap();
    options.releases = 4;
    let release = generate(&options).unwrap();
    release
        .write_views(&current, &[Snapshot, Full, Delta])
        .unwrap();
    assert_eq!(
        snapshot_builder(&previous)
            .build()
            .active_concepts()
            .count(),
        1_481
    );

    let mut group = c.benchmark_group("release_load");
    group.sample_size(20);
    for (name, view, expected_rows) in [
        ("snapshot", Snapshot, 17_380),
        ("full", Full, 18_249),
        ("delta_over_snapshot", Delta, 372),
    ] {
        let setup = || {
            if view == Delta {
                snapshot_builder(&previous)
            } else {
                SnapshotStoreBuilder::new()
            }
        };
        let mut builder = setup();
        let report = builder.load_release_dir(&current, view).unwrap();
        // A generator change can silently reset the workload (rule 3).
        let rows: usize = report
            .loaded
            .iter()
            .map(|path| {
                std::fs::read_to_string(path)
                    .unwrap()
                    .lines()
                    .skip(1)
                    .count()
            })
            .try_fold(0usize, usize::checked_add)
            .expect("fixture row count fits in usize");
        assert_eq!(
            rows, expected_rows,
            "review the {name} baseline in BENCHMARKS.md"
        );
        check_files(report);
        let store = builder.build();
        assert_eq!(store.concept_count(), 1_529);
        assert_eq!(store.active_concepts().count(), 1_445);
        assert!(store.validate().is_clean());
        drop(store);

        group.bench_function(name, |b| {
            b.iter_batched(
                setup,
                |mut builder| {
                    let report = builder.load_release_dir(black_box(&current), view).unwrap();
                    black_box((report, builder.build()))
                },
                BatchSize::PerIteration,
            )
        });
    }
    group.finish();

    let store = snapshot_builder(&current).build();
    c.bench_function("release_validate/snapshot", |b| {
        b.iter(|| black_box(black_box(&store).validate()))
    });
}

criterion_group!(benches, bench_release);
criterion_main!(benches);
