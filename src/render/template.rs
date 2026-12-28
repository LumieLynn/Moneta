// Template expressions follow caelestia-dots/lib's Theme::render, GPL-3.0-only.

use moneta_colours::{Mode, Palette, channels};

fn hsl(r: u8, g: u8, b: u8) -> (u32, u32, u32) {
    let (r, g, b) = (
        f64::from(r) / 255.,
        f64::from(g) / 255.,
        f64::from(b) / 255.,
    );
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let delta = max - min;
    let light = (max + min) / 2.;
    let qt_percent = |channel: f64| ((channel * 65535.).round() * 100. / 65535.).round() as u32;
    if delta == 0. {
        return (0, 0, qt_percent(light));
    }
    let saturation = if light < 0.5 {
        delta / (max + min)
    } else {
        delta / (2. - max - min)
    };
    let sector = if max == r {
        (g - b) / delta
    } else if max == g {
        2. + (b - r) / delta
    } else {
        4. + (r - g) / delta
    };
    (
        (sector.mul_add(60., 0.).rem_euclid(360.) * 100.).round() as u32 / 100,
        qt_percent(saturation),
        qt_percent(light),
    )
}

fn format_colour(value: u32, form: &str) -> Option<String> {
    let (r, g, b, a) = channels(value);
    let result = match form {
        "hex" => format!("{r:02x}{g:02x}{b:02x}"),
        "hexalpha" => format!("{r:02x}{g:02x}{b:02x}{a:02x}"),
        "rgb" => format!("rgb({r},{g},{b})"),
        "rgbalpha" => format!("rgba({r},{g},{b},{a})"),
        "red" => r.to_string(),
        "green" => g.to_string(),
        "blue" => b.to_string(),
        "hsl" | "hue" | "saturation" | "lightness" => {
            let (h, s, l) = hsl(r, g, b);
            match form {
                "hue" => h.to_string(),
                "saturation" => s.to_string(),
                "lightness" => l.to_string(),
                _ => format!("hsl({h},{s}%,{l}%)"),
            }
        }
        _ => return None,
    };
    Some(result)
}

fn resolve(field: &str, palette: &Palette, icon_theme: &str) -> Option<String> {
    match field.trim() {
        "mode" => Some(palette.mode.name().into()),
        "iconTheme" => Some(icon_theme.into()),
        field => {
            let (role, form) = field.split_once('.')?;
            format_colour(*palette.colours.get(role)?, form)
        }
    }
}

fn expression(field: &str, palette: &Palette, icon_theme: &str) -> Option<String> {
    let value = |field: &str| resolve(field, palette, icon_theme);
    let Some((subject, arms)) = field.split_once('?') else {
        return value(field);
    };
    let subject = value(subject)?;
    for arm in arms.split(" | ").map(str::trim) {
        let selected = match arm.split_once('=') {
            Some((key, branch)) if key.trim() == subject => branch.trim(),
            Some(_) => continue,
            None => arm,
        };
        return Some(value(selected).unwrap_or_else(|| selected.into()));
    }
    Some(String::new())
}

pub fn render(source: &str, palette: &Palette, icon_theme: Option<&str>) -> String {
    let icons = icon_theme.unwrap_or(match palette.mode {
        Mode::Dark => "Papirus-Dark",
        Mode::Light => "Papirus-Light",
    });
    let mut result = String::with_capacity(source.len());
    let mut rest = source;
    while let Some(open) = rest.find("{{") {
        result.push_str(&rest[..open]);
        rest = &rest[open..];
        let tail = &rest[2..];
        let end = tail.find("}}");
        let invalid = tail
            .find(['\n', '\r'])
            .into_iter()
            .chain(tail.find("{{"))
            .min();
        if let Some(end) = end.filter(|&end| invalid.is_none_or(|invalid| end < invalid)) {
            if let Some(value) = expression(tail[..end].trim(), palette, icons) {
                result.push_str(&value);
            } else {
                result.push_str(&rest[..end + 4]);
            }
            rest = &tail[end + 2..];
        } else {
            result.push_str("{{");
            rest = tail;
        }
    }
    result.push_str(rest);
    result
}
