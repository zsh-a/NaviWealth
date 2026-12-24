import { Action, DesignIcon, IconAction, palette, textStyle } from "naviwealth-sdk/ui";
import { signal, View } from "nsh";
import { Input } from "nsh/base";
import { tr } from "./i18n";
export function SearchBar(props: {
  value: string;
  canFilter: boolean;
  filters: () => void;
  change: (value: string) => void;
  submit: () => void;
  close: () => void;
}) {
  const typing = signal(false);
  const p = palette();
  return (
    <View style={{ flexDirection: "row", gap: 8, alignItems: "center" }}>
      <View
        style={{
          flex: 1,
          minWidth: 0,
          flexDirection: "row",
          alignItems: "center",
          gap: 8,
          paddingLeft: 16,
          paddingRight: props.value ? 0 : 16,
          borderRadius: p().touch / 2,
          backgroundColor: p().surface,
          borderWidth: 1,
          borderColor: typing() ? p().accent : p().line,
        }}
      >
        <DesignIcon icon="search" size={18} tone="muted" />
        <Input
          accessibilityLabel={tr("搜索记录")}
          placeholder={tr("搜索记录")}
          autoFocus
          returnKeyType="search"
          submitBehavior="blurAndSubmit"
          onSubmit={() => {
            props.submit();
          }}
          onFocus={() => typing.set(true)}
          onBlur={() => typing.set(false)}
          value={props.value}
          maxLength={120}
          onChange={(event) => props.change(event.value)}
          style={{
            ...textStyle("body"),
            flex: 1,
            minWidth: 0,
            minHeight: p().touch,
            paddingHorizontal: 0,
            paddingVertical: 10,
            backgroundColor: "transparent",
            color: p().ink,
            placeholderColor: p().muted,
            caretColor: p().accentInk,
          }}
        />
        {!!props.value && (
          <IconAction
            icon="close"
            label={tr("清空搜索")}
            id="clear-search"
            run={() => props.change("")}
          />
        )}
      </View>
      {props.canFilter && (
        <IconAction
          icon="filter"
          label={tr("筛选")}
          id="toggle-record-period"
          run={props.filters}
        />
      )}
      <Action
        variant="inline"
        label={tr("取消")}
        id="cancel-search"
        size="compact"
        run={props.close}
      />
    </View>
  );
}
