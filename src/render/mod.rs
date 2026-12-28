mod layout;
mod output;
mod template;

pub use output::scheme_json;

use crate::{cli::Render, desktop::Inputs, source::Cache};
use layout::Layout;

pub fn apply(
    render: &Render,
    layout: &Layout,
    inputs: &mut Inputs,
    cache: &mut Cache,
    first: bool,
) -> Result<(), String> {
    let mappings = layout.mappings(inputs)?;
    if first {
        eprint!("{}", layout.describe(&mappings));
    }
    let palette = render.source.palette(inputs, cache)?;
    let changed = output::write(
        layout,
        &mappings,
        inputs,
        &palette,
        render.icon_theme.as_deref(),
    )?;
    if changed || first {
        eprintln!(
            "{} / {} / {} -> {}",
            palette.name,
            palette.flavour,
            palette.mode.name(),
            layout.output.display()
        );
    }
    Ok(())
}

pub fn apply_once(render: Render) -> Result<(), String> {
    render.source.validate()?;
    let layout = render.locations.layout()?;
    apply(
        &render,
        &layout,
        &mut Inputs::default(),
        &mut Cache::default(),
        true,
    )
}
