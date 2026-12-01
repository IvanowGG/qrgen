//! Generating many codes from a CSV file.

use crate::payload::{self, Contact, Security};
use anyhow::{Context, Result, bail};
use serde::Deserialize;
use std::io::Read;

/// One CSV row. `file` and `type` select the output; the other columns depend on the type:
/// text/url → `value`; wifi → `ssid,password,security,hidden`; vcard → `name,phone,email,org,title,url,address,note`.
#[derive(Debug, Deserialize, Default)]
pub struct Row {
    pub file: String,
    #[serde(rename = "type", default)]
    pub kind: Option<String>,
    #[serde(default)]
    pub value: Option<String>,
    #[serde(default)]
    pub ssid: Option<String>,
    #[serde(default)]
    pub password: Option<String>,
    #[serde(default)]
    pub security: Option<Security>,
    #[serde(default)]
    pub hidden: Option<bool>,
    #[serde(flatten)]
    pub contact: Option<Contact>,
}

/// A parsed job: output file stem and the payload text.
#[derive(Debug, PartialEq)]
pub struct Job {
    pub file: String,
    pub data: String,
}

fn safe_stem(name: &str) -> Result<String> {
    let name = name.trim();
    if name.is_empty() {
        bail!("empty file name");
    }
    if name.contains(['/', '\\']) || name == "." || name == ".." {
        bail!("file name '{name}' must not contain path separators");
    }
    // Drop a known extension: the output format decides it.
    let stem = [".png", ".svg"]
        .iter()
        .find_map(|ext| name.strip_suffix(ext))
        .unwrap_or(name);
    Ok(stem.to_string())
}

pub fn row_to_job(row: Row) -> Result<Job> {
    let file = safe_stem(&row.file)?;
    let kind = row.kind.as_deref().unwrap_or("text").trim().to_lowercase();
    let value = row.value.unwrap_or_default();
    let data = match kind.as_str() {
        "" | "text" => payload::text(&value)?,
        "url" => payload::url(&value)?,
        "wifi" => payload::wifi(
            row.ssid.as_deref().unwrap_or(""),
            row.password.as_deref(),
            row.security.unwrap_or_default(),
            row.hidden.unwrap_or(false),
        )?,
        "vcard" => payload::vcard(&row.contact.unwrap_or_default())?,
        other => bail!("unknown type '{other}' (use text, url, wifi or vcard)"),
    };
    Ok(Job { file, data })
}

/// Reads all rows; errors carry the CSV line number.
pub fn read_jobs(reader: impl Read) -> Result<Vec<Job>> {
    let mut rdr = csv::ReaderBuilder::new()
        .trim(csv::Trim::All)
        .flexible(true)
        .from_reader(reader);
    let headers = rdr.headers().context("cannot read the CSV header")?.clone();
    if !headers.iter().any(|h| h == "file") {
        bail!("the CSV needs a 'file' column (and usually 'type' and 'value')");
    }
    let mut jobs = Vec::new();
    for (i, record) in rdr.records().enumerate() {
        let line = i + 2;
        let record = record.with_context(|| format!("CSV line {line}"))?;
        let row: Row = record
            .deserialize(Some(&headers))
            .with_context(|| format!("CSV line {line}"))?;
        jobs.push(row_to_job(row).with_context(|| format!("CSV line {line}"))?);
    }
    Ok(jobs)
}

#[cfg(test)]
mod tests {
    use super::*;

    const CSV: &str = "file,type,value,ssid,password,security,name,email\n\
        site,url,example.com,,,,,\n\
        note.png,,just text,,,,,\n\
        guest,wifi,,Guest Net,s3cret,wpa,,\n\
        ada,vcard,,,,,Ada Lovelace,ada@example.org\n";

    #[test]
    fn reads_all_types() {
        let jobs = read_jobs(CSV.as_bytes()).unwrap();
        assert_eq!(jobs.len(), 4);
        assert_eq!(
            jobs[0],
            Job {
                file: "site".into(),
                data: "https://example.com".into()
            }
        );
        assert_eq!(jobs[1].file, "note");
        assert_eq!(jobs[1].data, "just text");
        assert_eq!(jobs[2].data, "WIFI:T:WPA;S:Guest Net;P:s3cret;;");
        assert!(jobs[3].data.contains("EMAIL:ada@example.org"));
    }

    #[test]
    fn reports_line_numbers() {
        let err = read_jobs("file,type,value\nok,text,hi\nbad,qr,x\n".as_bytes()).unwrap_err();
        let msg = format!("{err:#}");
        assert!(msg.contains("CSV line 3"), "{msg}");
        assert!(msg.contains("unknown type 'qr'"));
        assert!(read_jobs("name,value\nx,y\n".as_bytes()).is_err());
        assert!(read_jobs("file,value\n../evil,y\n".as_bytes()).is_err());
    }
}
