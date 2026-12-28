use crate::{
    cli::Locations,
    desktop::Inputs,
    paths::{absolute, canonical, config_home, home, output_dir, read, resolve},
};
use serde::Deserialize;
use std::{fs, path::PathBuf};

#[derive(Deserialize, Debug)]
pub struct Mapping {
    pub from: PathBuf,
    pub to: PathBuf,
}

#[derive(Debug)]
pub struct Layout {
    pub templates: PathBuf,
    pub output: PathBuf,
    implicit: bool,
}

impl Locations {
    pub fn layout(&self) -> Result<Layout, String> {
        let templates = match &self.templates {
            Some(path) => absolute(path)?,
            None => config_home()?.join("moneta/templates"),
        };
        let output = output_dir(self.output.as_deref())?;
        Ok(Layout {
            templates,
            output,
            implicit: self.templates.is_none(),
        })
    }
}

impl Layout {
    pub fn mappings(&self, inputs: &mut Inputs) -> Result<Vec<Mapping>, String> {
        let path = &self.templates;
        inputs.track(path)?;
        if !self.implicit && path.is_file() {
            let mut mappings: Vec<Mapping> = serde_json::from_str(&read(path)?)
                .map_err(|e| format!("{}: {e}", path.display()))?;
            for entry in &mut mappings {
                entry.from = resolve(&entry.from, path.parent().unwrap())?;
                if !entry.to.is_absolute() {
                    entry.to = resolve(&entry.to, &home()?)?;
                }
                inputs.track(&entry.from)?;
            }
            return Ok(mappings);
        }
        let root = canonical(path)?;
        let out = canonical(&self.output)?;
        if out.starts_with(&root) || root.starts_with(&out) {
            return Err(format!(
                "template and output trees overlap: {} and {}",
                root.display(),
                out.display()
            ));
        }
        let mut entries = Vec::new();
        if self.implicit
            && !path
                .try_exists()
                .map_err(|e| format!("{}: {e}", path.display()))?
        {
            return Ok(entries);
        }
        let mut dirs = vec![path.clone()];
        while let Some(dir) = dirs.pop() {
            let children = fs::read_dir(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
            for child in children {
                let child = child.map_err(|e| format!("{}: {e}", dir.display()))?;
                let source = child.path();
                let kind = child
                    .file_type()
                    .map_err(|e| format!("{}: {e}", source.display()))?;
                if kind.is_dir() {
                    inputs.track(&source)?;
                    dirs.push(source);
                } else if kind.is_file() || (kind.is_symlink() && source.is_file()) {
                    inputs.track(&source)?;
                    let to = self.output.join(source.strip_prefix(path).unwrap());
                    entries.push(Mapping { from: source, to });
                }
            }
        }
        entries.sort_by(|a, b| a.from.cmp(&b.from));
        Ok(entries)
    }

    pub fn builtins(&self) -> [PathBuf; 2] {
        ["scheme.json", "sequences.txt"].map(|name| self.output.join(name))
    }

    pub fn describe(&self, mappings: &[Mapping]) -> String {
        use std::fmt::Write;
        let mut text = format!(
            "templates  {}\noutput     {}\nwatch log  {}\n",
            self.templates.display(),
            self.output.display(),
            self.output.join(".watch/watch.log").display()
        );
        for path in self.builtins() {
            writeln!(text, "generated  {}", path.display()).unwrap();
        }
        for entry in mappings {
            writeln!(
                text,
                "render     {} -> {}",
                entry.from.display(),
                entry.to.display()
            )
            .unwrap();
        }
        text
    }
}
