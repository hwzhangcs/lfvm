import { Alert, Checkbox, Flex, Segmented, Tag, Tooltip, Typography } from "antd";
import { useState } from "react";
import type { DocumentBlock, FileDiff } from "../api";
import { t } from "../locales/zh-CN";

function Block({ block }: { block: DocumentBlock }) {
  if (block.kind === "heading") return <strong className="lf-word-heading">{block.text || t.document.blank}</strong>;
  if (block.kind === "paragraph")
    return block.text || <Typography.Text type="secondary">{t.document.blank}</Typography.Text>;
  return (
    <div className="lf-word-row">
      {block.cells.map((cell, i) => (
        // biome-ignore lint/suspicious/noArrayIndexKey: 单元格按列号定位
        <span key={i}>{cell}</span>
      ))}
    </div>
  );
}

function Scope({ format }: { format: string }) {
  return (
    <Typography.Text type="secondary" style={{ fontSize: 12 }}>
      <Tag color="blue">{format.toUpperCase()}</Tag>{" "}
      {format === "tsv" ? t.plugins.tsvScope : format === "docx" ? t.document.scope : t.plugins.externalScope}
    </Typography.Text>
  );
}

export function DocumentPreview({
  blocks,
  height,
  format,
}: {
  blocks: DocumentBlock[];
  height: number;
  format: string;
}) {
  return (
    <Flex vertical gap={10}>
      <Scope format={format} />
      <div className="lf-word-paper" style={{ maxHeight: height }}>
        {blocks.length === 0
          ? t.document.empty
          : blocks.map((block, i) => (
              // biome-ignore lint/suspicious/noArrayIndexKey: 文档内容只读，块号稳定
              <div key={i} className="lf-word-block">
                <Block block={block} />
              </div>
            ))}
      </div>
    </Flex>
  );
}

export function DocumentDiff({ diff, height }: { diff: Extract<FileDiff, { kind: "document" }>; height: number }) {
  const [mode, setMode] = useState("both");
  const [only, setOnly] = useState(false);
  const { changes, format } = diff;
  const added = changes.filter((c) => c.tag === "insert").length;
  const removed = changes.filter((c) => c.tag === "delete").length;
  const visible = changes.filter((c) =>
    mode === "a" ? c.old_no !== null : mode === "b" ? c.new_no !== null : !only || c.tag !== "equal",
  );
  return (
    <Flex vertical gap={10}>
      <Scope format={format} />
      <Flex gap={8} align="center" wrap>
        <Segmented
          value={mode}
          onChange={setMode}
          options={[
            { label: t.document.changes, value: "both" },
            { label: t.document.before, value: "a" },
            { label: t.document.after, value: "b" },
          ]}
        />
        {mode === "both" && added + removed > 0 && (
          <Checkbox checked={only} onChange={(e) => setOnly(e.target.checked)}>
            {t.compare.changesOnly}
          </Checkbox>
        )}
      </Flex>
      {added + removed === 0 ? (
        <Alert showIcon type="info" title={diff.file_changed ? t.document.same : t.compare.identical} />
      ) : (
        mode === "both" && (
          <Tooltip title={t.document.legend}>
            <Flex gap={6}>
              <Tag color="green">{t.document.inserted(added)}</Tag>
              <Tag color="red">{t.document.deleted(removed)}</Tag>
            </Flex>
          </Tooltip>
        )
      )}
      <div key={mode + String(only)} className="lf-word-paper" style={{ maxHeight: height }}>
        {visible.length === 0
          ? t.document.empty
          : visible.map(({ old_no, new_no, tag, block }) => (
              <div key={`${old_no}-${new_no}`} className={`lf-word-block ${mode === "both" ? tag : ""}`}>
                {mode === "both" && (
                  <span className="lf-word-index">
                    {tag === "delete" ? "− A" : tag === "insert" ? "+ B" : "·"} {old_no ?? new_no}
                  </span>
                )}
                <div style={{ minWidth: 0, flex: 1 }}>
                  <Block block={block} />
                </div>
              </div>
            ))}
      </div>
    </Flex>
  );
}
