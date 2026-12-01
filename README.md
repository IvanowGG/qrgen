<div align="center">

# ▣ qrgen

**QR codes for text, URLs, Wi-Fi logins and vCards: in the terminal, as PNG or SVG, one at a time or in bulk from a CSV.**

[![CI](https://github.com/IvanowGG/qrgen/actions/workflows/ci.yml/badge.svg)](https://github.com/IvanowGG/qrgen/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/IvanowGG/qrgen)](https://github.com/IvanowGG/qrgen/releases)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
![Rust](https://img.shields.io/badge/rust-1.88%2B-orange?logo=rust)

<img src="docs/screenshots/hero.png" alt="qrgen terminal output and PNG/SVG examples" width="760">

</div>

## Features

- **Payloads**
  - `text` — anything, or `-` for stdin
  - `url` — adds `https://` when missing and rejects malformed URLs
  - `wifi` — phones join the network by scanning (`WPA`/`WEP`/open, hidden networks, special characters escaped)
  - `vcard` — vCard 3.0 contact: name, phone, email, organisation, title, URL, address, note
- **Outputs**: terminal (Unicode half blocks, works on dark and light themes), **PNG**, **SVG** (compact paths, crisp edges)
- **Styling**: foreground/background colors (`#rgb`, `#rrggbb`, `#rrggbbaa`, `transparent`), module size, quiet zone
- **Error correction** `L` / `M` / `Q` / `H`; prints the chosen QR version and size
- **Batch mode**: one code per CSV row, mixed types, clear per-line errors
- **Decode**: `qrgen decode photo.jpg` reads codes back from PNG/JPEG images
- Every PNG produced in the test suite is **decoded again** with [rqrr](https://crates.io/crates/rqrr) to prove it scans

## Quick start

```bash
cargo install --git https://github.com/IvanowGG/qrgen
qrgen url github.com/IvanowGG                       # show it in the terminal
qrgen wifi --ssid "Home" --password "s3cret" -o wifi.png
```

## Installation

**Release binary**: download the archive for your platform from the
[releases page](https://github.com/IvanowGG/qrgen/releases) (`x86_64-unknown-linux-gnu`,
`x86_64-unknown-linux-musl`, `x86_64-apple-darwin`, `aarch64-apple-darwin`, `x86_64-pc-windows-msvc`):

```bash
curl -LO https://github.com/IvanowGG/qrgen/releases/download/v1.1.0/qrgen-v1.1.0-x86_64-unknown-linux-musl.tar.gz
tar xzf qrgen-v1.1.0-x86_64-unknown-linux-musl.tar.gz
sudo mv qrgen-v1.1.0-x86_64-unknown-linux-musl/qrgen /usr/local/bin/
```

On Windows, unzip `qrgen-v1.1.0-x86_64-pc-windows-msvc.zip` and add the folder to `PATH`.

**With cargo** (Rust 1.88+): `cargo install --git https://github.com/IvanowGG/qrgen`

**From source**: `git clone https://github.com/IvanowGG/qrgen && cd qrgen && cargo build --release`

## Usage

```bash
qrgen text "Hello there"                                    # terminal
qrgen url example.com/docs -o docs.png                      # PNG (format from the extension)
qrgen url example.com -o code.svg --fg '#1e3a8a' --bg transparent
qrgen wifi --ssid "Guest" --password "welcome" -e Q -s 12 -o guest.png
qrgen wifi --ssid "Cafe" --security nopass --hidden -o cafe.svg
qrgen vcard --name "Ada Lovelace" --phone +44123 --email ada@example.org -o ada.png
echo "from a pipe" | qrgen text - -o piped.png
qrgen text "light theme" --light-terminal                   # for terminals with a white background
qrgen batch codes.csv --out-dir qr/ --format svg            # one file per row
qrgen decode wifi.png screenshot.jpg                        # print what codes in images contain
qrgen decode --json *.png
```

### Batch CSV

| Column | Used by | Notes |
|--------|---------|-------|
| `file` | all | Output name without extension (required) |
| `type` | all | `text` (default), `url`, `wifi`, `vcard` |
| `value` | text, url | The text or link |
| `ssid`, `password`, `security`, `hidden` | wifi | `security`: `wpa` (default), `wep`, `nopass` |
| `name`, `phone`, `email`, `org`, `title`, `url`, `address`, `note` | vcard | `name` is required |

```csv
file,type,value,ssid,password,security,name,email,phone
homepage,url,example.com,,,,,,
guest-wifi,wifi,,Guest,welcome2026,wpa,,,
reception,vcard,,,,,Front Desk,desk@example.org,+1 555 0100
```

<img src="docs/screenshots/batch.png" alt="qrgen batch output" width="600">

## Options

| Option | Default | Description |
|--------|---------|-------------|
| `-o, --output <FILE>` | terminal | `.png`, `.svg` or `.txt` |
| `-f, --format <FMT>` | from extension | `png`, `svg`, `txt` (batch default: `png`) |
| `-e, --ec <LEVEL>` | `M` | Error correction `L` (7%), `M` (15%), `Q` (25%), `H` (30%) |
| `-s, --size <PX>` | `10` | Pixels per module (PNG/SVG) |
| `-m, --margin <N>` | `4` | Quiet zone in modules (the spec asks for 4) |
| `--fg <COLOR>` / `--bg <COLOR>` | `#000000` / `#ffffff` | `#rgb`, `#rrggbb`, `#rrggbbaa`, `black`, `white`, `transparent` |
| `--light-terminal` | off | Draw dark modules (for light terminal themes) |
| `--show` | off | Also print the encoded payload |
| `--color <WHEN>` | `auto` | Colored messages |

Keep enough contrast between `--fg` and `--bg` (dark on light scans best).

## How it works

```
payload.rs  text / url / wifi / vcard  ──►  string
render.rs   qrcode crate ─► Matrix (modules + quiet zone)
              ├─ to_terminal()  half blocks ▀ ▄ █ (two module rows per line)
              ├─ to_svg()       one <path>, horizontal runs merged
              └─ to_image()     image::RgbaImage → PNG
batch.rs    csv rows ─► payloads ─► files
```

```
src/
├── main.rs      # entry point, exit codes
├── cli.rs       # clap subcommands and shared style options
├── payload.rs   # payload formats and escaping
├── render.rs    # matrix, colors, terminal/SVG/PNG renderers
└── batch.rs     # CSV jobs
tests/cli.rs     # generates PNGs and decodes them with rqrr
```

## Development

```bash
cargo fmt --all --check
cargo clippy --all-targets -- -D warnings
cargo test
```

## Roadmap

- [ ] Logo in the center (with automatic `H` error correction)
- [ ] Rounded / dot module styles for SVG
- [ ] Geo, SMS and calendar-event payloads

## License

[MIT](LICENSE) © Ivailo Ivanov
