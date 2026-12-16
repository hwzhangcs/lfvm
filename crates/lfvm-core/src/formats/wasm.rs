//! ABI 1. Each call has a fresh store. No host imports, WASI or shared instance.
use super::DocumentBlock;
use wasmi::{CompilationMode, Config, EnforcedLimits, Engine, Linker, Module, Store, StoreLimitsBuilder};

const FAILED: &str = "插件运行失败或超过资源限制，请停用或更新插件";
const ABI: &str = "插件不符合 ABI 1，需要 memory、alloc 和 extract";
const OUTPUT: &str = "插件输出不是受支持的文档块，或超出显示限制";

pub(super) fn extract(code: &[u8], bytes: &[u8]) -> Result<Vec<DocumentBlock>, String> {
    let mut config = Config::default();
    config.consume_fuel(true).compilation_mode(CompilationMode::Eager).enforced_limits(EnforcedLimits::strict());
    let engine = Engine::new(&config);
    let module = Module::new(&engine, code).map_err(|_| "无法编译此 WebAssembly 模块")?;
    if module.imports().next().is_some() {
        return Err("插件不得导入外部函数、内存或系统接口".into());
    }
    let limits = StoreLimitsBuilder::new()
        .memory_size(64 * 1024 * 1024)
        .memories(1)
        .tables(1)
        .table_elements(4096)
        .instances(1)
        .build();
    let mut store = Store::new(&engine, limits);
    store.limiter(|s| s);
    store.set_fuel(120_000_000).map_err(|_| FAILED)?;
    let instance = Linker::new(&engine).instantiate_and_start(&mut store, &module).map_err(|_| FAILED)?;
    let memory = instance.get_memory(&store, "memory").ok_or(ABI)?;
    let alloc = instance.get_typed_func::<u32, u32>(&store, "alloc").map_err(|_| ABI)?;
    let run = instance.get_typed_func::<(u32, u32), u64>(&store, "extract").map_err(|_| ABI)?;
    let len = bytes.len() as u32;
    let ptr = alloc.call(&mut store, len).map_err(|_| FAILED)?;
    memory.write(&mut store, ptr as usize, bytes).map_err(|_| FAILED)?;
    let result = run.call(&mut store, (ptr, len)).map_err(|_| FAILED)?;
    let size = result as u32 as usize;
    if result == 0 {
        return Err("插件无法解析此文件".into());
    }
    if !(2..=1024 * 1024).contains(&size) {
        return Err(OUTPUT.into());
    }
    let mut json = vec![0; size];
    memory.read(&store, (result >> 32) as usize, &mut json).map_err(|_| OUTPUT)?;
    let blocks: Vec<DocumentBlock> = serde_json::from_slice(&json).map_err(|_| OUTPUT)?;
    if blocks.len() > 5000 {
        return Err(OUTPUT.into());
    }
    let mut cells = 0;
    for block in &blocks {
        if let DocumentBlock::Row { cells: row } = block {
            cells += row.len();
            if row.is_empty() || row.len() > 128 || cells > 20000 {
                return Err(OUTPUT.into());
            }
        }
    }
    Ok(blocks)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn run(memory: u32, body: &str) -> Result<Vec<DocumentBlock>, String> {
        let code = wat::parse_str(format!(
            r#"(module
 (memory (export "memory") {memory})
 (func (export "alloc") (param i32) (result i32) i32.const 0)
 (func (export "extract") (param i32 i32) (result i64) {body}))"#
        ))
        .unwrap();
        extract(&code, b"[]")
    }
    #[test]
    fn bounded_execution_and_no_imports() {
        assert_eq!(run(1, "i64.const 2").unwrap(), vec![]);
        assert_eq!(run(1, "(loop br 0) unreachable").unwrap_err(), FAILED);
        assert_eq!(run(1025, "i64.const 2").unwrap_err(), FAILED);
        let code = wat::parse_str(r#"(module (import "host" "func" (func)))"#).unwrap();
        assert!(extract(&code, b"").unwrap_err().contains("不得导入"));
    }
    #[test]
    fn rejects_invalid_result_ranges_and_schema() {
        for body in ["i64.const -1", "i64.const 1048577", "i64.const 281474976710658", "i64.const 3"] {
            assert_eq!(run(1, body).unwrap_err(), OUTPUT);
        }
    }
}
