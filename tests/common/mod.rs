use std::{
    path::Path,
    process::{Command, Output},
};

pub fn moneta(home: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_moneta"));
    command
        .current_dir(home)
        .env("HOME", home)
        .env_remove("XDG_CONFIG_HOME")
        .env_remove("XDG_STATE_HOME");
    command
}

pub fn success(output: Output) -> String {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap()
}
