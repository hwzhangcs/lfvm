import type { OutputSource, SchemeList } from "../../api";
import { t } from "../../locales/zh-CN";

export interface OutputRoute {
  value: string;
  label: string;
  source: OutputSource;
}

// 默认历史没有方案 ID，直接使用列表中展示的最新版本。
export function outputRoutes(list: SchemeList | undefined): OutputRoute[] {
  if (!list) return [];
  const routes: OutputRoute[] = list.schemes.map((s) => ({
    value: s.scheme_id,
    label: s.name,
    source: { kind: "scheme", scheme_id: s.scheme_id },
  }));
  if (list.default_head) {
    routes.unshift({
      value: "default",
      label: t.schemes.defaultHistory,
      source: { kind: "version", version_id: list.default_head.version_id },
    });
  }
  return routes;
}
