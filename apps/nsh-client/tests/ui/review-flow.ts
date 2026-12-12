// Review's one period header: the caption names the period (本周, 上周,
// 前 3 月), the 周/月 pill switches the unit and ‹ › step to adjacent periods.
type App = {
  texts(): string[];
  press(selector: string): Promise<void>;
  waitFor(selector: string): Promise<void>;
};

type Shown = { unit: "week" | "month"; back: number };

const NAMED: Record<string, Shown> = {
  本周: { unit: "week", back: 0 },
  上周: { unit: "week", back: 1 },
  本月: { unit: "month", back: 0 },
  上月: { unit: "month", back: 1 },
  "Week to date": { unit: "week", back: 0 },
  "Last week": { unit: "week", back: 1 },
  "Month to date": { unit: "month", back: 0 },
  "Last month": { unit: "month", back: 1 },
};

export function shownPeriod(app: App): Shown | null {
  for (const text of app.texts()) {
    const name = text.split(" · ")[0];
    if (NAMED[name]) {
      return NAMED[name];
    }
    const older = /^前 (\d+) (周|月)$/.exec(name);
    if (older) {
      return { unit: older[2] === "周" ? "week" : "month", back: Number(older[1]) };
    }
    const ago = /^(\d+) (weeks|months) ago$/.exec(name);
    if (ago) {
      return { unit: ago[2] === "weeks" ? "week" : "month", back: Number(ago[1]) };
    }
  }
  return null;
}

/** Reach 本周, 上周, 本月 or 上月 with the header's own controls. */
export async function choosePeriod(app: App, name: keyof typeof NAMED) {
  const target = NAMED[name];
  await app.waitFor("id:review-presented-period");
  for (let i = 0; i < 24; i++) {
    const shown = shownPeriod(app);
    if (!shown) {
      throw new Error("The Review period caption is missing");
    }
    if (shown.unit === target.unit && shown.back === target.back) {
      return;
    }
    await app.press(
      shown.unit !== target.unit
        ? `id:extension-action-period-${target.unit}`
        : shown.back > target.back
          ? "id:extension-action-newer"
          : "id:extension-action-older",
    );
    for (let wait = 0; wait < 50; wait++) {
      const now = shownPeriod(app);
      if (now && (now.unit !== shown.unit || now.back !== shown.back)) {
        break;
      }
      await new Promise((resolve) => setTimeout(resolve, 20));
    }
  }
  throw new Error(`Review period ${name} was not reached`);
}
