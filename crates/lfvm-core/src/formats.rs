//! 只读格式扩展。解析器只收到校验后的字节，不接触项目目录、数据库或网络。
mod catalog;
mod docx;
mod external;
mod package;
mod wasm;
pub use external::PluginCandidate;
pub use package::MAX_PACKAGE_BYTES;
mod tsv;
use crate::{
    compare::{DIFF_TIMEOUT, FileDiff, LineTag},
    content::{PreviewContent, read_object},
    store::ObjectStore,
};
pub use catalog::{Extract, PluginInfo};
use serde::Serialize;
use similar::{Algorithm, ChangeTag, capture_diff_slices_deadline};
use std::time::Instant;

#[derive(Debug, Clone, Hash, Eq, PartialEq, Serialize, serde::Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum DocumentBlock {
    Paragraph { text: String },
    Heading { text: String },
    Row { cells: Vec<String> },
}

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct BlockChange {
    pub tag: LineTag,
    pub old_no: Option<u32>,
    pub new_no: Option<u32>,
    pub block: DocumentBlock,
}

pub(crate) struct Format {
    id: &'static str,
    name: &'static str,
    extension: &'static str,
    limit: u64,
    default_enabled: bool,
    extract: Extract,
    examples: [&'static [u8]; 2],
}
pub(crate) enum Reader {
    Builtin(&'static Format),
    External(package::Package),
}
impl Reader {
    fn extension(&self) -> &str {
        match self {
            Self::Builtin(p) => p.extension,
            Self::External(p) => &p.info.extension,
        }
    }

    fn load(&self, store: &ObjectStore, hash: &str) -> Result<Vec<DocumentBlock>, String> {
        let limit = match self {
            Self::Builtin(p) => p.limit,
            Self::External(p) => p.info.max_bytes as u64,
        };
        let bytes = read_object(store, hash, limit).map_err(|e| e.message)?;
        match self {
            Self::Builtin(p) => (p.extract)(&bytes),
            Self::External(p) => p.extract(&bytes),
        }
    }
    pub fn preview(&self, store: &ObjectStore, hash: &str) -> PreviewContent {
        match self.load(store, hash) {
            Ok(blocks) => PreviewContent::Document { format: self.extension().into(), blocks },
            Err(reason) => PreviewContent::Unsupported { reason },
        }
    }
    pub fn compare(&self, store: &ObjectStore, a: Option<&str>, b: Option<&str>) -> FileDiff {
        let load = |side: Option<&str>| side.map(|h| self.load(store, h)).transpose().map(Option::unwrap_or_default);
        let changes = load(a).and_then(|old| compare_blocks(&old, &load(b)?));
        match changes {
            Ok(changes) => FileDiff::Document { format: self.extension().into(), changes, file_changed: a != b },
            Err(reason) => FileDiff::Unsupported { reason },
        }
    }
}
fn compare_blocks(old: &[DocumentBlock], new: &[DocumentBlock]) -> Result<Vec<BlockChange>, String> {
    let deadline = Instant::now() + DIFF_TIMEOUT;
    let ops = capture_diff_slices_deadline(Algorithm::Myers, old, new, Some(deadline));
    if Instant::now() >= deadline {
        return Err("文档比较超时，只显示文件变化".into());
    }
    let mut out = Vec::new();
    for op in ops {
        for ch in op.iter_changes(old, new) {
            out.push(BlockChange {
                tag: match ch.tag() {
                    ChangeTag::Equal => LineTag::Equal,
                    ChangeTag::Delete => LineTag::Delete,
                    ChangeTag::Insert => LineTag::Insert,
                },
                old_no: ch.old_index().map(|i| i as u32 + 1),
                new_no: ch.new_index().map(|i| i as u32 + 1),
                block: ch.value(),
            });
        }
    }
    Ok(out)
}
