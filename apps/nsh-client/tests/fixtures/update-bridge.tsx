// Module stubs pass JSON only. Drive native progress and Android result codes
// at the same bridge boundary used by App.tsx.
import { host, mount } from "nsh";
import { App, Updates } from "naviwealth/native";

function UpdateBridge() {
  let cancel: (() => void) | undefined;
  let installs = 0;
  void Updates.connect(async (action) => {
    switch (action) {
      case "check":
        return host.params.offer;
      case "download":
        if (!host.params.pending) return "ready";
        return new Promise((resolve) => {
          cancel = () => resolve("cancelled");
          Updates.progress(68);
        });
      case "cancel":
        cancel?.();
        return null;
      case "install":
        return ["ERR_NSH_UPDATE_PERMISSION_REQUIRED", "failed", "opened"][installs++];
      default:
        throw new Error(action);
    }
  });
  return <App testMode={true} />;
}

mount(UpdateBridge);
