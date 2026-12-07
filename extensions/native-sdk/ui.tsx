import { colorScheme, Text, View } from "nsh";
import { Button } from "nsh/base";
import type { JSX } from "nsh/types";
import { readPalette } from "./palette";
import type { QueryResource } from "./runtime";

const palettes = new Map<boolean, ReturnType<typeof readPalette>>();
export function palette() {
  return () => {
    const dark = colorScheme() === "dark";
    let value = palettes.get(dark);
    if (!value) {
      value = readPalette(dark);
      palettes.set(dark, value);
    }
    return value;
  };
}

export function Note(props: { children?: JSX.Element; error?: boolean }) {
  const p = palette();
  return (
    <Text style={{ color: props.error ? p().danger : p().muted, fontSize: 14, lineHeight: 21 }}>
      {props.children}
    </Text>
  );
}

export function Section(props: { title?: string; children?: JSX.Element; glass?: boolean }) {
  const p = palette();
  return (
    <View
      style={{
        gap: 10,
        padding: props.glass ? 16 : 0,
        borderRadius: props.glass ? 22 : 0,
        backgroundColor: "transparent",
        backgroundImage: props.glass
          ? `linear-gradient(to bottom, ${p().glassTop}, ${p().glassBottom} 46%)`
          : undefined,
        backdropFilter: props.glass ? "blur(40px) saturate(2)" : undefined,
        borderWidth: props.glass ? 0.5 : 0,
        borderColor: props.glass ? p().glassRim : p().line,
      }}
    >
      {props.title && (
        <Text style={{ fontSize: 20, fontWeight: 600, color: p().ink }}>{props.title}</Text>
      )}
      {props.children}
    </View>
  );
}

export function Figure(props: { label: string; value: string; caption?: string; large?: boolean }) {
  const p = palette();
  return (
    <View style={{ flex: 1, minWidth: 0, gap: 3 }}>
      <Note>{props.label}</Note>
      <Text
        style={{
          fontSize: props.large ? 40 : 23,
          fontWeight: 400,
          fontVariant: ["tabular-nums"],
          color: p().ink,
        }}
      >
        {props.value}
      </Text>
      {props.caption && <Note>{props.caption}</Note>}
    </View>
  );
}

export function Row(props: { children?: JSX.Element }) {
  return (
    <View style={{ flexDirection: "row", flexWrap: "wrap", gap: 12, alignItems: "center" }}>
      {props.children}
    </View>
  );
}

export function Action(props: {
  label: string;
  accessibilityLabel?: string;
  id?: string;
  run: () => void;
  selected?: boolean;
  disabled?: boolean;
  primary?: boolean;
}) {
  const p = palette();
  return (
    <Button
      testID={props.id ? `extension-action-${props.id}` : undefined}
      accessibilityLabel={props.accessibilityLabel ?? props.label}
      disabled={props.disabled}
      onPress={props.run}
      style={{
        minHeight: 44,
        alignItems: "center",
        justifyContent: "center",
        paddingHorizontal: 12,
        paddingVertical: 8,
        borderRadius: 999,
        backgroundColor: props.primary
          ? p().action
          : props.selected
            ? p().accentSoft
            : "transparent",
      }}
    >
      <Text
        style={{
          fontSize: 15,
          fontWeight: props.selected || props.primary ? 600 : 500,
          color: props.disabled
            ? p().faint
            : props.primary
              ? p().onAction
              : props.selected
                ? p().accentInk
                : p().ink,
        }}
      >
        {props.label}
      </Text>
    </Button>
  );
}

export function ActionRow(props: {
  label: string;
  subtitle?: string;
  value?: string;
  id?: string;
  run: () => void;
  disabled?: boolean;
}) {
  const p = palette();
  return (
    <Button
      testID={props.id ? `extension-action-${props.id}` : undefined}
      accessibilityLabel={props.label}
      onPress={props.run}
      disabled={props.disabled}
      style={{
        minHeight: 48,
        flexDirection: "row",
        alignItems: "center",
        gap: 12,
        paddingVertical: 10,
        backgroundColor: "transparent",
      }}
    >
      <View style={{ flex: 1, minWidth: 0, gap: 2 }}>
        <Text style={{ fontSize: 16, color: p().ink, fontWeight: 500 }}>{props.label}</Text>
        {props.subtitle && <Note>{props.subtitle}</Note>}
      </View>
      {props.value && <Text style={{ fontSize: 15, color: p().ink }}>{props.value}</Text>}
      <Text style={{ color: p().muted, fontSize: 20 }}>›</Text>
    </Button>
  );
}

export function ResourceState<T>(props: { resource: QueryResource<T> }) {
  return (
    <>
      {props.resource.error() && (
        <View style={{ gap: 4 }}>
          <Note error>{props.resource.error()}</Note>
          <Action label="重试" run={props.resource.retry} />
        </View>
      )}
      {!props.resource.data() && props.resource.loading() && <Note>正在读取…</Note>}
    </>
  );
}
