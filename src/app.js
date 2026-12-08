(() => {
  const PAGE = 300;
  const EMPTY_COLOR = '#a39bac';
  const ALL_COLOR = '#171228';

  const backend = window.__TAURI__
    ? {
        invoke: (cmd, args) => window.__TAURI__.core.invoke(cmd, args),
        listen: (event, cb) => window.__TAURI__.event.listen(event, cb),
      }
    : mockBackend();

  const $ = (id) => document.getElementById(id);
  if (navigator.userAgent.includes('Mac')) document.body.classList.add('platform-mac');

  const state = {
    scan: null,
    settings: null,
    history: [],
    categories: [],
    activeCat: 'ALL',
    query: '',
    showEmpty: false,
    limit: PAGE,
    busy: false,
    lastRunCount: 0,
  };
  let t = I18N.ar;

  // ---------- helpers ----------

  const fmtNum = (n) => n.toLocaleString('en-US');

  function fmtBytes(bytes) {
    if (bytes < 1000) return `${bytes} B`;
    const units = ['KB', 'MB', 'GB', 'TB'];
    let v = bytes;
    let i = -1;
    do {
      v /= 1000;
      i++;
    } while (v >= 1000 && i < units.length - 1);
    return `${v >= 100 ? Math.round(v) : +v.toFixed(1)} ${units[i]}`;
  }

  function shortPath(p) {
    const short = p.replace(/^\/Users\/[^/]+/, '~').replace(/^[A-Za-z]:\\Users\\[^\\]+/, '~');
    if (short.length <= 36) return short;
    const sep = short.includes('\\') ? '\\' : '/';
    return `…${sep}${short.split(sep).slice(-2).join(sep)}`;
  }

  function el(tag, cls, text) {
    const node = document.createElement(tag);
    if (cls) node.className = cls;
    if (text !== undefined) node.textContent = text;
    return node;
  }

  function disc(color) {
    const d = el('span', 'cat-disc');
    d.style.background = color;
    return d;
  }

  function relTime(ms) {
    const mins = Math.floor((Date.now() - ms) / 60000);
    if (mins < 1) return t.justNow;
    if (mins < 60) return t.minutesAgo(mins);
    const hours = Math.floor(mins / 60);
    if (hours < 24) return t.hoursAgo(hours);
    return t.daysAgo(Math.floor(hours / 24));
  }

  const catById = (id) => state.scan?.categories.find((c) => c.id === id);
  const rootName = () => state.scan?.root_name || 'Downloads';

  let toastTimer;
  function toast(message) {
    const node = $('toast');
    node.textContent = message;
    node.classList.add('show');
    clearTimeout(toastTimer);
    toastTimer = setTimeout(() => node.classList.remove('show'), 3600);
  }

  // ---------- language ----------

  function applyLanguage() {
    const lang = state.settings?.language === 'en' ? 'en' : 'ar';
    t = I18N[lang];
    document.documentElement.lang = lang;
    document.documentElement.dir = lang === 'en' ? 'ltr' : 'rtl';
    document.querySelectorAll('[data-i18n]').forEach((n) => (n.textContent = t[n.dataset.i18n]));
    document.querySelectorAll('[data-i18n-placeholder]').forEach((n) => (n.placeholder = t[n.dataset.i18nPlaceholder]));
    document.querySelectorAll('[data-i18n-aria]').forEach((n) => n.setAttribute('aria-label', t[n.dataset.i18nAria]));
    document.querySelectorAll('[data-i18n-title]').forEach((n) => (n.title = t[n.dataset.i18nTitle]));
    document.querySelectorAll('#langSeg button').forEach((b) => b.classList.toggle('active', b.dataset.lang === lang));
  }

  // ---------- rendering ----------

  function render() {
    if (!state.scan || !state.settings) return;
    renderTitlebar();
    renderSidebar();
    renderHero();
    renderPreview();
    renderActivity();
  }

  function renderTitlebar() {
    $('pathText').textContent = shortPath(state.scan.root);
    $('organizedChipText').textContent = t.organizedChip(fmtNum(state.scan.organized));
  }

  function categoryButton(id, label, color, count, { all = false, empty = false } = {}) {
    const btn = el('button', 'cat-item');
    btn.type = 'button';
    btn.dataset.cat = id;
    if (all) btn.classList.add('all-cat');
    if (empty) btn.classList.add('empty-cat');
    if (state.activeCat === id) btn.classList.add('active');
    const main = el('span', 'cat-main');
    main.append(disc(color), el('span', 'cat-name', label));
    btn.append(main, el('span', 'count-pill', fmtNum(count)));
    btn.addEventListener('click', () => {
      state.activeCat = id;
      state.limit = PAGE;
      renderSidebar();
      renderPreview();
    });
    return btn;
  }

  function renderSidebar() {
    const { scan } = state;
    $('sidebarTitle').textContent = t.sidebarTitle(rootName());
    $('sidebarCount').textContent = t.categoriesCount(scan.categories.length);

    const list = $('categoriesList');
    list.replaceChildren();
    list.append(categoryButton('ALL', t.allWaiting, ALL_COLOR, scan.pending, { all: true }));

    const busy = scan.categories.filter((c) => c.pending > 0).sort((a, b) => b.pending - a.pending);
    const empty = scan.categories.filter((c) => c.pending === 0);
    busy.forEach((c) => list.append(categoryButton(c.id, c.label, c.color, c.pending)));

    if (empty.length) {
      const more = el('button', 'more-cats-btn');
      more.type = 'button';
      const label = el('span', '', state.showEmpty ? t.hideEmpty : `${t.moreCats(empty.length)} `);
      if (!state.showEmpty) {
        // The English names sit in their own left-to-right run so the brackets stay in place inside Arabic text.
        const names = empty.map((c) => c.label).sort((a, b) => a.length - b.length).slice(0, 3).join(', ');
        const bdi = el('bdi', '', `(${names}...)`);
        bdi.dir = 'ltr';
        label.append(bdi);
      }
      more.append(label);
      more.addEventListener('click', () => {
        state.showEmpty = !state.showEmpty;
        renderSidebar();
      });
      list.append(more);

      const hidden = el('div', 'hidden-cats');
      hidden.classList.toggle('open', state.showEmpty);
      empty.forEach((c) => hidden.append(categoryButton(c.id, c.label, EMPTY_COLOR, 0, { empty: true })));
      list.append(hidden);
    }

    const auto = state.settings.auto_mode;
    $('autoToggle').setAttribute('aria-checked', String(auto));
    $('autoSub').textContent = auto ? t.autoOn(rootName()) : t.autoOff;
  }

  function renderHero() {
    const { scan } = state;
    $('heroLabel').textContent = `${rootName().toUpperCase()} • ${fmtBytes(scan.pending_size)}`;
    $('waitingCount').textContent = fmtNum(scan.pending);
    $('organizedCountText').textContent = t.organizedAlready(fmtNum(scan.organized));
    $('organizeText').textContent = state.busy ? t.organizing : t.organize;
    $('organizeBtn').disabled = state.busy || scan.pending === 0;
    $('undoBtn').disabled = state.busy || !state.history.some((r) => !r.undone && r.count > 0);
  }

  function visibleItems() {
    const q = state.query.trim().toLowerCase();
    return state.scan.items.filter(
      (item) => (state.activeCat === 'ALL' || item.category === state.activeCat) && (!q || item.name.toLowerCase().includes(q)),
    );
  }

  function fileRow(item) {
    const color = catById(item.category)?.color || EMPTY_COLOR;
    const row = el('div', 'file-row');
    row.dataset.cat = item.category;
    row.classList.toggle('excluded', item.ignored);

    const info = el('div', 'file-info');
    const badge = el('span', 'file-badge', (item.is_dir ? (item.ext || 'DIR') : item.ext || '—').slice(0, 4).toUpperCase());
    badge.style.background = color;
    info.append(badge, el('span', 'file-name', item.name));

    const dest = el('span', 'dest-pill');
    dest.append(el('span', 'dest-arrow', '→'), document.createTextNode(' ' + (item.ignored ? t.skipped : `${rootName()}/${item.dest}`)));

    row.append(info, dest, el('span', 'file-size', item.is_dir ? '—' : fmtBytes(item.size)));
    row.title = item.name;
    row.addEventListener('click', () => toggleIgnored(item));
    return row;
  }

  function renderPreview() {
    const items = visibleItems();
    const list = $('previewList');
    list.replaceChildren();

    const cat = state.activeCat === 'ALL' ? null : catById(state.activeCat);
    $('previewFilterBadge').textContent = cat ? cat.label : t.all;
    const openBtn = $('openFolderBtn');
    openBtn.hidden = !cat || cat.organized === 0;
    openBtn.textContent = t.openFolder;

    const empty = $('emptyState');
    if (!items.length) {
      list.style.display = 'none';
      empty.classList.add('visible');
      const filtered = state.query || state.activeCat !== 'ALL';
      $('emptyTitle').textContent = filtered && state.scan.pending ? t.noMatches : t.emptyTitle(rootName());
      $('emptyText').textContent =
        filtered && state.scan.pending
          ? t.noMatchesSub
          : state.lastRunCount
            ? t.emptyAfterRun(fmtNum(state.lastRunCount), rootName())
            : t.emptyIdle;
      return;
    }
    list.style.display = 'block';
    empty.classList.remove('visible');

    const frag = document.createDocumentFragment();
    items.slice(0, state.limit).forEach((item) => frag.append(fileRow(item)));
    if (items.length > state.limit) {
      const more = el('button', 'more-cats-btn load-more');
      more.type = 'button';
      more.append(el('span', '', t.showMore(fmtNum(Math.min(PAGE, items.length - state.limit)))));
      more.addEventListener('click', () => {
        state.limit += PAGE;
        renderPreview();
      });
      frag.append(more);
    }
    list.append(frag);
  }

  function renderActivity() {
    const list = $('activityList');
    list.replaceChildren();
    const runs = state.history.slice(0, 3);
    if (!runs.length) {
      list.append(el('div', 'activity-empty', t.noActivity));
      return;
    }
    runs.forEach((run) => {
      const item = el('div', 'activity-item');
      if (run.failures.length && !run.count) item.classList.add('failed');
      item.title = run.failures.join('\n');
      const file = el('div', 'activity-file');
      const name = run.count === 1 ? run.first_name : run.count ? t.runSummary(fmtNum(run.count), run.folders) : t.failedCount(run.failures.length);
      file.append(disc(catById(run.first_category)?.color || EMPTY_COLOR), el('span', 'activity-name', name));
      item.append(file, el('span', 'activity-time', run.undone ? t.undone : relTime(run.id)));
      list.append(item);
    });
  }

  // ---------- data ----------

  let refreshing = null;
  async function refresh() {
    if (refreshing) return refreshing;
    refreshing = (async () => {
      try {
        const [scan, history] = await Promise.all([backend.invoke('scan'), backend.invoke('history')]);
        state.scan = scan;
        state.history = history;
        if (state.activeCat !== 'ALL' && !scan.categories.some((c) => c.id === state.activeCat)) state.activeCat = 'ALL';
        render();
      } finally {
        refreshing = null;
      }
    })();
    return refreshing;
  }

  async function saveSettings() {
    await backend.invoke('update_settings', { settings: state.settings });
  }

  function toggleIgnored(item) {
    const ignored = new Set(state.settings.ignored);
    if (ignored.has(item.name)) ignored.delete(item.name);
    else ignored.add(item.name);
    state.settings.ignored = [...ignored];
    item.ignored = ignored.has(item.name);
    saveSettings();
  }

  // ---------- actions ----------

  $('organizeBtn').addEventListener('click', async () => {
    const waiting = state.scan.pending;
    if (!waiting || state.busy) return;
    const ok = await backend.invoke('confirm', {
      message: t.confirmOrganize(fmtNum(waiting), rootName()),
      ok: t.confirmOk,
      cancel: t.cancel,
    });
    if (!ok) return;

    state.busy = true;
    renderHero();
    document.querySelectorAll('#previewList .file-row:not(.excluded)').forEach((row, i) => {
      setTimeout(() => row.classList.add('sorting-out'), Math.min(i, 30) * 30);
    });
    try {
      const outcome = await backend.invoke('organize', { exclude: [] });
      state.lastRunCount = outcome.moved;
      if (outcome.failures.length) toast(t.failedToast(fmtNum(outcome.failures.length)));
      else toast(outcome.moved ? t.movedToast(fmtNum(outcome.moved)) : t.nothingToast);
    } catch (err) {
      toast(String(err));
    } finally {
      state.busy = false;
      await refresh();
    }
  });

  $('undoBtn').addEventListener('click', async () => {
    if (state.busy) return;
    state.busy = true;
    renderHero();
    try {
      const restored = await backend.invoke('undo_last');
      state.lastRunCount = 0;
      toast(t.undoToast(fmtNum(restored)));
    } catch (err) {
      toast(String(err));
    } finally {
      state.busy = false;
      await refresh();
    }
  });

  $('autoToggle').addEventListener('click', () => {
    state.settings.auto_mode = !state.settings.auto_mode;
    renderSidebar();
    saveSettings();
  });

  $('searchInput').addEventListener('input', (e) => {
    state.query = e.target.value;
    state.limit = PAGE;
    renderPreview();
  });

  $('pathPill').addEventListener('click', async () => {
    const picked = await backend.invoke('pick_folder');
    if (picked) {
      state.settings = await backend.invoke('get_settings');
      state.activeCat = 'ALL';
      state.lastRunCount = 0;
      refresh();
    }
  });

  $('openFolderBtn').addEventListener('click', () => backend.invoke('open_category', { id: state.activeCat }));

  // ---------- settings ----------

  function renderSettings() {
    const s = state.settings;
    document.querySelectorAll('[data-setting]').forEach((card) => {
      card.querySelector('.toggle-btn').setAttribute('aria-checked', String(!!s[card.dataset.setting]));
    });
    $('ignoredSub').textContent = t.ignoredSub(s.ignored.length);
    $('clearIgnored').disabled = !s.ignored.length;

    const select = $('ruleCat');
    if (!select.options.length) {
      state.categories.forEach(([id, label]) => select.append(new Option(label, id)));
    }
    const rules = $('ruleList');
    rules.replaceChildren();
    Object.entries(s.custom_rules).forEach(([ext, cat]) => {
      const pill = el('span', 'dest-pill');
      const label = state.categories.find(([id]) => id === cat)?.[1] || cat;
      const remove = el('button', '', '×');
      remove.type = 'button';
      remove.setAttribute('aria-label', `${ext} → ${label}`);
      remove.addEventListener('click', () => {
        delete state.settings.custom_rules[ext];
        renderSettings();
        saveSettings();
      });
      pill.append(document.createTextNode(`.${ext} → ${label}`), remove);
      rules.append(pill);
    });
  }

  async function openSettings() {
    renderSettings();
    $('settingsBackdrop').classList.add('open');
    const enabled = await backend.invoke('get_autostart').catch(() => false);
    $('autostartToggle').setAttribute('aria-checked', String(enabled));
  }

  function closeSettings() {
    $('settingsBackdrop').classList.remove('open');
  }

  $('settingsBtn').addEventListener('click', openSettings);
  $('settingsClose').addEventListener('click', closeSettings);
  $('settingsBackdrop').addEventListener('click', (e) => {
    if (e.target === e.currentTarget) closeSettings();
  });
  document.addEventListener('keydown', (e) => {
    if (e.key === 'Escape') closeSettings();
  });

  document.querySelectorAll('[data-setting] .toggle-btn').forEach((btn) => {
    btn.addEventListener('click', () => {
      const key = btn.closest('[data-setting]').dataset.setting;
      state.settings[key] = !state.settings[key];
      renderSettings();
      saveSettings();
    });
  });

  $('autostartToggle').addEventListener('click', async () => {
    const want = $('autostartToggle').getAttribute('aria-checked') !== 'true';
    try {
      const enabled = await backend.invoke('set_autostart', { enabled: want });
      $('autostartToggle').setAttribute('aria-checked', String(enabled));
    } catch (err) {
      toast(String(err));
    }
  });

  document.querySelectorAll('#langSeg button').forEach((btn) => {
    btn.addEventListener('click', () => {
      state.settings.language = btn.dataset.lang;
      applyLanguage();
      render();
      renderSettings();
      saveSettings();
    });
  });

  $('ruleForm').addEventListener('submit', (e) => {
    e.preventDefault();
    const ext = $('ruleExt').value.trim().toLowerCase().replace(/^\.+/, '');
    if (!/^[a-z0-9_-]{1,16}$/.test(ext)) return;
    state.settings.custom_rules[ext] = $('ruleCat').value;
    $('ruleExt').value = '';
    renderSettings();
    saveSettings();
  });

  $('clearIgnored').addEventListener('click', () => {
    state.settings.ignored = [];
    renderSettings();
    saveSettings();
  });

  // ---------- start ----------

  async function start() {
    const [settings, categories] = await Promise.all([backend.invoke('get_settings'), backend.invoke('categories_list')]);
    state.settings = settings;
    state.categories = categories;
    applyLanguage();
    await refresh();

    let timer;
    backend.listen('rattib://changed', () => {
      clearTimeout(timer);
      timer = setTimeout(refresh, 250);
    });
    document.addEventListener('visibilitychange', () => {
      if (!document.hidden) refresh();
    });
  }

  start();

  // ---------- browser preview (no Tauri): sample data so the UI can be checked in a plain browser ----------

  function mockBackend() {
    const palette = {
      PDFs: '#19a483', Images: '#16a481', 'RAW Photos': '#d98607', Photoshop: '#6f39ad', Vector: '#226bb3',
      'Design Files': '#4286f4', 'Brushes & Presets': '#6f39ad', Fonts: '#4286f4', Videos: '#d98607', Audio: '#19a483',
      Archives: '#686373', Installers: '#226bb3', Documents: '#226bb3', Presentations: '#d98607', Spreadsheets: '#16a481',
      '3D & HDRI': '#4286f4', Code: '#686373', Folders: '#686373', Other: '#a39bac',
    };
    const labels = { Photoshop: 'Photoshop (PSD/PSB)', Vector: 'Vector (AI/EPS/SVG)' };
    const sample = [
      ['Brand-Identity-v2.psd', 'psd', 'Photoshop', 184e6], ['Assets-Pack.zip', 'zip', 'Archives', 1.4e9],
      ['Product-Demo.mp4', 'mp4', 'Videos', 312e6], ['Setup-Assistant.dmg', 'dmg', 'Installers', 96e6],
      ['DSC_0847.ARW', 'arw', 'RAW Photos', 42.1e6], ['Logo-Final.ai', 'ai', 'Vector', 18.6e6],
      ['Q3-Financial-Report.pdf', 'pdf', 'PDFs', 4.2e6], ['Screenshot_20241126.png', 'png', 'Images', 2.8e6],
      ['Inter-Variable-Pack.otf', 'otf', 'Fonts', 1.9e6], ['Podcast-Episode-12.mp3', 'mp3', 'Audio', 28.4e6],
    ];
    let settings = { root: '/Users/you/Downloads', auto_mode: false, split_by_format: false, month_folders: false,
      move_folders: true, notify: true, language: 'ar', ignored: [], custom_rules: {} };
    let moved = false;
    const history = [];
    return {
      async invoke(cmd, args) {
        switch (cmd) {
          case 'get_settings': return structuredClone(settings);
          case 'update_settings': settings = structuredClone(args.settings); return null;
          case 'categories_list': return Object.keys(palette).map((id) => [id, labels[id] || id]);
          case 'history': return history;
          case 'confirm': return window.confirm(args.message);
          case 'organize': moved = true; history.unshift({ id: Date.now(), count: 10, folders: 10, first_name: '', first_category: 'PDFs', failures: [], automatic: false, undone: false }); return { moved: 10, failures: [] };
          case 'undo_last': moved = false; history[0].undone = true; return 10;
          case 'get_autostart': return false;
          case 'scan': {
            const items = moved ? [] : sample.map(([name, ext, category, size]) => ({ name, ext, category, size, is_dir: false, dest: category, ignored: settings.ignored.includes(name) }));
            const categories = Object.keys(palette).map((id) => {
              const mine = items.filter((i) => i.category === id && !i.ignored);
              return { id, label: labels[id] || id, color: palette[id], pending: mine.length, pending_size: mine.reduce((s, i) => s + i.size, 0), organized: moved ? 1 : 0 };
            });
            return { root: settings.root, root_name: 'Downloads', pending: categories.reduce((s, c) => s + c.pending, 0),
              pending_size: categories.reduce((s, c) => s + c.pending_size, 0), organized: moved ? 10 : 0, skipped_recent: 0, categories, items };
          }
          default: return null;
        }
      },
      listen() {},
    };
  }
})();
