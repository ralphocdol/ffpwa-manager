use libadwaita::glib;
use serde_json::Value;
use std::time::Duration;
use ureq::ResponseExt;
use url::Url;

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
fn is_http_status(err: &str, code: u16) -> bool {
    let needle = format!("http status: {code}");
    err.to_ascii_lowercase().contains(&needle)
}

fn is_blocked_fetch(err: &str) -> bool {
    is_http_status(err, 403) || is_http_status(err, 429)
}

fn fetch(agent: &ureq::Agent, url: &str) -> Result<(String, String), String> {
    let mut resp = agent
        .get(url)
        .header("User-Agent", UA)
        .header(
            "Accept",
            "text/html,application/xhtml+xml,application/xml;q=0.9,application/manifest+json,application/json,*/*;q=0.8",
        )
        .header("Accept-Language", "en-US,en;q=0.9")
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
        let Some(rest) = rest.strip_prefix('=') else {
            continue;
        };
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

        let is_manifest = attr(tag, "rel").is_some_and(|rel| {
            rel.split_whitespace()
                .any(|t| t.eq_ignore_ascii_case("manifest"))
        });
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
        .header("Accept", "image/*,*/*;q=0.8")
        .header("Accept-Language", "en-US,en;q=0.9")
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
        let Some(src) = icon["src"].as_str() else {
            continue;
        };
        let Ok(url) = manifest_url.join(src) else {
            continue;
        };

        // "192x192 512x512" -> 512, "any" (scalable) -> 512
        let size = icon["sizes"]
            .as_str()
            .unwrap_or("")
            .split_whitespace()
            .map(|s| {
                if s.eq_ignore_ascii_case("any") {
                    512
                } else {
                    s.split(['x', 'X'])
                        .next()
                        .and_then(|w| w.parse().ok())
                        .unwrap_or(0)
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
        let Some(end) = lower[start..].find('>').map(|e| start + e) else {
            break;
        };
        from = end;
        let tag = &html[start..end];

        let Some(rel) = attr(tag, "rel").map(|r| r.to_ascii_lowercase()) else {
            continue;
        };
        if !rel.contains("icon") {
            continue;
        }
        // Media queries (dark-mode icons and the like) can't be evaluated here
        if attr(tag, "media")
            .is_some_and(|m| !matches!(m.trim().to_ascii_lowercase().as_str(), "" | "all"))
        {
            continue;
        }
        let Some(href) = attr(tag, "href") else {
            continue;
        };
        let Ok(src) = base.join(&href.replace("&amp;", "&")) else {
            continue;
        };

        let is_mask = rel.contains("mask-icon");
        let mime = attr(tag, "type")
            .filter(|t| {
                t.split_once('/')
                    .is_some_and(|(a, b)| !a.is_empty() && !b.is_empty())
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

fn fallback_detect(page: &Url) -> Detected {
    let manifest = serde_json::json!({ "start_url": page.as_str() });
    Detected {
        document_url: page.to_string(),
        manifest_url: data_manifest_url(&manifest),
        icon: None,
        name: None,
        description: None,
        categories: Vec::new(),
        keywords: Vec::new(),
        fallback_name: page.host_str().map(str::to_string),
        fallback_description: None,
    }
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
        glib::Uri::unescape_string(payload, None)?
            .as_bytes()
            .to_vec()
    };
    String::from_utf8(bytes).ok()
}

pub fn detect(input: &str) -> Result<Detected, String> {
    let page = parse_page(input)?;

    let agent = agent();
    let (final_url, html) = match fetch(&agent, page.as_str()) {
        Ok(ok) => ok,
        // Some sites block automated fetches (bot protection / rate limiting).
        // Fall back to a minimal install based on the entered address so the user can still add it.
        Err(e) if is_blocked_fetch(&e) => return Ok(fallback_detect(&page)),
        Err(e) => return Err(e),
    };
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
                match fetch(&agent, url.as_str()) {
                    Ok((_, body)) => body,
                    // A blocked manifest fetch shouldn't prevent installing the site.
                    Err(e) if is_blocked_fetch(&e) => {
                        let (data_url, manifest) = page_manifest(&html, &base, fallback_name.clone());
                        // Use the synthesized manifest instead.
                        // (icon_base is only used to resolve manifest icon URLs)
                        return Ok(Detected {
                            document_url: base.to_string(),
                            manifest_url: data_url,
                            icon: {
                                let icon_base = &base;
                                best_icon_url(&manifest, icon_base)
                                    .and_then(|url| fetch_bytes(&agent, url.as_str()).ok())
                            },
                            name: manifest["name"].as_str().map(str::trim).filter(|s| !s.is_empty()).map(str::to_string)
                                .or_else(|| manifest["short_name"].as_str().map(str::trim).filter(|s| !s.is_empty()).map(str::to_string)),
                            description: manifest["description"].as_str().map(str::trim).filter(|s| !s.is_empty()).map(str::to_string),
                            categories: string_list(&manifest, "categories"),
                            keywords: string_list(&manifest, "keywords"),
                            fallback_name,
                            fallback_description,
                        });
                    }
                    Err(e) => return Err(e),
                }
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
    let icon =
        best_icon_url(&manifest, &icon_base).and_then(|url| fetch_bytes(&agent, url.as_str()).ok());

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

#[cfg(test)]
mod tests {
    use super::*;

    #[rustfmt::skip]
    #[test]
    fn attr_reads_quoted_and_unquoted_values() {
        assert_eq!(
            attr(r#"<link rel="manifest""#, "rel").as_deref(),
            Some("manifest")
        );
        assert_eq!(attr("<link rel='manifest'>", "rel").as_deref(), Some("manifest"));
        assert_eq!(attr("<link rel=manifest>", "rel").as_deref(), Some("manifest"));
        assert_eq!(attr("<link rel=manifest>", "href"), None);
    }

    #[test]
    fn find_manifest_resolves_the_href() {
        let base = Url::parse("https://example.com/dir/page").unwrap();
        let html = r#"<link rel="manifest" href="app.webmanifest">"#;
        assert_eq!(
            find_manifest(html, &base)
                .map(|url| url.to_string())
                .as_deref(),
            Some("https://example.com/dir/app.webmanifest")
        );
        assert!(find_manifest(r#"<link rel="stylesheet" href="a.css">"#, &base).is_none());
    }

    #[test]
    fn clean_collapses_whitespace_and_entities() {
        assert_eq!(clean("  hello\n  world  ").as_deref(), Some("hello world"));
        assert_eq!(
            clean("&amp; &lt;tag&gt; &quot;q&quot; &#39;s&#39; &#x27;x&#x27;").as_deref(),
            Some("& <tag> \"q\" 's' 'x'")
        );
        assert_eq!(clean("   \n\t "), None);
    }

    #[test]
    fn page_title_uses_the_title_element() {
        let html = "<html><head><title>  My &amp; Site </title></head></html>";
        assert_eq!(page_title(html).as_deref(), Some("My & Site"));
        assert_eq!(page_title("<p>no title</p>"), None);
    }

    #[test]
    fn meta_content_matches_the_name_attribute() {
        let html = r#"<meta name="description" content="A &amp; B"><meta property="og:title" content="x">"#;
        assert_eq!(meta_description(html).as_deref(), Some("A & B"));
        assert_eq!(meta_content(html, "missing"), None);
        assert_eq!(
            meta_content(
                r#"<meta NAME="Description" CONTENT="Upper">"#,
                "description"
            )
            .as_deref(),
            Some("Upper")
        );
    }

    #[test]
    fn string_list_accepts_arrays_and_comma_separated_strings() {
        let manifest = serde_json::json!({
            "categories": ["  news ", "", "blog"],
            "keywords": "weather, maps,, news",
            "other": 7
        });
        assert_eq!(
            string_list(&manifest, "categories"),
            vec!["news".to_string(), "blog".to_string()]
        );
        assert_eq!(
            string_list(&manifest, "keywords"),
            vec![
                "weather".to_string(),
                "maps".to_string(),
                "news".to_string()
            ]
        );
        assert!(string_list(&manifest, "other").is_empty());
        assert!(string_list(&manifest, "missing").is_empty());
    }

    #[test]
    fn best_icon_url_prefers_the_largest_usable_icon() {
        let manifest_url = Url::parse("https://example.com/manifest.json").unwrap();
        let manifest = serde_json::json!({
            "icons": [
                {"src": "small.png", "sizes": "64x64"},
                {"src": "scalable.svg", "sizes": "any"},
                {"src": "mono.svg", "purpose": "monochrome"}
            ]
        });
        assert_eq!(
            best_icon_url(&manifest, &manifest_url)
                .map(|url| url.to_string())
                .as_deref(),
            Some("https://example.com/scalable.svg")
        );
        assert!(best_icon_url(&serde_json::json!({}), &manifest_url).is_none());
    }

    #[test]
    fn icon_sizes_are_any_or_width_by_height() {
        assert!(is_icon_size("any"));
        assert!(is_icon_size("192X192"));
        assert!(!is_icon_size("192"));
        assert!(!is_icon_size("192x"));
        assert!(!is_icon_size("192x192x2"));
        assert!(!is_icon_size("axb"));
    }

    #[test]
    fn page_icons_collects_declared_icons() {
        let base = Url::parse("https://example.com/page").unwrap();
        let html = r#"
            <link rel="icon" href="/favicon.png" sizes="32x32">
            <link rel="mask-icon" href="/mask.svg">
            <link rel="apple-touch-icon" href="/dark.png" media="(prefers-color-scheme: dark)">
        "#;
        let icons = page_icons(html, &base);
        assert_eq!(icons.len(), 2);
        assert_eq!(icons[0]["src"], "https://example.com/favicon.png");
        assert_eq!(icons[0]["sizes"], "32x32");
        assert_eq!(icons[0]["purpose"], "any");
        assert_eq!(icons[1]["src"], "https://example.com/mask.svg");
        assert_eq!(icons[1]["type"], "image/svg+xml");
        assert_eq!(icons[1]["sizes"], "any");
        assert_eq!(icons[1]["purpose"], "monochrome");
    }

    #[test]
    fn data_manifest_urls_round_trip() {
        let manifest = serde_json::json!({"name": "Example", "start_url": "https://example.com"});
        let url = data_manifest_url(&manifest);
        assert!(url.starts_with("data:application/manifest+json;base64,"));
        assert_eq!(decode_data_manifest(&url).unwrap(), manifest.to_string());
        assert_eq!(
            decode_data_manifest("data:application/json,%7B%7D").as_deref(),
            Some("{}")
        );
        assert!(decode_data_manifest("https://example.com").is_none());
        assert!(decode_data_manifest("data:application/json").is_none());
    }

    #[test]
    fn page_manifest_is_built_from_the_page() {
        let base = Url::parse("https://example.com/page").unwrap();
        let html = r#"<html><head><title>My Site</title><meta name="description" content="Desc"></head></html>"#;
        let (url, manifest) = page_manifest(html, &base, None);
        assert_eq!(manifest["name"], "My Site");
        assert_eq!(manifest["description"], "Desc");
        assert_eq!(manifest["start_url"], "https://example.com/page");
        assert!(url.starts_with("data:application/manifest+json;base64,"));
    }

    #[test]
    fn attr_requires_a_word_boundary() {
        assert_eq!(
            attr(r#"<link data-rel="x" rel="manifest">"#, "rel").as_deref(),
            Some("manifest")
        );
        assert_eq!(attr(r#"<link href="/rel">"#, "rel"), None);
    }

    #[test]
    fn find_manifest_handles_rel_tokens_and_entities() {
        let base = Url::parse("https://example.com/page").unwrap();
        let html = r#"
            <link rel="stylesheet" href="a.css">
            <link rel="alternate MANIFEST" href="app.json?a=1&amp;b=2">
        "#;
        assert_eq!(
            find_manifest(html, &base)
                .map(|url| url.to_string())
                .as_deref(),
            Some("https://example.com/app.json?a=1&b=2")
        );
    }

    #[test]
    fn fetch_image_rejects_unsupported_addresses() {
        assert_eq!(
            fetch_image("not a url"),
            Err("Not a valid address".to_string())
        );
        assert_eq!(
            fetch_image("ftp://example.com/icon.png"),
            Err("Only http and https addresses work".to_string())
        );
    }

    #[test]
    fn page_icons_filters_media_and_keeps_declared_types() {
        let base = Url::parse("https://example.com/page").unwrap();
        let html = r#"
            <link rel="icon" type="image/png" href="/ok.png" sizes="any 32x32 bad">
            <link rel="icon" href="/skip.png" media="print">
        "#;
        let icons = page_icons(html, &base);
        assert_eq!(icons.len(), 1);
        assert_eq!(icons[0]["src"], "https://example.com/ok.png");
        assert_eq!(icons[0]["type"], "image/png");
        assert_eq!(icons[0]["sizes"], "any 32x32");
    }

    #[test]
    fn page_manifest_uses_application_name_and_fallback() {
        let base = Url::parse("https://example.com/page").unwrap();

        let (_, manifest) = page_manifest(
            r#"<meta name="application-name" content="App Name"><title>Title</title>"#,
            &base,
            None,
        );
        assert_eq!(manifest["name"], "App Name");

        let (_, manifest) =
            page_manifest("<p>no metadata</p>", &base, Some("Fallback".to_string()));
        assert_eq!(manifest["name"], "Fallback");
    }

    #[test]
    fn manifestless_install_builds_a_data_manifest() {
        let (url, document) = manifestless_install("example.com", None).unwrap();
        assert_eq!(document, "https://example.com/");
        let manifest: Value = serde_json::from_str(&decode_data_manifest(&url).unwrap()).unwrap();
        assert_eq!(manifest["start_url"], "https://example.com/");

        let (url, _) =
            manifestless_install("example.com", Some("https://example.com/start")).unwrap();
        let manifest: Value = serde_json::from_str(&decode_data_manifest(&url).unwrap()).unwrap();
        assert_eq!(manifest["start_url"], "https://example.com/start");
    }

    #[test]
    fn address_parsing_adds_https_and_requires_a_host() {
        assert_eq!(
            parse_page("example.com").unwrap().as_str(),
            "https://example.com/"
        );
        assert!(is_valid_address("example.com"));
        assert!(is_valid_address("https://example.com/path"));
        assert!(is_valid_address("localhost:8080"));
        assert!(is_valid_address("app.localhost"));
        assert!(is_valid_address("127.0.0.1:8080"));
        assert!(is_valid_address("[::1]:8080"));
        assert!(!is_valid_address(""));
        assert!(!is_valid_address("example"));
        assert!(!is_valid_address("not a website"));
        assert!(!is_valid_address("ftp://example.com"));
    }

    #[test]
    fn http_status_is_detected_from_error_text() {
        assert!(is_http_status("http status: 403", 403));
        assert!(is_http_status("HTTP status: 403 Forbidden", 403));
        assert!(!is_http_status("http status: 404", 403));
    }

    #[test]
    fn blocked_fetch_covers_rate_limiting() {
        assert!(is_blocked_fetch("http status: 403"));
        assert!(is_blocked_fetch("http status: 429"));
        assert!(!is_blocked_fetch("http status: 404"));
        assert!(!is_blocked_fetch("http status: 503"));
    }

    #[test]
    fn fallback_detect_builds_a_minimal_manifest() {
        let page = Url::parse("https://example.com/").unwrap();
        let found = fallback_detect(&page);
        assert_eq!(found.document_url, "https://example.com/");
        assert_eq!(found.fallback_name.as_deref(), Some("example.com"));
        assert!(found.name.is_none());
        assert!(found.manifest_url.starts_with("data:application/manifest+json;base64,"));
        let manifest: Value =
            serde_json::from_str(&decode_data_manifest(&found.manifest_url).unwrap()).unwrap();
        assert_eq!(manifest["start_url"], "https://example.com/");
    }
}
