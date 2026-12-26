import { useInfiniteQuery } from "naviwealth-sdk/queries";
import type { PageScope } from "naviwealth-sdk/runtime";
import { setPreference, usePreference } from "naviwealth-sdk/storage";
import type { NaviExtension } from "naviwealth-sdk/types";
import {
  Action,
  ActionRow,
  DesignText,
  IconAction,
  LineInput,
  Note,
  SelectRow,
} from "naviwealth-sdk/ui";
import { cleanup, computed, Keyboard, signal, View } from "nsh";
import { presetName } from "./filter-labels";
import { type Field, fieldName, type Preset, presetKey, readPresets } from "./filter-model";
import { tr } from "./i18n";
import { ID } from "./queries";

export function Choices(props: {
  scope: PageScope;
  field: Field;
  from: string;
  to: string;
  id?: string;
  keyword?: string;
  choose: (id?: string, keyword?: string) => void;
}) {
  const search = signal(props.keyword ?? "");
  const needle = signal(search().trim());
  let timer: ReturnType<typeof setTimeout> | undefined;
  cleanup(() => clearTimeout(timer));
  const options = useInfiniteQuery<NaviExtension.RecordChoicesResult, string>(
    ID,
    () => props.scope,
    (page) => ({
      type: "record-choices",
      field: props.field,
      from: props.from,
      to: props.to,
      search: needle() || null,
      page,
    }),
    () => true,
    12,
    (p) => p.page,
  );
  function set(id?: string, keyword?: string) {
    Keyboard.dismiss();
    props.choose(id, keyword);
  }
  return (
    <View style={{ gap: 4 }}>
      <LineInput
        testID={`filter-${props.field}`}
        label={props.field === "account" ? tr("账户") : tr("分类")}
        placeholder={tr("名称关键词")}
        value={search()}
        maxLength={120}
        onChange={(v) => {
          search.set(v);
          clearTimeout(timer);
          timer = setTimeout(() => needle.set(v.trim()), 160);
        }}
      />
      <If
        when={!!search().trim()}
        else={
          <SelectRow
            title={tr("不限")}
            id="choose-any"
            selected={!props.id && !props.keyword}
            onPress={() => set()}
          />
        }
      >
        <SelectRow
          title={tr("包含“%{v}”", { v: search().trim() })}
          id="choose-keyword"
          selected={props.keyword === search().trim()}
          onPress={() => set(undefined, search().trim())}
        />
      </If>
      <If when={needle() === search().trim()}>
        <Each of={options.items()} key={(id) => id}>
          {(id, index) => (
            <SelectRow
              title={fieldName(id())}
              value={
                id().startsWith("负债")
                  ? tr("负债")
                  : id().startsWith("收入")
                    ? tr("收入")
                    : undefined
              }
              selected={id() === props.id}
              id={`choose-${props.field}-${index()}`}
              onPress={() => set(id())}
            />
          )}
        </Each>
        {options.hasMore() && (
          <Action label={tr("显示更多")} variant="inline" run={options.loadMore} />
        )}
        {options.error() && <Note error>{options.error()}</Note>}
      </If>
    </View>
  );
}

export function SavedFilters(props: {
  scope: PageScope;
  earliest: string;
  today: string;
  selection: Preset | null;
  choose: (item: Preset) => void;
}) {
  const source = usePreference(ID, () => props.scope, "savedFilters");
  const saved = computed(() => readPresets(source.data(), props.earliest, props.today));
  const name = () => props.selection && presetName(props.selection);
  const active = () => {
    const item = props.selection;
    return !!item && saved().some((p) => presetKey(p) === presetKey(item));
  };
  const busy = signal(false);
  const problem = signal("");
  async function save(next: Preset[]) {
    const previous = source.data();
    if (previous === undefined || busy()) {
      return;
    }
    busy.set(true);
    problem.set("");
    try {
      await setPreference(ID, props.scope, "savedFilters", next, previous);
    } catch (e) {
      problem.set(String(e));
    } finally {
      busy.set(false);
    }
  }
  return (
    <If when={!!saved().length || !!name() || !!source.error()}>
      <View style={{ gap: 2 }}>
        <View
          style={{ flexDirection: "row", alignItems: "center", justifyContent: "space-between" }}
        >
          <DesignText variant="headline">{tr("常用筛选")}</DesignText>
          <If when={!!name() && !active() && saved().length < 5}>
            <Action
              variant="inline"
              label={tr("保存当前筛选")}
              id="save-filter"
              disabled={busy() || source.data() === undefined}
              run={() => {
                if (props.selection) {
                  void save([props.selection, ...saved()]);
                }
              }}
            />
          </If>
        </View>
        <Each of={saved()} key={presetKey}>
          {(item, index) => (
            <View style={{ flexDirection: "row", alignItems: "center", gap: 4 }}>
              <View style={{ flex: 1, minWidth: 0 }}>
                <ActionRow
                  id={`saved-filter-${index()}`}
                  label={presetName(item())}
                  run={() => props.choose(item())}
                />
              </View>
              <IconAction
                id={`forget-filter-${index()}`}
                icon="close"
                label={tr("移除常用筛选：%{v}", { v: presetName(item()) })}
                disabled={busy()}
                run={() => void save(saved().filter((_, i) => i !== index()))}
              />
            </View>
          )}
        </Each>
        {(problem() || source.error()) && <Note error>{problem() || source.error()}</Note>}
      </View>
    </If>
  );
}
