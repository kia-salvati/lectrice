// A classic script in the page's head: it runs before the first paint, so a chosen theme never starts with the other one.
// The app takes over in `src/hooks/appearance.ts`; `tests/appearance.test.ts` holds the two together.
(function () {
  var stored = null;
  try {
    stored = localStorage.getItem('lectrice.theme');
  } catch {
    // Storage is off: follow the system.
  }
  var isChosen = stored === 'light' || stored === 'dark';
  var shown = isChosen ? stored : matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'light';
  document.documentElement.setAttribute('data-theme', shown);
  // The page's own background, until the stylesheet is there.
  document.querySelector('meta[name="color-scheme"]').content = shown;
})();
