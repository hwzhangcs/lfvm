import { expect, it } from "vitest";
import { outputRoutes } from "./routes";

const head = { version_id: "v2", seq: 2, name: "核对稿", note: "", created_at: 0 };
const scheme = {
  scheme_id: "s1",
  name: "另一种建议",
  base: { ...head, version_id: "v1", seq: 1 },
  head: { ...head, version_id: "v3", seq: 3 },
  created_at: 0,
  active: false,
  version_count: 1,
};

it("默认历史与一个自建方案可以并排展开，默认历史按版本输出", () => {
  const routes = outputRoutes({ default_active: true, default_head: head, schemes: [scheme] });
  expect(routes.map((r) => r.source)).toEqual([
    { kind: "version", version_id: "v2" },
    { kind: "scheme", scheme_id: "s1" },
  ]);
});

it("未加载或没有已保存版本时不提供空的默认历史", () => {
  expect(outputRoutes(undefined)).toEqual([]);
  expect(outputRoutes({ default_active: true, default_head: null, schemes: [] })).toEqual([]);
});
