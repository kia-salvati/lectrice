// A classic script in the page's head: it runs before the first paint, so a chosen paper never starts with another one.
// The app takes over in `src/hooks/appearance.ts`; `tests/appearance.test.ts` holds the two together.
(function () {
  // Each with the theme its other colours come from.
  var papers = { light: 'light', cream: 'light', dark: 'dark', black: 'dark', strong: 'light', strongDark: 'dark' };
  var read = function (key) {
    try {
      return localStorage.getItem(key);
    } catch {
      // Storage is off: follow the system.
      return null;
    }
  };
  var paper = read('lectrice.paper');
  if (paper !== 'system' && !Object.hasOwn(papers, paper)) {
    // Nothing picked since version 0.6: the theme of the version before.
    var theme = read('lectrice.theme');
    paper = theme === 'light' || theme === 'dark' ? theme : 'system';
  }
  if (paper === 'system') paper = matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'light';
  var root = document.documentElement;
  root.setAttribute('data-theme', papers[paper]);
  root.setAttribute('data-paper', paper);
  // The page's own background, until the stylesheet is there.
  document.querySelector('meta[name="color-scheme"]').content = papers[paper];
})();
