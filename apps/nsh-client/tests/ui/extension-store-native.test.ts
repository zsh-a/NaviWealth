import { test } from "nsh/test";
import { exerciseStore } from "./extension-store-flow";

test(
  "extension catalog discovery, search and optional feature recovery",
  () => exerciseStore(false),
  120000,
);
