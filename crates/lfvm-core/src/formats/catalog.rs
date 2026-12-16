use super::package::Package;
use crate::{Core, CoreResult, compare::FileDiff};
use serde::Serialize;

#[derive(Debug, Clone, Serialize, serde::Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct PluginInfo {
    pub id: String,
    pub name: String,
    pub version: String,
    pub api_version: u32,
    pub extension: String,
    pub max_bytes: u32,
    pub capabilities: Vec<String>,
    pub enabled: bool,
    pub external: bool,
}

impl Core {
    pub fn list_format_plugins(&self) -> CoreResult<Vec<PluginInfo>> {
        self.external_plugins()
    }
    pub fn set_format_plugin_enabled(&self, id: &str, enabled: bool) -> CoreResult<PluginInfo> {
        self.set_external(id, enabled)
    }
    pub fn test_format_plugin(&self, id: &str) -> CoreResult<FileDiff> {
        self.external_example(id)
    }
    pub(crate) fn active_format(&self, path: &str) -> CoreResult<Option<Package>> {
        let Some(ext) = std::path::Path::new(path).extension().and_then(|s| s.to_str()) else { return Ok(None) };
        self.external_package(&ext.to_ascii_lowercase(), true)
    }
}
