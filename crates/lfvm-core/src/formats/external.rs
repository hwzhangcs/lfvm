//! 一个数据库事务替换完整插件包，独立于历史数据库。
use super::{
    PluginInfo, compare_blocks,
    package::{Package, invalid},
};
use crate::{Core, CoreResult, compare::FileDiff, hash::hash_bytes};
use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct PluginCandidate {
    pub info: PluginInfo,
    pub sha256: String,
    pub installed_version: Option<String>,
}

fn db(core: &Core) -> CoreResult<Connection> {
    let conn = Connection::open(core.data_dir().join("plugins.sqlite"))?;
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS packages (
 id TEXT PRIMARY KEY, ext TEXT UNIQUE NOT NULL, version TEXT NOT NULL, enabled INTEGER NOT NULL,
 info TEXT NOT NULL, digest TEXT NOT NULL, package BLOB NOT NULL);",
    )?;
    Ok(conn)
}
fn candidate(conn: &Connection, p: &Package, digest: String) -> CoreResult<PluginCandidate> {
    let mut info = p.info.clone();
    if matches!(info.extension.as_str(), "png" | "jpeg" | "jpg") {
        return Err(invalid("不能覆盖内置格式"));
    }
    let installed = conn
        .query_row(
            "SELECT id,ext,version,enabled FROM packages WHERE id=?1 OR ext=?2",
            params![info.id, info.extension],
            |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, bool>(3)?)),
        )
        .optional()?;
    let installed_version = if let Some((id, ext, version, enabled)) = installed {
        if id != info.id || ext != info.extension {
            return Err(invalid("扩展名冲突，更新时必须保留插件 ID 和扩展名"));
        }
        let parse = |s: &str| semver::Version::parse(s).map_err(|_| invalid("无法读取版本号"));
        if parse(&version)? >= parse(&info.version)? {
            return Err(invalid("已安装相同或更新的版本，请选择更高版本"));
        }
        info.enabled = enabled;
        Some(version)
    } else {
        None
    };
    Ok(PluginCandidate { info, sha256: digest, installed_version })
}
fn example(p: &Package) -> CoreResult<FileDiff> {
    let [a, b] = &p.examples;
    let old = p.extract(a).map_err(invalid)?;
    let new = p.extract(b).map_err(invalid)?;
    let changes = compare_blocks(&old, &new).map_err(invalid)?;
    Ok(FileDiff::Document { format: p.info.extension.clone(), file_changed: a != b, changes })
}

impl Core {
    pub fn inspect_format_plugin(&self, bytes: &[u8]) -> CoreResult<PluginCandidate> {
        let p = Package::parse(bytes)?;
        candidate(&db(self)?, &p, hash_bytes(bytes))
    }
    pub fn install_format_plugin(&self, bytes: &[u8], expected_version: Option<&str>) -> CoreResult<PluginInfo> {
        self.install_format_plugins(&[(bytes, expected_version)])?.pop().ok_or_else(|| invalid("未选择插件"))
    }

    /// 每个包通过两份样例后才开始写入，批次内任一冲突都会回滚。
    pub fn install_format_plugins(&self, files: &[(&[u8], Option<&str>)]) -> CoreResult<Vec<PluginInfo>> {
        if !(1..=8).contains(&files.len()) {
            return Err(invalid("请选择 1 到 8 个插件包"));
        }
        let mut bundles = Vec::new();
        for &(bytes, expected) in files {
            let p = Package::parse(bytes)?;
            example(&p).map_err(|e| invalid(format!("{} · {}", p.info.name, e.message)))?;
            bundles.push((p, bytes, expected));
        }
        let mut conn = db(self)?;
        let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let mut installed = Vec::new();
        for (p, bytes, expected_version) in bundles {
            let c = candidate(&tx, &p, hash_bytes(bytes))?;
            if c.installed_version.as_deref() != expected_version {
                return Err(invalid("已安装版本发生变化，或同一插件选择了多个版本"));
            }
            let info = &c.info;
            let json = serde_json::to_string(info).map_err(|_| invalid("无法保存插件信息"))?;
            tx.execute("INSERT INTO packages(id,ext,version,enabled,info,digest,package) VALUES(?1,?2,?3,?4,?5,?6,?7)
                ON CONFLICT(id) DO UPDATE SET version=excluded.version,info=excluded.info,digest=excluded.digest,package=excluded.package",
                params![info.id,info.extension,info.version,info.enabled,json,c.sha256,bytes])?;
            installed.push(c.info);
        }
        tx.commit()?;
        Ok(installed)
    }
    pub fn uninstall_format_plugin(&self, id: &str) -> CoreResult<()> {
        if db(self)?.execute("DELETE FROM packages WHERE id=?1", [id])? == 0 {
            return Err(invalid("只能卸载已安装的外部插件"));
        }
        Ok(())
    }
    pub(super) fn external_plugins(&self) -> CoreResult<Vec<PluginInfo>> {
        if !self.data_dir().join("plugins.sqlite").try_exists()? {
            return Ok(Vec::new());
        }
        let conn = db(self)?;
        let mut stmt = conn.prepare("SELECT info,enabled FROM packages ORDER BY id")?;
        let mut rows = stmt.query([])?;
        let mut list = Vec::new();
        while let Some(row) = rows.next()? {
            let mut info: PluginInfo =
                serde_json::from_str(&row.get::<_, String>(0)?).map_err(|_| invalid("插件记录损坏"))?;
            info.enabled = row.get(1)?;
            list.push(info);
        }
        Ok(list)
    }
    pub(super) fn set_external(&self, id: &str, enabled: bool) -> CoreResult<PluginInfo> {
        let json: String = db(self)?
            .query_row("UPDATE packages SET enabled=?1 WHERE id=?2 RETURNING info", params![enabled, id], |r| r.get(0))
            .optional()?
            .ok_or_else(|| invalid("未找到此插件"))?;
        let mut info: PluginInfo = serde_json::from_str(&json).map_err(|_| invalid("插件记录损坏"))?;
        info.enabled = enabled;
        Ok(info)
    }
    pub(super) fn external_package(&self, key: &str, by_extension: bool) -> CoreResult<Option<Package>> {
        if !self.data_dir().join("plugins.sqlite").try_exists()? {
            return Ok(None);
        }
        let sql = if by_extension {
            "SELECT digest,package FROM packages WHERE ext=?1 AND enabled=1"
        } else {
            "SELECT digest,package FROM packages WHERE id=?1"
        };
        let row =
            db(self)?.query_row(sql, [key], |r| Ok((r.get::<_, String>(0)?, r.get::<_, Vec<u8>>(1)?))).optional()?;
        let Some((digest, bytes)) = row else { return Ok(None) };
        if digest != hash_bytes(&bytes) {
            return Err(invalid("插件包校验失败，请卸载并重新导入"));
        }
        Ok(Some(Package::parse(&bytes)?))
    }
    pub(super) fn external_example(&self, id: &str) -> CoreResult<FileDiff> {
        let p = self.external_package(id, false)?.ok_or_else(|| invalid("未找到此插件"))?;
        example(&p)
    }
}
