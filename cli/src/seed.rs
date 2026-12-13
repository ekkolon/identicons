use std::{fs::File, io::Read, path::Path};

use identicons::{IdentityDigest, IdentityHasher};

use crate::args::Source;

pub(super) fn identity(source: &Source, namespace: &[u8]) -> Result<IdentityDigest, String> {
    match source {
        Source::Id(id) => Ok(IdentityDigest::in_namespace(
            namespace,
            id.to_string().as_bytes(),
        )),
        Source::Seed(seed) => Ok(IdentityDigest::in_namespace(namespace, seed.as_bytes())),
        Source::File(path) => {
            file_identity(path, namespace).map_err(|err| format!("{}: {err}", path.display()))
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
    let mut identity = IdentityHasher::new(namespace, metadata.len());
    let mut buffer = [0; 8192];
    loop {
        let size = match file.read(&mut buffer) {
            Ok(0) => break,
            Ok(size) => size,
            Err(err) if err.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(err) => return Err(err.into()),
        };
        identity.update(&buffer[..size])?;
    }
    Ok(identity.finalize()?)
}
