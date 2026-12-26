import { messages } from "naviwealth-sdk/i18n";
import { displayAmount } from "naviwealth-sdk/money";
import { en } from "./en";

export const tr = messages("subs", en);

export function yuan(value: number | bigint, signed = false) {
  return displayAmount(String(value), "CNY", signed);
}
