//! 用一个真实的、隔离的项目演示 LFVM 的核心功能。这个流程不启动桌面窗口。

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use lfvm_core::compare::{FileDiff, LineTag};
use lfvm_core::content::{PreviewContent, SourceRef};
use lfvm_core::error::{CoreError, CoreResult, ErrorCode};
use lfvm_core::exclude::{ExclusionRule, RuleType};
use lfvm_core::model::EntryType;
use lfvm_core::ops::restore::WorkspaceOpRequest;
use lfvm_core::ops::single::{FileRestoreRequest, FileTarget};
use lfvm_core::ops::{OpStatus, OperationResult};
use lfvm_core::output::{OutputKind, OutputSource, OutputTarget};
use lfvm_core::progress::NoProgress;
use lfvm_core::scheme::{SwitchRequest, SwitchTarget};
use lfvm_core::search::SearchQuery;
use lfvm_core::storage::ClearRequest;
use lfvm_core::trail::TrailState;
use lfvm_core::version::{SaveRequest, SaveResult};
use lfvm_core::{Core, new_id};

const NOTE: &str = "docs/report.txt";
const OLD: &str = "docs/old.txt";
const NEW: &str = "docs/new.txt";
const IMAGE: &str = "cover.png";
const BINARY: &str = "raw.bin";
const PRIVATE: &str = "private/local.txt";
const EMPTY: &str = "docs/empty";
const V1: &str = "软件工程课程报告\n状态：初稿\n";
const V2: &str = "软件工程课程报告\n状态：核对完成\n";
const V3: &str = "软件工程课程报告\n状态：替代方案专有内容\n";

#[derive(Default)]
struct Options {
    keep: bool,
    out: Option<PathBuf>,
    pace_ms: u64,
}

fn options(args: &[String]) -> Result<Options, String> {
    let mut options = Options::default();
    let mut args = args.iter().map(String::as_str);
    let mut seen_pace = false;
    while let Some(arg) = args.next() {
        let mut value = || args.next().filter(|v| !v.starts_with("--")).ok_or_else(|| format!("{arg} 缺少参数"));
        match arg {
            "--keep" if !options.keep => options.keep = true,
            "--out" if options.out.is_none() => options.out = Some(value()?.into()),
            "--pace-ms" if !seen_pace => {
                options.pace_ms = value()?.parse().map_err(|_| "--pace-ms 需要非负整数".to_owned())?;
                if options.pace_ms > 10_000 {
                    return Err("--pace-ms 最大为 10000".into());
                }
                seen_pace = true;
            }
            _ => return Err(format!("未知或重复的参数：{arg}；请用 lfvm-tools demo --help 查看用法")),
        }
    }
    Ok(options)
}

pub(super) fn cli(args: &[String]) -> Result<(), String> {
    if matches!(args, [arg] if arg == "--help" || arg == "-h") {
        println!(
            "用法：lfvm-tools demo [--out 新报告.md] [--keep] [--pace-ms 毫秒]\n不传项目目录；默认在全新临时目录演示并自动清理。报告不会覆盖现有文件。"
        );
        return Ok(());
    }
    let options = options(args)?;
    let temp = tempfile::Builder::new().prefix("lfvm-demo-").tempdir().map_err(|e| format!("创建演示目录失败：{e}"))?;
    // create_new 原子拒绝覆盖现有文件（包括符号链接）。命令不接受可被递归删除的用户路径。
    let report = options
        .out
        .as_ref()
        .map(|p| OpenOptions::new().write(true).create_new(true).open(p))
        .transpose()
        .map_err(|e| format!("创建报告失败（不会覆盖已有文件）：{e}"))?;
    println!("LFVM 功能验收演示（真实核心 / 独立测试项目）");
    println!("演示目录：{}", temp.path().display());
    let mut run = Run::new(options.pace_ms);
    let result = scenario(temp.path(), &mut run);
    // Core/SQLite 已离开作用域，Windows 上也可安全清理。
    let artifact_note = if options.keep {
        format!("演示数据已保留：{}", temp.keep().display())
    } else {
        match temp.close() {
            Ok(()) => "演示目录已自动清理".to_owned(),
            Err(e) => format!("演示目录清理失败：{e}"),
        }
    };
    println!("{artifact_note}");
    let ok = result.is_ok();
    let mut md = super::header("LFVM 功能验收演示");
    md.push_str(&run.report(&artifact_note, ok));
    if let Some(mut file) = report {
        file.write_all(md.as_bytes()).and_then(|()| file.sync_all()).map_err(|e| format!("写入演示报告失败：{e}"))?;
        println!("报告：{}", options.out.as_ref().expect("已提供报告路径").display());
    }
    println!(
        "{}：{} 项通过、{} 项失败；失败后跳过依赖步骤。",
        if ok { "演示通过" } else { "演示失败" },
        run.passed(),
        run.steps.len() - run.passed()
    );
    result.map_err(|e| format!("演示未通过：{}", error(&e)))
}

struct Step {
    name: &'static str,
    expected: &'static str,
    actual: String,
    ok: bool,
    elapsed_ms: u128,
}

struct Run {
    steps: Vec<Step>,
    pace: Duration,
}

impl Run {
    fn new(pace_ms: u64) -> Self {
        Self { steps: Vec::new(), pace: Duration::from_millis(pace_ms) }
    }

    fn step<T>(
        &mut self,
        name: &'static str,
        expected: &'static str,
        run: impl FnOnce() -> CoreResult<(T, String)>,
    ) -> CoreResult<T> {
        print!("{:02}. {name} …… ", self.steps.len() + 1);
        let _ = std::io::stdout().flush();
        let start = Instant::now();
        let result = run();
        let elapsed_ms = start.elapsed().as_millis();
        let (ok, actual) = match &result {
            Ok((_, actual)) => (true, actual.clone()),
            Err(e) => (false, error(e)),
        };
        println!("[{}] {actual} ({elapsed_ms} ms)", if ok { "通过" } else { "失败" });
        self.steps.push(Step { name, expected, actual, ok, elapsed_ms });
        if ok && !self.pace.is_zero() {
            std::thread::sleep(self.pace);
        }
        result.map(|(value, _)| value)
    }

    fn passed(&self) -> usize {
        self.steps.iter().filter(|s| s.ok).count()
    }

    fn report(&self, artifacts: &str, ok: bool) -> String {
        let cell = |s: &str| s.replace('|', "\\|").replace(['\r', '\n'], " ");
        let mut md = format!(
            "- 范围：真实 Rust 核心、SQLite 与文件系统；不启动 Tauri 窗口。\n- 测试数据：脚本生成的课程报告、PNG、二进制文件、空目录和零字节文件。\n- 结果：{}（{} 项通过、{} 项失败；失败后续依赖步骤不执行）。\n- {}\n\n| 序号 | 功能 | 预期 | 实际 | 结果 | 耗时（ms） |\n|---|---|---|---|---|---:|\n",
            if ok { "通过" } else { "失败" },
            self.passed(),
            self.steps.len() - self.passed(),
            cell(artifacts)
        );
        for (i, s) in self.steps.iter().enumerate() {
            md.push_str(&format!(
                "| {} | {} | {} | {} | {} | {} |\n",
                i + 1,
                s.name,
                s.expected,
                cell(&s.actual),
                if s.ok { "通过" } else { "失败" },
                s.elapsed_ms
            ));
        }
        md
    }
}

fn error(e: &CoreError) -> String {
    let path = e.path.as_deref().map_or_else(String::new, |p| format!("（{p}）"));
    format!("{:?}：{}{path}", e.code, e.message)
}

fn check(ok: bool, message: impl Into<String>) -> CoreResult<()> {
    if ok { Ok(()) } else { Err(CoreError::new(ErrorCode::Internal, message)) }
}

fn must<T>(value: Option<T>, message: &str) -> CoreResult<T> {
    value.ok_or_else(|| CoreError::new(ErrorCode::Internal, message))
}

fn has_text(root: &Path, path: &str, expected: &str) -> CoreResult<()> {
    let p = root.join(path);
    let content = fs::read_to_string(&p).map_err(|e| CoreError::io(e, &p))?;
    check(content == expected, format!("{path} 内容与预期不符"))
}

fn save(core: &Core, pid: &str, name: &str) -> CoreResult<SaveResult> {
    core.save_version(
        &SaveRequest {
            project_id: pid.to_owned(),
            request_id: new_id(),
            name: name.to_owned(),
            note: "功能验收演示".into(),
        },
        &NoProgress,
    )
}

fn source(id: &str) -> SourceRef {
    SourceRef::Version { version_id: id.to_owned() }
}

fn save_image(root: &Path, color: [u8; 3], width: u32) -> CoreResult<()> {
    image::RgbImage::from_pixel(width, width / 2, image::Rgb(color))
        .save(root.join(IMAGE))
        .map_err(|e| CoreError::new(ErrorCode::Io, format!("生成 PNG 失败：{e}")))
}

fn operation_ok(r: &OperationResult) -> CoreResult<()> {
    check(
        r.status == OpStatus::Succeeded && r.failed.is_empty() && r.pending.is_empty(),
        format!("{}：{}", r.status.as_str(), r.message),
    )
}

fn restore_file(
    core: &Core,
    pid: &str,
    from: SourceRef,
    to: &FileTarget,
    must_confirm: bool,
) -> CoreResult<OperationResult> {
    let plan = core.check_file_restore(pid, &from, NOTE, to)?;
    check(plan.exists == must_confirm && plan.confirm_token.is_some() == must_confirm, "单文件恢复确认状态错误")?;
    let r = core.restore_file(
        &FileRestoreRequest {
            project_id: pid.to_owned(),
            request_id: new_id(),
            source: from,
            path: NOTE.into(),
            confirm_token: plan.confirm_token,
        },
        to,
        &NoProgress,
    )?;
    operation_ok(&r)?;
    Ok(r)
}

fn restore(core: &Core, pid: &str, version: &str) -> CoreResult<OperationResult> {
    let plan = core.plan_restore(pid, version, &NoProgress)?;
    check(plan.conflicts.is_empty() && !plan.items.is_empty(), "整版恢复的影响清单应当有改动且无冲突")?;
    let r = core.restore_version(
        &WorkspaceOpRequest {
            project_id: pid.to_owned(),
            request_id: new_id(),
            version_id: version.to_owned(),
            fingerprint: plan.fingerprint,
        },
        &NoProgress,
    )?;
    operation_ok(&r)?;
    Ok(r)
}

fn switch(core: &Core, pid: &str, target: SwitchTarget) -> CoreResult<()> {
    let check_result = core.check_switch(pid, &target, &NoProgress)?;
    check(!check_result.unsaved, "切换前不应存在未保存变化")?;
    let impact = must(check_result.impact, "切换方案缺少影响清单")?;
    let result = core.switch_scheme(
        &SwitchRequest { project_id: pid.to_owned(), request_id: new_id(), target, fingerprint: impact.fingerprint },
        &NoProgress,
    )?;
    operation_ok(&result)
}

fn output(
    core: &Core,
    pid: &str,
    root: &Path,
    name: &str,
    from: OutputSource,
    kind: OutputKind,
) -> CoreResult<PathBuf> {
    let result = core.output_version(
        pid,
        &new_id(),
        kind,
        &from,
        &OutputTarget { parent: root.to_owned(), folder_name: name.to_owned() },
        &NoProgress,
    )?;
    check(
        result.status == OpStatus::Succeeded && result.failed.is_empty() && result.files_written == result.total_files,
        format!("输出 {name} 失败：{}", result.message),
    )?;
    let folder = root.join(name);
    check(
        core.output_path(pid, &result.operation_id)? == lfvm_core::paths::canonical(&folder)?,
        "操作记录的输出目录不正确",
    )?;
    Ok(folder)
}

// 路径和文件字节一起比较，防止只用状态码证明真实文件操作成功。
type FileTree = Vec<(PathBuf, Option<Vec<u8>>)>;

fn tree(root: &Path) -> CoreResult<FileTree> {
    fn walk(root: &Path, dir: &Path, entries: &mut FileTree) -> CoreResult<()> {
        for child in fs::read_dir(dir)? {
            let child = child?;
            let path = child.path();
            let ty = child.file_type()?;
            let rel = path.strip_prefix(root).expect("目录遍历只取得根目录内的路径").to_owned();
            if ty.is_dir() {
                entries.push((rel, None));
                walk(root, &path, entries)?;
            } else {
                check(ty.is_file(), "演示目录不应出现特殊文件或链接")?;
                entries.push((rel, Some(fs::read(&path)?)));
            }
        }
        Ok(())
    }
    let mut entries = Vec::new();
    walk(root, root, &mut entries)?;
    entries.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(entries)
}

fn tracked_tree(root: &Path) -> CoreResult<FileTree> {
    let mut files = tree(root)?;
    files.retain(|(path, _)| !path.starts_with("private"));
    Ok(files)
}

fn scenario(root: &Path, run: &mut Run) -> CoreResult<()> {
    let project = root.join("课程设计演示");
    let artifacts = root.join("演示产物");
    let (core, pid) =
        run.step("加入项目与设置排除项", "加入后没有自动保存；排除规则生效", || {
            fs::create_dir_all(project.join(EMPTY))?;
            fs::create_dir_all(project.join("private"))?;
            fs::create_dir(&artifacts)?;
            fs::write(project.join(NOTE), V1)?;
            fs::write(project.join(OLD), "第一版附件\n")?;
            fs::write(project.join(PRIVATE), "不进入历史：第一版\n")?;
            fs::write(project.join("zero.txt"), [])?;
            fs::write(project.join(BINARY), [0, 255, 1, 2])?;
            save_image(&project, [30, 100, 220], 320)?;
            let core = Core::open(root.join("历史数据"))?;
            check(core.check_new_project(&project)?.previous.is_none(), "新目录不应带原历史")?;
            let pid = core.add_project(&project, None)?.project_id;
            let projects = core.list_projects()?;
            check(projects.len() == 1 && projects[0].project_id == pid, "项目列表不正确")?;
            let overview = core.open_project(&pid)?;
            check(overview.version_count == 0 && overview.baseline.is_none(), "加入项目时不应自动保存")?;
            let mut rules: Vec<_> = core.exclusion_rules(&pid)?.into_iter().map(|v| v.rule).collect();
            rules.push(ExclusionRule {
                relative_path: "private".into(),
                entry_type: RuleType::Directory,
                is_system_default: false,
                enabled: true,
            });
            core.save_exclusion_rules(&pid, &rules)?;
            check(
                core.list_workspace_dir(&pid, None)?.iter().any(|v| v.path == "private" && v.excluded),
                "工作区没有标记排除目录",
            )?;
            Ok(((core, pid), "项目列表新增 1 项、0 个版本；private/ 显示为已排除".into()))
        })?;

    let (a, b, tree_v1, tree_v2) = run.step(
        "扫描变化与保存两个版本",
        "第二版保存前识别新增、修改、删除；保存后无未保存变化",
        || {
            let tree_v1 = tracked_tree(&project)?;
            let first = save(&core, &pid, "初稿")?;
            check(first.seq == 1 && first.file_count == 5, "初稿文件数或版本号错误")?;
            fs::write(project.join(NOTE), V2)?;
            fs::remove_file(project.join(OLD))?;
            fs::write(project.join(NEW), "第二版附件\n")?;
            fs::write(project.join(PRIVATE), "不进入历史：保留本地修改\n")?;
            fs::write(project.join(BINARY), [0, 255, 2, 3, 4])?;
            save_image(&project, [220, 90, 45], 640)?;
            let c = core.current_changes(&pid, &NoProgress)?;
            check(
                c.baseline_version_id.as_deref() == Some(first.version_id.as_str())
                    && c.has_changes
                    && (c.counts.added, c.counts.modified, c.counts.deleted) == (1, 3, 1),
                format!("扫描变化计数不正确：{:?}", c.counts),
            )?;
            let second = save(&core, &pid, "提交稿")?;
            check(
                second.seq == 2 && !core.current_changes(&pid, &NoProgress)?.has_changes,
                "保存后版本号或工作区状态不正确",
            )?;
            Ok((
                (first.version_id, second.version_id, tree_v1, tracked_tree(&project)?),
                format!(
                    "V1、V2；新增 {}，修改 {}，删除 {}，排除项不进入历史",
                    c.counts.added, c.counts.modified, c.counts.deleted
                ),
            ))
        },
    )?;

    run.step("时间地图、历史清单及预览", "V2 的父版本为 V1；空目录和零字节文件保留；读取不改工作区", || {
        let before = tree(&project)?;
        let map = core.time_map(&pid)?;
        check(map.nodes.len() == 2 && map.default_head.as_deref() == Some(b.as_str()) && map.nodes.iter().any(|n| n.version_id == b && n.parent_version_id.as_deref() == Some(a.as_str())), "时间地图版本链不完整")?;
        let files = core.version_files(&pid, &a)?;
        check(files.iter().any(|f| f.path == EMPTY && f.entry_type == EntryType::Directory)
            && files.iter().any(|f| f.path == "zero.txt" && f.size == Some(0) && f.available)
            && files.iter().all(|f| !f.path.starts_with("private")), "历史清单的空目录、零字节文件或排除项错误")?;
        check(matches!(core.preview_file(&pid, &source(&a), NOTE)?.content, PreviewContent::Text { text, .. } if text == V1), "历史文本预览未读到 V1")?;
        check(matches!(core.preview_file(&pid, &source(&a), IMAGE)?.content, PreviewContent::Image { info, .. } if info.width == 320 && info.height == 160), "历史图片预览尺寸错误")?;
        check(matches!(core.preview_file(&pid, &source(&a), BINARY)?.content, PreviewContent::Unsupported { .. }), "二进制预览未降级")?;
        check(tree(&project)? == before, "浏览历史时改变了工作区")?;
        Ok(((), format!("V1 → V2；V1 清单 {} 项；文本及 PNG 可预览，二进制只显示状态", files.len())))
    })?;

    run.step("双向版本比较", "交换 A/B 后新增与删除反向；文本按行、图片分别比较", || {
        let ab = core.compare_versions(&pid, &a, &b, None)?;
        let ba = core.compare_versions(&pid, &b, &a, None)?;
        use lfvm_core::compare::CompareKind::{Added, Deleted};
        check(ab.items.iter().any(|i| i.path == NEW && i.kind == Added) && ba.items.iter().any(|i| i.path == NEW && i.kind == Deleted)
            && ab.items.iter().any(|i| i.path == OLD && i.kind == Deleted) && ba.items.iter().any(|i| i.path == OLD && i.kind == Added), "交换 A/B 后文件状态不正确")?;
        let text = core.diff_file(&pid, &a, &b, NOTE)?;
        check(matches!(text, FileDiff::Text { lines, .. } if lines.iter().any(|l| l.tag == LineTag::Delete && l.text.contains("初稿")) && lines.iter().any(|l| l.tag == LineTag::Insert && l.text.contains("核对完成"))), "文本行差异不正确")?;
        check(matches!(core.diff_file(&pid, &a, &b, IMAGE)?, FileDiff::Image { a: Some(x), b: Some(y) }
            if x.hash != y.hash && x.info.as_ref().is_some_and(|i| i.width == 320) && y.info.as_ref().is_some_and(|i| i.width == 640)), "图片并排比较未返回两侧正确数据")?;
        check(matches!(core.diff_file(&pid, &a, &b, BINARY)?, FileDiff::Unsupported { .. }), "二进制比较未降级")?;
        Ok(((), format!("{} 个差异项；文本显示‘初稿 → 核对完成’，图片宽度 320 → 640", ab.items.len())))
    })?;

    run.step(
        "搜索、文件轨迹与缩略图",
        "两版可搜索到同一文件；轨迹按版本顺序标记变化；生成真实缩略图",
        || {
            let hits = core.search_files(
                &pid,
                &SearchQuery { name: Some("report".into()), scope: Some(SwitchTarget::Default), ..Default::default() },
            )?;
            check(hits.total == 2 && hits.hits.iter().all(|h| h.path == NOTE), "搜索未命中两个版本的报告")?;
            let trail = core.file_trail(&pid, NOTE, &SwitchTarget::Default)?;
            check(
                trail.still_present
                    && trail.entries.len() == 2
                    && trail.entries[0].version.version_id == a
                    && trail.entries[1].version.version_id == b
                    && trail.entries[1].state == TrailState::Changed
                    && trail.entries[0].hash != trail.entries[1].hash,
                "文件轨迹不匹配两个版本",
            )?;
            let preview = core.preview_file(&pid, &source(&b), IMAGE)?;
            core.ensure_thumbnail(&pid, &preview.hash)?;
            let png = core.thumbnail_bytes(&pid, &preview.hash)?;
            let thumb = image::load_from_memory(&png)
                .map_err(|e| CoreError::new(ErrorCode::Internal, format!("缩略图不是可解码的图片：{e}")))?;
            check(thumb.width() == 256 && thumb.height() == 128, "缩略图未缩至最长边 256 或未保持宽高比")?;
            Ok((
                (),
                format!("{} 个搜索结果；V1 → V2 内容已变化；缩略图 {}×{}", hits.total, thumb.width(), thumb.height()),
            ))
        },
    )?;

    let backup_id = run.step(
        "单文件恢复、安全备份与找回",
        "原位恢复 V1 前先备份 V2；可从备份另存找回",
        || {
            let r = restore_file(&core, &pid, source(&a), &FileTarget::Original, true)?;
            has_text(&project, NOTE, V1)?;
            let backup_id = must(r.backup_id, "原位替换时没有生成安全备份")?;
            let detail = core.operation_detail(&pid, &r.operation_id)?;
            check(
                detail.summary.backup.is_some_and(|b| b.recoverable && b.backup_id == backup_id)
                    && detail.items.iter().any(|i| i.path == NOTE && i.backed_up),
                "操作记录没有标记可恢复的安全备份",
            )?;
            let backup = SourceRef::Backup { backup_id: backup_id.clone() };
            restore_file(&core, &pid, backup, &FileTarget::SaveAs(artifacts.clone()), false)?;
            has_text(&artifacts, "report.txt", V2)?;
            has_text(&project, NOTE, V1)?;
            Ok((backup_id, "工作区恢复为 V1；V2 已从安全备份找回到演示产物/report.txt".into()))
        },
    )?;

    run.step(
        "整版恢复与排除项保护",
        "恢复增删改、保留被排除的本地内容，不移动历史末端",
        || {
            let r = restore(&core, &pid, &a)?;
            has_text(&project, NOTE, V1)?;
            has_text(&project, OLD, "第一版附件\n")?;
            check(tracked_tree(&project)? == tree_v1, "整版恢复后的文件和目录不符合 V1")?;
            has_text(&project, PRIVATE, "不进入历史：保留本地修改\n")?;
            check(core.time_map(&pid)?.default_head.as_deref() == Some(b.as_str()), "整版恢复错误地改变了历史末端")?;
            restore(&core, &pid, &b)?;
            has_text(&project, NOTE, V2)?;
            check(
                tracked_tree(&project)? == tree_v2 && !core.current_changes(&pid, &NoProgress)?.has_changes,
                "恢复到末端后的工作区不符合 V2",
            )?;
            Ok((
                (),
                format!(
                    "恢复 V1 共执行 {} 项；排除目录仍是本地内容，历史末端仍为 V2；随后恢复到 V2",
                    r.completed.len()
                ),
            ))
        },
    )?;

    let (scheme, side, tree_v3) = run.step(
        "方案创建、改名、保存与切换",
        "从 V1 创建方案并保存 V3；切回默认历史读取 V2",
        || {
            let id = core.create_scheme(&pid, &a, "草案")?.scheme_id;
            core.rename_scheme(&pid, &id, "替代方案")?;
            switch(&core, &pid, SwitchTarget::Scheme { scheme_id: id.clone() })?;
            has_text(&project, NOTE, V1)?;
            fs::write(project.join(NOTE), V3)?;
            let v3 = save(&core, &pid, "替代方案稿")?;
            let tree_v3 = tracked_tree(&project)?;
            let map = core.time_map(&pid)?;
            check(
                map.active_scheme_id.as_deref() == Some(id.as_str())
                    && map
                        .schemes
                        .iter()
                        .any(|s| s.scheme_id == id && s.head_version_id == v3.version_id && s.name == "替代方案")
                    && map
                        .nodes
                        .iter()
                        .any(|n| n.version_id == v3.version_id && n.parent_version_id.as_deref() == Some(a.as_str())),
                "方案改名、末端或父版本不正确",
            )?;
            switch(&core, &pid, SwitchTarget::Default)?;
            has_text(&project, NOTE, V2)?;
            check(
                map.default_head.as_deref() == Some(b.as_str()) && core.time_map(&pid)?.active_scheme_id.is_none(),
                "切换没有回到默认历史",
            )?;
            Ok(((id, v3.version_id, tree_v3), format!("默认 V1 → V2，替代方案 V1 → V{}；已切回默认", v3.seq)))
        },
    )?;

    run.step(
        "并排展开与独立导出",
        "默认与替代方案分别展开；导出的 V1 保留空目录和零字节文件",
        || {
            let before = tree(&project)?;
            let left = output(
                &core,
                &pid,
                &artifacts,
                "展开-默认",
                OutputSource::Version { version_id: b.clone() },
                OutputKind::Expand,
            )?;
            let right = output(
                &core,
                &pid,
                &artifacts,
                "展开-替代",
                OutputSource::Scheme { scheme_id: scheme.clone() },
                OutputKind::Expand,
            )?;
            let exported = output(
                &core,
                &pid,
                &artifacts,
                "导出-V1",
                OutputSource::Version { version_id: a.clone() },
                OutputKind::Export,
            )?;
            has_text(&left, NOTE, V2)?;
            has_text(&right, NOTE, V3)?;
            has_text(&exported, NOTE, V1)?;
            check(
                tree(&left)? == tree_v2 && tree(&right)? == tree_v3 && tree(&exported)? == tree_v1,
                "展开或导出的目录及字节内容不符合对应版本",
            )?;
            check(tree(&project)? == before, "展开或导出改变了工作区")?;
            Ok(((), "已生成 3 个副本，分别核对 V2、V3、V1；项目工作区未变".into()))
        },
    )?;

    run.step(
        "存储清理与历史占位",
        "保护默认末端；释放废弃方案内容，保留时间地图占位和操作记录",
        || {
            let storage = core.storage_report(&pid)?;
            check(
                storage.versions.iter().any(|v| v.version.version_id == b && v.protected.is_some()),
                "默认末端未显示为受保护",
            )?;
            // 切回默认历史时也会备份 V3；一并清理可清理的备份才能真正释放其内容对象。
            let backups: Vec<_> =
                storage.backups.into_iter().filter(|v| v.protected.is_none()).map(|v| v.backup_id).collect();
            let backup_count = backups.len();
            check(backups.contains(&backup_id), "用于演示的安全备份未列为可清理")?;
            let clear = core.clear_storage(
                &pid,
                &ClearRequest {
                    request_id: new_id(),
                    versions: vec![side.clone(), b.clone()],
                    backups,
                    schemes: vec![scheme.clone()],
                },
            )?;
            let done = clear.items.iter().filter(|item| item.ok).count();
            check(
                clear.items.len() == backup_count + 3
                    && done == backup_count + 2
                    && clear.items.iter().any(|i| i.label == "V2" && !i.ok)
                    && clear.freed_bytes > 0,
                format!(
                    "未按预期清理或保护；释放 {} 字节，待回收 {} 字节：{:?}",
                    clear.freed_bytes, clear.pending_gc_bytes, clear.items
                ),
            )?;
            let map = core.time_map(&pid)?;
            check(
                map.nodes.iter().any(|n| n.version_id == side && n.cleared)
                    && map.nodes.iter().any(|n| n.version_id == b && !n.cleared),
                "清理后节点状态错误",
            )?;
            check(
                core.list_operations(&pid)?
                    .iter()
                    .any(|o| o.backup.as_ref().is_some_and(|v| v.backup_id == backup_id && !v.recoverable)),
                "清理备份后未保留操作记录",
            )?;
            has_text(&artifacts.join("展开-替代"), NOTE, V3)?;
            Ok((
                (),
                format!(
                    "清理 {backup_count} 份安全备份，共释放 {} 字节；V2 受保护，V3 保留占位，导出的副本仍在",
                    clear.freed_bytes
                ),
            ))
        },
    )?;

    run.step(
        "关闭重开、移除与重新关联",
        "跨重开可读历史；移除不删除工作区；重新加入可沿用原历史",
        || {
            drop(core);
            let core = Core::open(root.join("历史数据"))?;
            check(core.open_project(&pid)?.baseline.is_some_and(|v| v.version_id == b), "重新打开后未保留比较基准")?;
            let before = tree(&project)?;
            core.remove_project(&pid)?;
            check(core.list_projects()?.is_empty() && tree(&project)? == before, "移除没有更新列表，或改动了项目文件")?;
            let previous = must(core.check_new_project(&project)?.previous, "重新加入时没有发现原历史")?;
            let readded = core.add_project(&project, Some(&previous.project_id))?;
            check(
                readded.project_id == pid && core.open_project(&pid)?.version_count == 3,
                "重新关联未恢复原项目历史",
            )?;
            Ok(((), "重开后比较基准仍为 V2；移除前后文件逐字节一致；重新关联后保留 3 个历史节点".into()))
        },
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failed_step_is_recorded() {
        let mut run = Run::new(0);
        let result =
            run.step::<()>("一个检查", "应该成功", || Err(CoreError::new(ErrorCode::Internal, "测试 | 失败")));
        assert!(result.is_err());
        assert_eq!(run.passed(), 0);
        assert!(run.report("测试目录已清理", false).contains("测试 \\| 失败"));
    }

    #[test]
    fn rejects_unsafe_or_ambiguous_demo_arguments() {
        for args in [
            ["--out", "--keep"],
            ["--pace-ms", "-1"],
            ["--pace-ms", "10001"],
            ["--keep", "--keep"],
            ["real-project", "--keep"],
        ] {
            assert!(options(&args.map(str::to_owned)).is_err());
        }
    }
}
