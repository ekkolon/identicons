//! Frozen visual format and rendering invariants.

use identicons::{
    Identicon, IdentityDigest, Layout, Palette, Renderer, Symmetry, VisualConfig, VisualProfile,
};
use sha3::{Digest, Sha3_512};

const PROFILES: [VisualProfile; 4] = [
    VisualProfile::AvatarV1,
    VisualProfile::DenseV1,
    VisualProfile::BlocksV1,
    VisualProfile::ClassicV1,
];

#[test]
fn pattern_budget_excludes_colour_and_respects_the_digest_limit() {
    for (profile, mirrored, full) in [
        (VisualProfile::ClassicV1, 15, 25),
        (VisualProfile::BlocksV1, 125, 225),
        (VisualProfile::AvatarV1, 120, 225),
        (VisualProfile::DenseV1, 378, 729),
    ] {
        for (axis, bits) in [
            (Symmetry::Horizontal, mirrored),
            (Symmetry::Vertical, mirrored),
            (Symmetry::None, full),
        ] {
            let config = VisualConfig::new(profile, axis, Palette::LIGHT);
            assert_eq!(config.capacity().pattern_bits, bits);
            let limit = bits.min(512);
            assert_eq!(config.require_pattern_bits(limit), Some(config));
            assert_eq!(config.require_pattern_bits(limit + 1), None);
        }
    }
}

#[test]
fn independent_pixel_vectors() {
    use Symmetry::{Horizontal, None, Vertical};
    use VisualProfile::{AvatarV1, BlocksV1, ClassicV1, DenseV1};

    let identity = IdentityDigest::in_namespace(b"example.test", b"\0alice\xff");
    let fixtures = [
        (AvatarV1, Horizontal, Palette::LIGHT, 16, 0),
        (AvatarV1, Vertical, Palette::DARK, 32, 1),
        (AvatarV1, None, Palette::LIGHT, 64, 4),
        (DenseV1, Horizontal, Palette::LIGHT, 128, 5),
        (DenseV1, Vertical, Palette::DARK, 420, 30),
        (DenseV1, None, Palette::DARK, 79, 2),
        (BlocksV1, Horizontal, Palette::LIGHT, 32, 1),
        (BlocksV1, Vertical, Palette::DARK, 127, 1),
        (BlocksV1, None, Palette::LIGHT, 25, 0),
        (ClassicV1, Horizontal, Palette::LIGHT, 32, 1),
        (ClassicV1, Vertical, Palette::DARK, 16, 3),
        (ClassicV1, None, Palette::LIGHT, 5, 0),
    ];
    let vectors = include_str!("visual-v1.hex");
    assert_eq!(vectors.lines().count(), fixtures.len());
    for ((profile, symmetry, palette, edge, margin), expected) in
        fixtures.into_iter().zip(vectors.lines())
    {
        let config = VisualConfig::new(profile, symmetry, palette);
        let icon = Identicon::with_config(identity, config);
        let renderer = Renderer::new(&icon, Layout::new(edge, margin).unwrap()).unwrap();
        let mut raster = vec![0; renderer.rgb_len()];
        renderer.render_rgb_into(&mut raster).unwrap();
        let [r, g, b] = icon.color();
        let digest = IdentityDigest::from_bytes(Sha3_512::digest(raster).into());
        assert_eq!(format!("{r:02x}{g:02x}{b:02x} {digest}"), expected);
    }
}

#[test]
fn layouts_preserve_cells_and_png_scanline_geometry() {
    for profile in PROFILES {
        let grid = profile.grid();
        for symmetry in [Symmetry::Horizontal, Symmetry::Vertical, Symmetry::None] {
            for id in [0_u64, 1, 23, u64::MAX] {
                let identity = IdentityDigest::from_seed(&id.to_le_bytes());
                let icon = Identicon::with_config(
                    identity,
                    VisualConfig::default()
                        .with_profile(profile)
                        .with_symmetry(symmetry),
                );
                let pattern = icon.pattern();
                assert!(pattern.cells().any(|cell| cell));
                for (idx, cell) in pattern.cells().enumerate() {
                    let y = idx / grid;
                    let x = idx % grid;
                    assert_eq!(cell, pattern.is_filled(y, x));
                    match symmetry {
                        Symmetry::Horizontal => {
                            assert_eq!(cell, pattern.is_filled(y, grid - x - 1));
                        }
                        Symmetry::Vertical => assert_eq!(cell, pattern.is_filled(grid - y - 1, x)),
                        _ => (),
                    }
                }
                assert!(!pattern.is_filled(usize::MAX, usize::MAX));
                for (edge, margin) in [
                    (grid, 0),
                    (grid + 1, 0),
                    (grid * 2 + 5, 2),
                    (64, 2),
                    (128, 5),
                ] {
                    let layout =
                        Layout::new(u32::try_from(edge).unwrap(), u32::try_from(margin).unwrap())
                            .unwrap();
                    let renderer = Renderer::new(&icon, layout).unwrap();
                    let pitch = (edge - margin * 2) / grid;
                    let origin = (edge - pitch * grid) / 2;
                    let mut rgb = vec![0; renderer.rgb_len()];
                    let mut row = vec![0; renderer.rgb_row_len()];
                    renderer.render_rgb_into(&mut rgb).unwrap();
                    for (y, expected) in rgb.chunks_exact(row.len()).enumerate() {
                        renderer.render_rgb_row(y, &mut row).unwrap();
                        assert_eq!(row, expected);
                        for (x, pixel) in row.chunks_exact(3).enumerate() {
                            let filled = x >= origin
                                && y >= origin
                                && pattern.is_filled((y - origin) / pitch, (x - origin) / pitch);
                            assert_eq!(
                                pixel,
                                if filled {
                                    icon.color()
                                } else {
                                    icon.background()
                                }
                            );
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn checks_bounds_before_writing() {
    let icon = Identicon::from_seed(b"alice");
    assert!(Layout::new(0, 0).is_err());
    assert!(Layout::new(u32::MAX, 0).is_err());
    assert!(Layout::new(64, u32::MAX).is_err());
    assert!(Renderer::new(&icon, Layout::new(14, 0).unwrap()).is_err());
    let renderer = Renderer::new(&icon, Layout::new(16, 0).unwrap()).unwrap();
    let mut buffer = [0xa5; 48];
    assert!(renderer.render_rgb_row(16, &mut buffer).is_err());
    assert!(renderer.render_rgb_row(0, &mut buffer[..47]).is_err());
    assert!(renderer.render_rgb_into(&mut buffer).is_err());
    assert_eq!(buffer, [0xa5; 48]);
}

#[test]
fn palettes_and_identity_equality() {
    for palette in [Palette::LIGHT, Palette::DARK] {
        assert_eq!(
            Palette::new(palette.colors(), palette.background()),
            Ok(palette)
        );
    }
    assert!(Palette::new(&[], [0; 3]).is_err());
    assert!(Palette::new(&[[255; 3]; 3], [0; 3]).is_err());
    assert!(Palette::new(&[[255; 3]; 2], [0; 3]).is_err());
    assert!(Palette::new(&[[255; 3]], [255; 3]).is_err());
    let colors = [[255; 3]];
    let palette = Palette::new(&colors, [0; 3]).unwrap();
    let identity = IdentityDigest::from_seed(b"alice");
    let default = Identicon::from_identity(identity);
    let alternative =
        Identicon::with_config(identity, VisualConfig::default().with_palette(palette));
    assert_eq!(default.identity(), alternative.identity());
    assert_eq!(default.pattern(), alternative.pattern());
    assert_ne!(default, alternative);
    assert_eq!(alternative.color(), [255; 3]);

    for id in [0, 1, 23, u64::MAX] {
        assert_eq!(
            Identicon::from_user_id(id),
            Identicon::from_seed(id.to_string().as_bytes())
        );
    }
}

#[cfg(feature = "svg")]
#[test]
fn svg_paths_match_raster_and_propagate_writer_error() {
    let icon = Identicon::from_seed(b"alice");
    for layout in [
        Layout::new(49, 2).unwrap(),
        Layout::for_thumbnail(24, VisualProfile::AvatarV1).unwrap(),
        Layout::for_thumbnail(47, VisualProfile::AvatarV1).unwrap(),
    ] {
        check_svg(&icon, layout);
    }
}

#[cfg(feature = "svg")]
fn check_svg(icon: &Identicon, layout: Layout) {
    use core::fmt;

    struct Reject;
    impl fmt::Write for Reject {
        fn write_str(&mut self, _: &str) -> fmt::Result {
            Err(fmt::Error)
        }
    }

    let edge = layout.edge();
    let renderer = Renderer::new(icon, layout).unwrap();
    let mut svg = String::new();
    renderer.write_svg(&mut svg).unwrap();
    assert_eq!(renderer.svg().to_string(), svg);
    assert!(renderer.write_svg(&mut Reject).is_err());
    let [_, shape_and_end] = svg
        .split(" d=\"")
        .skip(1)
        .collect::<Vec<_>>()
        .try_into()
        .unwrap();
    let (shape, suffix) = shape_and_end.split_once('"').unwrap();
    assert_eq!(suffix, "/></svg>");

    let mut rasterized = icon.background().repeat(edge as usize * edge as usize);
    for command in shape.split('M').skip(1) {
        let fields = command
            .split([' ', 'h', 'v', 'H', 'z'])
            .filter(|field| !field.is_empty())
            .map(|field| field.parse::<usize>().unwrap())
            .collect::<Vec<_>>();
        let [x, y, width, height, x_again] = fields.try_into().unwrap();
        assert_eq!(x, x_again);
        for row in y..y + height {
            for col in x..x + width {
                let start = (row * edge as usize + col) * 3;
                rasterized[start..start + 3].copy_from_slice(&icon.color());
            }
        }
    }
    let mut expected = vec![0; renderer.rgb_len()];
    renderer.render_rgb_into(&mut expected).unwrap();
    assert_eq!(rasterized, expected);
}

#[test]
fn cell_iterator_keeps_exact_length_when_skipping_rows() {
    for profile in PROFILES {
        let icon = Identicon::with_config(
            IdentityDigest::from_seed(b"iterator"),
            VisualConfig::default().with_profile(profile),
        );
        let pattern = icon.pattern();
        let width = pattern.grid();
        let mut cells = pattern.cells();

        assert_eq!(cells.len(), width * width);
        assert_eq!(cells.nth(width), Some(pattern.is_filled(1, 0)));
        assert_eq!(cells.len(), width * (width - 1) - 1);
        assert_eq!(
            cells.by_ref().last(),
            Some(pattern.is_filled(width - 1, width - 1))
        );
        assert_eq!(cells.len(), 0);
        assert_eq!(cells.next(), None);
    }
}

#[test]
fn validation_errors_retain_actionable_details() {
    use identicons::{LayoutErrorKind, PaletteErrorKind, RenderErrorKind};
    let icon = Identicon::from_seed(b"alice");
    assert_eq!(
        Layout::new(0, 0).unwrap_err().kind(),
        LayoutErrorKind::Edge(0)
    );
    assert_eq!(
        Layout::new(18, 9).unwrap_err().kind(),
        LayoutErrorKind::Margin {
            edge: 18,
            margin: 9
        }
    );
    assert_eq!(
        Renderer::new(&icon, Layout::new(16, 1).unwrap())
            .unwrap_err()
            .kind(),
        LayoutErrorKind::Grid {
            available: 14,
            required: 15
        }
    );
    assert_eq!(
        Palette::new(&[], [0; 3]).unwrap_err().kind(),
        PaletteErrorKind::Length
    );
    assert_eq!(
        Palette::new(&[[255; 3]; 2], [0; 3]).unwrap_err().kind(),
        PaletteErrorKind::Duplicate(2)
    );
    assert_eq!(
        Palette::new(&[[255; 3], [0; 3]], [0; 3])
            .unwrap_err()
            .kind(),
        PaletteErrorKind::Contrast(2)
    );
    let renderer = Renderer::with_default_layout(&icon);
    assert_eq!(
        renderer.render_rgb_row(420, &mut []).unwrap_err().kind(),
        RenderErrorKind::Row {
            row: 420,
            edge: 420
        }
    );
    assert_eq!(
        renderer.render_rgb_row(0, &mut []).unwrap_err().kind(),
        RenderErrorKind::Buffer {
            actual: 0,
            expected: 1260
        }
    );
}

#[test]
fn layout_preflight_and_renderer_agree_across_all_supported_edges() {
    for profile in PROFILES {
        let icon = VisualConfig::default()
            .with_profile(profile)
            .derive(b"", b"layout");
        let grid = u32::try_from(profile.grid()).unwrap();
        for edge in 1..=Layout::MAX_EDGE {
            let last = edge.saturating_sub(grid) / 2;
            for margin in [0, last, last + 1, (edge - 1) / 2] {
                let Ok(layout) = Layout::new(edge, margin) else {
                    continue;
                };
                let fit = layout.validate_for(profile);
                assert_eq!(fit.is_ok(), edge - 2 * margin >= grid);
                assert_eq!(fit, Renderer::new(&icon, layout).map(|_| ()));
            }
        }
    }
}

#[test]
fn configuration_constructors_preserve_v1_defaults() {
    let identity = IdentityDigest::in_namespace(b"accounts", b"alice");
    assert_eq!(
        Identicon::in_namespace(b"accounts", b"alice"),
        Identicon::from_identity(identity)
    );
    let config = VisualConfig::default()
        .with_profile(VisualProfile::DenseV1)
        .with_symmetry(Symmetry::Vertical)
        .with_palette(Palette::DARK);
    assert_eq!(
        config,
        VisualConfig::new(VisualProfile::DenseV1, Symmetry::Vertical, Palette::DARK)
    );
    assert_eq!(
        config.derive(b"accounts", b"alice"),
        Identicon::with_config(identity, config)
    );
}

#[test]
fn strided_and_rgba_rendering_preserve_pixels_and_padding() {
    for profile in PROFILES {
        let icon = VisualConfig::default()
            .with_profile(profile)
            .derive(b"test", b"rgba");
        let renderer = Renderer::new(&icon, Layout::for_profile(33, profile).unwrap()).unwrap();
        let mut rgb = vec![0; renderer.rgb_len()];
        renderer.render_rgb_into(&mut rgb).unwrap();
        let mut rgba = vec![0; renderer.rgba_len()];
        renderer.render_rgba_into(&mut rgba).unwrap();

        for (rgb, rgba) in rgb.chunks_exact(3).zip(rgba.chunks_exact(4)) {
            assert_eq!(rgb, &rgba[..3]);
            assert_eq!(rgba[3], 255);
        }

        let stride = renderer.rgba_row_len() + 7;
        let mut strided = vec![0xa5; stride * 33];
        renderer.render_rgba_strided(stride, &mut strided).unwrap();
        for (row, (actual, expected)) in strided
            .chunks_exact(stride)
            .zip(rgba.chunks_exact(renderer.rgba_row_len()))
            .enumerate()
        {
            assert_eq!(&actual[..expected.len()], expected);
            assert!(actual[expected.len()..].iter().all(|&byte| byte == 0xa5));
            let mut scanline = vec![0; expected.len()];
            renderer.render_rgba_row(row, &mut scanline).unwrap();
            assert_eq!(scanline, expected);
        }

        let stride = renderer.rgb_row_len() + 5;
        let mut strided = vec![0xa5; stride * 32 + renderer.rgb_row_len()];
        renderer.render_rgb_strided(stride, &mut strided).unwrap();
        for (row, expected) in rgb.chunks_exact(renderer.rgb_row_len()).enumerate() {
            let start = row * stride;
            assert_eq!(&strided[start..start + expected.len()], expected);
            if row < 32 {
                assert_eq!(&strided[start + expected.len()..start + stride], &[0xa5; 5]);
            }
        }

        let mut rejected = [0xa5; 132];
        assert!(renderer.render_rgba_row(33, &mut rejected).is_err());
        assert!(renderer.render_rgba_into(&mut rejected).is_err());
        assert!(renderer.render_rgba_strided(131, &mut rejected).is_err());
        assert!(renderer.render_rgba_strided(132, &mut rejected).is_err());
        assert!(
            renderer
                .render_rgba_strided(usize::MAX, &mut rejected)
                .is_err()
        );
        assert_eq!(rejected, [0xa5; 132]);
    }
}

#[test]
fn public_values_can_be_shared_across_threads() {
    fn send_sync<T: Send + Sync>() {}
    fn copy_eq_hash<T: Copy + Eq + core::hash::Hash>() {}

    send_sync::<IdentityDigest>();
    send_sync::<Identicon>();
    send_sync::<VisualConfig<'static>>();
    send_sync::<Renderer<'static>>();
    copy_eq_hash::<IdentityDigest>();
    copy_eq_hash::<Identicon>();
    copy_eq_hash::<identicons::Pattern>();
}

#[test]
fn packed_indices_match_rgb_and_preserve_padding() {
    for profile in PROFILES {
        let icon = VisualConfig::default()
            .with_profile(profile)
            .derive(b"test", b"indexed");
        for edge in [27, 31, 32, 33, 64, 65, 420] {
            let renderer =
                Renderer::new(&icon, Layout::for_profile(edge, profile).unwrap()).unwrap();
            let edge = edge as usize;
            let stride = renderer.indexed_row_len() + 3;
            let mut packed = vec![0xa5; renderer.indexed_len()];
            renderer.render_indexed_into(&mut packed).unwrap();
            let mut strided = vec![0xa5; stride * (edge - 1) + renderer.indexed_row_len()];
            renderer
                .render_indexed_strided(stride, &mut strided)
                .unwrap();
            let mut rgb = vec![0; renderer.rgb_len()];
            renderer.render_rgb_into(&mut rgb).unwrap();
            let mut scanline = vec![0; renderer.indexed_row_len()];

            for (y, row) in packed.chunks_exact(renderer.indexed_row_len()).enumerate() {
                renderer.render_indexed_row(y, &mut scanline).unwrap();
                assert_eq!(scanline, row);
                assert_eq!(&strided[y * stride..y * stride + row.len()], row);
                if y + 1 < edge {
                    assert_eq!(
                        &strided[y * stride + row.len()..(y + 1) * stride],
                        &[0xa5; 3]
                    );
                }
                for x in 0..row.len() * 8 {
                    let foreground = row[x / 8] & (0x80 >> (x % 8)) != 0;
                    if x < edge {
                        let offset = (y * edge + x) * 3;
                        let expected = if foreground {
                            icon.color()
                        } else {
                            icon.background()
                        };
                        assert_eq!(&rgb[offset..offset + 3], &expected);
                    } else {
                        assert!(!foreground);
                    }
                }
            }

            let mut invalid = [0xa5; 2];
            assert!(renderer.render_indexed_into(&mut invalid).is_err());
            assert!(renderer.render_indexed_row(edge, &mut invalid).is_err());
            assert!(renderer.render_indexed_strided(0, &mut invalid).is_err());
            assert_eq!(invalid, [0xa5; 2]);
        }
    }
}

#[test]
fn thumbnail_margins_fit_every_supported_edge() {
    for profile in PROFILES {
        let grid = u32::try_from(profile.grid()).unwrap();
        for edge in [0, grid - 1, Layout::MAX_EDGE + 1, u32::MAX] {
            assert!(Layout::for_thumbnail(edge, profile).is_err());
        }
        for edge in grid..=Layout::MAX_EDGE {
            let layout = Layout::for_thumbnail(edge, profile).unwrap();
            let span = edge - 2 * layout.margin();
            assert!(span >= grid);
            assert!(span < grid + 2 || (32 * layout.margin()).abs_diff(edge) <= 16);
        }
    }
    let profile = VisualProfile::AvatarV1;
    assert_eq!(Layout::for_profile(32, profile), Layout::new(32, 2));
    for edge in [32, 64, 128, 256] {
        let layout = Layout::for_thumbnail(edge, profile).unwrap();
        assert_eq!(layout.margin(), edge / 32);
    }
}

#[test]
fn thumbnails_sample_the_grid_at_pixel_centers() {
    for profile in PROFILES {
        let grid = profile.grid();
        let icon = VisualConfig::default()
            .with_profile(profile)
            .with_symmetry(Symmetry::None)
            .derive(b"", b"thumbnail");
        for edge in [15, 16, 24, 27, 28, 31, 32, 33, 47, 48, 64, 79, 128, 255] {
            if edge < grid {
                continue;
            }
            let layout = Layout::for_thumbnail(u32::try_from(edge).unwrap(), profile).unwrap();
            let renderer = Renderer::new(&icon, layout).unwrap();
            let margin = layout.margin() as usize;
            let span = edge - 2 * margin;
            let cell = |p: usize| (2 * (p - margin) + 1) * grid / (2 * span);
            let inside = margin..edge - margin;
            let mut image = vec![0; renderer.rgb_len()];
            renderer.render_rgb_into(&mut image).unwrap();
            let mut row = vec![0; renderer.rgb_row_len()];
            for y in 0..edge {
                renderer.render_rgb_row(y, &mut row).unwrap();
                assert_eq!(row, image[y * edge * 3..(y + 1) * edge * 3]);
                for (x, pixel) in row.chunks_exact(3).enumerate() {
                    let filled = inside.contains(&x)
                        && inside.contains(&y)
                        && icon.pattern().is_filled(cell(y), cell(x));
                    let expected = if filled {
                        icon.color()
                    } else {
                        icon.background()
                    };
                    assert_eq!(pixel, expected, "{profile:?} edge={edge} x={x} y={y}");
                }
            }
        }
    }
}

#[test]
fn debug_redacts_identity_even_in_nested_values() {
    let icon = Identicon::from_seed(b"private");
    let digest = icon.identity();
    assert_eq!(format!("{digest:?}"), "IdentityDigest([redacted])");
    assert!(!format!("{icon:#?}").contains(&digest.to_string()));
    assert_eq!(digest.to_string().parse(), Ok(*digest));
}
