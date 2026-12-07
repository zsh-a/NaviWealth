import { mount, signal, colorScheme, computed, host } from "nsh";
import { Sheet } from "nsh/base";
import { checkForUpdate, shellInfo } from "nsh/updater";
import { App, NativePages, Updates } from "naviwealth/native";
import { ScalePanel } from "./tsx/ScalePanel";
import { scaleNative } from "./tsx/scale-bridge";
import { TabPage, FeaturePage, SettingsPage, ContextualPage } from "./tsx/extensions/Pages";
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
  return (
    <>
      <App
        testMode={host.params.testMode === true}
        scaleEnabled={true}
        onOpenScale={() => open.set(true)}
        todayPage={<TabPage tab="today" />}
        recordsPage={<TabPage tab="records" />}
        assetsPage={<TabPage tab="assets" />}
        reviewPage={<TabPage tab="review" />}
        extensionSettings={<SettingsPage />}
        extensionContextual={<ContextualPage />}
        extensionPageFirst={<FeaturePage depth={0} />}
        extensionPageSecond={<FeaturePage depth={1} />}
        extensionPageThird={<FeaturePage depth={2} />}
        extensionPageFourth={<FeaturePage depth={3} />}
        extensionPageFifth={<FeaturePage depth={4} />}
        extensionPageSixth={<FeaturePage depth={5} />}
        extensionPageSeventh={<FeaturePage depth={6} />}
        extensionPageEighth={<FeaturePage depth={7} />}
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
