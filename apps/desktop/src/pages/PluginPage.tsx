import {
  AppstoreOutlined,
  ArrowLeftOutlined,
  CodeOutlined,
  FileWordFilled,
  PlayCircleOutlined,
  TableOutlined,
} from "@ant-design/icons";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Link } from "@tanstack/react-router";
import { Alert, Button, Card, Empty, Flex, Input, Modal, Skeleton, Switch, Tabs, Tag, Typography } from "antd";
import { useState } from "react";
import { api, errorMessage, inDesktop, type PluginInfo, queryKeys } from "../api";
import { DiffView } from "../components/DiffView";
import { Page, PageHeader } from "../components/ui";
import { t } from "../locales/zh-CN";

const l = t.plugins;
const clientApi = `interface FormatPluginAPI {
  listFormatPlugins(): Promise<PluginInfo[]>
  setFormatPluginEnabled(id: string, enabled: boolean): Promise<PluginInfo>
  testFormatPlugin(id: string): Promise<FileDiff>
  previewFile(projectId: string, source: SourceRef, path: string): Promise<FilePreview>
  diffFile(projectId: string, versionA: string, versionB: string, path: string): Promise<FileDiff>
}`;
const rustApi = `pub type Extract = fn(&[u8]) -> Result<Vec<DocumentBlock>, String>;

pub enum DocumentBlock {
    Paragraph { text: String },
    Heading { text: String },
    Row { cells: Vec<String> },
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
const result = await api.testFormatPlugin("lfvm.docx")
if (result.kind === "document") console.table(result.changes)`}
      />
      <Code title={l.contract} text={rustApi} />
      <Typography.Paragraph>{l.integration}</Typography.Paragraph>
    </Flex>
  );
}
function Demo({ plugin }: { plugin: PluginInfo }) {
  const result = useQuery({
    queryKey: ["plugin-demo", plugin.id],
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
  const toggle = useMutation({
    mutationFn: (p: PluginInfo) => api.setFormatPluginEnabled(p.id, !p.enabled),
    onSuccess: async (p) => {
      client.setQueryData<PluginInfo[]>(queryKeys.plugins, (old) => old?.map((x) => (x.id === p.id ? p : x)));
      await Promise.all(["preview", "diff"].map((k) => client.resetQueries({ queryKey: [k] })));
    },
  });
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
        <Typography.Text type="secondary">
          {l.count(plugins.filter((p) => p.enabled).length, plugins.length)}
        </Typography.Text>
      </Flex>
      {toggle.error && <Alert type="error" title={errorMessage(toggle.error)} />}
      {!matches.length && <Empty description={l.empty} />}
      <div className="lf-plugin-grid">
        {matches.map((p) => (
          <Card key={p.id}>
            <Flex vertical gap={16}>
              <Flex gap={10} align="center" wrap>
                <span className={`lf-plugin-icon ${p.extension}`}>
                  {p.extension === "docx" ? <FileWordFilled /> : <TableOutlined />}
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
                    disabled={toggle.isPending}
                    loading={toggle.isPending && toggle.variables.id === p.id}
                    onChange={() => toggle.mutate(p)}
                  />
                </Flex>
              </Flex>
              <Typography.Text>
                {p.extension === "docx" ? l.docx : p.extension === "tsv" ? l.tsv : l.fallback}
              </Typography.Text>
              <Flex wrap gap={5}>
                <Tag color="blue">.{p.extension}</Tag>
                {p.capabilities.map((c) => (
                  <Tag key={c}>{c === "preview" ? l.preview : c === "diff" ? l.diff : c}</Tag>
                ))}
                <Tag>{p.max_bytes / 1048576} MiB</Tag>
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
