// biome-ignore lint/correctness/noUnusedImports: NSH transforms native JSX into NaviUI.h calls.
import * as NaviUI from "../../sdk/ui";
import { span, weight } from "./format";
import { intake, sleep } from "./health-format";

export function Health({
  health,
  previous,
}: {
  health: NaviExtension.ReviewHealth;
  previous: NaviExtension.ReviewSpan;
}): JSX.Element {
  const { current } = health;
  const prior = health.previous;
  return (
    <card title="身体">
      <text text={`前期完整区间：${span(previous)}`} />
      <list
        items={[
          {
            title: "已记录日的平均摄入",
            value: intake(current),
            sub: `本期 ${current.logged_days} 天 / 前期 ${prior.logged_days} 天`,
          },
          {
            title: "体重变化",
            value: weight(current.weight_change_kg),
            sub: `本期 ${current.weight_days} 天有实测`,
          },
          ...(current.recovery.sleep_seconds === null
            ? []
            : [{ title: "平均睡眠", value: sleep(current.recovery.sleep_seconds) }]),
        ]}
      />
      <button label="查看身体详情" action="open-body" />
    </card>
  );
}
