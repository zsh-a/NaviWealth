import { test } from "nsh/test";
import { exerciseStore } from "./extension-store-flow";

// Run on a real rendering host: nsh test tests/ui/extension-store-visual.test.ts --target linux
test("extension catalog: light and dark visual acceptance", () => exerciseStore(true), 120000);
