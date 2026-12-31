import { setUpDemo } from "./demo.js";
import { setUpPile } from "./pile.js";
import { setUpThemes } from "./theme.js";

const COPIED_MS = 1800;
const PLATFORMS = [
  { id: "windows", name: "Windows", pattern: /Windows/ },
  { id: "macos", name: "macOS", pattern: /Macintosh/ },
  { id: "linux", name: "Linux", pattern: /Linux(?!.*Android)/ },
];

function setUpDownload() {
  const platform = PLATFORMS.find(({ pattern }) => pattern.test(navigator.userAgent));
  if (!platform) return;
  const row = document.querySelector(`[data-platform="${platform.id}"]`);
  row.dataset.current = "";
  const download = document.querySelector("[data-download]");
  download.textContent = `Download for ${platform.name}`;
  download.href = row.querySelector("a.button").href;
}

function setUpCopy() {
  const button = document.querySelector("[data-copy]");
  const command = document.querySelector("[data-command]");
  button.addEventListener("click", async () => {
    try {
      await navigator.clipboard.writeText(command.textContent);
      button.textContent = "Copied";
      setTimeout(() => { button.textContent = "Copy"; }, COPIED_MS);
    } catch {
      getSelection().selectAllChildren(command);
      button.textContent = "Selected";
    }
  });
}

function setUpScripts() {
  const buttons = [...document.querySelectorAll("[data-show]")];
  const show = (name) => {
    buttons.forEach((button) => button.setAttribute("aria-pressed", button.dataset.show === name));
    document.querySelectorAll("[data-script]").forEach((script) => { script.hidden = script.dataset.script !== name; });
  };
  buttons.forEach((button) => button.addEventListener("click", () => show(button.dataset.show)));
}

const reducedMotion = matchMedia("(prefers-reduced-motion: reduce)").matches;
setUpDownload();
setUpCopy();
setUpScripts();
setUpThemes(reducedMotion);
setUpDemo(reducedMotion);
setUpPile(reducedMotion);
