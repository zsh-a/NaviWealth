import type { NaviExtension } from "naviwealth-sdk/types";
import { ActionRow, IconMenu, type IconName, TaskSheet } from "naviwealth-sdk/ui";
import { tr } from "./i18n";
import type { Kind } from "./queries";

export function RecordTools(props: {
  focused: boolean;
  open: boolean;
  close: () => void;
  kind: Kind;
  day: string;
  tracking: boolean;
  addLabel: string;
  add: () => void;
  utility: (target: NaviExtension.RecordUtilityTarget) => void;
}) {
  const tools = () => {
    const day = props.day;
    const entry = (
      id: string,
      label: string,
      icon: IconName,
      target: NaviExtension.RecordUtilityTarget,
    ) => ({ id, label, icon, run: () => props.utility(target) });
    const primary = [
      entry("quick-expense", tr("快捷支出"), "wallet", { type: "quick-expense", day }),
      entry("log-meal", tr("记饮食"), "meal", { type: "log-meal", day }),
      entry("log-weight", tr("记体重"), "scale", { type: "log-weight", day }),
      entry("log-event", tr("记事件"), "plus", { type: "log-event", day }),
    ];
    const kind = props.kind;
    const top =
      kind === "meal"
        ? 1
        : kind === "body" || kind === "weight" || kind === "garmin"
          ? 2
          : kind === "event"
            ? 3
            : 0;
    const items = [
      primary[top],
      ...primary.filter((_, i) => i !== top),
      { id: "new-entry", label: props.addLabel, icon: "sparkle" as const, run: props.add },
    ];
    if (props.tracking && kind === "event") {
      items.push(entry("manage-tracking", tr("管理追踪"), "settings", { type: "tracking" }));
    }
    items.push(entry("statement-import", tr("导入账单"), "import", { type: "statement-import" }));
    return items;
  };
  if (props.focused) {
    return (
      <TaskSheet
        closeLabel={tr("关闭")}
        mode="compact"
        id="record-tools-panel"
        title={tr("更多记录操作")}
        open={props.open}
        close={props.close}
      >
        <Each of={tools()} key={(item) => item.id}>
          {(item) => <ActionRow id={item().id} label={item().label} run={() => item().run()} />}
        </Each>
      </TaskSheet>
    );
  }
  return <IconMenu icon="plus" label={tr("更多记录操作")} id="record-tools" items={tools()} />;
}
