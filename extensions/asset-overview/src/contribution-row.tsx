import { displayAmount } from "naviwealth-sdk/money";
import {
  DesignIcon,
  DesignText,
  DisclosureChevron,
  palette,
  pressed,
  Reveal,
  toneColor,
} from "naviwealth-sdk/ui";
import { type JSX, View } from "nsh";
import { Button } from "nsh/base";
import { useMovement } from "./movement";

export const magnitude = (minor: string) => {
  const value = BigInt(minor);
  return value < 0n ? -value : value;
};

export function peak(amounts: string[]) {
  let max = 1n;
  for (const amount of amounts) {
    const value = magnitude(amount);
    if (value > max) {
      max = value;
    }
  }
  return max;
}

/** Scale only the graphic; keep exact signed minor units in the label. */
export function Contribution(props: {
  label: string;
  minor: string;
  currency: string;
  peak: bigint;
  neutral?: boolean;
  id?: string;
  expanded?: boolean;
  toggle?: () => void;
  run?: () => void;
  children?: JSX.Element;
}) {
  const p = palette();
  const movement = useMovement();
  const tone = () => (props.neutral ? "muted" : movement(props.minor));
  const amount = () => displayAmount(props.minor, props.currency, true);
  const bar = () => (
    <View style={{ width: "100%", height: 12, justifyContent: "center" }}>
      <View style={{ height: 1, opacity: 0.55, backgroundColor: p().line }} />
      <View
        style={{
          position: "absolute",
          left: "50%",
          width: 1,
          height: 10,
          backgroundColor: p().line,
        }}
      />
      <View
        style={{
          position: "absolute",
          ...(BigInt(props.minor) < 0n ? { right: "50%" as const } : { left: "50%" as const }),
          width: `${Number((magnitude(props.minor) * 5000n) / props.peak) / 100}%` as const,
          minWidth: BigInt(props.minor) === 0n ? 0 : 7,
          height: 5,
          borderRadius: 3,
          backgroundColor: toneColor(p(), tone()),
        }}
      />
    </View>
  );
  const row = () => (
    <View style={{ gap: 3, minHeight: 56, justifyContent: "center", paddingVertical: 6 }}>
      <View style={{ flexDirection: "row", alignItems: "center", gap: 8, flexWrap: "wrap" }}>
        <View style={{ flex: 1, minWidth: 68 }}>
          <DesignText>{props.label}</DesignText>
        </View>
        <View style={{ minWidth: 102, alignItems: "flex-end" }}>
          <DesignText numeric variant="callout" tone={tone()}>
            {amount()}
          </DesignText>
        </View>
        <View style={{ width: 16 }}>
          {props.run ? (
            <DesignIcon icon="chevron" size={15} tone="muted" />
          ) : (
            props.toggle && <DisclosureChevron expanded={props.expanded} />
          )}
        </View>
      </View>
      {bar()}
    </View>
  );
  if (!props.toggle && !props.run) {
    return row();
  }
  return (
    <Reveal open={!!props.expanded} content={props.children}>
      <Button
        testID={`extension-action-${props.id}`}
        accessibilityLabel={`${props.label} ${amount()}`}
        accessibilityState={{ expanded: props.expanded }}
        onPress={props.run ?? props.toggle}
        activeStyle={pressed("row")}
        style={{ backgroundColor: "transparent" }}
      >
        {row()}
      </Button>
    </Reveal>
  );
}
