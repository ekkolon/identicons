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
    let chunk_size = usize::from(bytes.first().copied().unwrap_or_default()) % 73 + 1;
    for chunk in seed.chunks(chunk_size) {
        stream.update(chunk).unwrap();
    }
    assert_eq!(stream.finalize(), Ok(digest));
    assert_eq!(digest.to_string().parse(), Ok(digest));
    assert_eq!(digest.to_string().to_ascii_uppercase().parse(), Ok(digest));

    if let Some((_, prefix)) = seed.split_last() {
        let mut shorter = IdentityHasher::new(namespace, prefix.len() as u64);
        assert!(shorter.update(seed).is_err());
        assert_eq!(shorter.remaining(), prefix.len() as u64);
        shorter.update(prefix).unwrap();
        assert_eq!(
            shorter.finalize(),
            Ok(IdentityDigest::in_namespace(namespace, prefix))
        );
        assert!(
            IdentityHasher::new(namespace, seed.len() as u64)
                .finalize()
                .is_err()
        );
    }
});
