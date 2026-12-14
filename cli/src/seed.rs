use std::{
    fs::File,
    io::{self, IsTerminal, Read},
    path::Path,
};

use identicons::{IdentityDigest, IdentityHasher};

use crate::args::Source;

pub(super) fn identity(source: &Source, namespace: &[u8]) -> Result<IdentityDigest, String> {
    match source {
        Source::Id(id) => Ok(IdentityDigest::from_user_id(namespace, *id)),
        Source::Seed(seed) => Ok(IdentityDigest::in_namespace(namespace, seed.as_bytes())),
        Source::File(path) => {
            file_identity(path, namespace).map_err(|err| format!("{}: {err}", path.display()))
        }
        Source::Stdin(length) => {
            let stdin = io::stdin();
            if stdin.is_terminal() {
                return Err("refusing to read seed bytes from an interactive terminal".into());
            }
            stream_identity(stdin.lock(), namespace, *length)
                .map_err(|err| format!("stdin: {err}"))
        }
    }
}

fn file_identity(
    path: &Path,
    namespace: &[u8],
) -> Result<IdentityDigest, Box<dyn std::error::Error>> {
    // Check before opening so a named pipe does not wait for a producer.
    if !std::fs::metadata(path)?.is_file() {
        return Err("seed input must be a regular file with a known length".into());
    }
    let mut file = File::open(path)?;
    let metadata = file.metadata()?;
    if !metadata.is_file() {
        return Err("seed input must be a regular file with a known length".into());
    }
    stream_identity(&mut file, namespace, metadata.len())
}

fn stream_identity(
    mut input: impl Read,
    namespace: &[u8],
    length: u64,
) -> Result<IdentityDigest, Box<dyn std::error::Error>> {
    let mut identity = IdentityHasher::new(namespace, length);
    let mut buffer = [0; 8192];
    loop {
        // Read at most one extra byte to detect excess input without
        // consuming an unbounded stream after the declared length.
        let limit = identity
            .remaining()
            .saturating_add(1)
            .min(buffer.len() as u64);
        let limit = usize::try_from(limit)?;
        let size = match input.read(&mut buffer[..limit]) {
            Ok(0) => break,
            Ok(size) => size,
            Err(err) if err.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(err) => return Err(err.into()),
        };
        identity.update(&buffer[..size])?;
    }
    Ok(identity.finalize()?)
}
