import { useQuery } from "naviwealth-sdk/runtime";
import type { NaviExtension } from "naviwealth-sdk/types";
import { Action, ContinuousList, DateField } from "naviwealth-sdk/ui";
import { batch, computed, fontScale, signal, View } from "nsh";
import { dated } from "./format";
import { tr } from "./i18n";
import { ID, type PageProps } from "./page-types";
import { Period } from "./period";
import type { Selection } from "./selection";
import { Footnote, Label, PageStack, Panel, Resource, Rows, Stack } from "./ui";

export function NotesPage(props: PageProps) {
  const selection = signal(props.selection),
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
          return (
            <PageStack>
              <Panel focus title={tr("写下本期观察")}>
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
                      earliest={summary().current.from}
                      latest={summary().current.to}
                      immediate
                      onChange={(value) => chosen.set(value)}
                    />
                  </View>
                  <Action
                    label={
                      items().some((item) => item.day === day())
                        ? tr("编辑所选日期笔记")
                        : tr("添加所选日期笔记")
                    }
                    id="edit-note"
                    variant="tonal"
                    run={() => edit(day())}
                  />
                </View>
              </Panel>
              <Panel title={tr("本期笔记")}>
                {items().length ? (
                  <Stack gap={8}>
                    <Footnote>{tr("共 %{length} 条笔记", { length: items().length })}</Footnote>
                    <ContinuousList
                      items={items()}
                      keyExtractor={(item) => item.day}
                      testID="notes-list"
                    >
                      {(item, i) => (
                        <Rows
                          items={[
                            {
                              title: item().text,
                              sub: dated(item().day),
                              accessibilityLabel: tr("编辑 %{day} 笔记", { day: item().day }),
                              id: `edit-note-${i()}`,
                              onPress: () => edit(item().day),
                            },
                          ]}
                          topHairline={i() > 0}
                        />
                      )}
                    </ContinuousList>
                  </Stack>
                ) : (
                  <Label muted>{tr("本期还没有笔记。")}</Label>
                )}
              </Panel>
            </PageStack>
          );
        }}
      </Resource>
    </PageStack>
  );
}
