use std::{
    fs::{self, File},
    io::{self, Write},
    path::{Path, PathBuf},
};
use tempfile::{NamedTempFile, TempPath};

struct Staged {
    destination: PathBuf,
    contents: TempPath,
    backup: Option<TempPath>,
}

fn temporary(
    path: &Path,
    bytes: &[u8],
    permissions: Option<fs::Permissions>,
) -> io::Result<TempPath> {
    let parent = path
        .parent()
        .ok_or_else(|| io::Error::other("missing parent directory"))?;
    fs::create_dir_all(parent)?;
    let mut temp = NamedTempFile::new_in(parent)?;
    temp.write_all(bytes)?;
    if let Some(perms) = permissions {
        temp.as_file().set_permissions(perms)?;
    }
    // A large template tree should not need two open files per destination.
    Ok(temp.into_temp_path())
}

fn stage(path: &Path, bytes: &[u8]) -> io::Result<Option<Staged>> {
    let previous = match fs::metadata(path) {
        Ok(meta) if meta.is_file() => Some((fs::read(path)?, meta.permissions())),
        Ok(_) => return Err(io::Error::other("destination is not a regular file")),
        Err(e) if e.kind() == io::ErrorKind::NotFound => None,
        Err(e) => return Err(e),
    };
    if previous.as_ref().is_some_and(|(old, _)| old == bytes) {
        return Ok(None);
    }
    let permissions = previous.as_ref().map(|(_, p)| p.clone());
    let contents = temporary(path, bytes, permissions)?;
    let backup = previous
        .map(|(old, p)| temporary(path, &old, Some(p)))
        .transpose()?;
    Ok(Some(Staged {
        destination: path.to_owned(),
        contents,
        backup,
    }))
}

// Each rename is atomic. If a later rename fails, restore previously published
// files in reverse order while the output directory lock is still held.
fn publish(batch: Vec<Staged>) -> Result<(), String> {
    let mut published: Vec<(PathBuf, Option<TempPath>)> = Vec::new();
    for Staged {
        destination,
        contents,
        backup,
    } in batch
    {
        if let Err(e) = contents.persist(&destination) {
            let mut error = format!("{}: {e}", destination.display());
            for (path, previous) in published.into_iter().rev() {
                let restored = match previous {
                    Some(temp) => temp.persist(&path).map_err(|e| e.error),
                    None => fs::remove_file(&path),
                };
                if let Err(e) = restored {
                    error.push_str(&format!("\nrestore {}: {e}", path.display()));
                }
            }
            return Err(error);
        }
        published.push((destination, backup));
    }
    Ok(())
}

pub(super) fn write(output: &Path, files: Vec<(PathBuf, String)>) -> Result<bool, String> {
    let directory = fs::create_dir_all(output)
        .and_then(|_| File::open(output))
        .map_err(|e| format!("{}: {e}", output.display()))?;
    directory
        .lock()
        .map_err(|e| format!("{}: {e}", output.display()))?;
    let mut batch = Vec::new();
    for (path, contents) in files {
        if let Some(file) =
            stage(&path, contents.as_bytes()).map_err(|e| format!("{}: {e}", path.display()))?
        {
            batch.push(file);
        }
    }
    let changed = !batch.is_empty();
    publish(batch)?;
    Ok(changed)
}
