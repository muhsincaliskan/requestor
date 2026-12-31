const REVEAL_MS = 650;
const root = document.documentElement;
const shot = document.querySelector("[data-shot]");
const picker = document.querySelector("[data-themes]");

function showScreenshot(theme) {
  const base = `images/app-${theme}`;
  shot.srcset = `${base}-1280.webp 1280w, ${base}.webp 2560w`;
  shot.src = `${base}-1280.webp`;
  return shot.decode().catch(() => {});
}

function remember(theme) {
  try { localStorage.setItem("theme", theme); } catch {}
}

async function apply(theme) {
  root.dataset.theme = theme;
  root.dispatchEvent(new CustomEvent("themechange"));
  await showScreenshot(theme);
}

function revealFrom(element) {
  const { left, top, width, height } = element.getBoundingClientRect();
  const x = left + width / 2;
  const y = top + height / 2;
  const radius = Math.hypot(Math.max(x, innerWidth - x), Math.max(y, innerHeight - y));
  root.animate(
    { clipPath: [`circle(0 at ${x}px ${y}px)`, `circle(${radius}px at ${x}px ${y}px)`] },
    { duration: REVEAL_MS, easing: "cubic-bezier(0.5, 0, 0.2, 1)", pseudoElement: "::view-transition-new(root)" },
  );
}

export function setUpThemes(reducedMotion) {
  const current = root.dataset.theme;
  picker.querySelector(`[value="${current}"]`).checked = true;
  showScreenshot(current);
  picker.addEventListener("change", ({ target }) => {
    remember(target.value);
    if (reducedMotion || !document.startViewTransition) {
      apply(target.value);
      return;
    }
    const transition = document.startViewTransition(() => apply(target.value));
    transition.ready.then(() => revealFrom(target.closest("label"))).catch(() => {});
  });
}
