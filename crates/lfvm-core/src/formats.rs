//! 只读格式扩展。解析器只收到校验后的字节，不接触项目目录、数据库或网络。
mod docx;
use crate::{
    compare::{DIFF_TIMEOUT, FileDiff, LineTag},
    content::{PreviewContent, read_object},
    store::ObjectStore,
};
use serde::Serialize;
use similar::{Algorithm, ChangeTag, capture_diff_slices_deadline};
use std::time::Instant;

#[derive(Debug, Clone, Hash, Eq, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(tag = "kind", rename_all = "snake_case")]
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
    extension: &'static str,
    limit: u64,
    extract: fn(&[u8]) -> Result<Vec<DocumentBlock>, String>,
}
const FORMATS: &[Format] = &[Format { extension: "docx", limit: 20 * 1024 * 1024, extract: docx::extract }];

pub(crate) fn find(path: &str) -> Option<&'static Format> {
    let ext = std::path::Path::new(path).extension()?.to_str()?;
    FORMATS.iter().find(|f| ext.eq_ignore_ascii_case(f.extension))
}
impl Format {
    fn load(&self, store: &ObjectStore, hash: &str) -> Result<Vec<DocumentBlock>, String> {
        let bytes = read_object(store, hash, self.limit).map_err(|e| e.message)?;
        (self.extract)(&bytes)
    }
    pub fn preview(&self, store: &ObjectStore, hash: &str) -> PreviewContent {
        match self.load(store, hash) {
            Ok(blocks) => PreviewContent::Document { format: self.extension.into(), blocks },
            Err(reason) => PreviewContent::Unsupported { reason },
        }
    }
    pub fn compare(&self, store: &ObjectStore, a: Option<&str>, b: Option<&str>) -> FileDiff {
        let load = |side: Option<&str>| side.map(|h| self.load(store, h)).transpose().map(Option::unwrap_or_default);
        let changes = load(a).and_then(|old| compare_blocks(&old, &load(b)?));
        match changes {
            Ok(changes) => FileDiff::Document { format: self.extension.into(), changes, file_changed: a != b },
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
