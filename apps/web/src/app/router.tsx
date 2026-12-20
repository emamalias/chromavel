// Routes (SPEC-EDT-010 FR-1 – FR-5; frontend-architecture.md, "Routes"), defined in code
// with TanStack Router. Development routes join the tree only in development and
// test-hooks builds, and load lazily, so production builds contain neither the routes nor
// their code.

import { ToastRegion } from "@chromavel/ui";
import {
  createRootRoute,
  createRoute,
  createRouter,
  lazyRouteComponent,
  Outlet,
} from "@tanstack/react-router";

import { EditorScreen } from "../editor/EditorScreen";
import { CommandPalette } from "../features/palette/CommandPalette";
import { NewDesignRoot } from "../features/projects/NewDesignDialog";
import { ShortcutsDialog } from "../features/shortcuts/ShortcutsDialog";
import { t } from "../i18n/messages";
import { AboutDialog } from "./AboutDialog";
import { EngineFailureDialog } from "./EngineFailureDialog";
import { NotFoundScreen } from "./screens/NotFoundScreen";
import { RecoveryScreen } from "./screens/RecoveryScreen";
import { StartScreen } from "./screens/StartScreen";

function RootLayout() {
  return (
    <>
      <Outlet />
      <AboutDialog />
      <NewDesignRoot />
      <ShortcutsDialog />
      <CommandPalette />
      <EngineFailureDialog />
      <ToastRegion label={t("toast.region")} closeLabel={t("toast.close")} />
    </>
  );
}

const rootRoute = createRootRoute({ component: RootLayout, notFoundComponent: NotFoundScreen });

// A render error in a screen replaces it with the recovery screen (FR-27).
function RouteError({ error }: { error: unknown }) {
  return <RecoveryScreen error={error} />;
}

const startRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: "/",
  component: StartScreen,
});

const editorRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: "/edit/$projectId",
  component: EditorScreen,
});

// The condition is written out, not imported from ./build, so that the bundler drops the
// development chunks from production builds (FR-5) rather than only their references.
const developmentRoutes =
  import.meta.env.DEV || import.meta.env.MODE === "test-hooks"
    ? [
        createRoute({
          getParentRoute: () => rootRoute,
          path: "/dev/components",
          component: lazyRouteComponent(() => import("../dev/GalleryRoute"), "GalleryRoute"),
        }),
        createRoute({
          getParentRoute: () => rootRoute,
          path: "/dev/recovery",
          component: lazyRouteComponent(() => import("../dev/RecoveryRoute"), "RecoveryRoute"),
        }),
        createRoute({
          getParentRoute: () => rootRoute,
          path: "/dev/engine",
          component: lazyRouteComponent(() => import("../dev/EngineRoute"), "EngineRoute"),
        }),
      ]
    : [];

const routeTree = rootRoute.addChildren([startRoute, editorRoute, ...developmentRoutes]);

export function createAppRouter() {
  return createRouter({ routeTree, trailingSlash: "never", defaultErrorComponent: RouteError });
}

declare module "@tanstack/react-router" {
  interface Register {
    router: ReturnType<typeof createAppRouter>;
  }
}
