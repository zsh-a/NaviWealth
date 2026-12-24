import { DesignText, IconAction, palette } from "naviwealth-sdk/ui";
import { type JSX, Scroll, safeArea, View } from "nsh";
import { Sheet } from "nsh/base";
import { tr } from "./i18n";
export function RecordSheet(props: {
  open: boolean;
  id: string;
  title: string;
  close: () => void;
  children?: JSX.Element;
  footer?: JSX.Element;
}) {
  const p = palette();
  return (
    <Sheet
      open={props.open}
      accessibilityLabel={props.title}
      onOpenChange={({ open }) => {
        if (!open) {
          props.close();
        }
      }}
      closeOnSwipe
      detents={["large"]}
      grabber
      grabberContent={
        <View style={{ width: 36, height: 4, borderRadius: 2, backgroundColor: p().lineStrong }} />
      }
      grabberStyle={{ height: 20, alignItems: "center", justifyContent: "center" }}
      backdropStyle={{ backgroundColor: "#00000055" }}
      popupStyle={{
        backgroundColor: p().surface,
        borderTopLeftRadius: p().sheetRadius,
        borderTopRightRadius: p().sheetRadius,
      }}
      footer={props.footer}
    >
      <View style={{ paddingHorizontal: p().gutter, flexDirection: "row", alignItems: "center" }}>
        <View style={{ flex: 1 }}>
          <DesignText variant="headline">{props.title}</DesignText>
        </View>
        <IconAction icon="close" label={tr("关闭")} id={`close-${props.id}`} run={props.close} />
      </View>
      <Scroll
        testID={props.id}
        style={{ flex: 1 }}
        contentStyle={{
          paddingHorizontal: p().gutter,
          paddingBottom: safeArea().bottom + 20,
          gap: 12,
        }}
      >
        {props.children}
      </Scroll>
    </Sheet>
  );
}
