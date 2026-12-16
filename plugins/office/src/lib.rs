#[cfg(feature = "docx")]
mod docx;
#[cfg(not(feature = "docx"))]
mod tsv;
#[cfg(feature = "docx")]
use docx as parser;
#[cfg(not(feature = "docx"))]
use tsv as parser;

#[derive(serde::Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum DocumentBlock {
    #[cfg(feature = "docx")]
    Paragraph {
        text: String,
    },
    #[cfg(feature = "docx")]
    Heading {
        text: String,
    },
    Row {
        cells: Vec<String>,
    },
}
#[unsafe(no_mangle)]
pub extern "C" fn alloc(len: u32) -> u32 {
    Box::into_raw(vec![0u8; len as usize].into_boxed_slice()) as *mut u8 as u32
}

/// # Safety
/// The host must provide the pointer returned by alloc and the original length.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn extract(ptr: u32, len: u32) -> u64 {
    let input = unsafe { std::slice::from_raw_parts(ptr as *const u8, len as usize) };
    let Ok(blocks) = parser::extract(input) else { return 0 };
    let data = serde_json::to_vec(&blocks).unwrap().into_boxed_slice();
    let size = data.len() as u64;
    ((Box::into_raw(data) as *mut u8 as u64) << 32) | size
}
