(function () {
  var KEY = 'plbls-theme';
  var THEMES = ['light', 'dark', 'auto'];
  var root = document.documentElement;

  function read() {
    var saved;
    try {
      saved = localStorage.getItem(KEY);
    } catch {
      return 'auto';
    }
    return THEMES.indexOf(saved) >= 0 ? saved : 'auto';
  }

  function apply(theme, persist) {
    root.setAttribute('data-theme', theme);
    if (!persist) return;
    try {
      localStorage.setItem(KEY, theme);
    } catch {
    }
  }

  apply(read(), false);

  var LABELS = {
    fr: { light: 'Clair', dark: 'Sombre', auto: 'Système', group: 'Thème' },
    en: { light: 'Light', dark: 'Dark', auto: 'System', group: 'Theme' },
  };

  document.addEventListener('DOMContentLoaded', function () {
    var labels = LABELS[(root.lang || 'fr').slice(0, 2)] || LABELS.fr;
    var bar = document.createElement('div');
    bar.className = 'plbls-theme-switch';
    bar.setAttribute('role', 'group');
    bar.setAttribute('aria-label', labels.group);

    THEMES.forEach(function (theme) {
      var btn = document.createElement('button');
      btn.type = 'button';
      btn.textContent = labels[theme];
      btn.setAttribute('data-theme-choice', theme);
      btn.addEventListener('click', function () {
        apply(theme, true);
        refresh();
      });
      bar.appendChild(btn);
    });

    function refresh() {
      var current = root.getAttribute('data-theme');
      Array.prototype.forEach.call(bar.children, function (btn) {
        btn.setAttribute('aria-pressed', String(btn.getAttribute('data-theme-choice') === current));
      });
    }

    refresh();
    document.body.appendChild(bar);
  });
})();
