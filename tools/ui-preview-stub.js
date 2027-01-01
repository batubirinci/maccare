/**
 * MacCare web önizleme IPC taslağı — YALNIZ geliştirme doğrulaması içindir; uygulama paketine girmez.
 *
 * Kullanım: önizleme sunucusu (tools/ui-preview-server.py; .claude/launch.json "ui-preview-worktree") yalnız /ui/ ile bu dosyayı sunar:
 *   http://127.0.0.1:8766/ui/index.html#disk-haritasi
 * Sayfa açıldıktan sonra (tarayıcı konsolu / javascript_tool / browser_evaluate):
 *   const s = document.createElement('script'); s.src = '/tools/ui-preview-stub.js'; document.head.appendChild(s);
 * Senaryo (sonraki "Haritayı Çıkar" taramasında geçerli):
 *   window.__MC_STUB__.setScenario('full' | 'single' | 'empty' | 'protected' | 'readonly' | 'many' | 'deep' | 'bulk' | 'tools')
 *
 * Disk Haritası, Hızlı Temizlik/Genel Bakış, Tarayıcı, Çift Dosyalar ve Fotoğraflar komutlarını; Çöp'ü boşalt,
 * yönetici izni (helper_status/register/unregister), sistem konumları ve Ayarlar tercihlerini taklit eder
 * (öteki ekranların verisi senaryodan bağımsızdır). Silme biçimi: `window.__MC_STUB__.calls` her çağrının
 * `{ command, args }` kaydıdır (ör. args.mode === 'Delete'); `__MC_STUB__.options.partialSystemClean = true`
 * sistem temizliğinde durma senaryosu; `__MC_STUB__.setHelper({ registration: 'enabled', reachable: true })` ve
 * `__MC_STUB__.setFullDiskAccess(true)` izin durumu. İzin penceresi (K9): başlangıçta Tam Disk Erişimi ve yardımcı
 * yoktur; "Sistem Ayarları'nı aç"tan `options.autoGrantMs` (varsayılan 3000) ms sonra izin gelir ve yarım işlem sürer.
 * Uygulama kaldırma komutları taklit edilmez: o akış yalnız yerel pencerede doğrulanır;
 * başka komut çağrılırsa hata fırlatır, böylece eksik taklit sessiz kalmaz.
 */
(function () {
  'use strict';

  // Finder gibi 1000 tabanlı (P14-E8): örnek veriler ekranda "3,9 GB" olarak okunur.
  const MB = 1_000_000;
  const GB = 1000 * MB;

  const KIND_BY_EXT = {
    image: ['png', 'jpg', 'jpeg', 'gif', 'webp', 'heic'],
    video: ['mov', 'mp4', 'mkv'],
    audio: ['mp3', 'm4a', 'wav'],
    document: ['pdf', 'doc', 'docx', 'txt'],
    archive: ['zip', 'tar', 'gz', 'iso', 'dmg'],
    code: ['rs', 'js', 'o'],
    disk: ['raw', 'qcow2'],
  };
  const KIND_TITLE = {
    image: 'Görsel', video: 'Video', audio: 'Müzik', document: 'Belge',
    archive: 'Arşiv', code: 'Kod ve derleme', disk: 'Sanal disk', package: 'Uygulama ve paket', other: 'Diğer',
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
  // Arka uç gibi: `~/Library` ve ev altındaki noktalı klasörlerin yalnız kendisi kilitlidir, içleri değil.
  const lockSelf = (node) => { node.protected = true; return node; };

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
      file('IMG_4021.jpg', 30 * MB),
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
    // tanınan klasörler (KNOWN_PLACES): aracının yönettikleri, Hızlı Temizlik'in temizlediği, okunamayan, adı tanınmayan sanal disk
    tools: () => dir('~', [
      lockSelf(dir('Library', [
        dir('Containers', [
          dir('com.docker.docker', [dir('Data', [file('Docker.raw', 15.6 * GB)]), file('settings.json', 2 * MB)]),
          dir('com.apple.mail', [file('zarflar.db', 400 * MB)]),
        ]),
        dir('Developer', [
          dir('CoreSimulator', [dir('Devices', [file('7B1C0F.bin', 8.1 * GB), file('A90F22.bin', 5.6 * GB)])]),
          dir('Xcode', [dir('DerivedData', [file('Uygulama.o', 3.2 * GB)])]),
        ]),
        dir('Caches', [file('com.spotify.client', 1.2 * GB)]),
      ])),
      lockSelf(dir('.claude', [dir('projects', [file('oturum.jsonl', 2.4 * GB)]), file('history.jsonl', 40 * MB)])),
      dir('Pictures', [pkg('Fotoğraflar Arşivi.photoslibrary', 6.3 * GB)]),
      dir('Sanal Makineler', [file('ubuntu.qcow2', 9 * GB)]),
      dir('Projeler', [dir('maccare', [file('target', 7 * GB)]), file('yedek.zip', 1 * GB)]),
      file('rapor.pdf', 200 * MB),
    ]),
  };

  // Arka uç `known_places` gibi; metinler src/scanner/disk_map/known_places.rs'den birkaç örnek. Boyut ağaçtan gelir,
  // ağaçta olmayan `unreadable` kayıt "okunamadı" görünür.
  const KNOWN_PLACES = [
    {
      key: 'docker', title: 'Docker verileri', path: ['Library', 'Containers', 'com.docker.docker'], managed: true,
      what: "Docker'ın imajları, kapsayıcıları, birimleri ve derleme önbelleği tek bir sanal disk dosyasında durur.",
      loss: 'imajlar, kapsayıcılar ve birimler (veritabanları dahil) gider.',
      advice: "Önce derleme önbelleğini aşağıdaki komutla silin, kullanmadığınız imajları Docker Desktop'ta kaldırın. Docker'ı kaldırdıysanız klasörün kendisini de silebilirsiniz.",
      command: 'docker builder prune',
    },
    {
      key: 'simulators', title: 'Xcode simülatörleri', path: ['Library', 'Developer', 'CoreSimulator', 'Devices'], managed: true,
      what: "Xcode'un sanal iPhone, iPad ve diğer aygıtları, içlerindeki uygulamalar ve verilerle birlikte.",
      loss: 'simülatörlere kurduğunuz uygulamalar ve verileri gider.',
      advice: "Kullanmadığınız simülatörü Xcode'un aygıt penceresinden silin (sürüme göre Device Hub ya da Devices and Simulators). İndirdiğiniz eski iOS sürümleri ayrı durur; onları Xcode → Settings → Components'ten kaldırın.",
      command: null,
    },
    {
      key: 'claude_history', title: 'Claude Code geçmişi', path: ['.claude', 'projects'], managed: true,
      what: 'Claude Code oturumlarının kayıtları ve proje belleği.',
      loss: 'eski oturumlar ve proje belleği gider, o oturumlara devam edilemez.',
      advice: 'Claude Code ayarlarında cleanupPeriodDays değerini düşürün; masaüstü uygulamasının oturumları için desktopSessionCleanupPeriodDays değerini de girin. Eski kayıtlar sonra kendiliğinden silinir.',
      command: null,
    },
    {
      key: 'photos', title: 'Fotoğraflar arşivi', path: ['Pictures', 'Fotoğraflar Arşivi.photoslibrary'], managed: true, incomplete: true,
      what: 'Fotoğraflar uygulamasındaki bütün fotoğraf ve videolarınız.',
      loss: 'içindeki bütün fotoğraf ve videolar gider.',
      advice: "Arşivi harici bir diske taşıyın, Fotoğraflar'da yeni yerini açın ve ancak ondan sonra eski kopyayı silin.",
      command: null,
    },
    {
      key: 'xcode_derived', title: 'Geliştirme: DerivedData', path: ['Library', 'Developer', 'Xcode', 'DerivedData'], managed: false,
      what: 'Xcode ara derleme dosyaları; bir sonraki derlemede yeniden üretilir.', loss: '',
      advice: 'Hızlı Temizlik ekranındaki "Geliştirme artıkları" buradaki eski dosyaları temizler; kaç günden eskileri alacağını Ayarlar\'daki "Hızlı Temizlik yaşı" belirler.', command: null,
    },
    {
      key: 'ios_backups', title: 'iPhone ve iPad yedekleri', path: ['Library', 'Application Support', 'MobileSync'], managed: true, unreadable: true,
      what: "Bu Mac'e alınmış iPhone ve iPad yedekleri.",
      loss: 'bu yedeklerden geri yükleme yapılamaz.',
      advice: "Aygıtı bağlayın, Finder'da seçin ve Genel sekmesindeki Yedeklemeleri Yönet'ten gereksiz olanı silin.",
      command: null,
    },
  ];
  function knownPlaces() {
    if (state.scenario !== 'tools') return [];
    return KNOWN_PLACES.flatMap(({ unreadable = false, incomplete = false, ...place }) => {
      const hit = find(place.path);
      if (!hit && !unreadable) return [];
      return [{ ...place, allocated: hit ? hit.node.allocated : 0, folder: !!hit && hit.node.kind === 'dir', incomplete: incomplete || !hit }];
    }).sort((a, b) => b.allocated - a.allocated);
  }

  const state = { scenario: 'full', root: null, scanId: 0, cancelled: false };
  const scenarioBuilder = () => SCENARIOS[state.scenario === 'readonly' ? 'full' : state.scenario];

  // Arka uç `to_dto` gibi: `limit` aşan çocuklar tek "… diğer N öğe" düğümünde (kind 'folded') toplanır.
  // Arka uç `Scope::is_personal` gibi: ev klasörünün doğrudan çocuğu olan kişisel klasörler `personal`.
  const PERSONAL = ['Desktop', 'Documents', 'Downloads', 'Movies', 'Music', 'Pictures'];
  function toDto(node, depth, limit, parentName = null) {
    const all = depth > 0 ? node.children : [];
    const kept = limit > 0 ? all.slice(0, limit) : all;
    const children = kept.map((child) => toDto(child, depth - 1, 60, node.name));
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
      protected: node.protected, personal: parentName === '~' && PERSONAL.includes(node.name),
      childCount: node.children.length, children,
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

  /* ---- tarama denetimi: tek etkin tarama, iptal bayrağı, gerçek sayaç (arka uç scan_control gibi) ---- */
  // `__MC_STUB__.setScanMs(8000)` taramaları uzatır; iptal ve ilerleme elle denenebilir.
  let scanMs = 400;
  let activeScan = null;
  async function scanning(result) {
    if (activeScan) throw new Error('Başka bir tarama sürüyor; bitmesini bekleyin ya da iptal edin');
    const scan = (activeScan = { cancelled: false, inspected: 0, started: Date.now() });
    try {
      for (let step = 0; step < Math.max(1, Math.round(scanMs / 100)); step += 1) {
        await delay(100);
        if (scan.cancelled) throw new Error('Tarama iptal edildi');
        scan.inspected += 137;
      }
      return result();
    } finally {
      activeScan = null;
    }
  }

  /* ---- öteki ekranlar: sahte tarama sonuçları (Rust DTO'ları, camelCase) ---- */
  const review = (category, path, sizeBytes) => ({ category, path, sizeBytes });
  // Logs bilerek boş: boş kategori seçilemez olmalı.
  const QUICK_ITEMS = [
    review('Caches', '~/Library/Caches/com.spotify.client', 1.2 * GB),
    review('Caches', '~/Library/Caches/com.tinyspeck.slackmacgap', 640 * MB),
    review('Development', '~/Library/Caches/Homebrew/downloads/node.bottle.tar.gz', 2.1 * GB),
    review('Development', '~/Library/Developer/Xcode/DerivedData/MacCare-abc', 3.4 * GB),
    review('Development', '~/Library/Developer/CoreSimulator/Caches', 900 * MB),
    review('Development', '~/.cargo/registry/cache/serde.crate', 450 * MB),
    review('Development', '~/Library/Developer/Xcode/Archives/2026-01-01/App.xcarchive', 1.6 * GB),
  ];
  const DEV_ROOTS = [
    {
      key: 'xcode_derived_data', label: 'Geliştirme: DerivedData', path: '~/Library/Developer/Xcode/DerivedData',
      safetyTier: 'safe', safetyLabel: 'Güvenli · Yeniden indirilebilir',
      description: 'Xcode ara derleme dosyaları; bir sonraki derlemede yeniden üretilir.', itemCount: 1, totalBytes: 3.4 * GB,
    },
    {
      key: 'homebrew', label: 'Homebrew Önbelleği', path: '~/Library/Caches/Homebrew',
      safetyTier: 'safe', safetyLabel: 'Güvenli · Yeniden indirilebilir',
      description: 'İndirilen Homebrew şişe ve formül arşivleri; brew gerektiğinde yeniden indirir.', itemCount: 1, totalBytes: 2.1 * GB,
    },
    {
      key: 'xcode_archives', label: 'Xcode Arşivleri', path: '~/Library/Developer/Xcode/Archives',
      safetyTier: 'review', safetyLabel: 'İncele · Yeniden derleme/indirme gerekir',
      description: 'Uygulama dağıtım ve dSYM arşivleri; eski sürümlerin sembolleri burada saklanır.', itemCount: 1, totalBytes: 1.6 * GB,
    },
    {
      key: 'cargo_registry', label: 'Cargo Kayıt Önbelleği', path: '~/.cargo/registry/cache',
      safetyTier: 'safe', safetyLabel: 'Güvenli · Yeniden indirilebilir',
      description: 'Sıkıştırılmış .crate arşivleri; Cargo gerektiğinde yeniden indirir.', itemCount: 1, totalBytes: 450 * MB,
    },
  ];
  const PERSONAL_ITEMS = {
    downloads: [review('Downloads', '~/Downloads/eski-kurulum.dmg', 1.8 * GB), review('Downloads', '~/Downloads/fatura-2024.pdf', 2 * MB)],
    largeFiles: [review('LargeFiles', '~/Movies/tatil-2025.mov', 6 * GB)],
  };
  let quickStateId = 0;
  let lastQuickItems = [];
  function quickScanResult(items) {
    quickStateId++;
    items = items.filter((item) => !(prefs.excludedPaths || []).some((p) => item.path === p || item.path.startsWith(p + '/')));
    lastQuickItems = items;
    const categories = ['Caches', 'Logs', 'Development', 'Downloads', 'LargeFiles']
      .map((category) => {
        const own = items.filter((item) => item.category === category);
        return { category, itemCount: own.length, totalBytes: own.reduce((sum, item) => sum + item.sizeBytes, 0) };
      })
      .filter((c) => c.itemCount > 0 || c.category === 'Logs');
    return {
      totalItems: items.length, totalBytes: items.reduce((sum, item) => sum + item.sizeBytes, 0),
      stateId: quickStateId, categories, issues: [], items: items.filter((i) => ['Downloads', 'LargeFiles'].includes(i.category)), devRoots: DEV_ROOTS,
    };
  }
  const cleanReport = (movedCount, freedBytes) => ({ movedCount, failedCount: 0, cancelledCount: 0, freedBytes, issues: [] });

  // Chrome açık: dosyaları kilitli (lockedHint). Firefox'ta yalnız önbellek var (Geçmiş/Çerez boş).
  const browserEntry = (browser, category, name, sizeBytes, lockedHint = false) => ({
    browser, profile: 'Default', category, path: `~/Library/${browser}/${name}`, sizeBytes, lockedHint,
  });
  const BROWSER_ENTRIES = [
    browserEntry('Safari', 'Cache', 'Cache.db', 420 * MB),
    browserEntry('Safari', 'History', 'History.db', 18 * MB),
    browserEntry('Safari', 'Cookies', 'Cookies.binarycookies', 3 * MB),
    browserEntry('Chrome', 'Cache', 'Cache_Data', 1.1 * GB, true),
    browserEntry('Chrome', 'History', 'History', 40 * MB, true),
    browserEntry('Chrome', 'Cookies', 'Cookies', 6 * MB, true),
    browserEntry('Firefox', 'Cache', 'cache2', 260 * MB),
    browserEntry('Arc', 'Cache', 'Cache_Data', 310 * MB),
    browserEntry('Arc', 'History', 'History', 12 * MB),
    browserEntry('Brave', 'Cache', 'Cache_Data', 180 * MB),
  ];

  const dupFile = (path, sizeBytes, kind, daysAgo) => ({
    path: `/Users/demo/${path}`, sizeBytes, modifiedUnixSeconds: 1760000000 - daysAgo * 86400, kind,
    displayFolder: `~/${path.split('/').slice(0, -1).join('/')}`,
  });
  const DUP_GROUPS = [
    { keep: 0, files: [dupFile('Downloads/tatil.mov', 2.4 * GB, 'Video', 400), dupFile('Desktop/tatil.mov', 2.4 * GB, 'Video', 30)] },
    { keep: 1, files: [dupFile('Downloads/sozlesme.pdf', 3 * MB, 'Document', 20), dupFile('Documents/sozlesme.pdf', 3 * MB, 'Document', 200), dupFile('Desktop/sozlesme (1).pdf', 3 * MB, 'Document', 2)] },
    { keep: 0, files: [dupFile('Downloads/IMG_0042.jpg', 6 * MB, 'Image', 90), dupFile('Pictures/IMG_0042.jpg', 6 * MB, 'Image', 10)] },
  ];

  // 10 fotoğraf, 8 aday (bulanık/karanlık/ekran görüntüsü/benzer kopya); 0 ve 5 temiz (benzer grupların ilki saklanır).
  const photo = (name, sizeBytes, flags = {}) => ({
    path: `/Users/demo/Pictures/${name}`, width: 4032, height: 3024, sizeBytes,
    blurry: !!flags.blurry, dark: !!flags.dark, error: flags.error || null,
  });
  const PHOTOS = [
    photo('IMG_1001.jpg', 3.1 * MB),
    photo('IMG_1002.jpg', 2.8 * MB, { blurry: true }),
    photo('IMG_1003.jpg', 2.2 * MB, { dark: true }),
    photo('Screenshot 2025-03-01.png', 900 * 1024),
    photo('Ekran Resmi 2025-04-11.png', 1.1 * MB),
    photo('IMG_1006.jpg', 3.0 * MB),
    photo('IMG_1007.jpg', 3.0 * MB),
    photo('IMG_1008.jpg', 2.5 * MB, { blurry: true, dark: true }),
    photo('IMG_1009.jpg', 2.9 * MB, { blurry: true }),
    photo('IMG_1010.jpg', 3.3 * MB),
    // Gerçek arka uç gibi: okunamayan görüntü satır olarak gelir, nedeniyle birlikte.
    { ...photo('eski-tarama.png', 0), width: 0, height: 0, error: 'görüntü bozuk ya da biçimi tanınmıyor' },
    { ...photo('panorama.tiff', 140 * MB), width: 0, height: 0, error: 'görüntü dosyası 128 MiB sınırını aşıyor, taranmadı' },
  ];
  // Taranmayan HEIC/HEIF dosyaları satır olmaz; `issues` içinde sayıyla bildirilir.
  const PHOTO_ISSUES = ['3 HEIC/HEIF dosyası bu sürümde desteklenmediği için taranmadı; benzerlik, bulanıklık ve karanlık denetimi bu dosyalara uygulanmadı.'];
  const PHOTO_SIMILAR = [[5, 6], [0, 9]];
  let folderStateId = 100;

  /* ---- güvenlik modeli: tercihler, yönetici izni, çağrı kaydı ---- */
  // PreferencesDto (camelCase) varsayılanları; Ayarlar kaydı burada kalır.
  let prefs = {
    quickCleanAgeDays: 30, clutterMinimumBytes: 500 * MB, clutterMinimumAgeDays: 30,
    keepLocalStatistics: true, reduceMotion: false, duplicateMinimumBytes: MB,
    largeAppBytes: GB, diskWarningPercent: 85, ignoreHiddenFiles: true,
    protectedCookieDomains: [], excludedPaths: [], appearance: 'Açık', defaultDisposal: 'Trash',
  };
  // Bayat kayıt senaryosu: setHelper({ registration: 'enabled', reachable: false, needsRepair: true,
  // issue: 'Yardımcı başlatılamıyor (…)' }) → "İzin ver" repair_helper'ı çağırır.
  let helper = { registration: 'notRegistered', reachable: false, version: null, issue: null, needsRepair: false };
  // Her çağrı `{ command, args }` olarak kaydedilir: `mode`/`secure` parametreleri buradan doğrulanır.
  const calls = [];
  // partialSystemClean: true → clean_system_root yalnız ilk öğeyi dener, kalanı atlar (durma senaryosu).
  // autoGrantMs (K9 izin penceresi): "İzin ver" Sistem Ayarları'nı açınca izin bu kadar ms sonra
  // kendiliğinden gelir ve yarım işlem sürer; null → izin yalnız setHelper/setFullDiskAccess ile gelir.
  // corruptLedger: true → get_statistics bozuk defter hatası fırlatır; reset_statistics onarır.
  // corruptPrefs: 'metin' → get_preferences `issue` taşır (kayıtlı dosya bozuk).
  const options = { partialSystemClean: false, autoGrantMs: 3000, corruptLedger: false, corruptPrefs: null };
  let fullDiskAccess = false;
  const FDA_ERROR = 'MacCare Çöp Sepeti\'ne erişemiyor. Sistem Ayarları → Gizlilik ve Güvenlik → Tam Disk Erişimi\'nden MacCare\'i açın ve yeniden deneyin.';
  const helperReady = () => helper.registration === 'enabled' && helper.reachable;
  const autoGrant = (grant) => { if (options.autoGrantMs != null) setTimeout(grant, options.autoGrantMs); };

  const STARTUP_ITEMS = [
    { label: 'com.spotify.client.startuphelper', path: '/Users/demo/Library/LaunchAgents/com.spotify.client.startuphelper.plist', kind: 'LaunchAgent', runAtLoad: true, keepAlive: false, enabled: true, toggleable: true },
    { label: 'com.docker.helper', path: '/Library/LaunchDaemons/com.docker.helper.plist', kind: 'LaunchDaemon', runAtLoad: true, keepAlive: true, enabled: true, toggleable: false },
    { label: 'com.adobe.GC.Invoker-1.0', path: '/Library/LaunchAgents/com.adobe.GC.Invoker-1.0.plist', kind: 'LaunchAgent', runAtLoad: false, keepAlive: false, enabled: false, toggleable: true },
  ];

  /* ---- taklit komutlar ---- */
  const handlers = {
    get_battery: () => ({ levelPercent: 82, cycleCount: 114, healthPercent: 96, temperatureC: 34.6 }),
    get_system_info: () => ({ model: 'MacBook Pro (14 inç, 2024)', processor: 'Apple M4 Pro', memoryBytes: 16 * (1024 ** 3) }),
    get_preferences: () => (options.corruptPrefs ? { ...prefs, issue: options.corruptPrefs } : { ...prefs }),
    save_preferences({ preferences }) { prefs = { ...preferences }; return { ok: true }; },
    begin_guided_scan() { return ++folderStateId; },
    stop_guided_scan() { return null; }, // Stage ownership is covered by native fake tests.
    apply_tray_preference() { return null; }, // browser fixture cannot create a native tray
    request_fixed_maintenance() { return false; }, // no native affirmative dialog in a preview
    add_excluded_path({ path }) {
      const normalized = String(path || '').trim().replace(/\/+$/, '');
      if (!normalized || (!normalized.startsWith('/') && !normalized.startsWith('~/')) || normalized.includes('..')) {
        throw new Error('Hariç tutulan yol geçersiz.');
      }
      if (!prefs.excludedPaths.some((p) => p.toLowerCase() === normalized.toLowerCase())) {
        prefs = { ...prefs, excludedPaths: prefs.excludedPaths.concat(normalized) };
      }
      return { ok: true, excludedPaths: prefs.excludedPaths.slice() };
    },
    remove_excluded_path({ path }) {
      const target = String(path || '').trim().replace(/\/+$/, '').toLowerCase();
      prefs = { ...prefs, excludedPaths: prefs.excludedPaths.filter((p) => p.toLowerCase() !== target) };
      return { ok: true, excludedPaths: prefs.excludedPaths.slice() };
    },
    open_system_settings({ pane }) {
      if (pane === 'fullDiskAccess') autoGrant(() => { fullDiskAccess = true; });
      return { ok: true };
    },
    // K9 yoklaması: yalnız durum.
    check_full_disk_access: () => ({ granted: fullDiskAccess }),
    async get_trash_size() {
      await delay(300);
      if (!fullDiskAccess) throw new Error(FDA_ERROR);
      return { bytes: 3 * GB };
    },
    // Arka uç gibi: satırlar en yeni başta ve silme biçimi/işlem türü taşır; iki ayrı toplam
    // (geri açılan alan ve Çöp'e taşınan alan). `kind: 'TrashEmptied'` boşaltılan Çöp'tür.
    reset_statistics() {
      const had = !options.corruptLedger;
      options.corruptLedger = false;
      options.ledgerEmpty = true;
      return had;
    },
    async scan_apps() {
      return scanning(() => ({
        apps: [
          { name: 'Xcode', path: '/Applications/Xcode.app', sizeBytes: 12 * GB, lastModifiedUnixSeconds: 1700000000, complete: true, large: true, source: 'Shared' },
          { name: 'Notlar Lite', path: '/Users/ornek/Applications/Notlar Lite.app', sizeBytes: 40 * MB, lastModifiedUnixSeconds: 1700000000, complete: true, large: false, source: 'User' },
        ],
        issues: [],
      }));
    },
    async scan_startup() {
      return scanning(() => ({ items: STARTUP_ITEMS.map((item) => ({ ...item })), issues: [] }));
    },
    async set_startup_item_enabled({ label, enabled }) {
      await delay(150);
      STARTUP_ITEMS.forEach((item) => { if (item.label === label) item.enabled = !!enabled; });
      return { enabled: !!enabled };
    },
    get_statistics: () => {
      if (options.corruptLedger) {
        throw new Error('İstatistik dosyası (statistics.toml) bozuk; kayıtlar okunamıyor. İstatistikler ekranındaki "Kayıtları sil" düğmesiyle sıfırlayabilirsiniz (bozuk kayıtlar da silinir).');
      }
      if (options.ledgerEmpty) return { cleanedGigabytes: 0, taskCount: 0, history: [], freedBytes: 0, trashedBytes: 0 };
      const now = Math.floor(Date.now() / 1000);
      const row = (operation, category, gb, daysAgo, disposal, kind) => ({
        operation, category, bytes: Math.round(gb * GB), timestamp: now - Math.round(daysAgo * 86400), disposal, kind,
      });
      const history = [
        row('Çöp Sepeti Boşaltma', 'Diğer', 2.1, 0.1, 'Delete', 'TrashEmptied'),
        row('Hızlı Temizlik', 'Önbellek', 3.9, 1, 'Trash', 'QuickClean'),
        row('Çift Dosyalar', 'Çift dosya', 1.2, 2, 'SecureDelete', 'Duplicates'),
        row('Uygulama Kaldırma', 'Uygulama', 4.2, 40, 'Trash', 'Application'),
      ];
      return {
        cleanedGigabytes: (3.9 + 1.2 + 4.2), taskCount: history.length, history,
        freedBytes: Math.round((2.1 + 1.2) * GB), trashedBytes: Math.round((3.9 + 4.2) * GB),
      };
    },
    get_system_metrics: () => ({ cpuPercent: 24.5, ramUsedGb: 10.4, ramTotalGb: 16, diskUsedGb: 412, diskTotalGb: 494, swapDiskGb: options.swapDiskGb ?? 14 }),
    pick_folder: () => options.pickedFolder ?? null,
    open_in_finder: () => ({ ok: true }),
    cancel_disk_map_scan: () => { state.cancelled = true; },

    cancel_scan: () => { if (activeScan) activeScan.cancelled = true; },
    scan_progress: () => (activeScan
      ? { active: true, inspected: activeScan.inspected, elapsedMs: Date.now() - activeScan.started }
      : { active: false, inspected: 0, elapsedMs: 0 }),

    async start_quick_scan() { return scanning(() => quickScanResult(QUICK_ITEMS)); },
    async quick_files_page({ stateId, category, cursor }) {
      if (stateId !== quickStateId) throw new Error('Tarama sonuçları güncel değil');
      const rows = lastQuickItems.filter((i) => i.category === category);
      return { items: rows.slice(cursor, cursor + 100), nextCursor: cursor + 100 < rows.length ? cursor + 100 : null };
    },
    async start_deep_scan({ options }) {
      const opts = options || {};
      return scanning(() => quickScanResult(QUICK_ITEMS
        .concat(opts.downloads ? PERSONAL_ITEMS.downloads : [])
        .concat(opts.largeFiles ? PERSONAL_ITEMS.largeFiles : [])));
    },
    async perform_quick_clean({ categories }) {
      await delay(400);
      const moved = QUICK_ITEMS.filter((item) => (categories || []).includes(item.category));
      return cleanReport(moved.length, moved.reduce((sum, item) => sum + item.sizeBytes, 0));
    },
    async scan_browser() { await delay(400); return { entries: BROWSER_ENTRIES, issues: [], inspected: 3 }; },
    async clean_browser({ selection }) { await delay(400); return cleanReport((selection || []).length, 0); },
    async scan_duplicates() { return scanning(() => { folderStateId += 1; return { stateId: folderStateId, groups: DUP_GROUPS, issues: [] }; }); },
    async clean_duplicates({ groups }) {
      await delay(400);
      return { movedCount: (groups || []).reduce((n, g) => n + g.removeIndexes.length, 0), freedBytes: 0, issues: [] };
    },
    async scan_photos() { return scanning(() => { folderStateId += 1; return { stateId: folderStateId, photos: PHOTOS, similarGroups: PHOTO_SIMILAR, issues: PHOTO_ISSUES }; }); },
    async clean_photos({ selection }) { await delay(400); return { movedCount: (selection || []).length, freedBytes: 0, issues: [] }; },

    // Güvenlik modeli: biçim (`mode`/`secure`) taklitte yalnız `calls`'a kaydedilir; gerçek silme yok.
    async empty_trash() {
      await delay(400);
      if (!fullDiskAccess) throw new Error(FDA_ERROR);
      return { removedCount: 12, freedBytes: 3 * GB, issues: [] };
    },
    // TEST FIXTURE ONLY: local UI schema, never reads the preview machine.
    inspect_security: () => ({
      checks: [{ name: 'FileVault', state: 'on', note: 'Örnek sonuç.' }, { name: 'Gatekeeper', state: 'unknown', note: 'Örnek sonuç.' }],
      inventory: { entries: [{ group: 'Quick Look', name: 'Örnek eklenti', risk: 'review', note: 'İmza bulunamadı.', path: '/Applications/Örnek.app' }], skipped: 1, excluded: 1, limited: false, inspected: 4 },
      listeners: [{ pid: 42, name: 'Örnek süreç', port: 8123, scope: 'loopback', signature: { risk: 'unknown', note: 'İmza doğrulanamadı.' } }],
      listenerNote: 'Örnek kullanıcı görünümü.', listenerSkipped: 0, cron: null, cronSkipped: 0, at: 0,
      diskAccess: 'Örnek klasör açılamadı.', helperRegistration: 'Kayıtlı değil.', helperRunning: 'Bağlantı denenmedi.', helperRule: 'Okunamadı.',
    }),
    cancel_security: () => null,
    helper_status: () => ({ ...helper }),
    async register_helper() {
      await delay(300);
      helper = { ...helper, registration: 'requiresApproval', reachable: false, issue: 'Sistem Ayarları\'nda onay bekliyor: Giriş Öğeleri ve Uzantılar → Arka planda izin ver altında MacCare\'i açın.' };
      autoGrant(() => { helper = { registration: 'enabled', reachable: true, version: '0.1.0', issue: null }; });
      return { ...helper };
    },
    async repair_helper() {
      await delay(600);
      helper = { ...helper, registration: 'requiresApproval', reachable: false, needsRepair: false, issue: 'Sistem Ayarları\'nda onay bekliyor: Giriş Öğeleri ve Uzantılar → Arka planda izin ver altında MacCare\'i açın.' };
      autoGrant(() => { helper = { registration: 'enabled', reachable: true, version: '0.1.0', issue: null, needsRepair: false }; });
      return { ...helper };
    },
    async unregister_helper() { await delay(300); helper = { registration: 'notRegistered', reachable: false, version: null, issue: null, needsRepair: false }; return { ...helper }; },
    // Yardımcı hazır değilse (helper_status enabled + reachable değil) her satır "Yönetici izni gerekli".
    async scan_system_roots() {
      await delay(400);
      const admin = !helperReady();
      const row = (data, bytes) => ({ ...data, bytes: admin ? null : bytes, needsAdmin: admin, issue: admin ? 'Yönetici izni gerekli' : null });
      return [
        row({ root: 'SystemCaches', title: 'Sistem önbellekleri', path: '/Library/Caches', items: [{ rel: 'com.example.app/Cache.db', dev: 1, ino: 2 }], unlistedFolders: 0, truncatedCount: 0 }, 120 * MB),
        row({ root: 'SystemLogs', title: 'Sistem günlükleri', path: '/Library/Logs', items: [{ rel: 'DiagnosticReports/a.ips', dev: 1, ino: 3 }, { rel: 'Vendor/install.log', dev: 1, ino: 4 }, { rel: 'Vendor/old.log', dev: 1, ino: 5 }], unlistedFolders: 2, truncatedCount: 3 }, 640 * MB),
        row({ root: { ExternalTrash: 'Yedek' }, title: 'Yedek · Çöp Sepeti', path: '/Volumes/Yedek/.Trashes/501', items: [{ rel: 'eski.dmg', dev: 9, ino: 10 }], unlistedFolders: 0, truncatedCount: 0 }, 2 * GB),
      ];
    },
    // İlk öğe denenir (attempted), kalanı "durdu" senaryosuyla atlanır: satırda yalnız denenmeyenler kalır.
    async clean_system_root({ items }) {
      await delay(400);
      if (!helperReady()) throw new Error('Yönetici izni gerekli: yardımcı kayıtlı değil ya da çalışmıyor; hiçbir öğe silinmedi.');
      const list = items || [];
      const attempted = options.partialSystemClean ? list.slice(0, 1) : list;
      const skippedCount = list.length - attempted.length;
      return { movedCount: attempted.length, failedCount: 0, skippedCount, freedBytes: 640 * MB, issues: skippedCount ? ['Yetki iptal edildi; kalan öğeler atlandı'] : [], attempted };
    },

    list_disk_volumes() {
      return [{ name: 'Sentetik Test USB', path: '/Volumes/Sentetik Test USB',
        identity: { device: '77', inode: '2' }, trashSupported: false }];
    },
    get_disk_volume_space({scanId}) {
      if (scanId !== state.scanId) throw new Error('Tarama durumu bulunamadı');
      return { total: 160 * GB, used: 100 * GB, scanned: 24 * GB, unaccounted: 76 * GB, swap: state.volume ? null : 14 * GB,
        purgeableEstimate: 12 * GB, apfs: true, snapshots: ['2026-10-03 01:02:03', '2026-10-02 01:02:03'] };
    },
    async start_disk_map_scan(args) {
      state.cancelled = false;
      state.root = scenarioBuilder()();
      state.scanId += 1;
      state.volume = !!args?.volume;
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
        scanId: state.scanId, rootPath: args?.volume ? args.folder : '/Users/demo', displayRoot: args?.volume ? args.folder : '~', rootIsHome: !args?.volume,
        writable: !args?.volume && state.scenario !== 'readonly',
        root: toDto(state.root, 1, 60), topFiles, kinds, knownPlaces: knownPlaces(), issues: [], entries: 11500, elapsedMs: 800,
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
      return Object.assign(report, { root: toDto(state.root, 1, 60), kinds: summary().kinds, knownPlaces: knownPlaces() });
    },

    async scan_dev_projects({ path }) {
      return scanning(() => ({
        stateId: ++folderStateId,
        rootPath: path || '/Users/demo/Projeler',
        minimumAgeDays: prefs.clutterMinimumAgeDays || 30,
        totalBytes: 3.1 * GB,
        issues: [],
        items: [
          {
            segments: ['eski-web', 'node_modules'], displayPath: 'eski-web/node_modules',
            projectName: 'eski-web', artifactKind: 'node_modules',
            safetyTier: 'review', safetyLabel: 'İncele · Yeniden derleme/indirme gerekir',
            sizeBytes: 1.4 * GB, fileCount: 18240, inactiveDays: 64,
          },
          {
            segments: ['eski-rust', 'target'], displayPath: 'eski-rust/target',
            projectName: 'eski-rust', artifactKind: 'Rust target',
            safetyTier: 'review', safetyLabel: 'İncele · Yeniden derleme/indirme gerekir',
            sizeBytes: 1.7 * GB, fileCount: 3420, inactiveDays: 47,
          },
        ],
      }));
    },
    async clean_dev_projects({ paths }) {
      await delay(200);
      const count = Array.isArray(paths) ? paths.length : 0;
      return cleanReport(count, count * 1.4 * GB);
    },
  };

  window.__TAURI__ = {
    core: {
      Channel: class { constructor() { this.onmessage = null; } },
      invoke: async (command, args) => {
        if (!Object.prototype.hasOwnProperty.call(handlers, command)) {
          throw new Error(`ui-preview-stub: ${command} taklit edilmiyor`);
        }
        calls.push({ command, args });
        return handlers[command](args || {});
      },
    },
  };

  window.__MC_STUB__ = {
    state,
    calls,
    options,
    /** Yönetici izni durumunu ayarlar, ör. { registration: 'enabled', issue: 'Yardımcıda yetki kuralı kurulamadı…' }. */
    setHelper(next) { helper = { ...helper, ...next }; },
    /** Tam Disk Erişimi durumunu ayarlar; izin penceresi yoklamada görür ve yarım işlemi sürdürür. */
    setFullDiskAccess(granted) { fullDiskAccess = !!granted; },
    /** Hızlı Temizlik, Derin Analiz, Çift Dosyalar ve Fotoğraflar taramalarının süresi (ms). */
    setScanMs(ms) { scanMs = Math.max(100, Number(ms) || 400); },
    setScenario(name) {
      if (name !== 'readonly' && !SCENARIOS[name]) throw new Error(`bilinmeyen senaryo: ${name}`);
      state.scenario = name;
    },
  };
})();
