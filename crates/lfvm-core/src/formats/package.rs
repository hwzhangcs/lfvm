//! ZIP entries are read in memory only. No paths from the archive are written to disk.
use super::{DocumentBlock, PluginInfo, wasm};
use crate::{CoreError, CoreResult, ErrorCode, hash::hash_bytes};
use serde::Deserialize;
use std::io::{Cursor, Read};
use zip::ZipArchive;

pub const MAX_PACKAGE_BYTES: usize = 2 * 1024 * 1024;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    id: String,
    name: String,
    extension: String,
    version: String,
    api_version: u32,
    max_bytes: u32,
    sha256: String,
}

pub(crate) struct Package {
    pub info: PluginInfo,
    code: Vec<u8>,
    pub examples: [Vec<u8>; 2],
}
pub(super) fn invalid(reason: impl Into<String>) -> CoreError {
    CoreError::new(ErrorCode::InvalidInput, reason)
}

impl Package {
    pub fn parse(raw: &[u8]) -> CoreResult<Self> {
        if raw.len() > MAX_PACKAGE_BYTES || !raw.starts_with(b"PK\x03\x04") {
            return Err(invalid("请选择 2 MiB 以内的 .lfvm-plugin 包"));
        }
        let mut zip = ZipArchive::new(Cursor::new(raw)).map_err(|_| invalid("插件包损坏"))?;
        if zip.len() != 4 {
            return Err(invalid("插件包应包含清单、模块和两份样例"));
        }
        let mut read = |path: &str, limit: usize| -> CoreResult<Vec<u8>> {
            let file = zip.by_name(path).map_err(|_| invalid(format!("插件包缺少或无法读取 {path}")))?;
            if !file.is_file() || file.is_symlink() || file.size() > limit as u64 {
                return Err(invalid("插件条目类型无效或超过限制"));
            }
            let mut bytes = Vec::new();
            file.take(limit as u64 + 1).read_to_end(&mut bytes).map_err(|_| invalid("解压插件条目失败"))?;
            if bytes.len() > limit {
                return Err(invalid("插件解压超限"));
            }
            Ok(bytes)
        };
        let m: Manifest = serde_json::from_slice(&read("manifest.json", 8192)?)
            .map_err(|_| invalid("清单字段错误或声明了不支持的权限"))?;
        if m.api_version != 1 {
            return Err(invalid("仅支持 API 1 的插件"));
        }
        let safe = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit());
        if !m.id.contains('.')
            || m.id.len() > 64
            || m.id.starts_with("lfvm.")
            || !m.id.split('.').all(safe)
            || !safe(&m.extension)
            || m.extension.len() > 16
            || m.name.trim().is_empty()
            || m.name.chars().count() > 48
            || m.name.chars().any(|c| c.is_control() || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}'))
        {
            return Err(invalid("插件标识、名称或扩展名不符合规范"));
        }
        let version = semver::Version::parse(&m.version).map_err(|_| invalid("版本号需要符合主版本.次版本.修订号"))?;
        if !version.build.is_empty() || !version.pre.is_empty() || !(1..=20 * 1024 * 1024).contains(&m.max_bytes) {
            return Err(invalid("需要正式版本号，文件上限不得超过 20 MiB"));
        }
        let code = read("plugin.wasm", 1024 * 1024)?;
        if m.sha256 != hash_bytes(&code) {
            return Err(invalid("模块 SHA-256 与清单不一致"));
        }
        let limit = (m.max_bytes as usize).min(65536);
        let examples = [read("examples/a", limit)?, read("examples/b", limit)?];
        let info = PluginInfo {
            id: m.id,
            name: m.name,
            extension: m.extension,
            version: m.version,
            api_version: 1,
            max_bytes: m.max_bytes,
            capabilities: vec!["preview".into(), "diff".into()],
            enabled: true,
            external: true,
        };
        Ok(Self { info, code, examples })
    }
    pub fn extract(&self, bytes: &[u8]) -> Result<Vec<DocumentBlock>, String> {
        wasm::extract(&self.code, bytes)
    }
}
