//! Standalone example. Each extraction uses a fresh wasm32 instance.
use serde_json::json;

#[unsafe(no_mangle)]
pub extern "C" fn alloc(len: u32) -> u32 {
    let buf = vec![0u8; len as usize].into_boxed_slice();
    Box::into_raw(buf) as *mut u8 as u32
}

/// # Safety
/// The host must pass the pointer returned by alloc with the same length.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn extract(ptr: u32, len: u32) -> u64 {
    // SAFETY: the ABI guarantees this range belongs to the current allocation.
    let bytes = unsafe { std::slice::from_raw_parts(ptr as *const u8, len as usize) };
    let Ok(text) = std::str::from_utf8(bytes) else { return 0 };
    let mut blocks = Vec::new();
    for line in text.trim_start_matches('\u{feff}').lines().map(str::trim) {
        let comment = line.starts_with([';', '#']);
        if line.is_empty() || (cfg!(feature = "skip-comments") && comment) {
            continue;
        }
        if blocks.len() >= 2000 {
            return 0;
        }
        blocks.push(if let Some(title) = line.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            json!({"kind":"heading", "text":title})
        } else if !comment && let Some((key, value)) = line.split_once('=') {
            json!({"kind":"row", "cells":[key.trim(),value.trim()]})
        } else {
            json!({"kind":"paragraph","text":line})
        });
    }
    let result = serde_json::to_vec(&blocks).unwrap().into_boxed_slice();
    let size = result.len() as u64;
    let ptr = Box::into_raw(result) as *mut u8 as u64;
    (ptr << 32) | size
}
