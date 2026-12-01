# Changelog

All notable changes to this project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [1.1.0] - 2026-12-01

### Added

- `qrgen decode <images>...` reads QR codes back from PNG/JPEG files (`--json` for scripts).

## [1.0.0] - 2026-12-01

### Added

- `text`, `url`, `wifi` and `vcard` payloads with validation and escaping.
- Terminal, PNG and SVG output with colors, transparent backgrounds, module size and quiet zone.
- Error correction levels L/M/Q/H.
- `batch` command generating one code per CSV row.
- Release binaries for Linux (gnu, musl), macOS (x86_64, arm64) and Windows.

[Unreleased]: https://github.com/IvanowGG/qrgen/compare/v1.1.0...HEAD
[1.1.0]: https://github.com/IvanowGG/qrgen/compare/v1.0.0...v1.1.0
[1.0.0]: https://github.com/IvanowGG/qrgen/releases/tag/v1.0.0
