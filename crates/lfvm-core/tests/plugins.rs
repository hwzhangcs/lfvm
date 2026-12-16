use lfvm_core::{
    Core,
    compare::{FileDiff, LineTag},
    content::{PreviewContent, SourceRef},
    formats::DocumentBlock,
    new_id,
    progress::NoProgress,
    version::SaveRequest,
};
use std::fs;

const DOCX: &[u8] = include_bytes!("../../../plugins/office/packages/docx-1.0.0.lfvm-plugin");
const TSV: &[u8] = include_bytes!("../../../plugins/office/packages/tsv-1.0.0.lfvm-plugin");
const INI: &[u8] = include_bytes!("../../../plugins/ini/packages/ini-1.0.0.lfvm-plugin");

#[test]
fn catalog_runs_local_examples_and_rejects_unknown_ids() {
    let temp = tempfile::tempdir().unwrap();
    let core = Core::open(temp.path()).unwrap();
    assert!(core.list_format_plugins().unwrap().is_empty());
    assert!(core.install_format_plugins(&[(DOCX, None), (TSV, None), (DOCX, None)]).is_err());
    assert!(core.list_format_plugins().unwrap().is_empty());
    core.install_format_plugins(&[(DOCX, None), (TSV, None), (INI, None)]).unwrap();
    let plugins = core.list_format_plugins().unwrap();
    assert_eq!(plugins.len(), 3);
    assert!(plugins.iter().any(|p| p.id == "office.docx" && p.enabled));
    assert!(plugins.iter().any(|p| p.id == "office.tsv" && p.enabled));
    for p in plugins {
        let FileDiff::Document { format, changes, .. } = core.test_format_plugin(&p.id).unwrap() else { panic!() };
        assert_eq!(p.extension, format);
        assert!(changes.iter().any(|c| c.tag == LineTag::Insert));
        assert!(changes.iter().any(|c| c.tag == LineTag::Delete));
    }
    assert!(core.set_format_plugin_enabled("unknown", true).is_err());
    assert!(core.test_format_plugin("unknown").is_err());
}

#[test]
fn plugin_selection_survives_restart_and_changes_both_read_paths() {
    let temp = tempfile::tempdir().unwrap();
    let work = temp.path().join("work");
    fs::create_dir(&work).unwrap();
    let db = temp.path().join("history");
    let core = Core::open(&db).unwrap();
    let pid = core.add_project(&work, None).unwrap().project_id;
    let name = "数据.TSV";
    let mut versions = Vec::new();
    for n in ["80", "126"] {
        fs::write(work.join(name), format!("问卷\t\t{n}\r\n")).unwrap();
        fs::write(work.join("报告.docx"), include_bytes!("../../../plugins/office/examples/V1.docx")).unwrap();
        versions.push(
            core.save_version(
                &SaveRequest { project_id: pid.clone(), request_id: new_id(), name: n.into(), note: String::new() },
                &NoProgress,
            )
            .unwrap()
            .version_id,
        );
    }
    let v = SourceRef::Version { version_id: versions[0].clone() };
    let preview = |core: &Core, path: &str| core.preview_file(&pid, &v, path).unwrap().content;
    let diff = |core: &Core, path: &str| core.diff_file(&pid, &versions[0], &versions[1], path).unwrap();
    assert!(matches!(preview(&core, name), PreviewContent::Text { .. }));
    assert!(matches!(diff(&core, name), FileDiff::Text { .. }));
    core.install_format_plugins(&[(DOCX, None), (TSV, None)]).unwrap();
    core.set_format_plugin_enabled("office.docx", false).unwrap();
    drop(core);
    let core = Core::open(db).unwrap();
    let PreviewContent::Document { blocks, .. } = preview(&core, name) else { panic!() };
    assert_eq!(blocks, vec![DocumentBlock::Row { cells: vec!["问卷".into(), "".into(), "80".into()] }]);
    assert!(matches!(diff(&core, name), FileDiff::Document { .. }));
    assert!(matches!(preview(&core, "报告.docx"), PreviewContent::Unsupported { .. }));
    assert!(matches!(diff(&core, "报告.docx"), FileDiff::Unsupported { .. }));
    core.set_format_plugin_enabled("office.docx", true).unwrap();
    assert!(matches!(preview(&core, "报告.docx"), PreviewContent::Document { .. }));
    core.uninstall_format_plugin("office.tsv").unwrap();
    core.uninstall_format_plugin("office.docx").unwrap();
    assert!(matches!(preview(&core, name), PreviewContent::Text { .. }));
    assert!(matches!(diff(&core, name), FileDiff::Text { .. }));
    assert!(matches!(preview(&core, "报告.docx"), PreviewContent::Unsupported { .. }));
    assert!(matches!(diff(&core, "报告.docx"), FileDiff::Unsupported { .. }));
    assert!(!core.current_changes(&pid, &NoProgress).unwrap().has_changes);
}

#[test]
fn corrupt_plugin_catalog_does_not_block_native_readers() {
    let tmp = tempfile::tempdir().unwrap();
    let work = tmp.path().join("work");
    fs::create_dir(&work).unwrap();
    let core = Core::open(tmp.path().join("history")).unwrap();
    let pid = core.add_project(&work, None).unwrap().project_id;
    let mut ids = Vec::new();
    for value in [1u8, 2] {
        fs::write(work.join("note.txt"), value.to_string()).unwrap();
        image::RgbImage::from_pixel(2, 2, image::Rgb([value, 0, 0])).save(work.join("photo.png")).unwrap();
        ids.push(
            core.save_version(
                &SaveRequest {
                    project_id: pid.clone(),
                    request_id: new_id(),
                    name: value.to_string(),
                    note: String::new(),
                },
                &NoProgress,
            )
            .unwrap()
            .version_id,
        );
    }
    fs::write(core.data_dir().join("plugins.sqlite"), b"invalid database file").unwrap();
    assert!(core.list_format_plugins().is_err());
    let src = SourceRef::Version { version_id: ids[0].clone() };
    let preview = |name| core.preview_file(&pid, &src, name).unwrap().content;
    let diff = |name| core.diff_file(&pid, &ids[0], &ids[1], name).unwrap();
    assert!(matches!(preview("note.txt"), PreviewContent::Text { .. }));
    assert!(matches!(preview("photo.png"), PreviewContent::Image { .. }));
    assert!(matches!(diff("note.txt"), FileDiff::Text { .. }));
    assert!(matches!(diff("photo.png"), FileDiff::Image { .. }));
}
