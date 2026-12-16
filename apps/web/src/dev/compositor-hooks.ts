// Controls of the compositor route for end-to-end tests (SPEC-RND-001 T-13). The route
// exists only in development and test-hooks builds, so builds served to users never
// have them.

import type { CompositorJob } from "@chromavel/engine-client";

export interface CompositorHooks {
  /** Draws `job`; the image's pixels are premultiplied RGBA8, rows top to bottom. */
  draw(job: CompositorJob): Promise<{ width: number; height: number; rgba: number[] }>;
}

declare global {
  interface Window {
    chromavelCompositor?: CompositorHooks;
  }
}
