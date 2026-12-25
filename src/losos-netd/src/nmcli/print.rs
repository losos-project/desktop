//! Printing an answer as nmcli does, terse or as a table.

use super::Output;

/// A row of a listing: each field by nmcli's name for it.
pub type Row = Vec<(&'static str, String)>;

/// Escapes a value for terse output: colons and backslashes get a backslash.
#[must_use]
pub fn escape(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for c in value.chars() {
        if c == ':' || c == '\\' {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// Prints `rows` as nmcli would: the fields asked for (or `default`), terse
/// as colon-separated values, otherwise as a table with a header.
///
/// # Errors
/// When the rows have no field of a name asked for.
pub fn format(rows: &[Row], output: &Output, default: &[&str]) -> Result<String, String> {
    let fields: Vec<String> = match &output.fields {
        Some(fields) if fields.iter().any(|f| f == "all") => rows
            .first()
            .map(|row| row.iter().map(|(k, _)| (*k).to_owned()).collect())
            .unwrap_or_default(),
        Some(fields) => fields.clone(),
        None => default.iter().map(|f| (*f).to_owned()).collect(),
    };
    if let Some(row) = rows.first() {
        if let Some(bad) = fields.iter().find(|f| !row.iter().any(|(k, _)| k == f)) {
            return Err(format!("invalid field '{bad}'"));
        }
    }
    let value = |row: &Row, field: &str| {
        row.iter()
            .find(|(k, _)| *k == field)
            .map(|(_, v)| v.clone())
            .unwrap_or_default()
    };
    let mut out = String::new();
    if output.terse {
        for row in rows {
            let values: Vec<String> = fields.iter().map(|f| escape(&value(row, f))).collect();
            out.push_str(&values.join(":"));
            out.push('\n');
        }
        return Ok(out);
    }
    let widths: Vec<usize> = fields
        .iter()
        .map(|f| {
            rows.iter()
                .map(|row| value(row, f).chars().count())
                .chain([f.len()])
                .max()
                .unwrap_or(0)
        })
        .collect();
    let line = |cells: Vec<String>| {
        let mut text = cells
            .iter()
            .zip(&widths)
            .map(|(cell, width)| format!("{cell:width$}"))
            .collect::<Vec<_>>()
            .join("  ");
        text.truncate(text.trim_end().len());
        text + "\n"
    };
    out.push_str(&line(fields.clone()));
    for row in rows {
        out.push_str(&line(fields.iter().map(|f| value(row, f)).collect()));
    }
    Ok(out)
}

/// nmcli's BARS for a signal from 0 to 100.
#[must_use]
pub fn bars(signal: u8) -> &'static str {
    match signal {
        76.. => "▂▄▆█",
        51..=75 => "▂▄▆_",
        26..=50 => "▂▄__",
        1..=25 => "▂___",
        0 => "____",
    }
}

/// An SSID's bytes as nmcli's SSID-HEX prints them.
#[must_use]
pub fn hex(bytes: &[u8]) -> String {
    let digits: Vec<String> = bytes.iter().map(|b| format!("{b:02X}")).collect();
    digits.concat()
}
