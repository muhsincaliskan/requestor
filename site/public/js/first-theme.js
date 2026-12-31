(() => {
  const themes = ["light", "dark", "midnight", "sepia"];
  let stored = null;
  try { stored = localStorage.getItem("theme"); } catch {}
  const preferred = matchMedia("(prefers-color-scheme: dark)").matches ? "dark" : "light";
  document.documentElement.dataset.theme = themes.includes(stored) ? stored : preferred;
})();
