use lfvm_core::{
    Core,
    compare::{FileDiff, LineTag},
    content::{PreviewContent, SourceRef},
    formats::DocumentBlock,
    new_id,
    output::{OutputKind, OutputSource, OutputTarget},
    progress::NoProgress,
    version::SaveRequest,
};
use std::{
    fs,
    io::{Cursor, Write},
};
use zip::{ZipWriter, write::SimpleFileOptions};

fn package(xml: &str) -> Vec<u8> {
    let mut z = ZipWriter::new(Cursor::new(Vec::new()));
    z.start_file("[Content_Types].xml", SimpleFileOptions::default()).unwrap();
    z.write_all(br#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/></Types>"#).unwrap();
    z.start_file("word/document.xml", SimpleFileOptions::default()).unwrap();
    z.write_all(xml.as_bytes()).unwrap();
    z.finish().unwrap().into_inner()
}
fn doc(body: &str) -> Vec<u8> {
    package(&format!(
        r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>{body}</w:body></w:document>"#
    ))
}
fn save(core: &Core, id: &str) -> String {
    core.save_version(
        &SaveRequest { project_id: id.into(), request_id: new_id(), name: new_id(), note: String::new() },
        &NoProgress,
    )
    .unwrap()
    .version_id
}

#[test]
fn docx_preview_compare_reverse_and_export() {
    let tmp = tempfile::tempdir().unwrap();
    let work = tmp.path().join("work");
    fs::create_dir(&work).unwrap();
    let core = Core::open(tmp.path().join("history")).unwrap();
    core.install_format_plugin(include_bytes!("../../../plugins/office/packages/docx-1.0.0.lfvm-plugin"), None)
        .unwrap();
    let pid = core.add_project(&work, None).unwrap().project_id;
    let path = "报告.DOCX";
    let file = work.join(path);
    let make = |value: &str| {
        doc(&format!(
            r#"<w:p><w:pPr><w:pStyle w:val="Heading1"/></w:pPr><w:r><w:t>调研</w:t></w:r></w:p>
 <w:p><w:r><w:t>甲 &amp; </w:t></w:r><w:r><w:t>乙</w:t><w:br/><w:t>行</w:t></w:r></w:p>
 <w:tbl><w:tr><w:tc><w:p><w:r><w:t>问卷</w:t></w:r></w:p></w:tc><w:tc><w:p><w:r><w:t>{value}</w:t></w:r></w:p></w:tc></w:tr></w:tbl>"#
        ))
    };
    let bytes = make("80");
    fs::write(&file, &bytes).unwrap();
    let a = save(&core, &pid);
    fs::write(&file, make("126")).unwrap();
    let b = save(&core, &pid);
    fs::remove_file(&file).unwrap();
    fs::write(work.join("留存.txt"), "ok").unwrap();
    let c = save(&core, &pid);
    let preview = core.preview_file(&pid, &SourceRef::Version { version_id: a.clone() }, path).unwrap();
    let PreviewContent::Document { blocks, .. } = preview.content else { panic!() };
    assert_eq!(
        blocks,
        vec![
            DocumentBlock::Heading { text: "调研".into() },
            DocumentBlock::Paragraph { text: "甲 & 乙\n行".into() },
            DocumentBlock::Row { cells: vec!["问卷".into(), "80".into()] }
        ]
    );
    for (from, to, val) in [(&a, &b, "126"), (&b, &a, "80")] {
        let FileDiff::Document { changes, .. } = core.diff_file(&pid, from, to, path).unwrap() else { panic!() };
        assert_eq!(
            changes.iter().map(|c| c.tag).collect::<Vec<_>>(),
            [LineTag::Equal, LineTag::Equal, LineTag::Delete, LineTag::Insert]
        );
        assert_eq!(changes[3].block, DocumentBlock::Row { cells: vec!["问卷".into(), val.into()] });
    }
    for (from, to, tag) in [(&a, &c, LineTag::Delete), (&c, &a, LineTag::Insert)] {
        let FileDiff::Document { changes, .. } = core.diff_file(&pid, from, to, path).unwrap() else { panic!() };
        assert_eq!(changes.len(), 3);
        assert!(changes.iter().all(|c| c.tag == tag));
    }
    core.output_version(
        &pid,
        &new_id(),
        OutputKind::Export,
        &OutputSource::Version { version_id: a },
        &OutputTarget { parent: tmp.path().into(), folder_name: "导出".into() },
        &NoProgress,
    )
    .unwrap();
    assert_eq!(fs::read(tmp.path().join("导出").join(path)).unwrap(), bytes);
    assert!(!file.exists());
}

#[test]
fn formatting_does_not_change_text() {
    let tmp = tempfile::tempdir().unwrap();
    let work = tmp.path().join("work");
    fs::create_dir(&work).unwrap();
    let core = Core::open(tmp.path().join("history")).unwrap();
    core.install_format_plugin(include_bytes!("../../../plugins/office/packages/docx-1.0.0.lfvm-plugin"), None)
        .unwrap();
    let pid = core.add_project(&work, None).unwrap().project_id;
    let path = "格式.docx";
    let file = work.join(path);
    fs::write(&file, doc("<w:p><w:r><w:t>甲乙</w:t></w:r></w:p>")).unwrap();
    let a = save(&core, &pid);
    fs::write(&file, doc("<w:p><w:r><w:t>甲</w:t></w:r><w:r><w:rPr><w:b/></w:rPr><w:t>乙</w:t></w:r></w:p>")).unwrap();
    let b = save(&core, &pid);
    let FileDiff::Document { changes, file_changed, .. } = core.diff_file(&pid, &a, &b, path).unwrap() else {
        panic!()
    };
    assert!(file_changed);
    assert_eq!(changes.len(), 1);
    assert_eq!(changes[0].tag, LineTag::Equal);
    for bad in [
        b"fake".to_vec(),
        b"PK\x03\x04".to_vec(),
        package("<bad>"),
        package("<!DOCTYPE x [<!ENTITY a 'test'>]><x/>"),
        doc(&" ".repeat(4194305)),
        doc(&"<w:p/>".repeat(5001)),
    ] {
        fs::write(&file, bad).unwrap();
        let v = save(&core, &pid);
        assert!(matches!(core.diff_file(&pid, &a, &v, path).unwrap(), FileDiff::Unsupported { .. }));
        assert!(matches!(
            core.preview_file(&pid, &SourceRef::Version { version_id: v }, path).unwrap().content,
            PreviewContent::Unsupported { .. }
        ));
    }
}
