mod atomic;

use super::{
    layout::{Layout, Mapping},
    template,
};
use crate::{desktop::Inputs, paths};
use moneta_colours::{Palette, channels};
use serde::Serialize;
use std::{
    collections::{BTreeMap, HashSet},
    fmt::Write as _,
};

pub fn scheme_json(palette: &Palette) -> String {
    #[derive(Serialize)]
    struct Scheme<'a> {
        name: &'a str,
        flavour: &'a str,
        mode: &'a str,
        colours: BTreeMap<&'a str, String>,
    }
    let scheme = Scheme {
        name: &palette.name,
        flavour: &palette.flavour,
        mode: palette.mode.name(),
        colours: palette
            .colours
            .iter()
            .map(|(role, colour)| (role.as_str(), format!("{:06x}", colour & 0x00ff_ffff)))
            .collect(),
    };
    let mut json = serde_json::to_string_pretty(&scheme).expect("scheme contains only strings");
    json.push('\n');
    json
}

fn sequences(palette: &Palette) -> String {
    let mut output = String::new();
    let mut osc = |code: &str, role: &str| {
        let (r, g, b, _) = channels(palette.colours[role]);
        write!(output, "\x1b]{code};rgb:{r:02x}/{g:02x}/{b:02x}\x1b\\").unwrap();
    };
    for (code, role) in [
        ("10", "onSurface"),
        ("11", "surface"),
        ("12", "secondary"),
        ("17", "secondary"),
    ] {
        osc(code, role);
    }
    for index in 0..16 {
        osc(&format!("4;{index}"), &format!("term{index}"));
    }
    for (code, role) in [
        ("4;16", "primary"),
        ("4;17", "secondary"),
        ("4;18", "tertiary"),
    ] {
        osc(code, role);
    }
    output
}

pub(super) fn write(
    layout: &Layout,
    mappings: &[Mapping],
    inputs: &Inputs,
    palette: &Palette,
    icons: Option<&str>,
) -> Result<bool, String> {
    let [scheme, terminal] = layout.builtins();
    let mut files = vec![
        (scheme, scheme_json(palette)),
        (terminal, sequences(palette)),
    ];
    for entry in mappings {
        let source = paths::read(&entry.from)?;
        files.push((entry.to.clone(), template::render(&source, palette, icons)));
    }
    let mut occupied: HashSet<_> = inputs
        .paths()
        .iter()
        .map(|p| paths::canonical(p))
        .collect::<Result<_, _>>()?;
    let output = paths::canonical(&layout.output)?;
    let directory_mode = !layout.templates.is_file();
    for (path, _) in &mut files {
        let key = paths::canonical(path)?;
        if key.starts_with(output.join(".watch")) || path.starts_with(layout.output.join(".watch"))
        {
            return Err(format!("{} is reserved for watcher state", path.display()));
        }
        if directory_mode && !key.starts_with(&output) {
            return Err(format!(
                "{} resolves outside {}",
                path.display(),
                output.display()
            ));
        }
        if !occupied.insert(key.clone()) {
            return Err(format!("input/output collision at {}", path.display()));
        }
        *path = key;
    }
    let destinations: HashSet<_> = files.iter().map(|(p, _)| p.as_path()).collect();
    if let Some(path) = destinations
        .iter()
        .find(|path| path.ancestors().skip(1).any(|a| destinations.contains(a)))
    {
        return Err(format!(
            "a parent of {} is also an output file",
            path.display()
        ));
    }
    atomic::write(&output, files)
}
