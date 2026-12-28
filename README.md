# Moneta

Moneta is a command-line wallpaper colour generator for macOS and Linux. Much like what caelestia-dots does on Linux, Moneta creates Caelestia palettes, renders UTF-8 templates, and writes terminal OSC sequences. The CLI installs as a single executable.

## Install

Build from the repository root with Rust 1.89 or newer. On macOS, install the Xcode Command Line Tools for the system SDK.

```sh
cargo install --path . --locked
moneta --version
```

## Quick start

Run `moneta apply` to generate files once. Run `moneta watch` to generate them immediately and keep them up to date in the background. Both commands use your desktop wallpaper and follow the system appearance by default.

```sh
moneta wallpaper
moneta appearance
moneta paths
moneta watch
moneta watch status
```

The launcher prints the process ID, output directory, and log path after the first successful render. You can close the terminal. Stop the watcher with `moneta watch stop`.

For built-in macOS wallpapers and **Your Photos** shuffle, use plain `moneta watch`. It reads local files and follows the system appearance without Screen Recording, camera or microphone access. Only `--live` requests Screen Recording. Run `moneta wallpaper` to see the file that supplies the colours.

## Files

| Default path | Purpose |
| --- | --- |
| `~/.config/moneta/templates/` | Template root, read recursively |
| `~/.local/state/moneta/scheme.json` | Palette name, flavour, mode, and colour roles |
| `~/.local/state/moneta/sequences.txt` | Terminal OSC escape sequences |
| `~/.local/state/moneta/<relative path>` | Rendered template with its original filename and subdirectories |
| `~/.local/state/moneta/.watch/watch.log` | Background watcher diagnostics |

Absolute `XDG_CONFIG_HOME` and `XDG_STATE_HOME` values override `~/.config` and `~/.local/state` respectively. Run `moneta paths` to see the resolved paths and template destinations from any working directory. A missing default template directory is fine. Moneta still writes the palette and terminal sequences.

## Templates

Every regular file in the template tree is a template. For example, run these commands from the repository root to install the Kitty example and create a CSS theme.

```sh
templates="${XDG_CONFIG_HOME:-$HOME/.config}/moneta/templates"
mkdir -p "$templates/web"
cp example-template/kitty.conf "$templates/kitty.conf"
cat > "$templates/web/theme.css" <<'CSS'
:root {
  --accent: #{{ primary.hex }};
  --background: {{ surface.rgb }};
  --text: #{{ onSurface.hex }};
  color-scheme: {{ mode }};
}
CSS
moneta paths
moneta apply
```

The default outputs are `~/.local/state/moneta/kitty.conf` and `~/.local/state/moneta/web/theme.css`. Use the absolute Kitty output path printed by `moneta paths` as the argument to `include` in your main Kitty configuration. Each application controls when it reloads its files.

Moneta follows symlinks to regular files and skips symlinked subdirectories. It reserves `scheme.json`, `sequences.txt`, and `.watch/` at the output root. Removing a template leaves its last rendered file in place.

### Ghostty

Install the example from the repository root. A running watcher picks up the template automatically. For a one-time render, run `moneta apply`.

```sh
templates="${XDG_CONFIG_HOME:-$HOME/.config}/moneta/templates"
mkdir -p "$templates"
cp example-template/ghostty.conf "$templates/ghostty.conf"
printf 'config-file = "%s/moneta/ghostty.conf"\n' "${XDG_STATE_HOME:-$HOME/.local/state}"
```

Paste the printed line into your main Ghostty configuration. For a custom output directory, use the absolute path shown by `moneta paths --output DIR`. Ghostty loads `config-file` after the main configuration, so Moneta's colours take precedence. To keep your own colour overrides, use `theme` with the same absolute path instead.

Reload Ghostty with `Cmd+Shift+,` on macOS or `Ctrl+Shift+,` on Linux after the generated colours change.

### Expressions

| Expression | Result |
| --- | --- |
| `#{{ primary.hex }}` | Six hexadecimal RGB digits with a leading `#` supplied by the template |
| `{{ surface.rgb }}` | `rgb(r,g,b)` |
| `{{ term1.red }}` | Decimal red channel |
| `{{ mode }}` | `dark` or `light` |
| `{{ iconTheme }}` | `Papirus-Dark` or `Papirus-Light`, overridable with `--icon-theme` |
| `{{ mode ? dark=primary.hex \| secondary.hex }}` | Primary in dark mode, secondary otherwise |

The last branch of a conditional is the fallback. Unknown expressions are preserved. Supported colour formats are `hex`, `hexalpha`, `rgb`, `rgbalpha`, `red`, `green`, `blue`, `hsl`, `hue`, `saturation`, and `lightness`. Run `moneta palette` to see every role.

### Custom directories and mappings

```sh
moneta paths --templates ./templates --output ./preview
moneta apply --templates ./templates --output ./preview --seed '#2962ff'
```

Use `--templates DIR` to select a template tree and `--output DIR` to select the output root. Keep these directories separate. To send individual outputs to other applications, pass an explicit Caelestia JSON mapping file with `--templates`.

```json
[
  { "from": "templates/web/theme.css", "to": ".config/example/theme.css" },
  { "from": "templates/kitty.conf", "to": "~/.config/kitty/colours.conf" }
]
```

Relative `from` paths start at the mapping file's directory. Relative `to` paths start at your home directory. Both fields accept absolute paths and `~/`. The mapping determines each template destination. The palette, OSC file, and watcher state still use the output root.

For older setups, pass `--templates ./templates.json --output ./generated` to use a repository-local mapping and output directory.

## Colours and appearance

```sh
moneta list
moneta palette --image wallpaper.png --mode auto
moneta apply --flavour expressive --style dynamic-hard --mode system
moneta apply --preset catppuccin/mocha/dark
moneta apply --scheme-file ./colours.txt --mode light
```

Choose one input from `--image`, `--seed`, `--preset`, `--scheme-file`, or `--live` (macOS only). Omit the input option to read the desktop wallpaper file.

- `--mode system` follows the macOS or GNOME appearance and falls back to `auto` when unavailable. This is the default for dynamic palettes.
- `--mode auto` chooses a mode from the image or seed brightness. Use `--mode light` or `--mode dark` to fix it.
- `--style dynamic-black` always uses dark mode. Other styles are `dynamic` and `dynamic-hard`.
- `--flavour auto` selects neutral, content, or tonalspot based on colourfulness. Run `moneta list` for all flavours and presets.

If you select **Auto** in **System Settings → Appearance** on macOS, use `moneta watch --mode system` or simply `moneta watch`. Moneta observes the effective AppKit appearance, including temporary Dark Mode overrides in Control Center. Run `moneta appearance` to see which mode is active now. To follow appearance changes with a fixed colour, run `moneta watch --seed 2962ff`.

Presets include their own mode. A custom scheme file contains one role and six-digit RGB value per line, such as `primary 2962ff`. Supply all 95 reference roles. Use `//` for comments. The default mode for a custom file is dark.

Moneta also provides the Material `shadow` role for templates and integrations such as the Caelestia VS Code theme. It defaults to `000000` in both modes, bringing built-in palettes to 96 roles. A custom scheme can override it with a line such as `shadow 121212`.

### Terminal colours

The OSC file sets the foreground, background, cursor, selection, and palette indices 0 through 18. Apply it in a compatible terminal with

```sh
cat "${XDG_STATE_HOME:-$HOME/.local/state}/moneta/sequences.txt"
```

## Background watching

Each output directory supports one watcher. Use the same `--output` path for all three commands when running a separate instance.

```sh
moneta watch --image ./wallpaper.png --output ./preview
moneta watch status --output ./preview
moneta watch stop --output ./preview
```

The launcher resolves relative paths before detaching. If the first render fails, the command exits with an error. Later input errors leave the last successful output in place. The watcher retries on the next input event. Stop and start the watcher to change its options. To see diagnostics directly, run `moneta watch --foreground` and press Ctrl-C to exit.

The watcher blocks on macOS desktop notifications and GCD file events or Linux inotify events. It follows atomic replacements and watches the nearest existing ancestor when a file disappears. Template edits reuse the palette. An appearance change reuses the image analysis when the selected frame stays the same. Moneta stages all changes before replacing individual files atomically and attempts to restore earlier files if a later replacement fails.

### Desktop and media support

On macOS, Moneta reads the primary display's wallpaper file or resolves a local asset through Wallpaper settings. The watcher follows selection, appearance, display and download events.

- **Built-in wallpapers.** Moneta uses local artwork for Tahoe, Sequoia, Sonoma, Ventura, Monterey and Macintosh. When available, light and dark artwork follows the appearance selected in Wallpaper settings. Automatic mode follows macOS. Macintosh provides a single static preview, so its animation and colour effects share one palette. For `.madesktop` descriptors, Moneta resolves the associated preview.
- **Aerials.** Moneta looks up the selected scene in Apple's local catalog and chooses the variant matching appearance and display orientation. It prefers a local preview. If only the movie is available, it reads one frame from the file. The palette follows scene and variant changes.
- **Photos.** A single selection uses the local original. For **Your Photos → Shuffle**, macOS can report only the collection. Moneta then watches file events on the originals listed in WallpaperAgent's local catalog. It infers the displayed photo from the read followed by a prefetch, and samples the matching Photos preview to avoid triggering another change. The preview may yield slightly different colours from the original.

Shuffle detection depends on local originals, previews and filesystem access times. Other apps opening the same originals can affect the selection. If the catalog is unavailable, open **System Settings → Wallpaper** to refresh it. For a fixed input, use `moneta watch --image PATH`.

For dynamic HEIC and HEIF files, Moneta reads Apple's desktop metadata. Light and dark variants follow system appearance. Time-based wallpapers use local time and a one-shot timer for the next transition. The watcher recalculates the selection after wake, clock, and time zone changes. Solar wallpapers use their light and dark fallback indices when available. These rules also apply to `--image`. The `--mode` option controls the generated palette independently of the wallpaper frame.

On Linux, Moneta reads the Caelestia wallpaper path from `${XDG_STATE_HOME:-$HOME/.local/state}/caelestia/wallpaper/path.txt` or queries GNOME using `gsettings`. On other desktops, use `moneta watch --image /path/to/current.png` and replace that file when the wallpaper changes.

Both platforms use the Rust crates `png` and `zune-jpeg` to feed non-interlaced still PNGs and ordinary JPEGs to the colour engine in rows at full resolution. The watcher caches the resulting colour analysis. Progressive JPEGs may require extra memory for coefficients. JPEG rounding can produce different palettes from earlier macOS releases that used ImageIO.

For other formats, including interlaced PNGs and animations, macOS uses ImageIO and Linux uses the `image` crate with PNG, JPEG, GIF, WebP and BMP support. Both platforms sample animated images. On macOS, AVFoundation can extract a still from a local `.mov`, `.mp4` or `.m4v` file with a supported codec.

### Optional window capture on macOS

On macOS 12.3 or later, `--live` explicitly requests capture of a shareable system wallpaper window on the primary display. Availability depends on how macOS renders the selected wallpaper. Some built-in landscapes and dynamic wallpapers work only through the default file-based input.

Run `moneta palette --live` from an interactive terminal to request Screen Recording permission. Allow the requesting program in **System Settings → Privacy & Security → Screen & System Audio Recording** (called **Screen Recording** on some releases). Restart the terminal if prompted and rerun the command to check the palette. File-based inputs need no screen capture permission.

To switch an existing background watcher to live input, run

```sh
moneta watch stop
moneta watch --live
moneta watch status
```

`moneta apply --live` renders once. Both commands use the usual templates and output directory, including `~/.local/state/moneta/scheme.json` and `~/.local/state/moneta/sequences.txt` by default.

ScreenCaptureKit delivers updates for a single system wallpaper window. Moneta keeps downscaled frames in memory, limits delivery to one frame per second, and skips small changes relative to the last accepted frame. It rechecks the window after Space, display, wallpaper settings, and wake events. If macOS exposes no matching window, Moneta reports an error. Third-party wallpaper windows are outside the capture filter. Live colours can differ from file colours because the desktop scales, crops, and colour-manages the image.

### Start at login on macOS

Install the binary at a stable path. Stop any manually started watcher for the same output directory first. Generate and load a LaunchAgent for your desktop user.

```sh
moneta watch stop
mkdir -p "$HOME/Library/LaunchAgents"
agent="$HOME/Library/LaunchAgents/local.moneta.wallpaper.plist"
moneta launch-agent --mode system > "$agent"
plutil -lint "$agent"
launchctl bootstrap "gui/$(id -u)" "$agent"
```

The generated plist runs `watch --foreground` under launchd supervision. To stop a login agent or replace its configuration, unload it first. Regenerate the plist after moving the executable, changing options, or upgrading from an older plist that runs `watch` without `--foreground`.

For a live watcher, generate the plist with `moneta launch-agent --live --mode system`. The login agent requires Screen Recording access in its own launch context. Permission granted to a terminal may apply only to that terminal.

```sh
launchctl bootout "gui/$(id -u)/local.moneta.wallpaper"
```

## Development

The Cargo workspace contains the `moneta` CLI and the dependency-free `moneta-colours` library. The library implements pixel quantisation, seed scoring, CAM16/HCT, Material tonal palettes, Caelestia role generation, and presets.

| Directory | Responsibility |
| --- | --- |
| `src/cli/` | Command parsing, dispatch and LaunchAgent generation |
| `src/desktop/` | Wallpaper selection, appearance and input events on macOS and Linux |
| `src/media/` | Streaming PNG and JPEG decoding, platform decoders and animation sampling |
| `src/render/` | Template discovery, expansion, output formats and atomic file replacement |
| `src/watch/` | Background process management and the event loop |
| `native/` | Objective-C implementations of the macOS bindings in `src/native.rs` |
| `crates/moneta-colours/` | Colour engine, embedded presets and library tests |

The CLI integration tests in `tests/` run the executable with temporary home directories. Decoder tests live in `tests/unit/media.rs` and macOS unit tests in `tests/unit/macos/`. The reference palette and wallpaper property lists live in `tests/fixtures/`.

```sh
cargo build --release --locked
cargo test --workspace --locked
cargo test -p moneta --test watch --locked
cargo test -p moneta-colours --locked
```

The executable is `target/release/moneta`. For Intel macOS, install the target and use `cargo build --release --locked --target x86_64-apple-darwin`. Cross-compiling to Linux requires the corresponding target standard library and linker.

### Using the colour library

Add `moneta-colours` as a path dependency pointing to `crates/moneta-colours`. Pass decoded RGBA pixels or create a seed with `Analysis::seed(parse_colour("#2962ff")?)`. Packed colours use `0xAARRGGBB`.

```rust
use moneta_colours::{Analysis, Palette, parse_colour};

fn main() -> Result<(), String> {
    let image = Analysis::analyse_rgba(&[[41, 98, 255, 255]])?;
    let palette = Palette::dynamic("dynamic", image.flavour(), image.mode(), image.seed)?;
    println!("#{:06x}", palette.colours["primary"] & 0xffffff);

    let seed = Analysis::seed(parse_colour("#2962ff")?);
    assert_eq!(image.seed, seed.seed);
    Ok(())
}
```

## Compatibility and licence

The compatibility references are `caelestia-dots/lib` at `4b30efa` and `m3colours` at `f38b918`. Static presets, template behaviour, terminal sequences, and palette extension rules are derived from Caelestia. Moneta is licensed under GPL-3.0-only. See [LICENSE](LICENSE).
