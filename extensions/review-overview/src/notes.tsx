import { signal, View } from "nsh";
import { DatePicker } from "nsh/base";
import { useQuery } from "../../native-sdk/runtime";
import { DesignText } from "../../native-sdk/ui";
import { ID, type PageProps } from "./page-types";
import { Period } from "./period";
import type { Selection } from "./selection";
import { Action, colors, Label, Pager, Panel, Resource, Stack } from "./ui";

const SIZE = 6;
export function NotesPage(props: PageProps) {
  const selection = signal(props.selection),
    offset = signal(0),
    chosen = signal<string | null>(null);
  const query = useQuery<NaviExtension.ReviewSummary>(
    ID,
    () => props.scope,
    () => ({ type: "review-summary", selection: selection() }),
    () => props.active !== false,
  );
  function change(value: Selection) {
    chosen.set(null);
    offset.set(0);
    selection.set(value);
  }
  const edit = (day: string) =>
    props.run({ type: "open-review-note", selection: selection(), day });
  return (
    <Stack>
      <Period selection={selection()} summary={query.data()} onChange={change} />
      <Resource {...query}>
        {(summary) => {
          const items = [...(summary.notes?.items ?? [])].reverse();
          const day = () => {
            const prior = chosen();
            return prior && prior >= summary.current.from && prior <= summary.current.to
              ? prior
              : (items[0]?.day ?? summary.current.to);
          };
          const dateMatcher = (date: string) =>
            date < summary.current.from || date > summary.current.to;
          return (
            <Stack>
              <Panel title="写下本期观察">
                <DatePicker
                  accessibilityLabel="笔记日期"
                  testID="extension-control-note-day"
                  value={day()}
                  dateFormat="%Y-%m-%d"
                  disabledMatcher={dateMatcher}
                  trigger={
                    <View
                      style={{
                        borderWidth: 0.5,
                        borderColor: colors().line,
                        borderRadius: 12,
                        padding: 12,
                        minHeight: 44,
                      }}
                    >
                      <DesignText variant="body">{day()}</DesignText>
                    </View>
                  }
                  onChange={({ value }) => {
                    if (typeof value === "string") {
                      chosen.set(value);
                    }
                  }}
                />
                <Action
                  label={
                    items.some((item) => item.day === day())
                      ? "编辑所选日期笔记"
                      : "添加所选日期笔记"
                  }
                  id="edit-note"
                  tonal
                  onPress={() => edit(day())}
                />
              </Panel>
              <Panel title="本期笔记">
                {() => {
                  const position = Math.min(
                    offset(),
                    Math.max(0, Math.floor((items.length - 1) / SIZE) * SIZE),
                  );
                  const page = items.slice(position, position + SIZE);
                  return page.length ? (
                    <Stack>
                      {page.map((item, i) => (
                        <Stack gap={6}>
                          <Label small muted>
                            {item.day}
                          </Label>
                          <Label>{item.text}</Label>
                          <Action
                            label={`编辑 ${item.day} 笔记`}
                            id={`edit-note-${i}`}
                            onPress={() => edit(item.day)}
                          />
                        </Stack>
                      ))}
                      <Pager
                        offset={position}
                        count={page.length}
                        limit={SIZE}
                        total={items.length}
                        noun="条笔记"
                        id="notes"
                        onChange={offset.set}
                      />
                    </Stack>
                  ) : (
                    <Label>本期还没有笔记。</Label>
                  );
                }}
              </Panel>
            </Stack>
          );
        }}
      </Resource>
    </Stack>
  );
}
