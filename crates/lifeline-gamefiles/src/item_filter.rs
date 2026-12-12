//! NeverSink's item filter for Path of Exile 2, default style, as published
//! on GitHub (`NeverSinkDev/NeverSink-Filter-for-PoE2`, MIT). Each release is
//! a tag; the default style is the seven `.filter` files at the top of the
//! repository, one per strictness. The game reads `.filter` files straight
//! from `Documents/My Games/Path of Exile 2`.

pub const REPO: &str = "NeverSinkDev/NeverSink-Filter-for-PoE2";

/// The default-style files, least to most strict.
pub const FILES: [&str; 7] = [
    "NeverSink's filter 2 - 0-SOFT.filter",
    "NeverSink's filter 2 - 1-REGULAR.filter",
    "NeverSink's filter 2 - 2-SEMI-STRICT.filter",
    "NeverSink's filter 2 - 3-STRICT.filter",
    "NeverSink's filter 2 - 4-VERY-STRICT.filter",
    "NeverSink's filter 2 - 5-UBER-STRICT.filter",
    "NeverSink's filter 2 - 6-UBER-PLUS-STRICT.filter",
];

/// What a NeverSink filter says about itself in its header:
/// `# VERSION:  1.0.0a`, `# TYPE:     1-REGULAR`, `# STYLE:    DEFAULT`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Header {
    pub version: String,
    pub kind: String,
    pub style: String,
}

/// The header of a NeverSink filter; None for any other file.
pub fn header(text: &str) -> Option<Header> {
    let head: Vec<&str> = text.lines().take(40).collect();
    if !head.iter().any(|l| l.contains("NeverSink")) {
        return None;
    }
    let field = |name: &str| {
        head.iter().find_map(|l| {
            let rest = l.trim_start_matches('#').trim_start().strip_prefix(name)?;
            Some(rest.trim_start_matches(':').trim().to_owned())
        })
    };
    Some(Header {
        version: field("VERSION").filter(|v| !v.is_empty())?,
        kind: field("TYPE").unwrap_or_default(),
        style: field("STYLE").unwrap_or_default(),
    })
}

/// "1.0.0a" → ([1, 0, 0], "a"). A leading "v" is ignored.
fn parse_version(v: &str) -> (Vec<u32>, String) {
    let v = v.trim().trim_start_matches(['v', 'V']);
    let split = v.find(|c: char| !(c.is_ascii_digit() || c == '.')).unwrap_or(v.len());
    let (nums, suffix) = v.split_at(split);
    (
        nums.split('.').filter(|p| !p.is_empty()).map(|p| p.parse().unwrap_or(0)).collect(),
        suffix.to_ascii_lowercase(),
    )
}

/// Whether release `latest` is newer than `installed` (1.0.0a > 1.0.0 > 0.10.4).
pub fn is_newer(latest: &str, installed: &str) -> bool {
    let (a, b) = (parse_version(latest), parse_version(installed));
    let width = a.0.len().max(b.0.len());
    let pad = |mut v: Vec<u32>| {
        v.resize(width, 0);
        v
    };
    (pad(a.0), a.1) > (pad(b.0), b.1)
}

/// Where to download one file of release `tag`.
pub fn raw_url(tag: &str, file: &str) -> String {
    let encode = |s: &str| {
        s.chars()
            .map(|c| match c {
                'A'..='Z' | 'a'..='z' | '0'..='9' | '-' | '.' | '_' | '~' => c.to_string(),
                _ => c.to_string().bytes().map(|b| format!("%{b:02X}")).collect(),
            })
            .collect::<String>()
    };
    format!("https://raw.githubusercontent.com/{REPO}/{}/{}", encode(tag), encode(file))
}

/// Checks a downloaded file before it replaces one in the game folder: a
/// default-style NeverSink filter of release `tag`, of a sensible size.
pub fn check_download(text: &str, tag: &str) -> Result<Header, String> {
    let h = header(text).ok_or("not a NeverSink filter")?;
    if h.version != tag.trim_start_matches(['v', 'V']) {
        return Err(format!("it says version {}, expected {tag}", h.version));
    }
    if !h.style.eq_ignore_ascii_case("DEFAULT") {
        return Err(format!("it is the {} style, not the default", h.style));
    }
    if text.len() < 20_000 || !text.contains("Show") {
        return Err("it is too short to be a whole filter".into());
    }
    Ok(h)
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEAD: &str = "#=====\r\n# NeverSink's Indepth Loot Filter - for Path of Exile 2\r\n#=====\r\n# VERSION:  1.0.0a\r\n# TYPE:     1-REGULAR\r\n# STYLE:    DEFAULT\r\n# AUTHOR:   NeverSink\r\n";

    #[test]
    fn reads_the_header() {
        let h = header(HEAD).unwrap();
        assert_eq!((h.version.as_str(), h.kind.as_str(), h.style.as_str()), ("1.0.0a", "1-REGULAR", "DEFAULT"));
        assert!(header("Show\n    BaseType \"Gold\"\n").is_none(), "not NeverSink's");
        assert!(header("# NeverSink\n# TYPE: 1-REGULAR\n").is_none(), "no version");
    }

    #[test]
    fn compares_release_versions() {
        assert!(is_newer("1.0.0a", "1.0.0"));
        assert!(is_newer("1.0.0", "0.10.4a"));
        assert!(is_newer("0.10.4", "0.9.9"));
        assert!(is_newer("0.52.0", "0.10.4"));
        assert!(is_newer("v1.0.1", "1.0.0a"));
        assert!(!is_newer("1.0.0a", "1.0.0a"));
        assert!(!is_newer("1.0.0", "1.0.0a"));
        assert!(!is_newer("0.10.4", "1.0"));
    }

    #[test]
    fn download_urls_are_encoded() {
        assert_eq!(
            raw_url("1.0.0a", FILES[1]),
            "https://raw.githubusercontent.com/NeverSinkDev/NeverSink-Filter-for-PoE2/1.0.0a/NeverSink%27s%20filter%202%20-%201-REGULAR.filter"
        );
    }

    #[test]
    fn checks_downloads() {
        let whole = format!("{HEAD}{}", "Show\n    BaseType \"Gold\"\n".repeat(1000));
        assert_eq!(check_download(&whole, "1.0.0a").unwrap().kind, "1-REGULAR");
        assert!(check_download(&whole, "1.0.1").unwrap_err().contains("version 1.0.0a"));
        assert!(check_download(HEAD, "1.0.0a").is_err(), "too short");
        assert!(check_download(&whole.replace("DEFAULT", "DARKMODE"), "1.0.0a").unwrap_err().contains("DARKMODE"));
        assert!(check_download("<html>404</html>", "1.0.0a").is_err());
    }
}
