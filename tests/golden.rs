//! Golden tests against real files served by github.com.
//!
//! `golden.tsv` holds, per user id, the MD5 of the *complete PNG file* GitHub returned.
//! Every line must be reproduced byte for byte (pixels, chunk layout, zlib stream).

use identicon::{Identicon, IMAGE_SIZE};
use md5::{Digest, Md5};

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    bytes.iter().fold(String::new(), |mut s, b| {
        write!(s, "{b:02x}").unwrap();
        s
    })
}

#[test]
fn png_bytes_match_github_exactly() {
    let mut n = 0;
    for line in include_str!("golden.tsv")
        .lines()
        .filter(|l| !l.starts_with('#'))
    {
        let (id, want) = line.split_once('\t').expect("tab separated");
        let id: u64 = id.parse().expect("numeric id");
        let got = hex(&Md5::digest(Identicon::from_user_id(id).to_png()));
        assert_eq!(got, want, "PNG bytes differ for user id {id}");
        n += 1;
    }
    assert!(n >= 500, "golden set unexpectedly small: {n}");
}

#[test]
fn png_decodes_to_the_rendered_pixels() {
    for id in [1_u64, 2, 583_231, 1_024_025, u64::from(u32::MAX), u64::MAX] {
        let icon = Identicon::from_user_id(id);
        let bytes = icon.to_png();
        let mut reader = png::Decoder::new(std::io::Cursor::new(bytes.as_slice())).read_info().unwrap();
        let mut buf = vec![0; reader.output_buffer_size().expect("output buffer size")];
        let info = reader.next_frame(&mut buf).unwrap();
        assert_eq!(
            (info.width as usize, info.height as usize),
            (IMAGE_SIZE, IMAGE_SIZE)
        );
        assert_eq!(info.color_type, png::ColorType::Rgb);
        assert_eq!(info.bit_depth, png::BitDepth::Eight);
        assert_eq!(&buf[..info.buffer_size()], icon.render_rgb().as_slice());
    }
}

#[test]
fn encoding_is_deterministic() {
    let a = Identicon::from_user_id(42);
    assert_eq!(a.to_png(), Identicon::from_user_id(42).to_png());
}
