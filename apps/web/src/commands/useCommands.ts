// Commands in React: the context a screen gives its commands, and the screen's shortcut
// listener (SPEC-EDT-010 FR-19).

import { useNavigate } from "@tanstack/react-router";
import { useEffect, useMemo } from "react";

import { useServices } from "../app/services";
import { createDesign } from "../editor/new-design";
import { browserPickers, chooseProjectFiles, importProjectFiles } from "../editor/project-files";
import { leaveCurrentSession } from "../editor/project-session";
import type { CommandContext } from "./context";
import type { Scope } from "./registry";
import { handleShortcut } from "./shortcuts";

/** The command context of a screen of `scope`; also listens for the commands' shortcuts. */
export function useCommandContext(scope: Scope): CommandContext {
  const services = useServices();
  const navigate = useNavigate();
  const ctx = useMemo<CommandContext>(
    () => ({
      scope,
      services,
      openNewDesign: () => {
        void createDesign(services.projects).then(async (projectId) => {
          if (projectId === null) return;
          // The editor is left once the new project is stored (SPEC-EDT-009 FR-68).
          await leaveCurrentSession();
          await navigate({ to: "/edit/$projectId", params: { projectId } });
        });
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
    document.addEventListener("keydown", listener);
    return () => {
      document.removeEventListener("keydown", listener);
    };
  }, [ctx, services]);
  return ctx;
}
