//! 简单 TSV，不推断引号、转义或合并行。
use super::DocumentBlock;

pub(super) fn extract(bytes: &[u8]) -> Result<Vec<DocumentBlock>, String> {
    let text = crate::content::decode_text(bytes)?.text;
    let mut rows = Vec::new();
    let mut total = 0;
    for line in text.lines() {
        let cells: Vec<_> = line.split('\t').take(129).map(str::to_owned).collect();
        total += cells.len();
        if rows.len() >= 5000 || cells.len() > 128 || total > 20000 {
            return Err("表格过大，停用 TSV 插件后可按文本查看".into());
        }
        rows.push(DocumentBlock::Row { cells });
    }
    Ok(rows)
}
