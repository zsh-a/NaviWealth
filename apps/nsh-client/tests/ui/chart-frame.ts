import { expect, type App } from "nsh/test";

/** Compare actual touch bounds, not the size of the surrounding card. */
export function chartFrame(app: App, selector: string) {
  const start = app.layout(selector);
  if (!start || !start.height) throw new Error(`Missing plot: ${selector}`);
  return () => {
    const current = app.layout(selector);
    expect(current?.y).toBe(start.y);
    expect(current?.height).toBe(start.height);
  };
}
