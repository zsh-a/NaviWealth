import { DesignIcon, DesignText } from "naviwealth-sdk/ui";
import { reduceMotion, View } from "nsh";
import { Button } from "nsh/base";

/** Related history stays available without expanding every observation on arrival. */
export function HistoryDisclosure(props: {
  title: string;
  subtitle: string;
  id: string;
  expanded: boolean;
  toggle: () => void;
}) {
  return (
    <Button
      testID={`extension-action-${props.id}`}
      accessibilityLabel={props.title}
      accessibilityState={{ expanded: props.expanded }}
      onPress={props.toggle}
      activeStyle={{ opacity: 0.65 }}
      style={{
        minHeight: 56,
        flexDirection: "row",
        alignItems: "center",
        gap: 10,
        paddingVertical: 8,
        backgroundColor: "transparent",
      }}
    >
      <View style={{ flex: 1, minWidth: 0, gap: 3 }}>
        <DesignText variant="body">{props.title}</DesignText>
        <DesignText variant="caption" tone="muted">
          {props.subtitle}
        </DesignText>
      </View>
      <View
        style={{
          transitionProperty: "transform",
          transitionDuration: reduceMotion() ? 0 : 160,
          transform: [{ rotate: props.expanded ? "-90deg" : "90deg" }],
        }}
      >
        <DesignIcon icon="chevron" size={18} tone="muted" />
      </View>
    </Button>
  );
}
