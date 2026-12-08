import type { NaviExtension } from "naviwealth-sdk/types";
import { signal, Text, View } from "nsh";
import { Button } from "nsh/base";
import { NativePages } from "naviwealth/native";

export function Page(props: { extension: string; scope: NaviExtension.Scope; active?: boolean }) {
  const count = signal(0);
  const result = signal("Not read");
  const detail = () => props.scope.type === "feature";
  function read() {
    void NativePages.query(props.extension, props.scope, { type: "today-summary" }).then(
      (value) => result.set(`Day: ${(value as NaviExtension.TodaySummary).day}`),
      (error) => result.set(String(error)),
    );
  }
  return (
    <View
      testID={detail() ? "installed-native-detail" : "installed-native-page"}
      style={{ gap: 12 }}
    >
      <Text>{detail() ? "Independent native detail" : "Independent native page"}</Text>
      <Text>Count: {count()}</Text>
      <Button onPress={() => count.update((value) => value + 1)}>
        <Text>Increment native state</Text>
      </Button>
      <Button onPress={read}>
        <Text>Read native day</Text>
      </Button>
      {!detail() && (
        <Button
          onPress={() =>
            void NativePages.command(props.extension, props.scope, {
              type: "open-page",
              route: "detail",
              params: {},
            }).catch((error) => result.set(String(error)))
          }
        >
          <Text>Open native detail</Text>
        </Button>
      )}
      <Text>{result()}</Text>
    </View>
  );
}
