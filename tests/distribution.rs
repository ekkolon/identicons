//! Reproducible long-run distribution checks for both mirrored profiles.

use std::collections::{HashSet, VecDeque};

use identicons::{Identicon, IdentityDigest, Palette, Pattern, VisualConfig, VisualProfile};

const SAMPLES: u32 = 50_000;
const WINDOW: usize = 64;

fn weight(a: &Pattern, b: &Pattern, mask: u32) -> u32 {
    a.rows()
        .iter()
        .zip(b.rows())
        .map(|(&a, &b)| ((a ^ b) & mask).count_ones())
        .sum()
}

fn qualify(profile: VisualProfile) {
    let grid = profile.grid();
    let width = grid.div_ceil(2);
    let mask = (1_u32 << width) - 1;
    let bits = grid * width;
    let config = VisualConfig {
        profile,
        ..VisualConfig::default()
    };
    let mut frequency = vec![0_u32; bits];
    let mut adjacent = vec![0_u32; bits - 1];
    let mut palette = [0_u32; 64];
    let mut density_hist = vec![0_u32; bits + 1];
    let mut avalanche_hist = vec![0_u32; bits + 1];
    let mut hamming_hist = vec![0_u32; bits + 1];
    let mut shapes = HashSet::new();
    let mut images = HashSet::new();
    let mut recent = VecDeque::<Pattern>::new();
    let mut nearest = u32::MAX;

    for n in 0..SAMPLES {
        let seed = n.to_be_bytes();
        let digest = IdentityDigest::in_namespace(b"distribution-v1", &seed);
        let icon = Identicon::with_config(digest, config);
        let pattern = *icon.pattern();
        let changed =
            IdentityDigest::in_namespace(b"distribution-v1", &(n ^ (1 << 31)).to_be_bytes());
        let changed_icon = Identicon::with_config(changed, config);
        let avalanche = weight(&pattern, changed_icon.pattern(), mask);
        avalanche_hist[avalanche as usize] += 1;

        let mut count = 0;
        let mut previous = false;
        for (i, counter) in frequency.iter_mut().enumerate() {
            let bit = pattern.is_filled(i / width, i % width);
            *counter += u32::from(bit);
            count += usize::from(bit);
            if i != 0 {
                adjacent[i - 1] += u32::from(previous && bit);
            }
            previous = bit;
        }
        density_hist[count] += 1;
        let slot = Palette::LIGHT
            .colors()
            .iter()
            .position(|&entry| entry == icon.color())
            .unwrap();
        palette[slot] += 1;
        assert!(shapes.insert(pattern));
        assert!(images.insert((pattern, icon.color())));

        if let Some(previous) = recent.back() {
            hamming_hist[weight(&pattern, previous, mask) as usize] += 1;
        }
        // This is a shape similarity proxy, weighted as visible cells.
        // Mirrored pairs count twice and the centre column counts once.
        if n < 4096 {
            for other in &recent {
                nearest = nearest.min(weight(&pattern, other, (1 << grid) - 1));
            }
        }
        recent.push_back(pattern);
        if recent.len() > WINDOW {
            recent.pop_front();
        }
    }

    assert!(frequency.iter().all(|&n| (24_000..=26_000).contains(&n)));
    assert!(adjacent.iter().all(|&n| (11_500..=13_500).contains(&n)));
    assert!(palette.iter().all(|&n| (650..=920).contains(&n)));

    let mean = |hist: &[u32], count| {
        let total: u32 = hist.iter().zip(0_u32..).map(|(&n, i)| i * n).sum();
        f64::from(total) / f64::from(count)
    };
    let half = f64::from(u32::try_from(bits).unwrap()) / 2.0;
    for (hist, count) in [
        (&density_hist, SAMPLES),
        (&avalanche_hist, SAMPLES),
        (&hamming_hist, SAMPLES - 1),
    ] {
        assert!((mean(hist, count) - half).abs() < 0.25);
        let variance = hist
            .iter()
            .zip(0_u32..)
            .map(|(&n, i)| (f64::from(i) - half).powi(2) * f64::from(n))
            .sum::<f64>()
            / f64::from(count);
        assert!((variance - half / 2.0).abs() < half * 0.035);
    }

    println!(
        "{profile:?}: {SAMPLES} shapes/images, no exact duplicates;               activation {:?}–{:?}; palette {:?}–{:?}; density {:.3}; avalanche {:.3};               neighbour Hamming {:.3}; minimum visually weighted distance {nearest}/{cells}",
        frequency.iter().min(),
        frequency.iter().max(),
        palette.iter().min(),
        palette.iter().max(),
        mean(&density_hist, SAMPLES),
        mean(&avalanche_hist, SAMPLES),
        mean(&hamming_hist, SAMPLES - 1),
        cells = grid * grid
    );
}

#[test]
#[ignore = "extended deterministic statistical qualification"]
fn distribution_regression() {
    qualify(VisualProfile::AvatarV1);
    qualify(VisualProfile::DenseV1);
}
