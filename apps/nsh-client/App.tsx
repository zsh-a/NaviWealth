import { mount, signal, colorScheme, computed, host } from "nsh";
import { Sheet } from "nsh/base";
import { checkForUpdate, shellInfo } from "nsh/updater";
import { App, NativePages, Updates } from "naviwealth/native";
import { ScalePanel } from "./tsx/ScalePanel";
import { scaleNative } from "./tsx/scale-bridge";
import {
  TabPage,
  FeaturePage,
  SettingsPage,
  ContextualPage,
  watchNavigation,
} from "./tsx/extensions/Pages";
import { invokeHandler } from "../../extensions/native-sdk/modules";

async function connectUpdater() {
  if ((await shellInfo()).version != null) {
    await Updates.setChecker(() => checkForUpdate());
  }
}

function MixedApp() {
  void NativePages.setHandlerLoader(invokeHandler);
  void connectUpdater().catch((error) => console.warn("Could not connect the updater", error));
  const open = signal(false);
  const scaleBusy = signal(false);
  const palette = computed(() => scaleNative.palette(colorScheme() === "dark"));
  const nav = watchNavigation();
  return (
    <>
      <App
        testMode={host.params.testMode === true}
        scaleEnabled={true}
        onOpenScale={() => open.set(true)}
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
      <Sheet
        open={open()}
        onOpenChange={(event) => {
          if (!scaleBusy()) open.set(event.open);
        }}
        closeOnEscape={!scaleBusy()}
        closeOnBackdropPress={!scaleBusy()}
        closeOnSwipe={!scaleBusy()}
        popupStyle={{
          backgroundColor: palette().surface,
          borderTopLeftRadius: palette().sheetRadius,
          borderTopRightRadius: palette().sheetRadius,
          borderTopWidth: 0.75,
          borderColor: palette().line,
        }}
        backdropStyle={{ backgroundColor: palette().scrim }}
      >
        <ScalePanel close={() => open.set(false)} busy={scaleBusy} />
      </Sheet>
    </>
  );
}
mount(MixedApp);
