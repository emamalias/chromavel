// Commands in React: the context a screen gives its commands, and the screen's shortcut
// listener (SPEC-EDT-010 FR-19).

import { useNavigate } from "@tanstack/react-router";
import { useEffect, useMemo } from "react";

import { useServices } from "../app/services";
import { browserPickers, chooseProjectFiles, importProjectFiles } from "../editor/project-files";
import { leaveCurrentSession } from "../editor/project-session";
import type { CommandContext } from "./context";
import type { Scope } from "./registry";
import { handleShortcut, handleShortcutRelease, releaseHeldCommands } from "./shortcuts";

/** The command context of a screen of `scope`; also listens for the commands' shortcuts. */
export function useCommandContext(scope: Scope): CommandContext {
  const services = useServices();
  const navigate = useNavigate();
  const ctx = useMemo<CommandContext>(
    () => ({
      scope,
      services,
      openNewDesign: () => {
        services.ui.getState().setNewDesignOpen(true);
      },
      openFile: () => {
        void chooseProjectFiles(browserPickers())
          .then((files) => importProjectFiles(services.projects, files))
          .then(async (imported) => {
            const [projectId] = imported;
            if (imported.length !== 1 || projectId === undefined) return;
            await leaveCurrentSession();
            await navigate({ to: "/edit/$projectId", params: { projectId } });
          });
      },
      goHome: () => {
        void leaveCurrentSession().then(() => navigate({ to: "/" }));
      },
    }),
    [scope, services, navigate],
  );
  useEffect(() => {
    const listener = (event: KeyboardEvent) => {
      handleShortcut(event, services.commands, ctx, services.applePlatform, document);
    };
    // Held commands (SPEC-IMG-001 section 8) end with their key, and whenever the window
    // stops receiving the key's release.
    const keyUp = (event: KeyboardEvent) => {
      handleShortcutRelease(event, services.commands, ctx, services.applePlatform);
    };
    const releaseAll = () => {
      releaseHeldCommands(services.commands, ctx);
    };
    const hidden = () => {
      if (document.visibilityState === "hidden") releaseAll();
    };
    document.addEventListener("keydown", listener);
    document.addEventListener("keyup", keyUp);
    window.addEventListener("blur", releaseAll);
    document.addEventListener("visibilitychange", hidden);
    return () => {
      document.removeEventListener("keydown", listener);
      document.removeEventListener("keyup", keyUp);
      window.removeEventListener("blur", releaseAll);
      document.removeEventListener("visibilitychange", hidden);
    };
  }, [ctx, services]);
  return ctx;
}
