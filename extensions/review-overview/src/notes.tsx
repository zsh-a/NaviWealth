import { useQuery } from "naviwealth-sdk/runtime";
import type { NaviExtension } from "naviwealth-sdk/types";
import { DesignText } from "naviwealth-sdk/ui";
import { batch, computed, fontScale, signal, View } from "nsh";
import { DatePicker } from "nsh/base";
import { ID, type PageProps } from "./page-types";
import { Period } from "./period";
import type { Selection } from "./selection";
import { Action, colors, Label, Pager, PageStack, Panel, Resource, Rows, Stack } from "./ui";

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
    () => "review-notes",
  );
  function change(value: Selection) {
    batch(() => {
      chosen.set(null);
      offset.set(0);
      selection.set(value);
    });
  }
  const edit = (day: string) => {
    const result = query.display();
    if (result) {
      props.run({ type: "open-review-note", selection: result.selection, day });
    }
  };
  return (
    <PageStack>
      <Period
        selection={selection()}
        summary={query.display()}
        pending={query.previous()}
        updating={query.loading()}
        onChange={change}
      />
      <Resource {...query}>
        {(summary) => {
          const items = computed(() => [...(summary().notes?.items ?? [])].reverse());
          const day = () => {
            const prior = chosen();
            return prior && prior >= summary().current.from && prior <= summary().current.to
              ? prior
              : (items()[0]?.day ?? summary().current.to);
          };
          const dateMatcher = (date: string) =>
            date < summary().current.from || date > summary().current.to;
          return (
            <PageStack>
              <Panel title="写下本期观察">
                <View
                  style={{
                    flexDirection: fontScale() > 1.2 ? "column" : "row",
                    alignItems: fontScale() > 1.2 ? "stretch" : "center",
                    gap: 8,
                  }}
                >
                  <View style={{ flex: 1, minWidth: 0 }}>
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
                            paddingHorizontal: 12,
                            minHeight: 48,
                            justifyContent: "center",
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
                  </View>
                  <Action
                    label={
                      items().some((item) => item.day === day())
                        ? "编辑所选日期笔记"
                        : "添加所选日期笔记"
                    }
                    id="edit-note"
                    tonal
                    onPress={() => edit(day())}
                  />
                </View>
              </Panel>
              <Panel title="本期笔记">
                {() => {
                  const position = Math.min(
                    offset(),
                    Math.max(0, Math.floor((items().length - 1) / SIZE) * SIZE),
                  );
                  const page = items().slice(position, position + SIZE);
                  return page.length ? (
                    <Stack gap={8}>
                      <Rows
                        items={page.map((item, i) => ({
                          title: item.text,
                          sub: item.day,
                          accessibilityLabel: `编辑 ${item.day} 笔记`,
                          id: `edit-note-${i}`,
                          onPress: () => edit(item.day),
                        }))}
                      />
                      <Pager
                        offset={position}
                        count={page.length}
                        limit={SIZE}
                        total={items().length}
                        noun="条笔记"
                        id="notes"
                        onChange={offset.set}
                      />
                    </Stack>
                  ) : (
                    <Label muted>本期还没有笔记。</Label>
                  );
                }}
              </Panel>
            </PageStack>
          );
        }}
      </Resource>
    </PageStack>
  );
}
