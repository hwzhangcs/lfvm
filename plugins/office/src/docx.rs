//! 只读取主文档，不解包到磁盘，不跟随关系或嵌入对象。
use super::DocumentBlock;
use roxmltree::{Document, Node, ParsingOptions};
use std::io::{Cursor, Read};
use zip::ZipArchive;

const INVALID: &str = "无法读取 DOCX，请检查文件是否损坏、加密或格式不匹配";
const LIMIT: &str = "文档过大或结构过于复杂，未加载正文";
const XML_MAX: u64 = 4 * 1024 * 1024;
const W: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
const STRICT: &str = "http://purl.oclc.org/ooxml/wordprocessingml/main";

pub(super) fn extract(bytes: &[u8]) -> Result<Vec<DocumentBlock>, String> {
    if !bytes.starts_with(b"PK\x03\x04") {
        return Err(INVALID.into());
    }
    let mut zip = ZipArchive::new(Cursor::new(bytes)).map_err(|_| INVALID)?;
    if zip.len() > 2048 {
        return Err(LIMIT.into());
    }
    if zip.index_for_name("[Content_Types].xml").is_none() {
        return Err(INVALID.into());
    }
    let part = zip.by_name("word/document.xml").map_err(|_| INVALID)?;
    if part.size() > XML_MAX {
        return Err(LIMIT.into());
    }
    let mut xml = String::new();
    part.take(XML_MAX + 1).read_to_string(&mut xml).map_err(|_| INVALID)?;
    if xml.len() as u64 > XML_MAX {
        return Err(LIMIT.into());
    }
    parse(&xml)
}
fn word(n: Node<'_, '_>, name: &str) -> bool {
    n.has_tag_name((W, name)) || n.has_tag_name((STRICT, name))
}
fn paragraph(p: Node<'_, '_>) -> String {
    let mut text = String::new();
    for n in p.descendants().filter(Node::is_element) {
        if !(word(n, "t") || word(n, "tab") || word(n, "br") || word(n, "cr")) {
            continue;
        }
        if n.ancestors().take_while(|a| *a != p).any(|a| {
            word(a, "del")
                || word(a, "moveFrom")
                || word(a, "drawing")
                || word(a, "pict")
                || word(a, "pPr")
                || word(a, "txbxContent")
        }) {
            continue;
        }
        if word(n, "t") {
            text.push_str(n.text().unwrap_or_default());
        } else if word(n, "tab") {
            text.push('\t');
        } else {
            text.push('\n');
        }
    }
    text
}

fn parse(xml: &str) -> Result<Vec<DocumentBlock>, String> {
    let opts = ParsingOptions { allow_dtd: false, nodes_limit: 120_000, ..Default::default() };
    let doc = Document::parse_with_options(xml, opts).map_err(|_| INVALID)?;
    let root = doc.root_element();
    if !word(root, "document") {
        return Err(INVALID.into());
    }
    let body = root.children().find(|n| word(*n, "body")).ok_or(INVALID)?;
    if body.descendants().any(|n| n.ancestors().nth(64).is_some()) {
        return Err(LIMIT.into());
    }
    let mut blocks = Vec::new();
    for n in body.children().filter(Node::is_element) {
        if word(n, "p") {
            let text = paragraph(n);
            let heading = n.children().filter(|p| word(*p, "pPr")).flat_map(|p| p.children()).any(|s| {
                if !word(s, "pStyle") {
                    return false;
                }
                let style =
                    s.attribute((W, "val")).or_else(|| s.attribute((STRICT, "val"))).unwrap_or("").to_ascii_lowercase();
                style == "title" || style.starts_with("heading") || style.starts_with("标题")
            });
            blocks.push(if heading { DocumentBlock::Heading { text } } else { DocumentBlock::Paragraph { text } });
        } else if word(n, "tbl") {
            for row in n.children().filter(|r| word(*r, "tr")) {
                let mut cells = Vec::new();
                for cell in row.children().filter(|c| word(*c, "tc")) {
                    if cells.len() >= 128 {
                        return Err(LIMIT.into());
                    }
                    cells.push(cell.children().filter(|p| word(*p, "p")).map(paragraph).collect::<Vec<_>>().join("\n"));
                }
                if !cells.is_empty() {
                    blocks.push(DocumentBlock::Row { cells });
                }
            }
        }
        if blocks.len() > 5000 {
            return Err(LIMIT.into());
        }
    }
    Ok(blocks)
}
