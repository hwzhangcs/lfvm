# LFVM 本地插件仓库与 API v1

## 外部插件

在插件仓库点「导入插件」，选择 1 到 8 个 .lfvm-plugin 包，核对清单和摘要后安装。使用插件卡片更新或卸载。支持离线 WebAssembly 解析器，详见[包格式、执行接口与示例工程](../plugins/README.md)。

## 使用插件仓库

从首页右上角或项目左侧打开「插件仓库」。在「格式插件」中搜索名称或扩展名，点「运行样例」可直接对比插件自带的两份数据并查看 JSON。点「查看清单」可查看 ID、版本、接口版本、扩展名、输入上限、能力和启用状态。插件开关影响当前历史库中的所有项目，重启有效。开关不改变原件、保存方式或导出结果。

| 插件 ID | 默认状态 | 启用后 | 停用后 |
| --- | --- | --- | --- |
| office.docx | 导入后启用 | 标题、段落和普通表格行 | 文件级变化 |
| office.tsv | 导入后启用 | 每行一块，按制表符分格 | 通用文本预览和逐行比较 |

TSV 支持 UTF-8 和带 BOM 的 UTF-16，保留空单元格，不处理引号、转义或多行字段。最多 10 MiB、5000 行、每行 128 列、总计 20000 格。

## 桌面接口

在应用前端通过 `apps/desktop/src/api/index.ts` 导入 `api` 和 `FormatPluginAPI`。调用返回 Promise，异常按 CoreError 处理。以下代码可放在 src/pages 下的异步函数中。

```ts
import { api, type FormatPluginAPI } from "../api"

async function inspect(client: FormatPluginAPI = api) {
  const plugins = await client.listFormatPlugins()
  if (!plugins.length) return plugins
  const sample = await client.testFormatPlugin(plugins[0].id)
  if (sample.kind === "document") console.table(sample.changes)
  return plugins
}
```

| TypeScript | Tauri 命令 | 结果 |
| --- | --- | --- |
| pickFormatPlugins() | pick_format_plugins | 多选插件包，返回 PluginCandidate[]，取消时为空 |
| discardFormatPlugins(digests) | discard_format_plugins | 取消时按顺序核对并释放所选包，旧摘要不能再次安装 |
| installFormatPlugins(digests) | install_format_plugins | 按选择顺序传入完整包摘要，成功后返回 PluginInfo[] |
| pickFormatPlugin() | pick_format_plugin | 弹出文件选择器，返回 PluginCandidate 或 null |
| installFormatPlugin(sha256) | install_format_plugin | 确认选择的包，安装或更新后返回 PluginInfo |
| uninstallFormatPlugin(id) | uninstall_format_plugin | 仅限已安装的外部插件 |
| listFormatPlugins() | list_format_plugins | PluginInfo[] |
| setFormatPluginEnabled(id, enabled) | set_format_plugin_enabled | 更新后的 PluginInfo |
| testFormatPlugin(id) | test_format_plugin | 使用包内样例产生 FileDiff，无需启用 |
| previewFile(projectId, source, path) | preview_file | 历史 FilePreview |
| diffFile(projectId, versionA, versionB, path) | diff_file | 指定相对路径的 FileDiff |

启停和样例运行仅接受已注册或已安装的 ID。source 为版本或安全备份，path 使用项目内相对路径。格式插件停用后，读取调用回到原有通用路径。界面会清除预览和比较缓存。

## 接入新格式

参考 [office](../plugins/office) 或 [ini](../plugins/ini) 的源码和构建脚本。声明独立 ID、格式、版本号和输入上限，提供两个样例并导出 ABI 1 的 alloc、extract 和 memory。宿主校验内容并统一比较和渲染。运行 `cargo test --locked -p lfvm-core --test plugins` 验证三个包的原子导入和重启后的启停状态。

## 已实现的 DOCX 首版

在时间地图选中版本，打开「查看文件」并选中 .docx。也可以选两个版本进行比较，切换「对比」「A 原文」「B 原文」和「只看改动」。比较按段落、常见标题和普通表格行进行，替换一块显示为删除旧块和插入新块。文件变化但提取结果相同时单独提示。A、B 原文指提取到的内容。精确排版、图片、批注、嵌套表格和修订历史未还原。

Word 插件源码位于 plugins/office/src/docx.rs。按扩展名查找解析器，读取并校验对象，在内存中处理 DOCX 的 word/document.xml。仅支持 UTF-8 主文档。压缩文件上限 20 MiB，包内条目最多 2048，正文 XML 上限 4 MiB，最多 5000 块。不可处理时保留文件变化和原因。预览和比较不会写回原件。

运行 `cargo test --locked -p lfvm-core --test docx` 可验证历史预览、正反向比较、单侧缺失、仅加粗、异常输入及逐字节导出。下文为扩展规划，包含尚未实现的能力。

## 先用一份调研报告验证价值

演示时，在「时间地图」选 V1 和 V2，打开「调研报告.docx」。左侧显示版本间的文件变化，右侧显示以下样例。

| 位置 | V1 | V2 | 操作 |
| --- | --- | --- | --- |
| 第二章 › 问卷回收 › 第 1 段 | 回收 80 份 | 回收 126 份 | 高亮数字，展开上下文 |
| 第二章 › 表 1 › 有效问卷 | 76 | 120 | 在原表定位单元格 |
| 第三章 › 开放建议 | 无 | 考试周开放至 23 点 | 跳转到新增段落 |
| 附录 › 封面图 | 旧图 | 新图 | 并排查看 |

首版只承诺正文、标题、普通表格的内容预览及段落级比较。下一版增加段内标记、表格对齐和内嵌图比较。分页、浮动图、字体布局、修订、批注、脚注和样式变化分别标注支持范围。无法识别的部分显示「仅比较了部分内容」。两个文件哈希不同且提取出的正文相同，应提示「已比较的正文相同，文件仍有变化」。

## 让插件只负责理解文件

1. LFVM 继续按原始字节保存对象、计算哈希和恢复文件。插件只在用户预览或比较时运行。卸载插件后仍能导出原文档。
2. 从 crates/lfvm-core/src/content.rs 的 preview_file 和 compare.rs 的 diff_file 接入。现有 preview_object、diff_objects 主要接收对象哈希，调用层补充扩展名提示。先核对内容签名和包内结构，扩展名只用来筛选候选。比较两侧分别识别，支持新增、删除及格式切换。
3. 第一版做内置 Rust 解析器和注册表，提供 detect、extract 两个入口。extract 返回有序块、定位信息、已覆盖范围和警告。宿主根据有序块做默认比较。复杂格式以后可以提供专有对齐方法。前端扩展 PreviewContent 和 FileDiff，统一绘制，保留现有文本和图片路径。
4. DOCX 读取包内主文档及受支持的内部关系。按文档顺序解析标题、段落、表格，合并同一段中的文字片段，保留换行和制表符。先用标题路径和相同段落当锚点，再对相邻变更做段内比较。避免只因字体拆分产生误报。重复段落或表格行无法可靠匹配时展示删除和新增。
5. 后续若加入历史全文检索，复用 extract 的结果，按项目、对象哈希、插件版本和解析选项缓存。默认按需处理，索引需用户开启，可单独清理，清理项目时一并删除。

## 远程仓库发布规划（尚未实现）

先把官方解析器放在主仓库随应用发布。第二个格式验证接口后，再建立独立的 lfvm-plugins 仓库，包含目录清单、每个插件的源码、样例、预期结果和兼容性测试。本地外部包已使用受限 Wasm 解释器。内置 Rust 代码与第三方扩展的信任边界不同。

- 清单声明插件 ID、版本、宿主接口版本、支持格式、能力、权限、包摘要和签名。安装前检查兼容性、签名和摘要。支持离线导入、停用、回滚及卸载。多插件冲突时显示当前选择并允许切换。
- 默认离线，目录更新与文件解析分开。插件只得到当前对象的受限字节流，不传真实路径、数据库句柄或其他项目。禁止网络、外部链接加载、宏、任意文件访问及执行命令。宿主只渲染经过校验的结构化数据。
- 限制压缩包条目数、实际解压总量、XML 深度、内存、执行时间和输出块数。拒绝外部实体与越界路径。加密、损坏、超限、崩溃时说明原因，保留文件级比较。日志不记正文。

## 下一个插件怎么选

| 顺序 | 格式 | 用户可以回答的问题 | 主要难点 |
| --- | --- | --- | --- |
| 1 | DOCX | 哪一段结论变了 | 段落拆分、修订与布局 |
| 2 | CSV、XLSX | 哪个学生的成绩、哪个公式变了 | 指定主键、行排序、公式与缓存值分开显示 |
| 3 | PPTX | 哪页调整了标题、图片或备注 | 幻灯片移动、形状与位置变化 |
| 4 | PDF | 哪一页的文字或画面变了 | 阅读顺序、扫描件需另选本地 OCR |
| 5 | JSON、配置文件 | 哪个字段从什么值改为什么值 | 数组顺序、重复键和敏感值遮挡 |

跨格式功能可以做「找出这句话最早出现在哪个版本」「导出带位置的变化清单」「从当前改动跳到对应版本」。对外导出报告前先预览内容和敏感字段。AI 摘要作为后续可选项，每条结论需要能回到具体原文。

## 首版验收

- 同文不同压缩顺序或文字片段拆分只改变文件级状态，正文无误报。
- 首段插入一句话，后面未变段落不应全部标红。交换 A、B 后新增和删除互换。
- 测试中文、空段、表格、重复标题、单侧缺失和仅样式变化。
- 测试伪装扩展名、损坏、加密、外部关系和超限输入，确保失败可退出、无联网、无原件写入。
- 禁用解析器后仍能保存、导出、恢复，导出的文件哈希与原始对象一致。
