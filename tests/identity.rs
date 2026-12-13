//! Independent primitive and framed identity vectors.

use identicon::{IdentityDigest, IdentityHasher};
use sha3::{Digest, Sha3_512};

#[test]
fn sha3_512_known_answers() {
    // SHA3-512 reference outputs for the empty message and the ASCII message abc.
    for (message, expected) in [
        (
            b"".as_slice(),
            concat!(
                "a69f73cca23a9ac5c8b567dc185a756e97c982164fe25859e0d1dcc1475c80a6",
                "15b2123af1f5f94c11e3e9402c3ac558f500199d95b6d3e301758586281dcd26"
            ),
        ),
        (
            b"abc".as_slice(),
            concat!(
                "b751850b1a57168a5693cd924b6b096e08f621827444f70d884f5d0240d2712e",
                "10e116e9192af3c91a7ec57647e3934057340b4cf408d5a56592f8274eec53f0"
            ),
        ),
    ] {
        let bytes: [u8; 64] = Sha3_512::digest(message).into();
        assert_eq!(
            IdentityDigest::from_bytes(bytes).to_hex(),
            expected.as_bytes()
        );
    }
}

#[test]
fn framed_vectors_and_streaming() {
    let large_seed = (0..=u8::MAX).collect::<Vec<_>>().repeat(1024);
    let inputs: [(&[u8], &[u8]); 6] = [
        (b"", b""),
        (b"", b"alice"),
        (b"example\0app", b"\0\x80\xff"),
        (b"", &large_seed),
        (b"a", b"bc"),
        (b"ab", b"c"),
    ];
    let vectors = include_str!("identity-v1.hex");
    assert_eq!(vectors.lines().count(), inputs.len());
    for ((namespace, seed), expected) in inputs.into_iter().zip(vectors.lines()) {
        let digest = IdentityDigest::in_namespace(namespace, seed);
        assert_eq!(digest.to_hex(), expected.as_bytes());
        assert_eq!(expected.parse(), Ok(digest));
        assert_eq!(expected.to_ascii_uppercase().parse(), Ok(digest));
        let mut state = IdentityHasher::new(namespace, seed.len() as u64);
        for chunk in seed.chunks(37) {
            state.update(chunk).unwrap();
        }
        assert_eq!(state.finalize(), Ok(digest));
    }
}

#[test]
fn invalid_inputs_and_recoverable_update_error() {
    for hex in [
        "a".repeat(127),
        "a".repeat(129),
        format!("{}é", "a".repeat(126)),
        format!("{} g", "a".repeat(126)),
    ] {
        assert!(hex.parse::<IdentityDigest>().is_err());
    }
    assert!(IdentityHasher::new(b"", 1).finalize().is_err());
    let mut hasher = IdentityHasher::new(b"", 3);
    hasher.update(b"a").unwrap();
    assert!(hasher.update(b"bcd").is_err());
    hasher.update(b"bc").unwrap();
    assert_eq!(hasher.finalize(), Ok(IdentityDigest::from_seed(b"abc")));
}
