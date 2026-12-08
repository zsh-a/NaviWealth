import { test } from "nsh/test";
import { exerciseStore } from "./extension-store-flow";

// The Android host fills the device viewport.
// nsh test tests/extension-store-android.test.ts --target android --device emulator-5554
test("extension catalog on the Android device", () => exerciseStore(true, false), 120000);
