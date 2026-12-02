use serde::Deserialize;
use std::collections::BTreeMap;
use std::path::PathBuf;

#[derive(Debug, Clone, Deserialize)]
pub struct Profile {
    pub ulid: String,
    pub name: Option<String>,
    pub description: Option<String>,
    // #[serde(default)]
    // pub sites: Vec<String>,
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