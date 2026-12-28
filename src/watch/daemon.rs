//! One watcher owns each output directory. The PID is for display only.
//! Removing its marker wakes the same file-event loop that drives rendering.
use crate::{cli::Render, paths};
use std::{
    env,
    fs::{self, File, OpenOptions, TryLockError},
    io::{self, BufRead, BufReader, Read, Seek, SeekFrom, Write},
    os::unix::{fs::OpenOptionsExt, process::CommandExt},
    path::{Path, PathBuf},
    process::{self, Command, Stdio},
};

fn prepare(output: &Path) -> Result<PathBuf, String> {
    let dir = output.join(".watch");
    fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    if dir.is_symlink() {
        return Err(format!(
            "{} must be a directory, not a symlink",
            dir.display()
        ));
    }
    Ok(dir)
}

// Serialize publication and removal of the marker. A stop request must never
// miss a watcher between acquiring its lifetime lock and publishing its PID.
fn control_lock(dir: &Path) -> io::Result<File> {
    let file = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_DIRECTORY)
        .open(dir)?;
    file.lock()?;
    Ok(file)
}

fn open(path: &Path) -> Result<File, String> {
    OpenOptions::new()
        .create(true)
        .append(true)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW)
        .open(path)
        .map_err(|e| format!("{}: {e}", path.display()))
}

fn last_error(path: &Path) -> Option<String> {
    let mut log = File::open(path).ok()?;
    let offset = log.metadata().ok()?.len().saturating_sub(4096);
    log.seek(SeekFrom::Start(offset)).ok()?;
    let mut tail = Vec::new();
    log.take(4096).read_to_end(&mut tail).ok()?;
    String::from_utf8_lossy(&tail)
        .lines()
        .last()
        .map(str::to_owned)
}

pub fn start(render: Render) -> Result<String, String> {
    render.source.validate()?;
    let output = paths::output_dir(render.locations.output.as_deref())?;
    let args = render.into_watch_args()?;
    let dir = prepare(&output)?;
    let log = dir.join("watch.log");
    let mut command = Command::new(env::current_exe().map_err(|e| e.to_string())?);
    command
        .args(args)
        .current_dir("/")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(open(&log)?);
    // Only the async-signal-safe setsid syscall runs between fork and exec.
    // AppKit and the event sources are initialized in the fresh executable.
    unsafe {
        command.pre_exec(|| {
            if libc::setsid() == -1 {
                return Err(io::Error::last_os_error());
            }
            Ok(())
        });
    }
    let mut child = command
        .spawn()
        .map_err(|e| format!("cannot start watcher: {e}"))?;
    let mut pipe = BufReader::new(child.stdout.take().unwrap());
    let mut line = String::new();
    match pipe.read_line(&mut line) {
        Ok(0) => {
            let _ = child.wait();
            let detail = last_error(&log).unwrap_or_else(|| "watcher exited before startup".into());
            Err(format!(
                "{} (see {})",
                detail.trim_start_matches("moneta: "),
                log.display()
            ))
        }
        Ok(_) => Ok(format!(
            "{line}output  {}\nlog     {}\n",
            output.display(),
            log.display()
        )),
        Err(e) => {
            let _ = child.kill();
            let _ = child.wait();
            Err(format!("watcher startup failed: {e}"))
        }
    }
}

pub(super) struct Instance {
    _lock: File,
    pub marker: PathBuf,
}

impl Instance {
    pub fn acquire(output: &Path) -> Result<Self, String> {
        let dir = prepare(output)?;
        let _guard = control_lock(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        let lock = open(&dir.join("lock"))?;
        match lock.try_lock() {
            Ok(()) => {}
            Err(TryLockError::WouldBlock) => {
                return Err(format!(
                    "a watcher is already running for {}",
                    output.display()
                ));
            }
            Err(e) => return Err(format!("cannot lock {}: {e}", dir.display())),
        }
        let marker = dir.join("pid");
        let mut file = tempfile::NamedTempFile::new_in(&dir).map_err(|e| e.to_string())?;
        writeln!(file, "{}", process::id()).map_err(|e| e.to_string())?;
        file.persist(&marker).map_err(|e| e.to_string())?;
        Ok(Self {
            _lock: lock,
            marker,
        })
    }
}

impl Drop for Instance {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.marker);
    }
}

// The kernel releases the lock even on a crash. A stale marker alone must
// never identify a running process or cause a signal to be sent to a reused PID.
fn running(output: &Path) -> Result<Option<(File, File)>, String> {
    let dir = output.join(".watch");
    let guard = match control_lock(&dir) {
        Ok(file) => file,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("{}: {e}", dir.display())),
    };
    let path = dir.join("lock");
    let lock = match OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW)
        .open(&path)
    {
        Ok(file) => file,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("{}: {e}", path.display())),
    };
    match lock.try_lock() {
        Ok(()) => Ok(None),
        Err(TryLockError::WouldBlock) => Ok(Some((guard, lock))),
        Err(e) => Err(format!("{}: {e}", path.display())),
    }
}

pub fn status(output: &Path) -> Result<String, String> {
    let dir = output.join(".watch");
    let state = if let Some((_guard, _lock)) = running(output)? {
        match fs::read_to_string(dir.join("pid")) {
            Ok(pid) => format!("running (pid {})", pid.trim()),
            Err(e) if e.kind() == io::ErrorKind::NotFound => "starting or stopping".into(),
            Err(e) => return Err(e.to_string()),
        }
    } else {
        "stopped".into()
    };
    Ok(format!(
        "{state}\noutput  {}\nlog     {}\n",
        output.display(),
        dir.join("watch.log").display()
    ))
}

pub fn stop(output: &Path) -> Result<String, String> {
    if let Some((_guard, lock)) = running(output)? {
        let marker = output.join(".watch/pid");
        match fs::remove_file(&marker) {
            Ok(()) => {}
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => return Err(format!("{}: {e}", marker.display())),
        }
        // Wait for the current render to commit or roll back before returning.
        lock.lock().map_err(|e| e.to_string())?;
    }
    Ok(format!("stopped: {}\n", output.display()))
}
