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
    /// 插件索引故障只影响扩展功能。仓库页仍通过 list_format_plugins 报告原始错误。
    pub(crate) fn active_format(&self, path: &str) -> Option<Package> {
        let ext = std::path::Path::new(path).extension()?.to_str()?;
        self.external_package(&ext.to_ascii_lowercase(), true).unwrap_or_else(|err| {
            self.log_error("active_format", &err);
            None
        })
    }
}
