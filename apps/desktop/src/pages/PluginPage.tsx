import {
  ApiOutlined,
  AppstoreOutlined,
  ArrowLeftOutlined,
  CodeOutlined,
  FileWordFilled,
  PlayCircleOutlined,
  TableOutlined,
  UploadOutlined,
} from "@ant-design/icons";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Link } from "@tanstack/react-router";
import { Alert, App, Button, Card, Empty, Flex, Input, Modal, Skeleton, Switch, Tabs, Tag, Typography } from "antd";
import { useState } from "react";
import { api, errorMessage, inDesktop, type PluginInfo, queryKeys } from "../api";
import { DiffView } from "../components/DiffView";
import { Page, PageHeader } from "../components/ui";
import { t } from "../locales/zh-CN";

const l = t.plugins;
const clientApi = `interface FormatPluginAPI {
  discardFormatPlugins(digests: string[]): Promise<boolean>
  pickFormatPlugins(): Promise<PluginCandidate[]>
  installFormatPlugins(digests: string[]): Promise<PluginInfo[]>
  pickFormatPlugin(): Promise<PluginCandidate | null>
  installFormatPlugin(sha256: string): Promise<PluginInfo>
  uninstallFormatPlugin(id: string): Promise<null>
  listFormatPlugins(): Promise<PluginInfo[]>
  setFormatPluginEnabled(id: string, enabled: boolean): Promise<PluginInfo>
  testFormatPlugin(id: string): Promise<FileDiff>
  previewFile(projectId: string, source: SourceRef, path: string): Promise<FilePreview>
  diffFile(projectId: string, versionA: string, versionB: string, path: string): Promise<FileDiff>
}`;
const rustApi = `#[unsafe(no_mangle)]
pub extern "C" fn alloc(len: u32) -> u32 {
    Box::into_raw(vec![0u8; len as usize].into_boxed_slice()) as *mut u8 as u32
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn extract(ptr: u32, len: u32) -> u64 {
    let bytes = unsafe { std::slice::from_raw_parts(ptr as *const u8, len as usize) };
    let Ok(text) = std::str::from_utf8(bytes) else { return 0 };
    let blocks = serde_json::json!([{"kind":"paragraph","text":text}]);
    let out = blocks.to_string().into_bytes().into_boxed_slice();
    let size = out.len() as u64;
    ((Box::into_raw(out) as *mut u8 as u64) << 32) | size
}`;
function Code({ title, text }: { title: string; text: string }) {
  return (
    <div>
      <Typography.Paragraph strong copyable={{ text }}>
        {title}
      </Typography.Paragraph>
      <pre className="lf-plugin-code">{text}</pre>
    </div>
  );
}
function ApiPanel() {
  return (
    <Flex vertical gap={15}>
      <Typography.Text type="secondary">{l.help}</Typography.Text>
      <Code title={l.client} text={clientApi} />
      <Code
        title={l.example}
        text={`import { api } from "../api"

const plugins = await api.listFormatPlugins()
if (plugins.length) {
  const result = await api.testFormatPlugin(plugins[0].id)
  if (result.kind === "document") console.table(result.changes)
}`}
      />
      <Code title={l.wasm} text={rustApi} />
      <Code title={l.contract} text={`[{"kind":"paragraph","text":"room"}]`} />
      <Typography.Paragraph>{l.integration}</Typography.Paragraph>
    </Flex>
  );
}
function Demo({ plugin }: { plugin: PluginInfo }) {
  const result = useQuery({
    queryKey: ["plugin-demo", plugin.id, plugin.version],
    queryFn: () => api.testFormatPlugin(plugin.id),
    gcTime: 0,
  });
  if (result.error) return <Alert type="error" title={errorMessage(result.error)} />;
  const data = result.data;
  if (!data) return <Skeleton active />;
  return (
    <Tabs
      items={[
        {
          key: "view",
          label: l.visual,
          children: data.kind === "document" ? <DiffView projectId="" diff={data} height={300} /> : null,
        },
        {
          key: "json",
          label: l.raw,
          children: <Code title={`api.testFormatPlugin("${plugin.id}")`} text={JSON.stringify(data, null, 2)} />,
        },
      ]}
    />
  );
}

function Catalog({ plugins }: { plugins: PluginInfo[] }) {
  const [search, setSearch] = useState("");
  const [detail, setDetail] = useState<{ id: string; demo: boolean } | null>(null);
  const selected = plugins.find((p) => p.id === detail?.id);
  const client = useQueryClient();
  const { modal, message } = App.useApp();
  const refresh = async () => {
    setSearch("");
    await Promise.all([
      client.invalidateQueries({ queryKey: queryKeys.plugins }),
      ...["preview", "diff", "plugin-demo"].map((k) => client.resetQueries({ queryKey: [k] })),
    ]);
  };
  const change = useMutation({
    mutationFn: async (action: { type: "pick"; target?: PluginInfo } | { type: "remove"; target: PluginInfo }) => {
      if (action.type === "remove") {
        const ok = await modal.confirm({
          title: l.removeTitle(action.target.name),
          content: l.removeHint,
          okText: l.uninstall,
          okButtonProps: { danger: true },
        });
        if (!ok) return;
        await api.uninstallFormatPlugin(action.target.id);
        message.success(l.removed);
      } else {
        const candidates = action.target
          ? [await api.pickFormatPlugin()].filter((c) => c !== null)
          : await api.pickFormatPlugins();
        const first = candidates[0];
        if (!first) return;
        const digests = candidates.map((c) => c.sha256);
        if (action.target && first.info.id !== action.target.id) {
          await api.discardFormatPlugins(digests);
          throw new Error(l.wrongId);
        }
        const batch = candidates.length > 1;
        const ok = await modal.confirm({
          width: 560,
          title: batch ? l.bulk(candidates.length) : first.installed_version ? l.replace : l.confirm,
          okText: batch ? l.bulk(candidates.length) : first.installed_version ? l.update : l.install,
          content: (
            <Flex vertical gap={12}>
              <div>{l.sandbox}</div>
              <Flex vertical gap={10} style={{ maxHeight: "42vh", overflow: "auto" }}>
                {candidates.map(({ info: p, installed_version: old, sha256 }) => (
                  <div className="lf-package" key={p.id}>
                    <Flex justify="space-between" wrap gap={4}>
                      <Typography.Text strong>
                        {p.name} · {p.id}
                      </Typography.Text>
                      <Tag color="blue">.{p.extension}</Tag>
                    </Flex>
                    <div>
                      {old ? `v${old} → ` : ""}v{p.version} · API {p.api_version} · {l.packageLimit(p.max_bytes / 1024)}
                    </div>
                    {!p.enabled && <Typography.Text type="warning">{l.keptOff}</Typography.Text>}
                    <Typography.Text
                      style={{ overflowWrap: "anywhere", fontSize: 12 }}
                      type="secondary"
                      copyable={{ text: sha256 }}
                    >
                      SHA-256 · {sha256}
                    </Typography.Text>
                  </div>
                ))}
              </Flex>
              <Alert type="warning" title={l.trust} />
            </Flex>
          ),
        });
        if (!ok) {
          await api.discardFormatPlugins(digests);
          return;
        }
        const installed = await api.installFormatPlugins(digests);
        message.success(batch ? l.batchDone(installed.length) : l.done(first.info.name, first.info.version));
      }
      await refresh();
    },
  });
  const toggle = useMutation({
    mutationFn: (p: PluginInfo) => api.setFormatPluginEnabled(p.id, !p.enabled),
    onSuccess: async (p) => {
      client.setQueryData<PluginInfo[]>(queryKeys.plugins, (old) => old?.map((x) => (x.id === p.id ? p : x)));
      await Promise.all(["preview", "diff"].map((k) => client.resetQueries({ queryKey: [k] })));
    },
  });
  const busy = change.isPending || toggle.isPending;
  const matches = plugins.filter((p) =>
    [p.name, p.id, p.extension].join(" ").toLowerCase().includes(search.trim().toLowerCase()),
  );
  return (
    <Flex vertical gap={16}>
      <Flex justify="space-between" align="center" wrap gap={10}>
        <Input.Search
          allowClear
          placeholder={l.search}
          value={search}
          onChange={(e) => setSearch(e.target.value)}
          style={{ width: 280, maxWidth: "100%" }}
        />
        <Flex align="center" gap={12} wrap>
          <Typography.Text type="secondary">
            {l.count(plugins.filter((p) => p.enabled).length, plugins.length)}
          </Typography.Text>
          <Button
            type="primary"
            icon={<UploadOutlined />}
            disabled={busy}
            title={l.importHint}
            onClick={() => change.mutate({ type: "pick" })}
          >
            {l.importLabel}
          </Button>
        </Flex>
      </Flex>
      {change.error && <Alert type="error" showIcon title={errorMessage(change.error)} />}
      {toggle.error && <Alert type="error" title={errorMessage(toggle.error)} />}
      {change.isPending && <Typography.Text type="secondary">{l.busy}</Typography.Text>}
      {!plugins.length ? (
        <div className="lf-package-empty">
          <AppstoreOutlined style={{ fontSize: 36, color: "var(--ant-color-primary)" }} />
          <Typography.Text strong style={{ fontSize: 18 }}>
            {l.emptyCatalog}
          </Typography.Text>
          <Typography.Text type="secondary">{l.bulkHint}</Typography.Text>
        </div>
      ) : (
        !matches.length && <Empty description={l.empty} />
      )}
      <div className="lf-plugin-grid">
        {matches.map((p) => (
          <Card key={p.id}>
            <Flex vertical gap={16}>
              <Flex gap={10} align="center" wrap>
                <span className={`lf-plugin-icon ${p.extension}`}>
                  {p.extension === "docx" ? (
                    <FileWordFilled />
                  ) : p.extension === "tsv" ? (
                    <TableOutlined />
                  ) : (
                    <ApiOutlined />
                  )}
                </span>
                <div style={{ flex: 1 }}>
                  <Typography.Text strong style={{ fontSize: 17 }}>
                    {p.name}
                  </Typography.Text>
                  <div className="lf-sub">
                    {p.id} · v{p.version}
                  </div>
                </div>
                <Flex gap={6} align="center">
                  <Typography.Text type="secondary">{p.enabled ? l.enabled : l.disabled}</Typography.Text>
                  <Switch
                    aria-label={l.toggle(p.name)}
                    checked={p.enabled}
                    disabled={busy}
                    loading={toggle.isPending && toggle.variables.id === p.id}
                    onChange={() => toggle.mutate(p)}
                  />
                </Flex>
              </Flex>
              <Typography.Text>
                {p.extension === "docx"
                  ? l.docx
                  : p.extension === "tsv"
                    ? l.tsv
                    : p.id === "demo.ini"
                      ? l.ini
                      : l.fallback}
              </Typography.Text>
              <Flex wrap gap={5}>
                <Tag color={p.external ? "purple" : "default"}>{p.external ? l.external : l.builtin}</Tag>
                <Tag color="blue">.{p.extension}</Tag>
                {p.capabilities.map((c) => (
                  <Tag key={c}>{c === "preview" ? l.preview : c === "diff" ? l.diff : c}</Tag>
                ))}
                <Tag>{p.max_bytes >= 1048576 ? `${p.max_bytes / 1048576} MiB` : `${p.max_bytes / 1024} KiB`}</Tag>
              </Flex>
              <Flex wrap gap={8}>
                <Button
                  type="primary"
                  icon={<PlayCircleOutlined />}
                  onClick={() => setDetail({ id: p.id, demo: true })}
                >
                  {l.demo}
                </Button>
                <Button icon={<CodeOutlined />} onClick={() => setDetail({ id: p.id, demo: false })}>
                  {l.manifest}
                </Button>
                {p.external && (
                  <>
                    <Button disabled={busy} onClick={() => change.mutate({ type: "pick", target: p })}>
                      {l.update}
                    </Button>
                    <Button danger disabled={busy} onClick={() => change.mutate({ type: "remove", target: p })}>
                      {l.uninstall}
                    </Button>
                  </>
                )}
              </Flex>
            </Flex>
          </Card>
        ))}
      </div>
      <Typography.Text type="secondary">{l.note}</Typography.Text>
      <Modal
        open={!!selected}
        destroyOnHidden
        width={690}
        footer={null}
        onCancel={() => setDetail(null)}
        title={`${selected?.name} · ${detail?.demo ? l.demo : l.manifest}`}
      >
        {selected &&
          (detail?.demo ? (
            <Demo plugin={selected} />
          ) : (
            <Code title={`${selected.id} · API v${selected.api_version}`} text={JSON.stringify(selected, null, 2)} />
          ))}
      </Modal>
    </Flex>
  );
}
export function PluginPage() {
  const q = useQuery({ queryKey: queryKeys.plugins, queryFn: api.listFormatPlugins, enabled: inDesktop });
  const body = !inDesktop ? (
    <Alert title={t.app.browserOnly} />
  ) : q.error ? (
    <Alert type="error" title={errorMessage(q.error)} action={<Button onClick={() => q.refetch()}>{l.retry}</Button>} />
  ) : q.data ? (
    <Catalog plugins={q.data} />
  ) : (
    <Skeleton active />
  );
  return (
    <Page>
      <PageHeader title={l.title} sub={l.sub} extra={<Tag color="geekblue">{l.local}</Tag>} />
      <Tabs
        items={[
          { key: "list", icon: <AppstoreOutlined />, label: l.catalog, children: body },
          { key: "api", icon: <CodeOutlined />, label: l.api, children: <ApiPanel /> },
        ]}
      />
    </Page>
  );
}
export function PluginHome() {
  return (
    <div className="lf-home">
      <div className="lf-home-inner">
        <Link to="/">
          <ArrowLeftOutlined /> {t.nav.backToProjects}
        </Link>
        <div className="lf-plugin-home">
          <PluginPage />
        </div>
      </div>
    </div>
  );
}
