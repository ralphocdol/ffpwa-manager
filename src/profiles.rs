use serde::Deserialize;
use std::collections::BTreeMap;
use std::path::PathBuf;

#[derive(Debug, Clone, Deserialize)]
pub struct Profile {
    pub ulid: String,
    pub name: Option<String>,
    pub description: Option<String>,
    #[serde(default)]
    pub sites: Vec<String>,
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
}

#[derive(Debug, Clone, Default, Deserialize)]
struct SiteManifest {
    name: Option<String>,
    description: Option<String>,
    categories: Option<Vec<String>>,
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
}

#[derive(Deserialize)]
struct Config {
    #[serde(default)]
    profiles: BTreeMap<String, Profile>,
    #[serde(default)]
    sites: BTreeMap<String, App>,
}

fn config_path() -> PathBuf {
    let base = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| {
            PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".local/share")
        });
    base.join("firefoxpwa/config.json")
}

pub fn load() -> (Vec<Profile>, Vec<App>) {
    let path = config_path();
    let text = match std::fs::read_to_string(&path) {
        Ok(t) => t,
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