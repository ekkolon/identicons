#![no_main]

use identicons::{IdentityDigest, IdentityHasher};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|bytes: &[u8]| {
    if let Ok(text) = core::str::from_utf8(bytes) {
        if let Ok(digest) = text.parse::<IdentityDigest>() {
            assert_eq!(
                digest.to_hex().as_slice(),
                text.to_ascii_lowercase().as_bytes()
            );
        }
    }

    let (namespace, seed) = bytes.split_at(bytes.len() / 4);
    let digest = IdentityDigest::in_namespace(namespace, seed);
    let mut stream = IdentityHasher::new(namespace, seed.len() as u64);
    for chunk in seed.chunks(31) {
        stream.update(chunk).unwrap();
    }
    assert_eq!(stream.finalize(), Ok(digest));
    assert_eq!(digest.to_string().parse(), Ok(digest));
});
