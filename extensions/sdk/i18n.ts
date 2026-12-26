/**
 * Package copy through NSH's official i18n (`nsh/i18n`). Messages are
 * written once, in Chinese, where they are used (gettext-style message IDs):
 *
 * ```ts
 * tr("今日摄入"); tr("还差 %{n}", { n: "1,050" });
 * ```
 *
 * Each package registers its English dictionary with `addTranslations`
 * under its own namespace, because every package shares the surface's
 * dictionary. Dictionary keys are short hashes of the Chinese source
 * (`messageId`), with the source kept beside each entry as a comment, so a
 * package does not carry every Chinese string twice. The shown language
 * follows `locale()`, like native text; Chinese
 * shows the source itself and English is read through `t`.
 * `%{name}` placeholders follow rust-i18n, and `tool/tests/extension-i18n`
 * checks every message has English with the same placeholders.
 */
import { locale, localeSettings } from "nsh";
import { addTranslations, t } from "nsh/i18n";

/** The same first weekday as the native date picker and Review engine. */
export function sundayFirst() {
  return (
    !chinese() &&
    /[-_]([a-z]{2}|[0-9]{3})\b/i.test(locale()) &&
    localeSettings().firstDayOfWeek === 7
  );
}

export function calendarColumn(day: string) {
  return (new Date(`${day}T00:00:00Z`).getUTCDay() + (sundayFirst() ? 0 : 6)) % 7;
}

export type Messages = Readonly<Record<string, string>>;
/** Placeholder values; null and undefined render as empty text. */
export type Args = Readonly<Record<string, string | number | null | undefined>>;
export type Translate = (source: string, args?: Args) => string;

/** FNV-1a over UTF-16 code units, base 36: the dictionary key of a source. */
export function messageId(source: string): string {
  let hash = 0x811c9dc5;
  for (let i = 0; i < source.length; i++) {
    hash ^= source.charCodeAt(i);
    hash = Math.imul(hash, 0x01000193) >>> 0;
  }
  return hash.toString(36);
}

function fill(text: string, args?: Args): string {
  return args
    ? text.replace(/%\{(\w+)\}/g, (all, name) => (name in args ? String(args[name] ?? "") : all))
    : text;
}

function present(args?: Args): Readonly<Record<string, string | number>> | undefined {
  return args
    ? Object.fromEntries(Object.entries(args).map(([name, value]) => [name, value ?? ""]))
    : undefined;
}

const lookup = t as (key: string, options?: Readonly<Record<string, string | number>>) => string;

// Both languages exist in the surface's dictionary, so NSH's own framework
// text keeps following a Chinese locale too.
addTranslations({ en: { "sdk|lang": "en" }, zh: { "sdk|lang": "zh" } });

/**
 * Whether the shown language is Chinese. Extensions follow `locale()` exactly
 * as native text does (`i18n::s`), so a page never mixes languages.
 */
export function chinese(): boolean {
  return locale().toLowerCase().startsWith("zh");
}

/** Register a package's English (keyed by `messageId`) and return its `tr`. */
export function messages(namespace: string, en: Messages): Translate {
  const english: Record<string, string> = {};
  for (const [id, text] of Object.entries(en)) {
    english[`${namespace}|${id}`] = text;
  }
  addTranslations({ en: english });
  return (source, args) => {
    const id = messageId(source);
    return chinese() || !Object.hasOwn(en, id)
      ? fill(source, args)
      : lookup(`${namespace}|${id}`, { ...present(args), locale: "en" });
  };
}
