// Controls of the rendering-spike route for end-to-end tests (M1.4). The route exists
// only in development and test-hooks builds, so builds served to users never have them.

export interface RenderSpikeHooks {
  /** The scene at `timeSeconds`, rendered offscreen, as RGBA8 values (premultiplied). */
  readFrame(timeSeconds: number, widthPx: number, heightPx: number): Promise<number[]>;
  loseDevice(): void;
}

declare global {
  interface Window {
    chromavelRenderSpike?: RenderSpikeHooks;
  }
}
