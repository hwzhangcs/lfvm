//! 简单 TSV，不推断引号、转义或合并行。
use super::DocumentBlock;

pub(super) fn extract(bytes: &[u8]) -> Result<Vec<DocumentBlock>, String> {
    let text = match bytes {
        [0xff, 0xfe, rest @ ..] | [0xfe, 0xff, rest @ ..] => {
            if rest.len() % 2 != 0 {
                return Err("UTF-16".into());
            }
            let decode = if bytes[0] == 0xff { u16::from_le_bytes } else { u16::from_be_bytes };
            String::from_utf16(&rest.as_chunks::<2>().0.iter().map(|v| decode(*v)).collect::<Vec<_>>())
                .map_err(|_| "UTF-16")?
        }
        _ => std::str::from_utf8(bytes).map_err(|_| "UTF-8")?.trim_start_matches('\u{feff}').to_owned(),
    };
    if text.contains('\0') {
        return Err("binary".into());
    }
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
