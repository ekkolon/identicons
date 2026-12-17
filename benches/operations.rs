//! Reproducible, dependency-light timings for individual operations.

use std::{hint::black_box, time::Instant};

use cshake::digest::CustomizedInit;
use identicons::{
    Identicon, IdentityDigest, Layout, Palette, PngCompression, PngFormat, PngOptions, Renderer,
    VisualConfig, VisualProfile,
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
        measure("raw SHAKE256 (64B output)", count, || {
            let mut hasher = shake::Shake256::default();
            hasher.update(black_box(&seed));
            let mut output = [0; 64];
            hasher.finalize_xof().read(&mut output);
            output
        });
        measure("customized cSHAKE256 (64B)", count, || {
            let mut hasher = cshake::CShake256::new_customized(b"identicons benchmark");
            hasher.update(black_box(&seed));
            let mut output = [0; 64];
            hasher.finalize_xof().read(&mut output);
            output
        });
        measure("V1 avatar end to end", count, || {
            Identicon::from_seed(black_box(&seed))
        });
    }
}

fn rendering() {
    let identity = IdentityDigest::from_seed(b"alice");
    for profile in [VisualProfile::AvatarV1, VisualProfile::DenseV1] {
        let config = VisualConfig::default().with_profile(profile);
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
            let mut rgba = vec![0; renderer.rgba_len()];
            let mut indexed = vec![0; renderer.indexed_len()];
            let stride = renderer.rgb_row_len() + 16;
            let mut strided = vec![0; stride * edge as usize];
            let mut svg = String::new();
            println!("Edge {edge} px");
            measure("RGB8 preallocated", 4_000, || {
                renderer.render_rgb_into(black_box(&mut pixels)).unwrap();
            });
            let thumbnail = Layout::for_thumbnail(edge, profile).unwrap();
            measure("RGB8 thumbnail with layout resolution", 4_000, || {
                Renderer::new(&icon, black_box(thumbnail))
                    .unwrap()
                    .render_rgb_into(black_box(&mut pixels))
                    .unwrap();
            });
            measure("RGBA8 preallocated", 4_000, || {
                renderer.render_rgba_into(black_box(&mut rgba)).unwrap();
            });
            measure("RGB8 strided", 4_000, || {
                renderer
                    .render_rgb_strided(stride, black_box(&mut strided))
                    .unwrap();
            });
            measure("Indexed1 preallocated", 4_000, || {
                renderer
                    .render_indexed_into(black_box(&mut indexed))
                    .unwrap();
            });
            measure("RGB8 allocating", 4_000, || {
                black_box(&renderer).render_rgb().unwrap()
            });
            measure("SVG to reusable string", 1_000, || {
                svg.clear();
                renderer.write_svg(black_box(&mut svg)).unwrap();
                svg.len()
            });
            let mut png = Vec::new();
            for format in [PngFormat::Rgb8, PngFormat::Indexed1] {
                measure(&format!("{format:?} PNG to reused buffer"), 250, || {
                    png.clear();
                    renderer
                        .write_png_with_format(black_box(&mut png), format)
                        .unwrap();
                    png.len()
                });
                println!("{format:?} PNG file size: {} bytes", png.len());
            }
        }
    }

    println!("Standalone operations");
    let fixed_color =
        VisualConfig::default().with_palette(Palette::new(&[[0; 3]], [255; 3]).unwrap());
    measure("single-colour derivation", 75_000, || {
        Identicon::with_config(*black_box(&identity), fixed_color)
    });
    let avatar = Identicon::from_identity(identity);
    measure("avatar PNG allocating 420", 250, || {
        black_box(&avatar).to_png().unwrap()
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

fn mixed_png_batch() {
    println!("Mixed PNG batch");
    let icons: [Identicon; 16] =
        core::array::from_fn(|index| Identicon::from_seed(&(index as u64).to_le_bytes()));
    let renderers = icons.each_ref().map(Renderer::with_default_layout);
    let mut buffer = Vec::new();
    for format in [PngFormat::Rgb8, PngFormat::Indexed1] {
        measure(&format!("{format:?} PNG 420 batch of 16"), 40, || {
            let mut size = 0;
            for renderer in &renderers {
                buffer.clear();
                renderer
                    .write_png_with_format(black_box(&mut buffer), format)
                    .unwrap();
                size += buffer.len();
            }
            size
        });
    }
}

fn compression_tradeoff() {
    println!("Compression tradeoff");
    let avatar = Identicon::from_seed(b"alice");
    let renderer = Renderer::with_default_layout(&avatar);
    let mut buffer = Vec::new();
    for format in [PngFormat::Rgb8, PngFormat::Indexed1] {
        for compression in [PngCompression::Fast, PngCompression::Compact] {
            let options = PngOptions::new(format, compression);
            measure(&format!("{format:?} {compression:?} PNG 420"), 250, || {
                buffer.clear();
                renderer
                    .write_png_with_options(black_box(&mut buffer), options)
                    .unwrap();
                buffer.len()
            });
            println!(
                "{format:?} {compression:?} file size: {} bytes",
                buffer.len()
            );
        }
    }
}

fn main() {
    if std::env::args_os().any(|arg| arg == "--compression-only") {
        compression_tradeoff();
        return;
    }
    println!("Median wall time and min/max of five samples; 100 warmup operations.");
    println!(
        "Type sizes in bytes: IdentityDigest={}, Identicon={}, IdentityHasher={}",
        std::mem::size_of::<IdentityDigest>(),
        std::mem::size_of::<Identicon>(),
        std::mem::size_of::<identicons::IdentityHasher>()
    );
    if !std::env::args_os().any(|arg| arg == "--render-only") {
        hash_comparison();
    }
    rendering();
    mixed_png_batch();
    compression_tradeoff();
}
