use assert_cmd::Command;
use predicates::prelude::*;
use std::fs;
use std::path::Path;

fn qrgen() -> Command {
    Command::cargo_bin("qrgen").unwrap()
}

/// Decodes the single QR code in a PNG file.
fn decode(path: &Path) -> String {
    let img = image::open(path).unwrap().to_luma8();
    let mut prepared = rqrr::PreparedImage::prepare(img);
    let grids = prepared.detect_grids();
    assert_eq!(grids.len(), 1, "expected one QR code in {}", path.display());
    grids[0].decode().unwrap().1
}

#[test]
fn help_shows_examples() {
    qrgen()
        .arg("--help")
        .assert()
        .success()
        .stdout(predicate::str::contains("Examples:"))
        .stdout(predicate::str::contains("wifi"));
}

#[test]
fn text_png_round_trips() {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("hello.png");
    qrgen()
        .args(["text", "Hello, QR! ünïcode ✓", "-o"])
        .arg(&out)
        .assert()
        .success()
        .stderr(predicate::str::contains("saved"));
    assert_eq!(decode(&out), "Hello, QR! ünïcode ✓");
}

#[test]
fn url_gets_scheme_and_custom_colors() {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("url.png");
    qrgen()
        .args([
            "url",
            "example.com/docs?x=1",
            "--fg",
            "#1e3a8a",
            "--bg",
            "#fef9c3",
            "-e",
            "H",
            "-s",
            "6",
            "-o",
        ])
        .arg(&out)
        .assert()
        .success();
    assert_eq!(decode(&out), "https://example.com/docs?x=1");
    let img = image::open(&out).unwrap().to_rgba8();
    assert_eq!(img.get_pixel(0, 0).0, [0xfe, 0xf9, 0xc3, 255]);
    assert_eq!(img.width() % 6, 0);
}

#[test]
fn wifi_and_vcard_payloads() {
    let dir = tempfile::tempdir().unwrap();
    let wifi = dir.path().join("wifi.png");
    qrgen()
        .args([
            "wifi",
            "--ssid",
            "Home;Net",
            "--password",
            "pa:ss",
            "--hidden",
            "-o",
        ])
        .arg(&wifi)
        .assert()
        .success();
    assert_eq!(decode(&wifi), r"WIFI:T:WPA;S:Home\;Net;P:pa\:ss;H:true;;");

    let card = dir.path().join("card.png");
    qrgen()
        .args([
            "vcard",
            "--name",
            "Ada Lovelace",
            "--email",
            "ada@example.org",
            "--org",
            "Engines",
            "-o",
        ])
        .arg(&card)
        .assert()
        .success();
    let text = decode(&card);
    assert!(text.starts_with("BEGIN:VCARD"));
    assert!(text.contains("FN:Ada Lovelace"));
    assert!(text.contains("EMAIL:ada@example.org"));
}

#[test]
fn svg_output() {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("code.svg");
    qrgen()
        .args(["text", "svg please", "--bg", "transparent", "-m", "2", "-o"])
        .arg(&out)
        .assert()
        .success();
    let svg = fs::read_to_string(&out).unwrap();
    assert!(svg.contains("<svg"));
    assert!(svg.contains(r#"viewBox="0 0 25 25""#));
    assert!(!svg.contains("<rect"), "transparent background has no rect");
}

#[test]
fn terminal_output_and_stdin() {
    qrgen()
        .args(["text", "-"])
        .write_stdin("from stdin\n")
        .assert()
        .success()
        .stdout(predicate::str::contains("█"))
        .stdout(predicate::str::contains("▀").or(predicate::str::contains("▄")));
}

#[test]
fn batch_from_csv() {
    let dir = tempfile::tempdir().unwrap();
    let csv = dir.path().join("codes.csv");
    fs::write(
        &csv,
        "file,type,value,ssid,password,name\n\
         site,url,example.com,,,\n\
         guest,wifi,,Guest,secret123,\n\
         me,vcard,,,,Grace Hopper\n",
    )
    .unwrap();
    let out_dir = dir.path().join("out");
    qrgen()
        .arg("batch")
        .arg(&csv)
        .arg("-d")
        .arg(&out_dir)
        .assert()
        .success()
        .stdout(predicate::str::contains("Generated 3 of 3 codes"));
    assert_eq!(decode(&out_dir.join("site.png")), "https://example.com");
    assert_eq!(
        decode(&out_dir.join("guest.png")),
        "WIFI:T:WPA;S:Guest;P:secret123;;"
    );
    assert!(decode(&out_dir.join("me.png")).contains("FN:Grace Hopper"));
}

#[test]
fn batch_reports_bad_rows() {
    let dir = tempfile::tempdir().unwrap();
    let csv = dir.path().join("bad.csv");
    fs::write(&csv, "file,type,value\nok,text,hi\nnope,wifi,\n").unwrap();
    qrgen()
        .arg("batch")
        .arg(&csv)
        .arg("-d")
        .arg(dir.path().join("o"))
        .assert()
        .code(2)
        .stderr(predicate::str::contains("CSV line 3"))
        .stderr(predicate::str::contains("SSID"));
}

#[test]
fn errors() {
    qrgen()
        .args(["url", "not a url"])
        .assert()
        .code(2)
        .stderr(predicate::str::contains("invalid URL"));
    qrgen()
        .args(["wifi", "--ssid", "x"])
        .assert()
        .code(2)
        .stderr(predicate::str::contains("password is required"));
    qrgen()
        .args(["text", "x", "--fg", "blueish"])
        .assert()
        .code(2)
        .stderr(predicate::str::contains("invalid color"));
    qrgen()
        .args(["text", "x", "-o", "out.jpg"])
        .assert()
        .code(2)
        .stderr(predicate::str::contains("cannot tell the format"));
    let big = "x".repeat(4000);
    qrgen()
        .args(["text", &big, "-e", "H"])
        .assert()
        .code(2)
        .stderr(predicate::str::contains("cannot encode"));
}

#[test]
fn decode_command_reads_codes_back() {
    let dir = tempfile::tempdir().unwrap();
    let png = dir.path().join("wifi.png");
    qrgen()
        .args(["wifi", "--ssid", "Lab", "--password", "p4ss", "-o"])
        .arg(&png)
        .assert()
        .success();
    qrgen()
        .arg("decode")
        .arg(&png)
        .assert()
        .success()
        .stdout("WIFI:T:WPA;S:Lab;P:p4ss;;\n");
    let blank = dir.path().join("blank.png");
    image::RgbaImage::from_pixel(40, 40, image::Rgba([255, 255, 255, 255]))
        .save(&blank)
        .unwrap();
    let out = qrgen()
        .args(["decode", "--json"])
        .arg(&png)
        .arg(&blank)
        .assert()
        .code(1)
        .get_output()
        .stdout
        .clone();
    let v: serde_json::Value = serde_json::from_slice(&out).unwrap();
    assert_eq!(v[0]["codes"][0], "WIFI:T:WPA;S:Lab;P:p4ss;;");
    assert!(v[1]["codes"].as_array().unwrap().is_empty());
}
