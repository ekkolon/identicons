//! Reproducible, dependency-light timings for individual operations.

use std::{hint::black_box, time::Instant};

use cshake::digest::CustomizedInit;
use identicon::{
    Identicon, IdentityDigest, Layout, Palette, Renderer, VisualConfig, VisualProfile, legacy_v1,
};
use sha3::{Digest, Sha3_384, Sha3_512};
use shake::digest::{ExtendableOutput, Update, XofReader};

fn measure<T>(name: &str, count: u32, mut operation: impl FnMut() -> T) {
    for _ in 0..100 {
        black_box(operation());
    }
    let mut samples = [0.0; 5];
    for sample in &mut samples {
        let start = Instant::now();
        for _ in 0..count {
            black_box(operation());
        }
        *sample = start.elapsed().as_secs_f64() * 1e9 / f64::from(count);
    }
    samples.sort_by(f64::total_cmp);
    println!(
        "{name:>32} {:>12.1} ns   [{:.1}, {:.1}]",
        samples[2], samples[0], samples[4]
    );
}

fn hash_comparison() {
    for size in [0_u32, 16, 32, 64, 256, 1024, 65_536, 1_048_576] {
        let seed = vec![0x42; size as usize];
        let count = 100_000 / (size / 64 + 1) + 32;
        println!("Seed {size} bytes");
        measure("framed SHA3-512", count, || {
            IdentityDigest::from_seed(black_box(&seed))
        });
        measure("raw SHA3-512", count, || Sha3_512::digest(black_box(&seed)));
        measure("raw SHA3-384", count, || Sha3_384::digest(black_box(&seed)));
        measure("raw BLAKE3", count, || blake3::hash(black_box(&seed)));
        measure("raw SHAKE256 (64B output)", count, || {
            let mut hasher = shake::Shake256::default();
            hasher.update(black_box(&seed));
            let mut output = [0; 64];
            hasher.finalize_xof().read(&mut output);
            output
        });
        measure("customized cSHAKE256 (64B)", count, || {
            let mut hasher = cshake::CShake256::new_customized(b"identicon benchmark");
            hasher.update(black_box(&seed));
            let mut output = [0; 64];
            hasher.finalize_xof().read(&mut output);
            output
        });
        measure("v1 end to end", count, || {
            legacy_v1::Identicon::from_seed(black_box(&seed))
        });
        measure("v2 avatar end to end", count, || {
            Identicon::from_seed(black_box(&seed))
        });
    }
}

fn rendering() {
    let identity = IdentityDigest::from_seed(b"alice");
    for profile in [VisualProfile::AvatarV2, VisualProfile::DenseV2] {
        let config = VisualConfig {
            profile,
            ..VisualConfig::default()
        };
        println!("Profile {profile:?}");
        measure("visual derivation only", 75_000, || {
            Identicon::with_config(*black_box(&identity), config)
        });
        let icon = Identicon::with_config(identity, config);
        measure("cell iteration", 10_000, || {
            black_box(&icon)
                .pattern()
                .cells()
                .filter(|&bit| bit)
                .count()
        });
        for edge in [32, 64, 128, 420] {
            let renderer = Renderer::new(&icon, Layout::new(edge, edge / 14).unwrap()).unwrap();
            let mut pixels = vec![0; renderer.rgb_len()];
            let mut svg = String::new();
            println!("Edge {edge} px");
            measure("RGB8 preallocated", 4_000, || {
                renderer.render_rgb_into(black_box(&mut pixels)).unwrap();
            });
            measure("RGB8 allocating", 4_000, || {
                black_box(&renderer).render_rgb().unwrap()
            });
            measure("SVG to reusable string", 1_000, || {
                svg.clear();
                renderer.write_svg(black_box(&mut svg)).unwrap();
                svg.len()
            });
            measure("PNG to reusable buffer", 250, {
                let mut png = Vec::new();
                move || {
                    png.clear();
                    renderer.write_png(black_box(&mut png)).unwrap();
                    png.len()
                }
            });
        }
    }

    let legacy = legacy_v1::Identicon::from_seed(b"alice");
    measure("v1 RGB8 allocating 420", 4_000, || {
        black_box(&legacy).render_rgb()
    });
    measure("v1 PNG allocating 420", 250, || {
        black_box(&legacy).to_png().unwrap()
    });
    measure("v2 PNG allocating 420", 250, || {
        black_box(Identicon::from_seed(b"alice")).to_png().unwrap()
    });
    measure("validate 64-entry palette", 50_000, || {
        Palette::new(
            black_box(Palette::LIGHT.colors()),
            Palette::LIGHT.background(),
        )
        .unwrap()
    });
    let mut batch = vec![Identicon::from_seed(b""); 256];
    measure("256 avatars into reused buffer", 100, || {
        for (index, icon) in batch.iter_mut().enumerate() {
            *icon = Identicon::from_seed(black_box(&(index as u64).to_le_bytes()));
        }
        black_box(batch.as_slice());
    });
}

fn main() {
    println!("Median wall time and min/max of five samples; 100 warmup operations.");
    println!(
        "Type sizes in bytes: IdentityDigest={}, Identicon={}, IdentityHasher={}",
        std::mem::size_of::<IdentityDigest>(),
        std::mem::size_of::<Identicon>(),
        std::mem::size_of::<identicon::IdentityHasher>()
    );
    hash_comparison();
    rendering();
}
