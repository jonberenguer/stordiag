use anyhow::{bail, Context, Result};

/// Parse a human-friendly size string into a byte count.
///
/// Accepts an optional decimal number followed by an optional unit suffix.
/// Units are base-1024: `K`/`KB`/`KiB` = 1024, `M`/`MB`/`MiB` = 1024^2, etc.
/// A bare number (or a `B` suffix) is interpreted as raw bytes.
pub fn parse_size(input: &str) -> Result<u64> {
    let s = input.trim();
    if s.is_empty() {
        bail!("empty size value");
    }

    // Split the leading numeric portion from the trailing unit.
    let split = s.find(|c: char| c.is_ascii_alphabetic()).unwrap_or(s.len());
    let (num_part, unit_part) = s.split_at(split);

    let num: f64 = num_part
        .trim()
        .parse()
        .with_context(|| format!("invalid numeric value in size '{input}'"))?;
    if num < 0.0 || !num.is_finite() {
        bail!("size must be a non-negative, finite number: '{input}'");
    }

    let unit = unit_part.trim().to_ascii_lowercase();
    let mult: f64 = match unit.as_str() {
        "" | "b" => 1.0,
        "k" | "kb" | "kib" => 1024f64,
        "m" | "mb" | "mib" => 1024f64.powi(2),
        "g" | "gb" | "gib" => 1024f64.powi(3),
        "t" | "tb" | "tib" => 1024f64.powi(4),
        "p" | "pb" | "pib" => 1024f64.powi(5),
        other => bail!("unknown size unit '{other}' in '{input}'"),
    };

    Ok((num * mult) as u64)
}

/// Format a byte count as a human-readable base-1024 string (e.g. "1.50 GiB").
pub fn format_size(bytes: u64) -> String {
    const UNITS: [&str; 6] = ["B", "KiB", "MiB", "GiB", "TiB", "PiB"];
    let mut size = bytes as f64;
    let mut idx = 0;
    while size >= 1024.0 && idx < UNITS.len() - 1 {
        size /= 1024.0;
        idx += 1;
    }
    if idx == 0 {
        format!("{bytes} B")
    } else {
        format!("{size:.2} {}", UNITS[idx])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_plain_bytes() {
        assert_eq!(parse_size("100").unwrap(), 100);
        assert_eq!(parse_size("0").unwrap(), 0);
    }

    #[test]
    fn parse_units() {
        assert_eq!(parse_size("1K").unwrap(), 1024);
        assert_eq!(parse_size("1KiB").unwrap(), 1024);
        assert_eq!(parse_size("2M").unwrap(), 2 * 1024 * 1024);
        assert_eq!(parse_size("1.5G").unwrap(), (1.5 * 1024f64.powi(3)) as u64);
        assert_eq!(parse_size(" 10 mb ").unwrap(), 10 * 1024 * 1024);
    }

    #[test]
    fn parse_rejects_garbage() {
        assert!(parse_size("").is_err());
        assert!(parse_size("abc").is_err());
        assert!(parse_size("-5M").is_err());
        assert!(parse_size("5Z").is_err());
    }

    #[test]
    fn format_roundish() {
        assert_eq!(format_size(0), "0 B");
        assert_eq!(format_size(512), "512 B");
        assert_eq!(format_size(1024), "1.00 KiB");
        assert_eq!(format_size(1536), "1.50 KiB");
    }
}
