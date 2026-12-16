/**
 * 路由。页面与 SRS 表 8-3 的主要界面一一对应。
 * 桌面程序从本地协议加载页面，使用 hash 路由避免刷新时找不到页面。
 */
import { createHashHistory, createRootRoute, createRoute, createRouter, Outlet } from "@tanstack/react-router";
import { ProjectLayout } from "./layouts/ProjectLayout";
import { BackupsPage } from "./pages/BackupsPage";
import { ComparePage } from "./pages/ComparePage";
import { FileTreePage } from "./pages/FileTreePage";
import { FindPage } from "./pages/FindPage";
import { OverviewPage } from "./pages/OverviewPage";
import { PluginHome, PluginPage } from "./pages/PluginPage";
import { ProjectListPage } from "./pages/ProjectListPage";
import { SchemesPage } from "./pages/SchemesPage";
import { StoragePage } from "./pages/StoragePage";
import { TimeMapPage } from "./pages/TimeMapPage";

const rootRoute = createRootRoute({ component: Outlet });

const projectListRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: "/",
  component: ProjectListPage,
});

export const projectRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: "/projects/$projectId",
  component: ProjectLayout,
});

const overviewRoute = createRoute({
  getParentRoute: () => projectRoute,
  path: "/",
  component: OverviewPage,
});
const timeMapRoute = createRoute({
  getParentRoute: () => projectRoute,
  path: "map",
  component: TimeMapPage,
});
const compareRoute = createRoute({
  getParentRoute: () => projectRoute,
  path: "compare",
  validateSearch: (s: Record<string, unknown>): { a: string; b: string; scope?: string } => ({
    a: typeof s.a === "string" ? s.a : "",
    b: typeof s.b === "string" ? s.b : "",
    scope: typeof s.scope === "string" && s.scope ? s.scope : undefined,
  }),
  component: ComparePage,
});
const fileTreeRoute = createRoute({
  getParentRoute: () => projectRoute,
  path: "versions/$versionId/files",
  component: FileTreePage,
});
const findRoute = createRoute({
  getParentRoute: () => projectRoute,
  path: "find",
  component: FindPage,
});
const schemesRoute = createRoute({
  getParentRoute: () => projectRoute,
  path: "schemes",
  component: SchemesPage,
});
const backupsRoute = createRoute({
  getParentRoute: () => projectRoute,
  path: "backups",
  validateSearch: (s: Record<string, unknown>): { op?: string } => ({
    op: typeof s.op === "string" && s.op ? s.op : undefined,
  }),
  component: BackupsPage,
});
const storageRoute = createRoute({
  getParentRoute: () => projectRoute,
  path: "storage",
  component: StoragePage,
});

const pluginHome = createRoute({ getParentRoute: () => rootRoute, path: "/plugins", component: PluginHome });
const pluginsRoute = createRoute({ getParentRoute: () => projectRoute, path: "plugins", component: PluginPage });
const routeTree = rootRoute.addChildren([
  projectListRoute,
  pluginHome,
  projectRoute.addChildren([
    overviewRoute,
    timeMapRoute,
    compareRoute,
    fileTreeRoute,
    findRoute,
    schemesRoute,
    backupsRoute,
    storageRoute,
    pluginsRoute,
  ]),
]);

export const router = createRouter({ routeTree, history: createHashHistory() });

declare module "@tanstack/react-router" {
  interface Register {
    router: typeof router;
  }
}
