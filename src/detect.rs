use serde_json::Value;
use std::time::Duration;
use ureq::ResponseExt;
use url::Url;

#[derive(Debug, Clone)]
pub struct Detected {
    pub document_url: String,
    pub manifest_url: String,
    /// The manifest's own values (used to decide what is sent as null)
    pub name: Option<String>,
    pub description: Option<String>,
    pub categories: Vec<String>,
    pub keywords: Vec<String>,
    /// Page-derived values, only used to prefill the form
    pub fallback_name: Option<String>,
    pub fallback_description: Option<String>,
}

const UA: &str = "Mozilla/5.0 (X11; Linux x86_64; rv:140.0) Gecko/20100101 Firefox/140.0";

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(15)))
        .build()
        .into()
}

/// Returns (final URL after redirects, body)
fn fetch(agent: &ureq::Agent, url: &str) -> Result<(String, String), String> {
    let mut resp = agent
        .get(url)
        .header("User-Agent", UA)
        .call()
        .map_err(|e| e.to_string())?;
    let final_url = resp.get_uri().to_string();
    let body = resp
        .body_mut()
        .read_to_string()
        .map_err(|e| e.to_string())?;
    Ok((final_url, body))
}

/// Value of an attribute inside a single tag, e.g. attr("<link rel=x>", "rel")
fn attr(tag: &str, name: &str) -> Option<String> {
    let lower = tag.to_ascii_lowercase();
    let mut from = 0;
    while let Some(pos) = lower[from..].find(name) {
        let at = from + pos;
        from = at + name.len();
        let before_ok = lower[..at]
            .chars()
            .next_back()
            .is_some_and(|c| c.is_whitespace() || c == '"' || c == '\'');
        if !before_ok {
            continue;
        }
        let rest = tag[from..].trim_start();
        let Some(rest) = rest.strip_prefix('=') else { continue };
        let rest = rest.trim_start();
        return match rest.chars().next()? {
            q @ ('"' | '\'') => rest[1..].split(q).next().map(str::to_string),
            _ => Some(
                rest.split(|c: char| c.is_whitespace() || c == '>')
                    .next()?
                    .to_string(),
            ),
        };
    }
    None
}

fn find_manifest(html: &str, base: &Url) -> Option<Url> {
    let lower = html.to_ascii_lowercase(); // same byte offsets as `html`
    let mut from = 0;
    while let Some(pos) = lower[from..].find("<link") {
        let start = from + pos;
        let end = lower[start..].find('>').map(|e| start + e)?;
        from = end;
        let tag = &html[start..end];

        let is_manifest = attr(tag, "rel")
            .is_some_and(|rel| rel.split_whitespace().any(|t| t.eq_ignore_ascii_case("manifest")));
        if !is_manifest {
            continue;
        }
        if let Some(href) = attr(tag, "href") {
            if let Ok(url) = base.join(&href.replace("&amp;", "&")) {
                return Some(url);
            }
        }
    }
    None
}

fn clean(s: &str) -> Option<String> {
    let joined = s.split_whitespace().collect::<Vec<_>>().join(" ");
    let s = joined
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&#x27;", "'")
        .replace("&amp;", "&");
    (!s.is_empty()).then_some(s)
}

fn page_title(html: &str) -> Option<String> {
    let lower = html.to_ascii_lowercase();
    let start = lower.find("<title")?;
    let open_end = lower[start..].find('>')? + start + 1;
    let close = lower[open_end..].find("</title")? + open_end;
    clean(&html[open_end..close])
}

fn meta_description(html: &str) -> Option<String> {
    let lower = html.to_ascii_lowercase();
    let mut from = 0;
    while let Some(pos) = lower[from..].find("<meta") {
        let start = from + pos;
        let end = lower[start..].find('>').map(|e| start + e)?;
        from = end;
        let tag = &html[start..end];
        if attr(tag, "name").is_some_and(|n| n.eq_ignore_ascii_case("description")) {
            return attr(tag, "content").and_then(|c| clean(&c));
        }
    }
    None
}

/// Manifest list fields; accepts an array of strings or a comma-separated string
fn string_list(manifest: &Value, key: &str) -> Vec<String> {
    match &manifest[key] {
        Value::Array(items) => items
            .iter()
            .filter_map(|v| v.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .collect(),
        Value::String(s) => s
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .collect(),
        _ => Vec::new(),
    }
}

pub fn detect(input: &str) -> Result<Detected, String> {
    let input = input.trim();
    if input.is_empty() {
        return Err("Enter a website address".into());
    }

    // "example.com" and "localhost:8080" get https:// added
    let page = Url::parse(input)
        .ok()
        .filter(|u| u.has_host())
        .or_else(|| Url::parse(&format!("https://{input}")).ok())
        .ok_or("That doesn't look like a valid address")?;

    let agent = agent();
    let (final_url, html) = fetch(&agent, page.as_str())?;
    let base = Url::parse(&final_url).unwrap_or(page);

    let manifest_url = find_manifest(&html, &base).ok_or(
        "No web app manifest found on this page. If you know its address, paste it into Manifest URL.",
    )?;

    // Page-derived values, used only to prefill when the manifest has none
    let fallback_name = page_title(&html).or_else(|| base.host_str().map(str::to_string));
    let fallback_description = meta_description(&html);

    let (_, body) = fetch(&agent, manifest_url.as_str())?;
    let manifest: Value = serde_json::from_str(body.trim_start_matches('\u{feff}'))
        .map_err(|e| format!("The manifest is not valid JSON: {e}"))?;

    let text = |key: &str| {
        manifest[key]
            .as_str()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
    };

    Ok(Detected {
        document_url: base.to_string(),
        manifest_url: manifest_url.to_string(),
        name: text("name").or_else(|| text("short_name")),
        description: text("description"),
        categories: string_list(&manifest, "categories"),
        keywords: string_list(&manifest, "keywords"),
        fallback_name,
        fallback_description,
    })
}