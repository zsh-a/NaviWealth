import type { Stage } from "../src/convert.ts";
import { explain, type Issue } from "../src/errors.ts";

declare const WORKER_SOURCE: string;
const get = <T extends HTMLElement = HTMLElement>(id: string) => document.getElementById(id) as T;
const form = get<HTMLFormElement>("input");
const picker = get<HTMLInputElement>("file");
const password = get<HTMLInputElement>("password");
const download = get<HTMLAnchorElement>("download");
const theme = get("theme");
const language = get("lang");
const drop = get("drop");
const reveal = get<HTMLButtonElement>("reveal");
const action = get<HTMLButtonElement>("convert");
const root = document.documentElement;
const fields = [...document.querySelectorAll<HTMLElement>("[data-en]")];
const chinese = fields.map((el) => el.textContent);
const steps = {
  unlock: ["正在验证口令…", "Checking passphrase…"],
  migrate: ["正在迁移记录…", "Converting records…"],
  verify: ["正在加密并校验…", "Encrypting and verifying…"],
};
const labels: Record<string, string[]> = {
  conversations: ["对话", "Conversations"],
  securities: ["证券档案", "Securities"],
  transactions: ["交易", "Transactions"],
  trades: ["证券交易", "Trades"],
  meals: ["饮食", "Meals"],
  weights: ["体重", "Weights"],
  messages: ["对话消息", "Messages"],
  memories: ["记忆版本", "Memory versions"],
  events: ["追踪记录", "Tracking entries"],
  extensionData: ["扩展私有库", "Extension data"],
  photos: ["照片", "Photos"],
};
let english = !navigator.language.toLowerCase().startsWith("zh");
let issue: Issue | undefined;
let stage: Stage | undefined;
let worker: Worker | undefined;
let result: { counts: Record<string, number>; size: number } | undefined;
const t = (zh: string, en: string) => (english ? en : zh);
const size = (n: number) =>
  n < 1024 * 1024 ? (n / 1024).toFixed(1) + " KiB" : (n / 1048576).toFixed(1) + " MiB";

function render() {
  root.lang = t("zh-CN", "en");
  document.title = t("升级备份", "Upgrade backup") + " · NaviWealth";
  language.textContent = t("English", "中文");
  theme.setAttribute(
    "aria-label",
    root.classList.contains("dark") ? t("浅色模式", "Light mode") : t("深色模式", "Dark mode"),
  );
  fields.forEach((el, i) => (el.textContent = english ? el.dataset.en! : chinese[i]));
  const file = picker.files?.[0];
  get("filename").textContent = file?.name ?? t("选择备份文件", "Choose backup file");
  const hint = matchMedia("(pointer: coarse)").matches
    ? t("支持 .nwbk 文件", "Select a .nwbk file")
    : t("或将 .nwbk 文件拖到这里", "or drop a .nwbk file here");
  get("hint").textContent = file ? size(file.size) + " · " + t("重新选择", "Change file") : hint;
  picker.setAttribute("aria-label", t("选择备份文件", "Choose backup file"));
  password.placeholder = t("输入创建备份时的口令", "Enter the original passphrase");
  reveal.setAttribute("aria-label", t("显示口令", "Show passphrase"));
  reveal.setAttribute("aria-pressed", String(password.type === "text"));
  get("error").hidden = !issue;
  get("error").textContent = issue ? explain(issue, english) : "";
  action.disabled = picker.disabled = password.disabled = reveal.disabled = !!stage;
  get("cancel").hidden = !stage;
  get("action").textContent = stage
    ? steps[stage][+english]
    : t("转换并下载", "Convert and download");
  form.hidden = !!result;
  get("result").hidden = !result;
  if (result && file) {
    get("sizes").textContent = file.name + " · " + size(file.size) + " → " + size(result.size);
    get("counts").replaceChildren(
      ...Object.entries(result.counts).map(([label, count]) => {
        const row = document.createElement("div");
        const term = document.createElement("dt");
        const value = document.createElement("dd");
        term.textContent = labels[label][+english];
        value.textContent = String(count);
        row.append(term, value);
        return row;
      }),
    );
  }
}

function resetSecret() {
  password.value = "";
  password.type = "password";
}

function finish(error?: Issue) {
  worker?.terminate();
  worker = undefined;
  stage = undefined;
  issue = error;
  resetSecret();
  render();
  if (error) password.focus();
}

function reset() {
  if (result) URL.revokeObjectURL(download.href);
  download.removeAttribute("href");
  result = undefined;
  form.reset();
  finish();
}

form.onsubmit = (event) => {
  event.preventDefault();
  const file = picker.files?.[0];
  if (!file || worker) return;
  stage = "unlock";
  issue = undefined;
  const url = URL.createObjectURL(new Blob([WORKER_SOURCE], { type: "text/javascript" }));
  try {
    const task = new Worker(url);
    worker = task;
    task.onerror = (event) => {
      event.preventDefault();
      if (worker === task) finish("runtime");
    };
    task.onmessage = ({ data }) => {
      if (worker !== task) return;
      if (data.issue) return finish(data.issue);
      if (data.stage) {
        stage = data.stage;
        render();
        return;
      }
      const blob = new Blob([data.bytes], { type: "application/octet-stream" });
      download.href = URL.createObjectURL(blob);
      download.download = file.name.replace(/\.nwbk$/i, "") + "-1.0.0.nwbk";
      result = { counts: data.counts, size: blob.size };
      finish();
      get("done").focus();
      download.click();
    };
    task.postMessage({ file, password: password.value });
    resetSecret();
    render();
  } catch {
    finish("runtime");
  } finally {
    URL.revokeObjectURL(url);
  }
};

picker.onchange = () => {
  issue = undefined;
  resetSecret();
  render();
};
window.ondragover = (event) => event.preventDefault();
window.ondrop = (event) => event.preventDefault();
drop.ondragover = () => {
  if (!stage) drop.classList.add("over");
};
drop.ondragleave = () => drop.classList.remove("over");
drop.ondrop = (event) => {
  event.preventDefault();
  drop.classList.remove("over");
  if (worker) return;
  const files = event.dataTransfer?.files;
  if (files?.length !== 1) {
    picker.value = "";
    return finish("read");
  }
  picker.files = files;
  picker.dispatchEvent(new Event("change"));
};
get("cancel").onclick = () => finish();
get("again").onclick = () => {
  reset();
  picker.focus();
};
reveal.onclick = () => {
  password.type = password.type === "password" ? "text" : "password";
  render();
};
language.onclick = () => {
  english = !english;
  render();
};
theme.onclick = () => {
  root.classList.toggle("dark");
  render();
};
root.classList.toggle("dark", matchMedia("(prefers-color-scheme: dark)").matches);
get("offline").hidden = location.protocol === "file:";
window.addEventListener("pagehide", reset);
get("action").setAttribute("aria-live", "polite");
render();
