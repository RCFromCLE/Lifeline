//! NeverSink's item filter, default style: which version is in the game's
//! folder, whether NeverSink has published a newer one on GitHub, and
//! installing it when the player asks. The files are written exactly as
//! NeverSink publishes them; the player picks the strictness in game.

use std::io::Read;
use std::path::Path;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use lifeline_gamefiles::config_ini::ConfigIni;
use lifeline_gamefiles::item_filter::{self, FILES};
use lifeline_gamefiles::paths;
use serde_json::{json, Value};

/// NeverSink's newest release: version (the tag), name, date and page.
/// Fetched at most every ten minutes; None when offline.
fn latest() -> Option<Value> {
    static CACHE: Mutex<Option<(Instant, Value)>> = Mutex::new(None);
    if let Some((at, v)) = CACHE.lock().unwrap().as_ref() {
        if at.elapsed() < Duration::from_secs(600) {
            return Some(v.clone());
        }
    }
    let mut resp = crate::builds::web()
        .get(&format!("https://api.github.com/repos/{}/releases/latest", item_filter::REPO))
        .header("User-Agent", "Lifeline filter check")
        .header("Accept", "application/vnd.github+json")
        .call()
        .ok()?;
    let body: Value = serde_json::from_str(&resp.body_mut().read_to_string().ok()?).ok()?;
    let tag = body["tag_name"].as_str()?.to_owned();
    // The tag goes into download URLs: plain version text only.
    if tag.is_empty() || !tag.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-') {
        return None;
    }
    let v = json!({
        "version": tag,
        "name": body["name"].as_str().unwrap_or_default(),
        "published": body["published_at"].as_str().unwrap_or_default(),
        "url": format!("https://github.com/{}/releases/tag/{tag}", item_filter::REPO),
    });
    *CACHE.lock().unwrap() = Some((Instant::now(), v.clone()));
    Some(v)
}

/// The header of one filter file (its first few KB).
fn file_header(path: &Path) -> Option<item_filter::Header> {
    let mut head = Vec::with_capacity(4096);
    std::fs::File::open(path).ok()?.take(4096).read_to_end(&mut head).ok()?;
    item_filter::header(&String::from_utf8_lossy(&head))
}

/// The NeverSink default-style files in the game folder and the oldest
/// version among them.
fn installed(dir: &Path) -> (Option<String>, usize) {
    let versions: Vec<String> = FILES
        .iter()
        .filter_map(|f| file_header(&dir.join(f)))
        .map(|h| h.version)
        .collect();
    let oldest = versions
        .iter()
        .min_by(|a, b| match (item_filter::is_newer(a, b), item_filter::is_newer(b, a)) {
            (true, _) => std::cmp::Ordering::Greater,
            (_, true) => std::cmp::Ordering::Less,
            _ => std::cmp::Ordering::Equal,
        })
        .cloned();
    (oldest, versions.len())
}

/// What's installed, what's newest, and whether to offer the install.
pub fn status() -> Value {
    let dir = paths::user_dir();
    let (version, files) = dir.as_deref().map(installed).unwrap_or_default();
    let newest = latest();
    let newest_version = newest.as_ref().and_then(|l| l["version"].as_str());
    let update = match (newest_version, version.as_deref()) {
        (Some(l), Some(i)) => item_filter::is_newer(l, i) || files < FILES.len(),
        (Some(_), None) => true,
        _ => false,
    };
    let selected = dir
        .as_deref()
        .and_then(|d| std::fs::read_to_string(paths::config_file(d)).ok())
        .and_then(|t| ConfigIni::parse(&t).item_filter().map(str::to_owned))
        .filter(|s| !s.is_empty() && s != "None");
    json!({
        "folder": dir,
        "installed": version,
        "files": files,
        "total": FILES.len(),
        "latest": newest,
        "update": update,
        "selected": selected,
        "selected_is_neversink": selected.as_deref().is_some_and(|s| FILES.contains(&s)),
    })
}

/// Downloads NeverSink's newest release and puts its seven default-style
/// files in the game folder. Every file is downloaded and checked first;
/// nothing is replaced unless all of them are good.
pub fn install() -> Result<Value, String> {
    let dir = paths::user_dir().ok_or("Couldn't find Documents/My Games/Path of Exile 2.")?;
    let newest = latest().ok_or("Couldn't reach GitHub for NeverSink's latest filter.")?;
    let tag = newest["version"].as_str().unwrap_or_default().to_owned();
    let mut downloaded = Vec::with_capacity(FILES.len());
    for file in FILES {
        let text = crate::builds::http_get(&item_filter::raw_url(&tag, file))?;
        item_filter::check_download(&text, &tag).map_err(|e| format!("The download of {file} looks wrong ({e}); nothing was changed."))?;
        downloaded.push((file, text));
    }
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    for (file, text) in &downloaded {
        crate::state::write_atomic(&dir.join(file), text).map_err(|e| format!("Couldn't write {file}: {e}"))?;
    }
    Ok(status())
}
