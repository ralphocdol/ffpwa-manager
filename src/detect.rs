use serde_json::Value;
use std::time::Duration;
use ureq::ResponseExt;
use url::Url;
use libadwaita::glib;

#[derive(Debug, Clone)]
pub struct Detected {
    pub document_url: String,
    pub manifest_url: String,
    pub icon: Option<Vec<u8>>,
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

/// `<meta name="..." content="...">`
fn meta_content(html: &str, wanted: &str) -> Option<String> {
    let lower = html.to_ascii_lowercase();
    let mut from = 0;
    while let Some(pos) = lower[from..].find("<meta") {
        let start = from + pos;
        let end = lower[start..].find('>').map(|e| start + e)?;
        from = end;
        let tag = &html[start..end];
        if attr(tag, "name").is_some_and(|n| n.eq_ignore_ascii_case(wanted)) {
            return attr(tag, "content").and_then(|c| clean(&c));
        }
    }
    None
}

fn meta_description(html: &str) -> Option<String> {
    meta_content(html, "description")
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

fn fetch_bytes(agent: &ureq::Agent, url: &str) -> Result<Vec<u8>, String> {
    let mut resp = agent
        .get(url)
        .header("User-Agent", UA)
        .call()
        .map_err(|e| e.to_string())?;
    resp.body_mut().read_to_vec().map_err(|e| e.to_string())
}

/// Download an image for the icon preview
pub fn fetch_image(input: &str) -> Result<Vec<u8>, String> {
    let url = Url::parse(input.trim()).map_err(|_| "Not a valid address".to_string())?;
    if !matches!(url.scheme(), "http" | "https") {
        return Err("Only http and https addresses work".into());
    }
    fetch_bytes(&agent(), url.as_str())
}

/// The biggest icon the manifest lists, ignoring monochrome-only ones
fn best_icon_url(manifest: &Value, manifest_url: &Url) -> Option<Url> {
    let mut best: Option<(u32, Url)> = None;

    for icon in manifest["icons"].as_array()? {
        let purpose = icon["purpose"].as_str().unwrap_or("any");
        if !purpose.is_empty() && purpose.split_whitespace().all(|p| p == "monochrome") {
            continue;
        }
        let Some(src) = icon["src"].as_str() else { continue };
        let Ok(url) = manifest_url.join(src) else { continue };

        // "192x192 512x512" -> 512, "any" (scalable) -> 512
        let size = icon["sizes"]
            .as_str()
            .unwrap_or("")
            .split_whitespace()
            .map(|s| {
                if s.eq_ignore_ascii_case("any") {
                    512
                } else {
                    s.split(['x', 'X']).next().and_then(|w| w.parse().ok()).unwrap_or(0)
                }
            })
            .max()
            .unwrap_or(0);

        if best.as_ref().is_none_or(|(b, _)| size > *b) {
            best = Some((size, url));
        }
    }

    best.map(|(_, url)| url)
}

/// "any" or "WxH"
fn is_icon_size(token: &str) -> bool {
    if token.eq_ignore_ascii_case("any") {
        return true;
    }
    let mut parts = token.split(['x', 'X']);
    match (parts.next(), parts.next(), parts.next()) {
        (Some(w), Some(h), None) => {
            !w.is_empty()
                && !h.is_empty()
                && w.bytes().all(|b| b.is_ascii_digit())
                && h.bytes().all(|b| b.is_ascii_digit())
        }
        _ => false,
    }
}

/// Icons the page declares itself: <link rel="icon">, apple-touch-icon and so on
fn page_icons(html: &str, base: &Url) -> Vec<Value> {
    let lower = html.to_ascii_lowercase();
    let mut icons = Vec::new();
    let mut from = 0;

    while let Some(pos) = lower[from..].find("<link") {
        let start = from + pos;
        let Some(end) = lower[start..].find('>').map(|e| start + e) else { break };
        from = end;
        let tag = &html[start..end];

        let Some(rel) = attr(tag, "rel").map(|r| r.to_ascii_lowercase()) else { continue };
        if !rel.contains("icon") {
            continue;
        }
        // Media queries (dark-mode icons and the like) can't be evaluated here
        if attr(tag, "media")
            .is_some_and(|m| !matches!(m.trim().to_ascii_lowercase().as_str(), "" | "all"))
        {
            continue;
        }
        let Some(href) = attr(tag, "href") else { continue };
        let Ok(src) = base.join(&href.replace("&amp;", "&")) else { continue };

        let is_mask = rel.contains("mask-icon");
        let mime = attr(tag, "type")
            .filter(|t| {
                t.split_once('/').is_some_and(|(a, b)| !a.is_empty() && !b.is_empty())
                    && !t.contains(char::is_whitespace)
            })
            .or_else(|| is_mask.then(|| "image/svg+xml".to_string()));
        let sizes = attr(tag, "sizes")
            .map(|s| {
                s.split_whitespace()
                    .filter(|t| is_icon_size(t))
                    .collect::<Vec<_>>()
                    .join(" ")
            })
            .filter(|s| !s.is_empty())
            .or_else(|| (mime.as_deref() == Some("image/svg+xml")).then(|| "any".to_string()));
        let purpose = if is_mask { "monochrome" } else { "any" };

        let mut icon = serde_json::Map::new();
        icon.insert("src".into(), Value::String(src.to_string()));
        if let Some(mime) = mime {
            icon.insert("type".into(), Value::String(mime));
        }
        icon.insert("purpose".into(), Value::String(purpose.to_string()));
        if let Some(sizes) = sizes {
            icon.insert("sizes".into(), Value::String(sizes));
        }
        icons.push(Value::Object(icon));
    }
    icons
}

/// A manifest built from the page itself, like the FirefoxPWA extension does for sites
/// that have none. Returns the data: URL and the manifest inside it.
fn page_manifest(html: &str, base: &Url, fallback_name: Option<String>) -> (String, Value) {
    let name = meta_content(html, "application-name")
        .or_else(|| page_title(html))
        .or(fallback_name);

    let mut manifest = serde_json::Map::new();
    manifest.insert("start_url".into(), Value::String(base.to_string()));
    if let Some(name) = name {
        manifest.insert("name".into(), Value::String(name));
    }
    if let Some(description) = meta_description(html) {
        manifest.insert("description".into(), Value::String(description));
    }
    manifest.insert("icons".into(), Value::Array(page_icons(html, base)));

    let manifest = Value::Object(manifest);
    (data_manifest_url(&manifest), manifest)
}

/// Encodes a manifest as the data: URL that the connector accepts.
fn data_manifest_url(manifest: &Value) -> String {
    let encoded = glib::base64_encode(manifest.to_string().as_bytes());
    format!("data:application/manifest+json;base64,{encoded}")
}

/// A minimal manifest for a site that has none.
pub fn manifestless_install(
    address: &str,
    start_url: Option<&str>,
) -> Result<(String, String), String> {
    let document = parse_page(address)?;
    let start = start_url.unwrap_or_else(|| document.as_str());
    let manifest = serde_json::json!({ "start_url": start });

    Ok((data_manifest_url(&manifest), document.to_string()))
}

/// Whether the input is a usable http(s) website address.
pub fn is_valid_address(input: &str) -> bool {
    parse_page(input).is_ok()
}

/// Accepts "example.com" and "localhost:8080" by adding https:// when needed.
fn parse_page(input: &str) -> Result<Url, String> {
    let input = input.trim();
    if input.is_empty() {
        return Err("Enter a website address".into());
    }

    let url = Url::parse(input)
        .ok()
        .filter(|u| u.has_host())
        .or_else(|| Url::parse(&format!("https://{input}")).ok())
        .filter(|u| matches!(u.scheme(), "http" | "https"))
        .ok_or_else(|| "That doesn't look like a valid address".to_string())?;

    if !is_website_host(&url) {
        return Err("Enter a full website address, like example.com".into());
    }

    Ok(url)
}

/// A bare word is not a website address. Domains need a dot (or be localhost);
/// IP addresses are accepted as they are.
fn is_website_host(url: &Url) -> bool {
    match url.host() {
        Some(url::Host::Ipv4(_) | url::Host::Ipv6(_)) => true,
        Some(url::Host::Domain(host)) => {
            let host = host.trim_end_matches('.');
            host.eq_ignore_ascii_case("localhost")
                || host.to_ascii_lowercase().ends_with(".localhost")
                || host.contains('.')
        }
        None => false,
    }
}

/// The text inside a data: URL (base64 or percent-encoded)
fn decode_data_manifest(url: &str) -> Option<String> {
    let (header, payload) = url.strip_prefix("data:")?.split_once(',')?;
    let bytes = if header.ends_with(";base64") {
        glib::base64_decode(payload)
    } else {
        glib::Uri::unescape_string(payload, None)?.as_bytes().to_vec()
    };
    String::from_utf8(bytes).ok()
}

pub fn detect(input: &str) -> Result<Detected, String> {
    let page = parse_page(input)?;

    let agent = agent();
    let (final_url, html) = fetch(&agent, page.as_str())?;
    let base = Url::parse(&final_url).unwrap_or(page);

    // Page-derived values, used to prefill the form when the manifest has none
    let fallback_name = page_title(&html).or_else(|| base.host_str().map(str::to_string));
    let fallback_description = meta_description(&html);

    // The page's own manifest if it links one (it may even be a data: URL);
    // otherwise one built from the page, like the extension does
    let (manifest_url, manifest, icon_base) = match find_manifest(&html, &base) {
        Some(url) => {
            let body = if url.scheme() == "data" {
                decode_data_manifest(url.as_str())
                    .ok_or("The manifest link is not a valid data: URL")?
            } else {
                fetch(&agent, url.as_str())?.1
            };
            let manifest: Value = serde_json::from_str(body.trim_start_matches('\u{feff}'))
                .map_err(|e| format!("The manifest is not valid JSON: {e}"))?;
            (url.to_string(), manifest, url)
        }
        None => {
            let (data_url, manifest) = page_manifest(&html, &base, fallback_name.clone());
            (data_url, manifest, base.clone())
        }
    };

    let text = |key: &str| {
        manifest[key]
            .as_str()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
    };

    // Best effort: a missing icon just means the preview keeps its placeholder
    let icon = best_icon_url(&manifest, &icon_base)
        .and_then(|url| fetch_bytes(&agent, url.as_str()).ok());

    Ok(Detected {
        document_url: base.to_string(),
        manifest_url,
        name: text("name").or_else(|| text("short_name")),
        description: text("description"),
        categories: string_list(&manifest, "categories"),
        keywords: string_list(&manifest, "keywords"),
        fallback_name,
        fallback_description,
        icon,
    })
}