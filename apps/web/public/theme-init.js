// Applies the stored theme override before first paint (SPEC-EDT-010 FR-22, TR-8): a
// classic, render-blocking script, external so that a strict content security policy
// allows it. It must agree with src/stores/theme.ts, which T-4 checks.
try {
  const theme = localStorage.getItem("chromavel.theme");
  if (theme === "light" || theme === "dark") document.documentElement.dataset.theme = theme;
} catch {
  // Storage unavailable: the theme follows the system.
}
