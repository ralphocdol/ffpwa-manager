use serde::Deserialize;
use std::collections::BTreeMap;
use std::path::PathBuf;

#[derive(Debug, Clone, Deserialize)]
pub struct Profile {
    pub ulid: String,
    pub name: Option<String>,
    pub description: Option<String>,
}

impl Profile {
    pub fn display_name(&self) -> String {
        match self.name.as_deref() {
            Some(n) if !n.is_empty() => n.to_string(),
            _ => "Default".to_string(),
        }
    }

    pub fn description(&self) -> String {
        self.description.clone().unwrap_or_default()
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
struct SiteConfig {
    name: Option<String>,
    document_url: Option<String>,
    description: Option<String>,
    categories: Option<Vec<String>>,
    keywords: Option<Vec<String>>,
    start_url: Option<String>,
    icon_url: Option<String>,
    #[serde(default)]
    launch_on_login: bool,
    #[serde(default)]
    launch_on_browser: bool,
}

#[derive(Debug, Clone, Default, Deserialize)]
struct SiteManifest {
    name: Option<String>,
    description: Option<String>,
    categories: Option<Vec<String>>,
    keywords: Option<Vec<String>>,
    start_url: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct App {
    pub ulid: String,
    pub profile: String,
    #[serde(default)]
    config: SiteConfig,
    #[serde(default)]
    manifest: SiteManifest,
}

impl App {
    pub fn display_name(&self) -> String {
        [&self.config.name, &self.manifest.name]
            .into_iter()
            .flatten()
            .find(|n| !n.is_empty())
            .cloned()
            .unwrap_or_else(|| "Unnamed".to_string())
    }

    pub fn url(&self) -> String {
        self.config.document_url.clone().unwrap_or_default()
    }

    pub fn description(&self) -> String {
        [&self.config.description, &self.manifest.description]
            .into_iter()
            .flatten()
            .find(|d| !d.is_empty())
            .cloned()
            .unwrap_or_default()
    }

    pub fn categories(&self) -> Vec<String> {
        [&self.config.categories, &self.manifest.categories]
            .into_iter()
            .flatten()
            .find(|c| !c.is_empty())
            .cloned()
            .unwrap_or_default()
    }

    pub fn start_url(&self) -> String {
        [&self.config.start_url, &self.manifest.start_url]
            .into_iter()
            .flatten()
            .find(|u| !u.is_empty())
            .cloned()
            .unwrap_or_default()
    }

    pub fn icon_url(&self) -> String {
        self.config.icon_url.clone().unwrap_or_default()
    }

    pub fn keywords(&self) -> Vec<String> {
        self.config.keywords.clone().unwrap_or_default()
    }

    pub fn launch_on_login(&self) -> bool {
        self.config.launch_on_login
    }

    pub fn launch_on_browser(&self) -> bool {
        self.config.launch_on_browser
    }
    pub fn manifest_categories(&self) -> Vec<String> {
        self.manifest.categories.clone().unwrap_or_default()
    }

    pub fn manifest_keywords(&self) -> Vec<String> {
        self.manifest.keywords.clone().unwrap_or_default()
    }
}

#[derive(Deserialize)]
struct Config {
    #[serde(default)]
    profiles: BTreeMap<String, Profile>,
    #[serde(default)]
    sites: BTreeMap<String, App>,
}

fn config_path() -> PathBuf {
    crate::settings::get().config_file()
}

fn default_profile() -> Profile {
    Profile {
        ulid: "00000000000000000000000000".to_string(),
        name: None,
        description: None,
    }
}

pub fn load() -> (Vec<Profile>, Vec<App>) {
    let path = config_path();
    let text = match std::fs::read_to_string(&path) {
        Ok(t) => t,
        // firefoxpwa treats a missing config as its built-in default storage
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return (vec![default_profile()], vec![]);
        }
        Err(e) => {
            eprintln!("cannot read {}: {e}", path.display());
            return (vec![], vec![]);
        }
    };
    match serde_json::from_str::<Config>(&text) {
        Ok(c) => (
            c.profiles.into_values().collect(),
            c.sites.into_values().collect(),
        ),
        Err(e) => {
            eprintln!("cannot parse {}: {e}", path.display());
            (vec![], vec![])
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(value: serde_json::Value) -> App {
        serde_json::from_value(value).unwrap()
    }

    #[test]
    fn app_values_prefer_config_then_manifest() {
        let app = app(serde_json::json!({
            "ulid": "abc",
            "profile": "p",
            "config": {
                "name": "Config Name",
                "document_url": "https://example.com",
                "icon_url": "https://example.com/icon.png",
                "launch_on_login": true
            },
            "manifest": {
                "name": "Manifest Name",
                "description": "Manifest description",
                "start_url": "https://example.com/start",
                "categories": ["news"],
                "keywords": ["k"]
            }
        }));
        assert_eq!(app.display_name(), "Config Name");
        assert_eq!(app.url(), "https://example.com");
        assert_eq!(app.description(), "Manifest description");
        assert_eq!(app.start_url(), "https://example.com/start");
        assert_eq!(app.categories(), vec!["news".to_string()]);
        assert!(app.keywords().is_empty());
        assert_eq!(app.icon_url(), "https://example.com/icon.png");
        assert!(app.launch_on_login());
        assert!(!app.launch_on_browser());
    }

    #[test]
    fn app_falls_back_to_manifest_and_defaults() {
        let app = app(serde_json::json!({
            "ulid": "abc",
            "profile": "p",
            "config": {"name": ""},
            "manifest": {
                "name": "Manifest Name",
                "categories": ["news"],
                "keywords": ["k"]
            }
        }));
        assert_eq!(app.display_name(), "Manifest Name");
        assert_eq!(app.categories(), vec!["news".to_string()]);
        assert_eq!(app.manifest_categories(), vec!["news".to_string()]);
        assert_eq!(app.manifest_keywords(), vec!["k".to_string()]);
        assert_eq!(app.start_url(), "");
        assert_eq!(app.description(), "");
    }

    #[test]
    fn unnamed_app_has_a_placeholder_name() {
        let app = app(serde_json::json!({"ulid": "abc", "profile": "p"}));
        assert_eq!(app.display_name(), "Unnamed");
    }

    #[test]
    fn profile_display_name_defaults() {
        let profile = Profile {
            ulid: "0".to_string(),
            name: None,
            description: None,
        };
        assert_eq!(profile.display_name(), "Default");
        assert_eq!(profile.description(), "");

        let profile = Profile {
            ulid: "0".to_string(),
            name: Some("Work".to_string()),
            description: Some("Desc".to_string()),
        };
        assert_eq!(profile.display_name(), "Work");
        assert_eq!(profile.description(), "Desc");

        let profile = Profile {
            ulid: "0".to_string(),
            name: Some(String::new()),
            description: None,
        };
        assert_eq!(profile.display_name(), "Default");
    }

    #[test]
    fn default_profile_uses_the_zero_ulid() {
        let profile = default_profile();
        assert_eq!(profile.ulid, "00000000000000000000000000");
        assert_eq!(profile.display_name(), "Default");
        assert_eq!(profile.description(), "");
    }
}
