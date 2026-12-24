import { DesignIcon, DesignText, type IconName, palette, pressed } from "naviwealth-sdk/ui";
import { colorScheme, fontScale, View, windowSize } from "nsh";
import { Button, Menu, MenuItem } from "nsh/base";
import type { TodayActions } from "./format";
import { tr } from "./i18n";

export function QuickActions(props: TodayActions & { favorites: boolean; ready: boolean }) {
  const p = palette();
  const stacked = () => windowSize().width / fontScale() < 350;
  const content = (icon: IconName, label: string) => (
    <View
      style={{
        minHeight: p().touch,
        flexDirection: stacked() ? "column" : "row",
        gap: stacked() ? 3 : 6,
        alignItems: "center",
        justifyContent: "center",
        paddingVertical: 6,
      }}
    >
      <DesignIcon icon={icon} size={17} tone="accent" />
      <DesignText variant="subhead">{label}</DesignText>
    </View>
  );
  const button = () => ({ flex: 1, minWidth: 0, borderRadius: 14, backgroundColor: p().group });
  const mealItems = () => [
    ...(props.favorites
      ? [{ id: "favorite-meals", label: tr("收藏餐食"), target: "favorite-meals" as const }]
      : []),
    { id: "meal-photo", label: tr("拍照或选图记录"), target: "new-photo" as const },
    { id: "meal-text", label: tr("描述餐食"), target: "new-entry" as const },
    ...(!props.ready
      ? [{ id: "meal-setup", label: tr("设置模型"), target: "model-settings" as const }]
      : []),
  ];
  return (
    <View testID="today-actions" style={{ flexDirection: "row", gap: 8 }}>
      <Button
        testID="extension-action-quick-expense"
        accessibilityLabel={tr("记支出")}
        style={button()}
        activeStyle={pressed("row")}
        onPress={() => props.action("quick-expense")}
      >
        {content("plus", tr("记支出"))}
      </Button>
      <View style={button()}>
        <Menu
          presentation="popover"
          align="center"
          margin={12}
          offset={6}
          accessibilityLabel={tr("记饮食")}
          popupStyle={{
            minWidth: 200,
            padding: 6,
            borderRadius: 16,
            backgroundColor: colorScheme() === "dark" ? p().surface2 : p().surface,
            boxShadow: "0 8px 28px rgba(0,0,0,0.18)",
          }}
          trigger={<View testID="extension-action-log-meal">{content("meal", tr("记饮食"))}</View>}
        >
          {mealItems().map((item) => (
            <MenuItem
              testID={`extension-action-${item.id}`}
              accessibilityLabel={item.label}
              activeStyle={pressed("row")}
              style={{ minHeight: p().touch, paddingHorizontal: 12, justifyContent: "center" }}
              onSelect={() => props.action(item.target)}
            >
              <DesignText>{item.label}</DesignText>
            </MenuItem>
          ))}
        </Menu>
      </View>
      <Button
        testID="extension-action-log-weight"
        accessibilityLabel={tr("记体重")}
        style={button()}
        activeStyle={pressed("row")}
        onPress={() => props.action("log-weight")}
      >
        {content("scale", tr("记体重"))}
      </Button>
    </View>
  );
}
