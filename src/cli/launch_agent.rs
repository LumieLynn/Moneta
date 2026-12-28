use super::Render;
use std::{env, ffi::OsStr, path::Path};

fn xml(value: &OsStr) -> Result<String, String> {
    let text = value.to_str().ok_or("LaunchAgent paths must use UTF-8")?;
    if text
        .chars()
        .any(|ch| ch < ' ' && !matches!(ch, '\n' | '\t' | '\r'))
    {
        return Err("invalid control character in LaunchAgent argument".into());
    }
    Ok(text
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;"))
}

pub fn plist(render: Render) -> Result<String, String> {
    render.source.validate()?;
    let mut args = vec![
        env::current_exe()
            .map_err(|e| e.to_string())?
            .into_os_string(),
    ];
    args.extend(render.into_watch_args()?);
    let mut environment = String::new();
    if let Some(root) = env::var_os("XDG_CONFIG_HOME").filter(|v| Path::new(v).is_absolute()) {
        environment = format!("<key>XDG_CONFIG_HOME</key><string>{}</string>", xml(&root)?);
    }
    let arguments = args
        .iter()
        .map(|arg| xml(arg).map(|s| format!("    <string>{s}</string>")))
        .collect::<Result<Vec<_>, _>>()?
        .join("\n");
    Ok(format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key><string>local.moneta.wallpaper</string>
  <key>ProgramArguments</key>
  <array>
{arguments}
  </array>
  <key>KeepAlive</key><true/>
  <key>EnvironmentVariables</key>
  <dict>
    <key>PATH</key><string>/opt/homebrew/bin:/usr/local/bin:/usr/bin:/bin</string>
    {environment}
  </dict>
</dict>
</plist>
"#
    ))
}
