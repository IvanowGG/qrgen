//! Command-line interface.

use crate::batch;
use crate::payload::{self, Contact, Security};
use crate::render::{Ec, Matrix, parse_color};
use anyhow::{Context, Result, bail};
use clap::{Args, Parser, Subcommand, ValueEnum};
use colored::Colorize;
use std::io::{self, IsTerminal, Read, Write};
use std::path::{Path, PathBuf};

const EXAMPLES: &str = "\
Examples:
  qrgen text \"Hello there\"                          print a QR code in the terminal
  qrgen url github.com/IvanowGG -o repo.png          PNG (https:// is added)
  qrgen url example.com -o code.svg --fg '#1e3a8a' --bg transparent
  qrgen wifi --ssid \"Home\" --password 's3cret' -o wifi.png
  qrgen vcard --name \"Ada Lovelace\" --phone +44123 --email ada@example.org -o ada.svg
  echo \"from stdin\" | qrgen text - -e H --size 12 -o out.png
  qrgen batch codes.csv --out-dir qr/ --format svg   one file per CSV row
  qrgen decode photo.jpg                             read a QR code back from an image

The output format follows the -o extension (.png, .svg, .txt); without -o the code is printed.";

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum Format {
    Png,
    Svg,
    /// Unicode half blocks (also what the terminal shows)
    Txt,
}

/// QR code generator for text, URLs, Wi-Fi logins and vCards: terminal, PNG or SVG output.
#[derive(Debug, Parser)]
#[command(name = "qrgen", version, about, after_help = EXAMPLES)]
pub struct Cli {
    /// When to color messages
    #[arg(long, value_enum, default_value_t = ColorChoice::Auto, global = true)]
    pub color: ColorChoice,

    #[command(subcommand)]
    pub command: Command,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum ColorChoice {
    Auto,
    Always,
    Never,
}

#[derive(Debug, Args, Clone)]
pub struct Style {
    /// Write to this file (.png, .svg or .txt); prints to the terminal when omitted
    #[arg(short, long, global = true)]
    pub output: Option<PathBuf>,
    /// Output format (default: from the file extension)
    #[arg(short, long, value_enum, global = true)]
    pub format: Option<Format>,
    /// Error correction level
    #[arg(short = 'e', long = "ec", value_enum, default_value_t = Ec::M, global = true, ignore_case = true)]
    pub ec: Ec,
    /// Pixels per module for PNG/SVG
    #[arg(short, long, default_value_t = 10, global = true, value_parser = clap::value_parser!(u32).range(1..=100))]
    pub size: u32,
    /// Quiet zone around the code, in modules
    #[arg(short, long, default_value_t = 4, global = true, value_parser = clap::value_parser!(u32).range(0..=40))]
    pub margin: u32,
    /// Dark module color (#rgb, #rrggbb, #rrggbbaa, black, white)
    #[arg(long, default_value = "#000000", global = true)]
    pub fg: String,
    /// Light module color (or "transparent")
    #[arg(long, default_value = "#ffffff", global = true)]
    pub bg: String,
    /// Terminal output for light-background terminals (draws dark modules)
    #[arg(long, global = true)]
    pub light_terminal: bool,
    /// Also print the encoded text
    #[arg(long, global = true)]
    pub show: bool,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Any text (use - to read stdin)
    Text {
        text: String,
        #[command(flatten)]
        style: Style,
    },
    /// A link; https:// is added when no scheme is given
    Url {
        url: String,
        #[command(flatten)]
        style: Style,
    },
    /// Wi-Fi login that phones can join by scanning
    Wifi {
        #[arg(long)]
        ssid: String,
        #[arg(long)]
        password: Option<String>,
        #[arg(long, value_enum, default_value_t = Security::Wpa)]
        security: Security,
        /// The network does not broadcast its SSID
        #[arg(long)]
        hidden: bool,
        #[command(flatten)]
        style: Style,
    },
    /// Contact card (vCard 3.0)
    Vcard {
        #[arg(long)]
        name: String,
        #[arg(long)]
        phone: Option<String>,
        #[arg(long)]
        email: Option<String>,
        #[arg(long)]
        org: Option<String>,
        #[arg(long)]
        title: Option<String>,
        #[arg(long)]
        url: Option<String>,
        #[arg(long)]
        address: Option<String>,
        #[arg(long)]
        note: Option<String>,
        #[command(flatten)]
        style: Style,
    },
    /// Generate one file per row of a CSV (columns: file,type,value,ssid,password,security,name,...)
    Batch {
        /// CSV file (- for stdin)
        csv: PathBuf,
        /// Folder for the generated files
        #[arg(short = 'd', long, default_value = "qrcodes")]
        out_dir: PathBuf,
        #[command(flatten)]
        style: Style,
    },
    /// Read QR codes from PNG/JPEG images and print their content
    Decode {
        #[arg(required = true)]
        images: Vec<PathBuf>,
        /// JSON output: [{"file": ..., "codes": [...]}]
        #[arg(long)]
        json: bool,
    },
}

struct Colors {
    fg: [u8; 4],
    bg: [u8; 4],
}

fn colors(style: &Style) -> Result<Colors> {
    Ok(Colors {
        fg: parse_color(&style.fg)?,
        bg: parse_color(&style.bg)?,
    })
}

fn format_for(path: &Path, explicit: Option<Format>) -> Result<Format> {
    if let Some(f) = explicit {
        return Ok(f);
    }
    match path
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .as_deref()
    {
        Some("png") => Ok(Format::Png),
        Some("svg") => Ok(Format::Svg),
        Some("txt") => Ok(Format::Txt),
        _ => bail!(
            "cannot tell the format of {}; use .png/.svg/.txt or --format",
            path.display()
        ),
    }
}

fn write_file(m: &Matrix, path: &Path, format: Format, style: &Style, c: &Colors) -> Result<()> {
    match format {
        Format::Png => m.save_png(path, style.size, c.fg, c.bg),
        Format::Svg => std::fs::write(path, m.to_svg(style.size, c.fg, c.bg))
            .with_context(|| format!("cannot write {}", path.display())),
        Format::Txt => std::fs::write(path, m.to_terminal(!style.light_terminal))
            .with_context(|| format!("cannot write {}", path.display())),
    }
}

fn describe(m: &Matrix, bytes: usize) -> String {
    let inner = 17 + 4 * m.version as usize;
    format!(
        "version {} ({inner}×{inner}), error correction {:?}, {bytes} bytes",
        m.version, m.ec
    )
}

fn emit(data: &str, style: &Style) -> Result<i32> {
    let c = colors(style)?;
    let m = Matrix::encode(data, style.ec, style.margin as usize)?;
    let mut err = io::stderr();
    match &style.output {
        Some(path) => {
            let format = format_for(path, style.format)?;
            write_file(&m, path, format, style, &c)?;
            writeln!(
                err,
                "{} {}  {}",
                "saved".green().bold(),
                path.display(),
                describe(&m, data.len()).dimmed()
            )?;
        }
        None => {
            if matches!(style.format, Some(Format::Png | Format::Svg)) {
                bail!("PNG and SVG output need a file: add -o code.png");
            }
            let mut out = io::stdout().lock();
            write!(out, "{}", m.to_terminal(!style.light_terminal))?;
            if io::stdout().is_terminal() {
                writeln!(err, "{}", describe(&m, data.len()).dimmed())?;
            }
        }
    }
    if style.show {
        writeln!(err, "{}\n{data}", "encoded:".dimmed())?;
    }
    Ok(0)
}

fn read_stdin_if_dash(s: &str) -> Result<String> {
    if s == "-" {
        let mut buf = String::new();
        io::stdin().read_to_string(&mut buf)?;
        Ok(buf.trim_end_matches(['\r', '\n']).to_string())
    } else {
        Ok(s.to_string())
    }
}

fn setup_colors(choice: ColorChoice) {
    let enabled = match choice {
        ColorChoice::Always => true,
        ColorChoice::Never => false,
        ColorChoice::Auto => io::stderr().is_terminal() && std::env::var_os("NO_COLOR").is_none(),
    };
    colored::control::set_override(enabled);
}

pub fn run(cli: Cli) -> Result<i32> {
    setup_colors(cli.color);
    match cli.command {
        Command::Text { text, style } => emit(&payload::text(&read_stdin_if_dash(&text)?)?, &style),
        Command::Url { url, style } => emit(&payload::url(&read_stdin_if_dash(&url)?)?, &style),
        Command::Wifi {
            ssid,
            password,
            security,
            hidden,
            style,
        } => emit(
            &payload::wifi(&ssid, password.as_deref(), security, hidden)?,
            &style,
        ),
        Command::Vcard {
            name,
            phone,
            email,
            org,
            title,
            url,
            address,
            note,
            style,
        } => {
            let contact = Contact {
                name,
                phone,
                email,
                org,
                title,
                url,
                address,
                note,
            };
            emit(&payload::vcard(&contact)?, &style)
        }
        Command::Decode { images, json } => decode(&images, json),
        Command::Batch {
            csv,
            out_dir,
            style,
        } => batch_run(&csv, &out_dir, &style),
    }
}

fn decode(images: &[PathBuf], json: bool) -> Result<i32> {
    #[derive(serde::Serialize)]
    struct J {
        file: String,
        codes: Vec<String>,
    }
    let mut results = Vec::new();
    let mut empty = 0;
    for path in images {
        let codes = crate::decode::decode_file(path)?;
        if codes.is_empty() {
            empty += 1;
        }
        results.push(J {
            file: path.display().to_string(),
            codes,
        });
    }
    let mut out = io::stdout().lock();
    if json {
        writeln!(out, "{}", serde_json::to_string_pretty(&results)?)?;
    } else {
        for r in &results {
            if results.len() > 1 {
                writeln!(out, "{}", format!("{}:", r.file).bold())?;
            }
            if r.codes.is_empty() {
                writeln!(
                    io::stderr(),
                    "{} no QR code found in {}",
                    "warning:".yellow().bold(),
                    r.file
                )?;
            }
            for c in &r.codes {
                writeln!(out, "{c}")?;
            }
        }
    }
    Ok(if empty == 0 { 0 } else { 1 })
}

fn batch_run(csv: &Path, out_dir: &Path, style: &Style) -> Result<i32> {
    let c = colors(style)?;
    let format = style.format.unwrap_or(Format::Png);
    let jobs = if csv == Path::new("-") {
        batch::read_jobs(io::stdin().lock())?
    } else {
        let f =
            std::fs::File::open(csv).with_context(|| format!("cannot open {}", csv.display()))?;
        batch::read_jobs(f)?
    };
    if jobs.is_empty() {
        bail!("{} has no rows", csv.display());
    }
    std::fs::create_dir_all(out_dir)
        .with_context(|| format!("cannot create {}", out_dir.display()))?;
    let ext = match format {
        Format::Png => "png",
        Format::Svg => "svg",
        Format::Txt => "txt",
    };
    let mut out = io::stdout().lock();
    let mut failed = 0;
    for job in &jobs {
        let path = out_dir.join(format!("{}.{ext}", job.file));
        let result = Matrix::encode(&job.data, style.ec, style.margin as usize)
            .and_then(|m| write_file(&m, &path, format, style, &c).map(|_| m));
        match result {
            Ok(m) => writeln!(
                out,
                "  {} {}  {}",
                "✓".green(),
                path.display(),
                format!("v{} · {} bytes", m.version, job.data.len()).dimmed()
            )?,
            Err(e) => {
                failed += 1;
                writeln!(
                    out,
                    "  {} {}  {}",
                    "✗".red(),
                    path.display(),
                    format!("{e:#}").red()
                )?;
            }
        }
    }
    writeln!(
        out,
        "{} {} of {} codes in {}",
        "Generated".bold(),
        jobs.len() - failed,
        jobs.len(),
        out_dir.display()
    )?;
    Ok(if failed == 0 { 0 } else { 1 })
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::CommandFactory;

    #[test]
    fn cli_is_valid() {
        Cli::command().debug_assert();
    }

    #[test]
    fn formats_from_extension() {
        assert_eq!(format_for(Path::new("a.PNG"), None).unwrap(), Format::Png);
        assert_eq!(format_for(Path::new("a.svg"), None).unwrap(), Format::Svg);
        assert_eq!(
            format_for(Path::new("a"), Some(Format::Txt)).unwrap(),
            Format::Txt
        );
        assert!(format_for(Path::new("a.jpg"), None).is_err());
    }

    #[test]
    fn describes_versions() {
        let m = Matrix::encode("hi", Ec::Q, 4).unwrap();
        assert_eq!(
            describe(&m, 2),
            "version 1 (21×21), error correction Q, 2 bytes"
        );
    }
}
