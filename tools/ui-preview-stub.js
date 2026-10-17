/**
 * MacCare web önizleme IPC taslağı — YALNIZ geliştirme doğrulaması içindir; uygulama paketine girmez.
 *
 * Kullanım: önizleme sunucusu (tools/ui-preview-server.py; .claude/launch.json "ui-preview-worktree") yalnız /ui/ ile bu dosyayı sunar:
 *   http://127.0.0.1:8766/ui/index.html#disk-haritasi
 * Sayfa açıldıktan sonra (tarayıcı konsolu / javascript_tool / browser_evaluate):
 *   const s = document.createElement('script'); s.src = '/tools/ui-preview-stub.js'; document.head.appendChild(s);
 * Senaryo (sonraki "Haritayı Çıkar" taramasında geçerli):
 *   window.__MC_STUB__.setScenario('full' | 'single' | 'empty' | 'protected' | 'readonly' | 'many' | 'deep' | 'bulk')
 *
 * Yalnız Disk Haritası komutlarını (ve onun açılışta çağırdığı sistem komutlarını) taklit eder;
 * başka komut çağrılırsa hata fırlatır, böylece eksik taklit sessiz kalmaz.
 */
(function () {
  'use strict';

  const MB = 1024 * 1024;
  const GB = 1024 * MB;

  const KIND_BY_EXT = {
    image: ['png', 'jpg', 'jpeg', 'gif', 'webp', 'heic'],
    video: ['mov', 'mp4', 'mkv'],
    audio: ['mp3', 'm4a', 'wav'],
    document: ['pdf', 'doc', 'docx', 'txt'],
    archive: ['zip', 'tar', 'gz', 'iso', 'dmg'],
    code: ['rs', 'js', 'o'],
  };
  const KIND_TITLE = {
    image: 'Görsel', video: 'Video', audio: 'Müzik', document: 'Belge',
    archive: 'Arşiv', code: 'Kod ve derleme', package: 'Uygulama ve paket', other: 'Diğer',
  };

  function diskKind(node) {
    if (node.kind === 'package') return 'package';
    const ext = node.name.includes('.') ? node.name.split('.').pop().toLowerCase() : '';
    return Object.keys(KIND_BY_EXT).find((kind) => KIND_BY_EXT[kind].includes(ext)) || 'other';
  }

  /* ---- sahte ağaç ---- */
  const make = (name, kind, size) => ({
    name, kind, logical: size, allocated: size, files: kind === 'dir' ? 0 : 1, dirs: 0,
    modifiedUnixSeconds: 1760000000, protected: false, children: [],
  });
  const file = (name, size) => make(name, 'file', Math.round(size));
  const pkg = (name, size) => make(name, 'package', Math.round(size));

  function recount(node) {
    if (node.kind !== 'dir') return node;
    node.children.forEach(recount);
    node.children.sort((a, b) => b.allocated - a.allocated);
    node.allocated = node.children.reduce((sum, child) => sum + child.allocated, 0);
    node.logical = node.allocated;
    node.files = node.children.reduce((sum, child) => sum + (child.kind === 'dir' ? child.files : 1), 0);
    node.dirs = node.children.reduce((sum, child) => sum + (child.kind === 'dir' ? 1 + child.dirs : 0), 0);
    return node;
  }
  const dir = (name, children) => recount(Object.assign(make(name, 'dir', 0), { children }));
  const lock = (node) => { node.protected = true; node.children.forEach(lock); return node; };

  const SCENARIOS = {
    full: () => dir('~', [
      lock(dir('Library', [
        dir('Caches', [file('com.apple.Safari.cache', 9 * GB), file('Xcode-DerivedData', 6 * GB)]),
        dir('Application Support', [file('Slack.db', 3 * GB), file('Chrome', 5 * GB)]),
        file('Mail.sqlite', 2 * GB),
      ])),
      dir('Movies', [file('tatil-2025.mov', 6 * GB), file('dugun.mov', 5 * GB), file('klip-01.mp4', 3 * GB)]),
      dir('Downloads', [pkg('Xcode.xip.app', 8 * GB), file('ubuntu.iso', 4 * GB), file('rapor-arsiv.zip', 2 * GB), file('notlar.pdf', 40 * MB)]),
      pkg('Xcode.app', 11 * GB),
      file('podcast-arsiv.m4a', 3 * GB),
      dir('Projeler', [
        dir('maccare', [file('target', 7 * GB), file('node_modules', 2 * GB)]),
        dir('eski', [file('yedek.tar.gz', 1 * GB)]),
      ]),
      file('yedek-2024.zip', 4 * GB),
      file('rapor.pdf', 200 * MB),
      file('IMG_4021.heic', 30 * MB),
      file('main.o', 5 * MB),
    ]),
    single: () => dir('~', [file('Tek-Dosya.mov', 12 * GB)]),
    empty: () => dir('~', []),
    protected: () => dir('~', [
      lock(dir('Library', [file('a', 20 * GB)])),
      lock(dir('Keychains', [file('b', 8 * GB)])),
      lock(dir('iCloud Drive', [file('c', 6 * GB)])),
      dir('Belgeler', [file('tez.docx', 300 * MB)]),
      file('not.txt', 1 * MB),
    ]),
    many: () => dir('~', Array.from({ length: 60 }, (_, i) => dir(
      `Klasor-${String(i + 1).padStart(2, '0')}`,
      Array.from({ length: 40 }, (__, j) => file(`dosya-${j + 1}.bin`, ((60 - i) * (41 - j) * 4 * MB) / 10)),
    ))),
    // 12 büyük klasör × 60 dosya: iç hücrelerin en kötü çizim durumu
    deep: () => dir('~', Array.from({ length: 12 }, (_, i) => dir(
      `Klasor-${String(i + 1).padStart(2, '0')}`,
      Array.from({ length: 60 }, (__, j) => file(`dosya-${j + 1}.bin`, ((12 - i) * (61 - j) * 40 * MB) / 10)),
    ))),
    // kökte 150 dosya: ilk yüklemede 60 satır + "… diğer 90 öğe" özet satırı; "Tüm öğeleri göster" + tümünü seç + 100+ öğe uyarısı
    bulk: () => dir('~', Array.from({ length: 150 }, (_, i) => file(`dosya-${String(i + 1).padStart(3, '0')}.bin`, (150 - i) * 3 * MB))),
  };

  const state = { scenario: 'full', root: null, scanId: 0, cancelled: false };
  const scenarioBuilder = () => SCENARIOS[state.scenario === 'readonly' ? 'full' : state.scenario];

  // Arka uç `to_dto` gibi: `limit` aşan çocuklar tek "… diğer N öğe" düğümünde (kind 'folded') toplanır.
  function toDto(node, depth, limit) {
    const all = depth > 0 ? node.children : [];
    const kept = limit > 0 ? all.slice(0, limit) : all;
    const children = kept.map((child) => toDto(child, depth - 1, 60));
    const rest = all.slice(kept.length);
    if (rest.length) {
      const sum = (key) => rest.reduce((total, child) => total + child[key], 0);
      children.push({
        name: `… diğer ${rest.length} öğe`, kind: 'folded', logical: sum('logical'), allocated: sum('allocated'),
        files: sum('files'), dirs: sum('dirs'), modifiedUnixSeconds: 0, protected: false, childCount: 0, children: [],
      });
    }
    return {
      name: node.name, kind: node.kind, logical: node.logical, allocated: node.allocated,
      files: node.files, dirs: node.dirs, modifiedUnixSeconds: node.modifiedUnixSeconds,
      protected: node.protected, childCount: node.children.length, children,
    };
  }

  function find(path) {
    let parent = null;
    let node = state.root;
    for (const name of path) {
      parent = node;
      node = node.children.find((child) => child.name === name);
      if (!node) return null;
    }
    return { node, parent };
  }

  function collectFiles(node, path, out) {
    node.children.forEach((child) => {
      const childPath = path.concat(child.name);
      if (child.kind === 'dir') collectFiles(child, childPath, out);
      else out.push({ path: childPath, allocated: child.allocated, logical: child.logical, kind: diskKind(child), protected: child.protected });
    });
    return out;
  }

  function summary() {
    const files = collectFiles(state.root, [], []);
    const topFiles = files.slice().sort((a, b) => b.allocated - a.allocated).slice(0, 50);
    const totals = {};
    files.forEach((entry) => {
      const total = totals[entry.kind] || (totals[entry.kind] = { kind: entry.kind, title: KIND_TITLE[entry.kind], allocated: 0, count: 0 });
      total.allocated += entry.allocated;
      total.count += 1;
    });
    return { topFiles, kinds: Object.values(totals).sort((a, b) => b.allocated - a.allocated) };
  }

  const delay = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

  /* ---- taklit komutlar ---- */
  const handlers = {
    get_battery: () => null,
    get_system_info: () => null,
    get_preferences: () => null,
    get_statistics: () => null,
    get_system_metrics: () => ({ diskUsedGb: 412, diskTotalGb: 494 }),
    pick_folder: () => null,
    open_in_finder: () => ({ ok: true }),
    cancel_disk_map_scan: () => { state.cancelled = true; },

    async start_disk_map_scan(args) {
      state.cancelled = false;
      state.root = scenarioBuilder()();
      state.scanId += 1;
      const channel = args && args.onProgress;
      for (let step = 1; step <= 5; step += 1) {
        await delay(160);
        if (state.cancelled) throw new Error('Tarama iptal edildi');
        if (channel && typeof channel.onmessage === 'function') {
          channel.onmessage({ entries: step * 2300, bytes: step * 4 * GB, current: `~/Klasor-${step}` });
        }
      }
      const { topFiles, kinds } = summary();
      return {
        scanId: state.scanId, rootPath: '/Users/demo', displayRoot: '~', rootIsHome: true,
        writable: state.scenario !== 'readonly',
        root: toDto(state.root, 1, 60), topFiles, kinds, issues: [], entries: 11500, elapsedMs: 800,
      };
    },

    get_disk_map_children({ scanId, path, depth, limit }) {
      if (scanId !== state.scanId) throw new Error('Tarama durumu bulunamadı');
      const hit = find(path || []);
      if (!hit) throw new Error('Yol bulunamadı');
      return toDto(hit.node, Math.min(2, Math.max(1, depth || 1)), limit || 0); // arka uç depth'i 1..2'ye kelepçeler
    },

    async trash_disk_map_items({ scanId, paths }) {
      if (scanId !== state.scanId) throw new Error('Tarama durumu bulunamadı');
      await delay(900);
      const report = { movedCount: 0, freedBytes: 0, issues: [] };
      paths.forEach((path) => {
        const display = path.join('/');
        const hit = find(path);
        if (!hit) { report.issues.push(`${display}: ağaçta bulunamadı (zaten taşınmış olabilir)`); return; }
        if (hit.node.protected) { report.issues.push(`${display}: korunan konum, taşınmadı`); return; }
        hit.parent.children.splice(hit.parent.children.indexOf(hit.node), 1);
        report.movedCount += 1;
        report.freedBytes += hit.node.allocated;
      });
      recount(state.root);
      return Object.assign(report, { root: toDto(state.root, 1, 60), kinds: summary().kinds });
    },
  };

  window.__TAURI__ = {
    core: {
      Channel: class { constructor() { this.onmessage = null; } },
      invoke: async (command, args) => {
        if (!Object.prototype.hasOwnProperty.call(handlers, command)) {
          throw new Error(`ui-preview-stub: ${command} taklit edilmiyor`);
        }
        return handlers[command](args || {});
      },
    },
  };

  window.__MC_STUB__ = {
    state,
    setScenario(name) {
      if (name !== 'readonly' && !SCENARIOS[name]) throw new Error(`bilinmeyen senaryo: ${name}`);
      state.scenario = name;
    },
  };
})();
