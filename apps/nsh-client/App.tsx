import { mount, host } from "nsh";
import { checkForUpdate, downloadUpdate, installAndRestart, shellInfo } from "nsh/updater";
import { App, NativePages, Updates } from "naviwealth/native";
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
    let transfer: AbortController | undefined;
    await Updates.connect(async (action: string) => {
      switch (action) {
        case "check":
          return checkForUpdate();
        case "download": {
          const controller = new AbortController();
          transfer = controller;
          let percent = -1;
          try {
            await downloadUpdate(
              ({ received, total }) => {
                if (!total || controller.signal.aborted) return;
                const next = Math.min(100, Math.floor((100 * received) / total));
                if (next !== percent) {
                  percent = next;
                  void Updates.progress(next);
                }
              },
              { signal: controller.signal },
            );
            return controller.signal.aborted ? "cancelled" : "ready";
          } catch (error) {
            if (controller.signal.aborted) return "cancelled";
            throw error;
          } finally {
            transfer = undefined;
          }
        }
        case "cancel":
          transfer?.abort();
          return null;
        case "install":
          try {
            await installAndRestart();
            return "opened";
          } catch (error) {
            return (error as { code?: string }).code ?? "failed";
          }
        default:
          throw new Error("Unknown update action");
      }
    });
  }
}

function MixedApp() {
  void NativePages.setHandlerLoader(invokeHandler);
  installBleTransport();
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
