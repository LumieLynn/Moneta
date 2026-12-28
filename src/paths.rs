use std::{
    env, fs,
    path::{Path, PathBuf},
};

pub fn home() -> Result<PathBuf, String> {
    env::var_os("HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .ok_or_else(|| "set HOME to an absolute path".into())
}

fn xdg(name: &str, fallback: &str) -> Result<PathBuf, String> {
    match env::var_os(name)
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
    {
        Some(path) => Ok(path),
        None => Ok(home()?.join(fallback)),
    }
}

pub fn state_home() -> Result<PathBuf, String> {
    xdg("XDG_STATE_HOME", ".local/state")
}

pub fn output_dir(path: Option<&Path>) -> Result<PathBuf, String> {
    match path {
        Some(path) => absolute(path),
        None => Ok(state_home()?.join("moneta")),
    }
}

pub fn config_home() -> Result<PathBuf, String> {
    xdg("XDG_CONFIG_HOME", ".config")
}

pub fn resolve(path: &Path, base: &Path) -> Result<PathBuf, String> {
    if path.as_os_str().is_empty() {
        return Err("a path cannot be empty".into());
    }
    if let Ok(relative) = path.strip_prefix("~") {
        return Ok(home()?.join(relative));
    }
    Ok(base.join(path))
}

pub fn absolute(path: &Path) -> Result<PathBuf, String> {
    resolve(path, &env::current_dir().map_err(|e| e.to_string())?)
}

pub fn read(path: &Path) -> Result<String, String> {
    fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))
}

// Resolve existing ancestors before appending missing components. This also
// catches aliases through symlinks and '..' in paths not created yet.
pub fn canonical(path: &Path) -> Result<PathBuf, String> {
    use std::path::Component;
    let mut result = PathBuf::new();
    for part in path.components() {
        match part {
            Component::ParentDir => {
                result.pop();
            }
            Component::CurDir => {}
            _ => {
                result.push(part);
                match result.symlink_metadata() {
                    Ok(meta) if meta.is_symlink() => {
                        result = result
                            .canonicalize()
                            .map_err(|e| format!("{}: {e}", result.display()))?;
                    }
                    Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                        return Err(format!("{}: {e}", result.display()));
                    }
                    _ => {}
                }
            }
        }
    }
    Ok(result)
}
