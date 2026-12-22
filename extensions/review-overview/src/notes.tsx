import type { NaviExtension } from "naviwealth-sdk/types";
import { Action, DateField } from "naviwealth-sdk/ui";
import { computed, fontScale, type Signal, signal, View } from "nsh";
import { dated } from "./format";
import { tr } from "./i18n";
import type { PageProps } from "./page-types";
import { MoreLink, Panel, Rows, Stack } from "./ui";

const SHORT = 2;

/** This period's notes, newest first. Pressing one edits it where it stands. */
export function Notes(props: {
  summary: NaviExtension.ReviewSummary;
  run: PageProps["run"];
  /** Opened by "write a note" while the period has none. */
  composing: Signal<boolean>;
}) {
  const chosen = signal<string | null>(null);
  const items = computed(() => [...(props.summary.notes?.items ?? [])].reverse());
  const shown = () => (props.composing() ? items() : items().slice(0, SHORT));
  const day = () => {
    const { from, to } = props.summary.current;
    const prior = chosen();
    return prior && prior >= from && prior <= to ? prior : to;
  };
  const edit = (day: string) =>
    props.run({ type: "open-review-note", selection: props.summary.selection, day });
  return (
    <If when={!!props.summary.notes && (items().length > 0 || props.composing())}>
      <Panel
        first
        title={tr("笔记")}
        trailing={
          <MoreLink
            id="open-notes"
            label={props.composing() ? tr("收起笔记") : tr("展开全部笔记")}
            text={
              props.composing()
                ? tr("收起")
                : items().length > SHORT
                  ? tr("全部 %{n}", { n: items().length })
                  : tr("写笔记")
            }
            onPress={() => props.composing.set(!props.composing())}
          />
        }
      >
        <Stack gap={8} testID="review-notes">
          <If when={props.composing()}>
            <View
              style={{
                flexDirection: fontScale() > 1.2 ? "column" : "row",
                alignItems: fontScale() > 1.2 ? "stretch" : "center",
                gap: 8,
              }}
            >
              <View style={{ flex: 1, minWidth: 0 }}>
                <DateField
                  label={tr("笔记日期")}
                  testID="extension-control-note-day"
                  value={day()}
                  earliest={props.summary.current.from}
                  latest={props.summary.current.to}
                  immediate
                  onChange={(value) => chosen.set(value)}
                />
              </View>
              <Action
                label={items().some((item) => item.day === day()) ? tr("编辑") : tr("写笔记")}
                id="edit-note"
                variant="tonal"
                run={() => edit(day())}
              />
            </View>
          </If>
          <If when={shown().length > 0}>
            <Rows
              items={shown().map((item, i) => ({
                title: item.text,
                sub: dated(item.day),
                accessibilityLabel: tr("编辑 %{day} 笔记", { day: item.day }),
                id: `edit-note-${i}`,
                onPress: () => edit(item.day),
              }))}
            />
          </If>
        </Stack>
      </Panel>
    </If>
  );
}
