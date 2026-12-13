use std::{
    fs::{self, File},
    io,
    path::Path,
};

/// Stage regular file output beside its destination and publish after encoding.
pub(super) fn write_file(
    path: &Path,
    in_place: bool,
    encode: impl FnOnce(&mut File) -> Result<(), String>,
) -> Result<(), String> {
    if in_place {
        return encode(&mut File::create(path).map_err(|err| err.to_string())?);
    }

    let existing_permissions = match fs::symlink_metadata(path) {
        Ok(info) if info.is_file() => Some(info.permissions()),
        Ok(_) => {
            return Err("output is not a regular file; use --in-place to write directly".into());
        }
        Err(err) if err.kind() == io::ErrorKind::NotFound => None,
        Err(err) => return Err(err.to_string()),
    };
    let parent = path
        .parent()
        .filter(|dir| !dir.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let mut builder = tempfile::Builder::new();
    builder.prefix(".identicons-");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        // Match ordinary file creation: the operating system applies umask.
        builder.permissions(fs::Permissions::from_mode(0o666));
    }
    let mut temporary = builder.tempfile_in(parent).map_err(|err| err.to_string())?;
    encode(temporary.as_file_mut())?;

    let published = if let Some(permissions) = existing_permissions {
        temporary
            .as_file()
            .set_permissions(permissions)
            .map_err(|err| err.to_string())?;
        temporary.persist(path)
    } else {
        temporary.persist_noclobber(path)
    };
    published.map(|_| ()).map_err(|err| err.error.to_string())
}

#[cfg(test)]
mod tests {
    use std::{fs, io::Write};

    use super::write_file;

    #[test]
    fn encoding_failure_keeps_the_existing_file() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("avatar.png");
        fs::write(&file, b"previous image").unwrap();
        assert!(
            write_file(&file, false, |output| {
                output.write_all(b"incomplete image").unwrap();
                Err("injected encoding failure".into())
            })
            .is_err()
        );
        assert_eq!(fs::read(&file).unwrap(), b"previous image");
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    }

    #[test]
    fn newly_created_destination_is_not_clobbered() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("avatar.png");
        assert!(
            write_file(&file, false, |output| {
                output.write_all(b"staged").unwrap();
                fs::write(&file, b"concurrent writer").unwrap();
                Ok(())
            })
            .is_err()
        );
        assert_eq!(fs::read(&file).unwrap(), b"concurrent writer");
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    }
    #[cfg(unix)]
    #[test]
    fn replacement_preserves_existing_permissions() {
        use std::os::unix::fs::PermissionsExt;

        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("avatar.png");
        fs::write(&file, b"previous image").unwrap();
        fs::set_permissions(&file, fs::Permissions::from_mode(0o640)).unwrap();
        write_file(&file, false, |output| {
            output
                .write_all(b"new image")
                .map_err(|err| err.to_string())
        })
        .unwrap();
        assert_eq!(fs::read(&file).unwrap(), b"new image");
        assert_eq!(
            fs::metadata(&file).unwrap().permissions().mode() & 0o777,
            0o640
        );
    }
}
