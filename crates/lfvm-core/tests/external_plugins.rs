use lfvm_core::{
    Core,
    compare::{FileDiff, LineTag},
    content::{PreviewContent, SourceRef},
    formats::DocumentBlock,
    new_id,
    progress::NoProgress,
    version::SaveRequest,
};
use std::{
    fs,
    io::{Cursor, Read, Write},
};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

const V1: &[u8] = include_bytes!("../../../plugins/ini/packages/ini-1.0.0.lfvm-plugin");
const V2: &[u8] = include_bytes!("../../../plugins/ini/packages/ini-1.1.0.lfvm-plugin");

fn rewrite(edit: impl FnOnce(&mut serde_json::Value, &mut Vec<u8>)) -> Vec<u8> {
    let mut archive = ZipArchive::new(Cursor::new(V2)).unwrap();
    let mut module = Vec::new();
    archive.by_name("plugin.wasm").unwrap().read_to_end(&mut module).unwrap();
    let mut m = serde_json::from_reader(archive.by_name("manifest.json").unwrap()).unwrap();
    edit(&mut m, &mut module);
    let mut w = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, data) in [
        ("manifest.json", serde_json::to_vec(&m).unwrap()),
        ("plugin.wasm", module),
        ("examples/a", b"old".to_vec()),
        ("examples/b", b"new".to_vec()),
    ] {
        w.start_file(name, SimpleFileOptions::default()).unwrap();
        w.write_all(&data).unwrap();
    }
    w.finish().unwrap().into_inner()
}

#[test]
fn external_lifecycle_against_real_history() {
    let tmp = tempfile::tempdir().unwrap();
    let db = tmp.path().join("db");
    let work = tmp.path().join("files");
    fs::create_dir(&work).unwrap();
    let core = Core::open(&db).unwrap();
    let pid = core.add_project(&work, None).unwrap().project_id;
    let path = "settings.INI";
    let save = |text: &str| {
        fs::write(work.join(path), text).unwrap();
        core.save_version(
            &SaveRequest { project_id: pid.clone(), request_id: new_id(), name: new_id(), note: String::new() },
            &NoProgress,
        )
        .unwrap()
        .version_id
    };
    let a = save("; A\n[room]\nchairs=80");
    let b = save("; B\n[room]\nchairs=100");
    let preview =
        |core: &Core| core.preview_file(&pid, &SourceRef::Version { version_id: a.clone() }, path).unwrap().content;
    let diff = |core: &Core| core.diff_file(&pid, &a, &b, path).unwrap();
    assert!(matches!(preview(&core), PreviewContent::Text { .. }));
    let c = core.inspect_format_plugin(V1).unwrap();
    assert_eq!(c.installed_version, None);
    assert!(core.list_format_plugins().unwrap().iter().all(|p| !p.external));
    let p = core.install_format_plugin(V1, None).unwrap();
    assert!(p.external && p.enabled);
    let PreviewContent::Document { blocks, .. } = preview(&core) else { panic!() };
    assert_eq!(blocks.len(), 3);
    assert_eq!(blocks[2], DocumentBlock::Row { cells: vec!["chairs".into(), "80".into()] });
    assert!(matches!(core.test_format_plugin(&p.id).unwrap(), FileDiff::Document { .. }));
    let FileDiff::Document { changes, .. } = diff(&core) else { panic!() };
    assert_eq!(changes.iter().filter(|c| c.tag == LineTag::Insert).count(), 2);
    core.set_format_plugin_enabled(&p.id, false).unwrap();
    assert!(matches!(diff(&core), FileDiff::Text { .. }));
    let update = core.inspect_format_plugin(V2).unwrap();
    assert_eq!(update.installed_version.as_deref(), Some("1.0.0"));
    assert!(core.install_format_plugin(V2, None).is_err());
    assert!(!core.install_format_plugin(V2, Some("1.0.0")).unwrap().enabled);
    drop(core);
    let core = Core::open(&db).unwrap();
    assert!(matches!(preview(&core), PreviewContent::Text { .. }));
    core.set_format_plugin_enabled(&p.id, true).unwrap();
    let FileDiff::Document { changes, .. } = diff(&core) else { panic!() };
    assert_eq!(changes.iter().filter(|c| c.tag == LineTag::Insert).count(), 1);
    assert_eq!(changes.len(), 3);
    assert!(core.inspect_format_plugin(V1).is_err());
    core.uninstall_format_plugin(&p.id).unwrap();
    assert!(core.test_format_plugin(&p.id).is_err());
    assert!(matches!(diff(&core), FileDiff::Text { .. }));
    assert!(matches!(preview(&core), PreviewContent::Text { .. }));
    assert!(!core.current_changes(&pid, &NoProgress).unwrap().has_changes);
}

#[test]
fn rejected_packages_do_not_replace_previous_plugin() {
    let tmp = tempfile::tempdir().unwrap();
    let core = Core::open(tmp.path()).unwrap();
    core.install_format_plugin(V1, None).unwrap();
    for raw in [
        b"broken".to_vec(),
        V1.to_vec(),
        rewrite(|m, _| m["extension"] = "docx".into()),
        rewrite(|m, _| m["id"] = "other.ini".into()),
        rewrite(|m, _| m["api_version"] = 9.into()),
        rewrite(|m, _| m["permissions"] = "network".into()),
        rewrite(|_, code| code.push(0)),
        rewrite(|m, code| {
            *code = b"\0asm\x01\0\0\0".to_vec();
            m["sha256"] = lfvm_core::hash::hash_bytes(code).into();
        }),
    ] {
        assert!(core.install_format_plugin(&raw, Some("1.0.0")).is_err());
    }
    assert!(core.uninstall_format_plugin("lfvm.docx").is_err());
    assert_eq!(core.list_format_plugins().unwrap().last().unwrap().version, "1.0.0");
    assert!(core.test_format_plugin("demo.ini").is_ok());
}
