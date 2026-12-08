import { mount, signal, effect, host, setColorScheme } from "nsh";
import { checkForUpdate, shellInfo } from "nsh/updater";
import { App, Design, NativePages, Updates } from "naviwealth/native";
import { installBleTransport } from "./tsx/extensions/BleTransport";
import {
  TabPage,
  FeaturePage,
  SettingsPage,
  ContextualPage,
  watchNavigation,
} from "./tsx/extensions/Pages";
import { invokeHandler } from "naviwealth-sdk/modules";

async function connectUpdater() {
  if ((await shellInfo()).version != null) {
    await Updates.setChecker(() => checkForUpdate());
  }
}

function MixedApp() {
  void NativePages.setHandlerLoader(invokeHandler);
  installBleTransport();
  // Rust's appearance action updates the native root, but NSH 0.8 keeps
  // a separate script override. Apply the same setting to both environments.
  const appearance = signal<(() => string) | null>(null);
  void Design.appearance().then((choice) => appearance.set(choice));
  effect(() => {
    const choice = appearance()?.();
    if (choice === "light" || choice === "dark" || choice === "system") {
      setColorScheme(choice);
    }
  });
  void connectUpdater().catch((error) => console.warn("Could not connect the updater", error));
  const nav = watchNavigation();
  return (
    <>
      <App
        testMode={host.params.testMode === true}
        todayPage={<TabPage tab="today" nav={nav} />}
        recordsPage={<TabPage tab="records" nav={nav} />}
        assetsPage={<TabPage tab="assets" nav={nav} />}
        reviewPage={<TabPage tab="review" nav={nav} />}
        extensionSettings={<SettingsPage nav={nav} />}
        extensionContextual={<ContextualPage />}
        extensionPageFirst={<FeaturePage depth={0} nav={nav} />}
        extensionPageSecond={<FeaturePage depth={1} nav={nav} />}
        extensionPageThird={<FeaturePage depth={2} nav={nav} />}
        extensionPageFourth={<FeaturePage depth={3} nav={nav} />}
        extensionPageFifth={<FeaturePage depth={4} nav={nav} />}
        extensionPageSixth={<FeaturePage depth={5} nav={nav} />}
        extensionPageSeventh={<FeaturePage depth={6} nav={nav} />}
        extensionPageEighth={<FeaturePage depth={7} nav={nav} />}
      />
    </>
  );
}
mount(MixedApp);
