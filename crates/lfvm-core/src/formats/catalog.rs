//! 内置插件目录。状态独立于项目数据库，旧版仍可以打开同一份历史。
use super::{DocumentBlock, Format, compare_blocks, docx, tsv};
use crate::{Core, CoreError, CoreResult, ErrorCode, compare::FileDiff};
use serde::Serialize;
use std::{fs, path::PathBuf};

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

/// 内置格式接口 v1。解析器的输入是已校验的内容，输出由宿主统一展示与比较。
pub type Extract = fn(&[u8]) -> Result<Vec<DocumentBlock>, String>;

pub(super) const FORMATS: &[Format] = &[
    Format {
        id: "lfvm.docx",
        name: "Word",
        extension: "docx",
        limit: 20 * 1024 * 1024,
        default_enabled: true,
        extract: docx::extract,
        examples: [include_bytes!("examples/V1.docx"), include_bytes!("examples/V2.docx")],
    },
    Format {
        id: "lfvm.tsv",
        name: "TSV",
        extension: "tsv",
        limit: 10 * 1024 * 1024,
        default_enabled: false,
        extract: tsv::extract,
        examples: ["项目\t数量\n问卷\t80".as_bytes(), "项目\t数量\n问卷\t126\n访谈\t6".as_bytes()],
    },
];

fn by_id(id: &str) -> CoreResult<&'static Format> {
    FORMATS.iter().find(|p| p.id == id).ok_or_else(|| CoreError::new(ErrorCode::NotFound, "未找到此插件"))
}
impl Format {
    fn setting(&self, core: &Core) -> PathBuf {
        core.data_dir().join(format!("{}.enabled", self.id))
    }
    fn enabled(&self, core: &Core) -> CoreResult<bool> {
        let path = self.setting(core);
        match fs::read(&path) {
            Ok(v) if v == b"1" => Ok(true),
            Ok(v) if v == b"0" => Ok(false),
            Ok(_) => Err(CoreError::new(ErrorCode::InvalidInput, "插件设置无法读取")),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(self.default_enabled),
            Err(e) => Err(CoreError::io(e, &path)),
        }
    }
    fn info(&self, core: &Core) -> CoreResult<PluginInfo> {
        Ok(PluginInfo {
            id: self.id.into(),
            name: self.name.into(),
            version: env!("CARGO_PKG_VERSION").into(),
            api_version: 1,
            extension: self.extension.into(),
            max_bytes: self.limit as u32,
            capabilities: vec!["preview".into(), "diff".into()],
            enabled: self.enabled(core)?,
            external: false,
        })
    }
}

impl Core {
    pub fn list_format_plugins(&self) -> CoreResult<Vec<PluginInfo>> {
        let mut list = FORMATS.iter().map(|p| p.info(self)).collect::<CoreResult<Vec<_>>>()?;
        list.extend(self.external_plugins()?);
        Ok(list)
    }
    pub fn set_format_plugin_enabled(&self, id: &str, enabled: bool) -> CoreResult<PluginInfo> {
        let Ok(plugin) = by_id(id) else { return self.set_external(id, enabled) };
        let path = plugin.setting(self);
        let tmp = self.data_dir().join(format!("{}.tmp", crate::new_id()));
        fs::write(&tmp, if enabled { b"1" } else { b"0" })
            .and_then(|()| lfvm_platform::atomic_replace(&tmp, &path))
            .map_err(|e| {
                let _ = fs::remove_file(&tmp);
                CoreError::io(e, &path)
            })?;
        plugin.info(self)
    }
    /// 仅运行插件自带的示例，不访问用户项目。允许先试用再启用。
    pub fn test_format_plugin(&self, id: &str) -> CoreResult<FileDiff> {
        let Ok(p) = by_id(id) else { return self.external_example(id) };
        let invalid = |reason: String| CoreError::new(ErrorCode::InvalidInput, reason);
        let [a, b] = p.examples;
        let old = (p.extract)(a).map_err(invalid)?;
        let new = (p.extract)(b).map_err(invalid)?;
        Ok(FileDiff::Document {
            format: p.extension.into(),
            changes: compare_blocks(&old, &new).map_err(invalid)?,
            file_changed: a != b,
        })
    }
    pub(crate) fn active_format(&self, path: &str) -> CoreResult<Option<super::Reader>> {
        let Some(ext) = std::path::Path::new(path).extension().and_then(|s| s.to_str()) else { return Ok(None) };
        let Some(p) = FORMATS.iter().find(|p| ext.eq_ignore_ascii_case(p.extension)) else {
            return Ok(self.external_package(&ext.to_ascii_lowercase(), true)?.map(super::Reader::External));
        };
        Ok(p.enabled(self)?.then_some(super::Reader::Builtin(p)))
    }
}
