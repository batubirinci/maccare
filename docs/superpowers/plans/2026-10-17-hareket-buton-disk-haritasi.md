# Hareket, Düğme Durumları ve Disk Haritası Uygulama Planı

> **Ajanlar için:** ZORUNLU ALT-BECERİ: Bu planı görev görev uygulamak için superpowers:subagent-driven-development (önerilen) ya da superpowers:executing-plans kullanın. Adımlar izleme için onay kutusu (`- [ ]`) sözdizimini kullanır.

**Hedef:** Ekran geçişlerine çıkış animasyonu, tüm düğmelere tek bir durum kural kümesi (basma / odak / devre dışı / çalışıyor), temizleme eylemlerine sayaçlı sonuç yanıtı, Disk Haritası'na SVG görsellik ve "dokununca seç + tümünü seç" davranışı eklemek.

**Mimari:** Her şey arayüz katmanında kalır, Rust komut katmanı değişmez: `ui/index.html` (adlandırılmış CSS blokları), `ui/app.js` (`MacCareMotion` durum makineleri), `ui/diskmap.js` + yeni DOM'suz `ui/diskmap-logic.js` (yerleşim ve seçim mantığı, Node ile birim test). Her faz önce kırmızı testle başlar. Bu plandaki her yama, temiz bir prova kopyasında sırayla uygulanıp doğrulanmış sürümdür (testler, `cargo test`/`fmt`/`clippy`, tarayıcı betikleri); bütünlük özetleri (`shasum`) her yamanın altındadır.

**Teknoloji:** Tauri 2 arayüzü (vanilla JS, statik Tailwind 3.4.17), Rust `include_str!` sözleşme testleri, Node `node --test` birim testleri, Playwright (MCP) tarayıcı doğrulaması.

**Spec:** `docs/superpowers/specs/2026-10-17-hareket-buton-disk-haritasi-design.md` (onaylı; plan provasında bulunan sapmalar spec sonundaki "10. Düzeltmeler" bölümündedir). Karar varsayılanları: K1-A tek tık seç / çift tık gir, K2-A SVG treemap, K3-A Faz 6 isteğe bağlı (G3'te sorulur), K4-A Kaydır+Otur + çıkış solması.

---

## 0. Çalışma kuralları (tüm fazlar için)

### 0.1 Ortam

- **Çalışma dizini:** `/Users/batuhan/Desktop/Projeler/ccleaner-pro-rebuild/.claude/worktrees/hareket-buton-disk-haritasi` (worktree), dal `claude/hareket-buton-disk-haritasi`. Ana checkout'a (`/Users/batuhan/Desktop/Projeler/ccleaner-pro-rebuild`) yazılmaz. Oturum bu worktree'ye `EnterWorktree` ile girmiş olmalı; Write/Edit "başka worktree" diye reddederse önce `EnterWorktree(path)` ile bu yola geç.
- **Git:** yalnız `/usr/bin/git`, düz ve ayrı komutlar (RTK kancası `git` / `rtk git` çağrılarını ve değişken/döngü içeren karmaşık komutları worktree korumasıyla reddeder). Bloklardaki komutları ayrı ayrı çalıştır. Commit mesajı Conventional Commit olur ve son paragrafı `Co-Authored-By: Claude Sonnet 5.5 <noreply@anthropic.com>` satırıdır (komutlarda ikinci `-m`).
- **Kabuk:** komutların başına `rtk` koy (AGENTS.md); kanca zaten yeniden yazar.
- **Cargo:** ilk derleme uzun sürer. Hızlandırmak için ana checkout'un `target/` dizinini APFS kopyası olarak kullan: `cp -c -R /Users/batuhan/Desktop/Projeler/ccleaner-pro-rebuild/target <scratchpad>/cargo-target` ve cargo komutlarına `CARGO_TARGET_DIR=<scratchpad>/cargo-target` ekle (bağımlılıklar yeniden derlenmez). Disk darsa `CARGO_INCREMENTAL=0`.
- **Node:** Faz 4'ten itibaren `node` zorunlu (`node --test`); Node yoksa ilgili test **kırmızı** olur, sessizce atlanmaz.
- **Tarayıcı:** Playwright MCP gerektiren doğrulama adımlarını ana oturum yürütür; alt ajanlar yalnız kod/test işini yapar.

### 0.2 Değişmezler (spec §4; her faz için geçerli)

1. **Tarama yalnız kullanıcı tıklamasıyla başlar.** `switchView`, geçişler ve yeni yardımcılar IPC/tarama çağırmaz.
2. **Taşıma:** yalnız kullanıcının seçtikleri, ayrı onaydan sonra, aynı aygıt Çöp Sepeti'ne. "Tümünü seç" onay adımını atlamaz; korunan, `folded` ve salt-okunur kök öğeler asla seçilmez.
3. **Sıfır Toast:** geri bildirim tetikleyicinin yanında (düğme durumu + satır içi bant).
4. **Hareketi azalt çift kilidi:** `prefers-reduced-motion` ve `body.reduce-motion`; yeni her animasyon anında son duruma geçer; WAAPI çağrıları `_cachedReduceMotion`'ı kendisi denetler.
5. **CSP:** satır içi betik ve olay işleyici özniteliği yok (`script-src 'self'`).
6. **Koyu tema:** yeni her renk/gölge `html.dark` karşılığıyla gelir.
7. **Dil:** Türkçe metin, açıklayıcı aria etiketleri; ağ ve telemetri yok.
8. **Tailwind statik derleme:** yeni yardımcı sınıf eklenirse `ui/tw.config.js` başlığındaki komutla yeniden derlenir ve `tailwind.css` commit'lenir.

### 0.3 Kapılar (her fazın sonunda)

```bash
rtk cargo test
rtk cargo fmt --check
rtk cargo clippy --all-targets -- -D warnings
rtk git diff --check
node --check ui/app.js
node --check ui/diskmap.js
```

Faz 4'ten sonra ayrıca `node --check ui/diskmap-logic.js` ve `node --check tests/js/diskmap_logic.test.mjs`. (`node --check` yalnız ilk dosyayı denetler; bu yüzden dosya başına ayrı komut.)

### 0.4 Yama uygulama protokolü

Bu plandaki `diff` blokları sırayla ve **kümülatif** uygulanır (bir fazın yaması yalnız önceki fazlar uygulanmışken geçerlidir). Her blok için:

1. Bloğu olduğu gibi `.playwright-mcp/patches/<kimlik>.patch` dosyasına `Write` ile kaydet (klasör `.gitignore`'dadır; yoksa `mkdir -p .playwright-mcp/patches`).
2. `/usr/bin/git apply --check .playwright-mcp/patches/<kimlik>.patch` — çıktı boş olmalı.
3. `/usr/bin/git apply .playwright-mcp/patches/<kimlik>.patch`.
4. Bloğun altındaki `shasum -a 256` satırlarıyla dosya özetlerini karşılaştır. Uyuşmazlık = plandan sapma: yamayı atlama, farkı incele ve nedenini raporla.

### 0.5 Tarayıcı doğrulama protokolü

- **Önizleme sunucusu:** Faz 0'dan sonra `mcp__Claude_Browser__preview_start` ile `ui-preview-worktree` (port 8766) ya da `python3 tools/ui-preview-server.py 8766` (arka planda). Adresler: `http://127.0.0.1:8766/ui/index.html#<ekran>` ve IPC taslağı `http://127.0.0.1:8766/tools/ui-preview-stub.js`.
- **Betik çalıştırma:** betiği `.playwright-mcp/<ad>.js` olarak `Write` ile kaydet, `mcp__playwright__browser_run_code_unsafe` aracını `filename: ".playwright-mcp/<ad>.js"` ile çağır. Sonuç `allPassed: true` olmalı; değilse `failed` listesi düşen kontrolü adıyla söyler.
- Betikler IPC taslağını kendileri yükler. Web önizlemede `window.__TAURI__` olmadığı için `showResultMotion` başarıyı hata sayar; bu davranış korunur, taslak yüklenince başarı yolu çalışır.
- Ekran görüntüleri `.playwright-mcp/shots/` altına yazılır (git dışı). Göz kontrolü gereken yerlerde dosyayı `Read` ile aç.

### 0.6 Dosya yapısı

| Dosya | Faz | Sorumluluk |
|---|---|---|
| `tools/ui-preview-server.py`, `tools/ui-preview-stub.js` (yeni), `.claude/launch.json` | 0 | Önbelleksiz önizleme sunucusu, IPC taslağı, `ui-preview-worktree` düzeltmesi |
| `ui/app.js` | 1–3 | `switchView` (sıralı geçiş), `MacCareMotion`: `paneExit`, `setButtonBusy`, `buttonReset`, `buttonResult`; `showResultMotion` |
| `ui/index.html` | 1–5 | CSS blokları (14) DÜĞME DURUMLARI, (15) SONUÇ YANITI; Disk Haritası SVG, sprite, liste başlığı |
| `ui/diskmap.js` | 2–5 | Taşıma düğmesi durumları, SVG treemap, seçim arayüzü |
| `ui/diskmap-logic.js` (yeni) | 4–5 | DOM'suz saf mantık: `squarify`, `layoutCells`, seçim işlevleri |
| `ui/assets/icons/disk_map.svg`, `ui/assets/illustrations/disk_map_empty.svg` (yeni) | 4 | Hero ve boş durum çizimleri |
| `ui/assets/vendor/tailwind.css` | 4 | Statik derlemenin yenilenmesi |
| `tests/ui_contract.rs` | 1–5 | Statik sözleşme testleri |
| `tests/ui_logic.rs`, `tests/js/diskmap_logic.test.mjs` (yeni) | 4–5 | Node birim testleri `cargo test` içinden |
| `notes/motion/motion-system.md`, `notes/motion/button-feedback-inventory.md` (yeni) | 1–5 | Hareket sistemi belgesi ve envanter |
| `AGENTS.md`, `notes/session-logs/2026-10-08-maccare-handoff.md`, `docs/validation/2026-10-17-hareket-buton-disk-haritasi/*.jpg` | 7 | Devir ve "sonra" görüntüleri |

### 0.7 Faz ve onay durakları

| Faz | Konu | Durak |
|---|---|---|
| 0 | Zemin ve taban çizgisi | **G1** — kullanıcı onayı |
| 1 | Ekran geçişleri | — |
| 2 | Düğme aktivasyon durumları | — |
| 3 | Buton sonrası yanıt animasyonları | **G2** — kullanıcı onayı |
| 4 | Disk Haritası SVG görselliği | — |
| 5 | Seçim: tümünü seç + dokununca seç | **G3** — kullanıcı onayı + Faz 6 kararı |
| 7 | Kapanış | **G4** — kullanıcı onayı |

Durakta kısa rapor ve görüntülerle durulur; kullanıcı "devam" demeden sonraki faza geçilmez. **Faz 6 (diğer ekranlara yayma) bu planda yoktur**; G3'te onaylanırsa ayrı bölüm olarak eklenir (K3-A).

---

## Faz 0 — Zemin ve taban çizgisi (G1)

**Kabul:** dal ucu `b523080` (spec) ya da onun üstündeki plan/spec düzeltme commit'lerine dayanıyor; dört kapı yeşil ve sayılar kayıtlı; önizleme araçları çalışıyor; 30 taban görüntüsü alındı.

### Task 0.1: Ortamı ve tabanı doğrula

**Dosyalar:** yok (yalnız ölçüm).

- [ ] **Adım 1: Dal ve temizlik**

```bash
/usr/bin/git status --short
/usr/bin/git log --oneline -5
```

Beklenen: `status` boş; `log` en üstte plan/spec commit'lerini, altında `b523080 docs: add motion, button states and disk map design spec` ve `968aedf`'i gösterir.

- [ ] **Adım 2: Taban kapıları**

Bölüm 0.3'teki kapıları çalıştır (`node --check` yalnız `ui/app.js` ve `ui/diskmap.js` için). Beklenen (2026-10-17'de ölçüldü):

| Kapı | Sonuç |
|---|---|
| `rtk cargo test` | `594 passed (29 suites)` (RTK özeti; AGENTS.md'deki "30 suite" doc-test'i de sayıyordu) |
| `rtk cargo fmt --check` | temiz (çıkış 0) |
| `rtk cargo clippy --all-targets -- -D warnings` | `No issues found` |
| `rtk git diff --check` | temiz |
| `node --check` | temiz |

- [ ] **Adım 3:** Sayılar farklıysa bu tablonun değerlerini ve Faz sonu beklentilerini ("taban + N") gerçek ölçüme göre bu dosyada düzelt ve commit'le (`docs: record measured baseline`). Aynıysa commit yok.

### Task 0.2: Önizleme araçları

**Dosyalar:**
- Oluştur: `tools/ui-preview-server.py`, `tools/ui-preview-stub.js`
- Değiştir: `.claude/launch.json` (`ui-preview-worktree` bu worktree'nin kökünü sunar)

- [ ] **Adım 1: Yamayı uygula**

<!-- patch:F0-tools -->
**Yama `F0-tools`** — dosyalar: `tools/ui-preview-server.py`, `tools/ui-preview-stub.js`, `.claude/launch.json`. Kaydet: `.playwright-mcp/patches/F0-tools.patch`

```diff
--- /dev/null
+++ b/tools/ui-preview-server.py
@@ -0,0 +1,27 @@
+"""MacCare arayüz önizleme sunucusu (yalnız geliştirme; uygulama paketine girmez).
+
+Depo kökünü önbelleksiz sunar, böylece düzenlenen ui/*.js her yüklemede yeniden okunur:
+    python3 tools/ui-preview-server.py [port]        (varsayılan 8766)
+    http://127.0.0.1:8766/ui/index.html#disk-haritasi
+    http://127.0.0.1:8766/tools/ui-preview-stub.js   (IPC taslağı)
+"""
+import functools
+import http.server
+import os
+import sys
+
+ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
+PORT = int(sys.argv[1]) if len(sys.argv) > 1 else 8766
+
+
+class NoStore(http.server.SimpleHTTPRequestHandler):
+    def end_headers(self):
+        self.send_header("Cache-Control", "no-store")
+        super().end_headers()
+
+    def log_message(self, *args):
+        pass
+
+
+handler = functools.partial(NoStore, directory=ROOT)
+http.server.ThreadingHTTPServer(("127.0.0.1", PORT), handler).serve_forever()
--- /dev/null
+++ b/tools/ui-preview-stub.js
@@ -0,0 +1,224 @@
+/**
+ * MacCare web önizleme IPC taslağı — YALNIZ geliştirme doğrulaması içindir; uygulama paketine girmez.
+ *
+ * Kullanım: önizleme sunucusu (.claude/launch.json "ui-preview-worktree") depo kökünü sunar:
+ *   http://127.0.0.1:8766/ui/index.html#disk-haritasi
+ * Sayfa açıldıktan sonra (tarayıcı konsolu / javascript_tool / browser_evaluate):
+ *   const s = document.createElement('script'); s.src = '/tools/ui-preview-stub.js'; document.head.appendChild(s);
+ * Senaryo (sonraki "Haritayı Çıkar" taramasında geçerli):
+ *   window.__MC_STUB__.setScenario('full' | 'single' | 'empty' | 'protected' | 'readonly' | 'many' | 'deep' | 'bulk')
+ *
+ * Yalnız Disk Haritası komutlarını (ve onun açılışta çağırdığı sistem komutlarını) taklit eder;
+ * başka komut çağrılırsa hata fırlatır, böylece eksik taklit sessiz kalmaz.
+ */
+(function () {
+  'use strict';
+
+  const MB = 1024 * 1024;
+  const GB = 1024 * MB;
+
+  const KIND_BY_EXT = {
+    image: ['png', 'jpg', 'jpeg', 'gif', 'webp', 'heic'],
+    video: ['mov', 'mp4', 'mkv'],
+    audio: ['mp3', 'm4a', 'wav'],
+    document: ['pdf', 'doc', 'docx', 'txt'],
+    archive: ['zip', 'tar', 'gz', 'iso', 'dmg'],
+    code: ['rs', 'js', 'o'],
+  };
+  const KIND_TITLE = {
+    image: 'Görsel', video: 'Video', audio: 'Müzik', document: 'Belge',
+    archive: 'Arşiv', code: 'Kod ve derleme', package: 'Uygulama ve paket', other: 'Diğer',
+  };
+
+  function diskKind(node) {
+    if (node.kind === 'package') return 'package';
+    const ext = node.name.includes('.') ? node.name.split('.').pop().toLowerCase() : '';
+    return Object.keys(KIND_BY_EXT).find((kind) => KIND_BY_EXT[kind].includes(ext)) || 'other';
+  }
+
+  /* ---- sahte ağaç ---- */
+  const make = (name, kind, size) => ({
+    name, kind, logical: size, allocated: size, files: kind === 'dir' ? 0 : 1, dirs: 0,
+    modifiedUnixSeconds: 1760000000, protected: false, children: [],
+  });
+  const file = (name, size) => make(name, 'file', Math.round(size));
+  const pkg = (name, size) => make(name, 'package', Math.round(size));
+
+  function recount(node) {
+    if (node.kind !== 'dir') return node;
+    node.children.forEach(recount);
+    node.children.sort((a, b) => b.allocated - a.allocated);
+    node.allocated = node.children.reduce((sum, child) => sum + child.allocated, 0);
+    node.logical = node.allocated;
+    node.files = node.children.reduce((sum, child) => sum + (child.kind === 'dir' ? child.files : 1), 0);
+    node.dirs = node.children.reduce((sum, child) => sum + (child.kind === 'dir' ? 1 + child.dirs : 0), 0);
+    return node;
+  }
+  const dir = (name, children) => recount(Object.assign(make(name, 'dir', 0), { children }));
+  const lock = (node) => { node.protected = true; node.children.forEach(lock); return node; };
+
+  const SCENARIOS = {
+    full: () => dir('~', [
+      lock(dir('Library', [
+        dir('Caches', [file('com.apple.Safari.cache', 9 * GB), file('Xcode-DerivedData', 6 * GB)]),
+        dir('Application Support', [file('Slack.db', 3 * GB), file('Chrome', 5 * GB)]),
+        file('Mail.sqlite', 2 * GB),
+      ])),
+      dir('Movies', [file('tatil-2025.mov', 6 * GB), file('dugun.mov', 5 * GB), file('klip-01.mp4', 3 * GB)]),
+      dir('Downloads', [pkg('Xcode.xip.app', 8 * GB), file('ubuntu.iso', 4 * GB), file('rapor-arsiv.zip', 2 * GB), file('notlar.pdf', 40 * MB)]),
+      pkg('Xcode.app', 11 * GB),
+      file('podcast-arsiv.m4a', 3 * GB),
+      dir('Projeler', [
+        dir('maccare', [file('target', 7 * GB), file('node_modules', 2 * GB)]),
+        dir('eski', [file('yedek.tar.gz', 1 * GB)]),
+      ]),
+      file('yedek-2024.zip', 4 * GB),
+      file('rapor.pdf', 200 * MB),
+      file('IMG_4021.heic', 30 * MB),
+      file('main.o', 5 * MB),
+    ]),
+    single: () => dir('~', [file('Tek-Dosya.mov', 12 * GB)]),
+    empty: () => dir('~', []),
+    protected: () => dir('~', [
+      lock(dir('Library', [file('a', 20 * GB)])),
+      lock(dir('Keychains', [file('b', 8 * GB)])),
+      lock(dir('iCloud Drive', [file('c', 6 * GB)])),
+      dir('Belgeler', [file('tez.docx', 300 * MB)]),
+      file('not.txt', 1 * MB),
+    ]),
+    many: () => dir('~', Array.from({ length: 60 }, (_, i) => dir(
+      `Klasor-${String(i + 1).padStart(2, '0')}`,
+      Array.from({ length: 40 }, (__, j) => file(`dosya-${j + 1}.bin`, ((60 - i) * (41 - j) * 4 * MB) / 10)),
+    ))),
+    // 12 büyük klasör × 60 dosya: iç hücre (INNER_MAX) en kötü durumu
+    deep: () => dir('~', Array.from({ length: 12 }, (_, i) => dir(
+      `Klasor-${String(i + 1).padStart(2, '0')}`,
+      Array.from({ length: 60 }, (__, j) => file(`dosya-${j + 1}.bin`, ((12 - i) * (61 - j) * 40 * MB) / 10)),
+    ))),
+    // kökte 150 dosya: "Tüm öğeleri göster" + tümünü seç + 100+ öğe uyarısı
+    bulk: () => dir('~', Array.from({ length: 150 }, (_, i) => file(`dosya-${String(i + 1).padStart(3, '0')}.bin`, (150 - i) * 3 * MB))),
+  };
+
+  const state = { scenario: 'full', root: null, scanId: 0, cancelled: false };
+  const scenarioBuilder = () => SCENARIOS[state.scenario === 'readonly' ? 'full' : state.scenario];
+
+  function toDto(node, depth, limit) {
+    const kids = depth > 0 ? (limit > 0 ? node.children.slice(0, limit) : node.children) : [];
+    return {
+      name: node.name, kind: node.kind, logical: node.logical, allocated: node.allocated,
+      files: node.files, dirs: node.dirs, modifiedUnixSeconds: node.modifiedUnixSeconds,
+      protected: node.protected, childCount: node.children.length,
+      children: kids.map((child) => toDto(child, depth - 1, 60)),
+    };
+  }
+
+  function find(path) {
+    let parent = null;
+    let node = state.root;
+    for (const name of path) {
+      parent = node;
+      node = node.children.find((child) => child.name === name);
+      if (!node) return null;
+    }
+    return { node, parent };
+  }
+
+  function collectFiles(node, path, out) {
+    node.children.forEach((child) => {
+      const childPath = path.concat(child.name);
+      if (child.kind === 'dir') collectFiles(child, childPath, out);
+      else out.push({ path: childPath, allocated: child.allocated, logical: child.logical, kind: diskKind(child), protected: child.protected });
+    });
+    return out;
+  }
+
+  function summary() {
+    const files = collectFiles(state.root, [], []);
+    const topFiles = files.slice().sort((a, b) => b.allocated - a.allocated).slice(0, 50);
+    const totals = {};
+    files.forEach((entry) => {
+      const total = totals[entry.kind] || (totals[entry.kind] = { kind: entry.kind, title: KIND_TITLE[entry.kind], allocated: 0, count: 0 });
+      total.allocated += entry.allocated;
+      total.count += 1;
+    });
+    return { topFiles, kinds: Object.values(totals).sort((a, b) => b.allocated - a.allocated) };
+  }
+
+  const delay = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
+
+  /* ---- taklit komutlar ---- */
+  const handlers = {
+    get_battery: () => null,
+    get_system_info: () => null,
+    get_preferences: () => null,
+    get_statistics: () => null,
+    get_system_metrics: () => ({ diskUsedGb: 412, diskTotalGb: 494 }),
+    pick_folder: () => null,
+    open_in_finder: () => ({ ok: true }),
+    cancel_disk_map_scan: () => { state.cancelled = true; },
+
+    async start_disk_map_scan(args) {
+      state.cancelled = false;
+      state.root = scenarioBuilder()();
+      state.scanId += 1;
+      const channel = args && args.onProgress;
+      for (let step = 1; step <= 5; step += 1) {
+        await delay(160);
+        if (state.cancelled) throw new Error('Tarama iptal edildi');
+        if (channel && typeof channel.onmessage === 'function') {
+          channel.onmessage({ entries: step * 2300, bytes: step * 4 * GB, current: `~/Klasor-${step}` });
+        }
+      }
+      const { topFiles, kinds } = summary();
+      return {
+        scanId: state.scanId, rootPath: '/Users/demo', displayRoot: '~', rootIsHome: true,
+        writable: state.scenario !== 'readonly',
+        root: toDto(state.root, 1, 60), topFiles, kinds, issues: [], entries: 11500, elapsedMs: 800,
+      };
+    },
+
+    get_disk_map_children({ scanId, path, depth, limit }) {
+      if (scanId !== state.scanId) throw new Error('Tarama durumu bulunamadı');
+      const hit = find(path || []);
+      if (!hit) throw new Error('Yol bulunamadı');
+      return toDto(hit.node, depth || 1, limit || 0);
+    },
+
+    async trash_disk_map_items({ scanId, paths }) {
+      if (scanId !== state.scanId) throw new Error('Tarama durumu bulunamadı');
+      await delay(900);
+      const report = { movedCount: 0, freedBytes: 0, issues: [] };
+      paths.forEach((path) => {
+        const display = path.join('/');
+        const hit = find(path);
+        if (!hit) { report.issues.push(`${display}: ağaçta bulunamadı (zaten taşınmış olabilir)`); return; }
+        if (hit.node.protected) { report.issues.push(`${display}: korunan konum, taşınmadı`); return; }
+        hit.parent.children.splice(hit.parent.children.indexOf(hit.node), 1);
+        report.movedCount += 1;
+        report.freedBytes += hit.node.allocated;
+      });
+      recount(state.root);
+      return Object.assign(report, { root: toDto(state.root, 1, 60), kinds: summary().kinds });
+    },
+  };
+
+  window.__TAURI__ = {
+    core: {
+      Channel: class { constructor() { this.onmessage = null; } },
+      invoke: async (command, args) => {
+        if (!Object.prototype.hasOwnProperty.call(handlers, command)) {
+          throw new Error(`ui-preview-stub: ${command} taklit edilmiyor`);
+        }
+        return handlers[command](args || {});
+      },
+    },
+  };
+
+  window.__MC_STUB__ = {
+    state,
+    setScenario(name) {
+      if (name !== 'readonly' && !SCENARIOS[name]) throw new Error(`bilinmeyen senaryo: ${name}`);
+      state.scenario = name;
+    },
+  };
+})();
--- a/.claude/launch.json
+++ b/.claude/launch.json
@@ -10,7 +10,7 @@
     {
       "name": "ui-preview-worktree",
       "runtimeExecutable": "python3",
-      "runtimeArgs": ["-m", "http.server", "8766", "--directory", "/Users/batuhan/Desktop/Projeler/ccleaner-pro-rebuild/.claude/worktrees/ui-audit-disk-size-ff5329/ui", "--bind", "127.0.0.1"],
+      "runtimeArgs": ["/Users/batuhan/Desktop/Projeler/ccleaner-pro-rebuild/.claude/worktrees/hareket-buton-disk-haritasi/tools/ui-preview-server.py", "8766"],
       "port": 8766
     }
   ]
```

Bütünlük — uygulamadan sonra `shasum -a 256 tools/ui-preview-server.py tools/ui-preview-stub.js .claude/launch.json` şunu vermeli:

```text
d231fd46ed5065f52d88bab5ed92b35c7388be88299fe244a6e701cb6a629901  tools/ui-preview-server.py
42e118600e8823fb0792a34e74a929bb86af6fbbeb1a049192fc5d2d4c59c3ac  tools/ui-preview-stub.js
a47b058a69cb708e72718cbd1db64b9a248d926587f6506332742cc5a695741a  .claude/launch.json
```

- [ ] **Adım 2: Sunucuyu başlat ve duman testi yap**

`mcp__Claude_Browser__preview_start` ile `ui-preview-worktree` başlat (ya da `python3 tools/ui-preview-server.py 8766` komutunu arka planda çalıştır). **Port doluysa** (ör. silinmiş bir worktree'yi sunan bayat bir `http.server`; `preview_start` "port in use" der) süreci `lsof -nP -iTCP:8766 -sTCP:LISTEN` ile bul: bu işe ait değilse durdurmadan önce kullanıcıya sor ya da sunucuyu başka portta (`python3 tools/ui-preview-server.py 8767`) başlatıp betiklerdeki `8766`'yı değiştir. Sonra `.playwright-mcp/ping.js` olarak kaydedip çalıştır:

```js
async (page) => {
  await page.goto('http://127.0.0.1:8766/ui/index.html#genel-bakis', { waitUntil: 'load' });
  const stub = await page.evaluate(async () => (await fetch('/tools/ui-preview-stub.js')).status);
  return { title: await page.title(), stub };
}
```

Beklenen: `{ "title": "MacCare — Sistem Bakımı", "stub": 200 }`.

- [ ] **Adım 3: Sözdizimi**

```bash
node --check tools/ui-preview-stub.js
```

Beklenen: çıktı yok.

- [ ] **Adım 4: Commit**

```bash
/usr/bin/git add tools/ui-preview-server.py tools/ui-preview-stub.js .claude/launch.json
/usr/bin/git commit -m "chore(tools): add ui preview server and IPC stub, fix preview launch config" -m "Co-Authored-By: Claude Sonnet 5.5 <noreply@anthropic.com>"
```

### Task 0.3: Taban görüntüleri (commit edilmez)

Kıyas için 11 ekran × {geniş 1280×800, dar 800×600} ve Disk Haritası sonuç durumları (dolu / tek öğe / boş / korumalı) × 2 boyut = 30 görüntü.

- [ ] **Adım 1:** Klasörü oluştur: `mkdir -p .playwright-mcp/shots/before`
- [ ] **Adım 2:** Betiği `.playwright-mcp/shots.js` olarak kaydet ve çalıştır (sabitler: `OUT` taban klasörü, `EXT` `png`):

`.playwright-mcp/shots.js`:

```js
async (page) => {
  const BASE = 'http://127.0.0.1:8766'; // önizleme sunucusu, ör. http://127.0.0.1:8766
  const OUT = '/Users/batuhan/Desktop/Projeler/ccleaner-pro-rebuild/.claude/worktrees/hareket-buton-disk-haritasi/.playwright-mcp/shots/before'; // çıktı klasörü (mutlak yol; yoksa oluşturulur)
  const EXT = 'png'; // png (kıyas) | jpg (docs/validation)
  const views = [
    'genel-bakis', 'hizli-temizlik', 'disk-haritasi', 'tarayici-temizligi', 'cift-dosyalar', 'fotograflar',
    'uygulamalar', 'baslangic', 'sistem-izleme', 'istatistikler', 'ayarlar',
  ];
  const sizes = [['wide', 1280, 800], ['compact', 800, 600]];
  const shot = (name) => page.screenshot({
    path: `${OUT}/${name}.${EXT}`,
    ...(EXT === 'jpg' ? { type: 'jpeg', quality: 82 } : {}),
  });
  const files = [];
  for (const [sizeName, width, height] of sizes) {
    await page.setViewportSize({ width, height });
    // 11 ekran: ilk (boşta) durum
    for (const view of views) {
      await page.goto(`${BASE}/ui/index.html?shots=${Date.now()}#${view}`, { waitUntil: 'load' });
      await page.waitForTimeout(700); // giriş animasyonu bitsin
      await shot(`${view}-${sizeName}`);
      files.push(`${view}-${sizeName}`);
    }
    // Disk Haritası sonuç durumları (IPC taslağıyla): dolu / tek öğe / boş / korumalı
    for (const scenario of ['full', 'single', 'empty', 'protected']) {
      await page.goto(`${BASE}/ui/index.html?shots=${Date.now()}#disk-haritasi`, { waitUntil: 'load' });
      await page.evaluate((src) => new Promise((res, rej) => {
        const s = document.createElement('script');
        s.src = src;
        s.onload = res;
        s.onerror = rej;
        document.head.appendChild(s);
      }), `${BASE}/tools/ui-preview-stub.js`);
      await page.evaluate((name) => window.__MC_STUB__.setScenario(name), scenario);
      await page.click('#dmScanBtn');
      await page.waitForSelector('#dmBreadcrumb button', { timeout: 8000 });
      await page.waitForTimeout(900);
      await page.mouse.move(2, 2);
      await shot(`disk-haritasi-${scenario}-${sizeName}`);
      files.push(`disk-haritasi-${scenario}-${sizeName}`);
    }
  }
  return { count: files.length, dir: OUT, ext: EXT };
}
```

Beklenen: `{ "count": 30, "dir": ".../.playwright-mcp/shots/before", "ext": "png" }`.

- [ ] **Adım 3:** `ls .playwright-mcp/shots/before | wc -l` → `30`. `disk-haritasi-full-wide.png` ve `genel-bakis-compact.png` dosyalarını `Read` ile aç: canvas treemap, sistem monitörü hero görseli ve boş durum kartları görünür (bu taban 11 ekranın Faz 7'de "sonra" ile kıyaslanacağı hâldir).

### Task 0.4: Önizleme araçlarında inceleme düzeltmeleri

Task 0.2'nin kalite incelemesi (bkz. "SDD kararları") üç düzeltme istedi; `F0b-tools` bunları ayrı bir commit olarak uygular. Bu görev Faz 0 ilk kez uygulandıktan sonra eklendi; Faz 0'ı sıfırdan yürüten Task 0.2'den hemen sonra uygular.

**Dosyalar:** Değiştir: `tools/ui-preview-stub.js`, `tools/ui-preview-server.py`, `.claude/launch.json`

- Taslak: arka uç `to_dto` gibi, `limit` aşan çocukları tek "… diğer N öğe" düğümünde (`kind: 'folded'`) toplar; `depth` 1..2'ye kelepçelenir. Arka uç 60'tan fazla çocuğu olan her klasörde böyle bir satır üretir; taslak üretmeyince arayüzün özet satırı davranışı hiç görünmüyordu.
- Sunucu: yalnız `/ui/` ve `/tools/ui-preview-stub.js` sunulur (`.git`, `target`, `.claude` açılmaz); erişim günlüğü kapalı, hata satırları görünür; `__main__` koruması.
- `launch.json`: `ui-preview-worktree` göreli yol kullanır (`tools/ui-preview-server.py`), worktree silinse ya da dal başka bir checkout'a birleşse de bayatlamaz.

- [ ] **Adım 1: Yamayı uygula**

<!-- patch:F0b-tools -->
**Yama `F0b-tools`** — dosyalar: `tools/ui-preview-server.py`, `tools/ui-preview-stub.js`, `.claude/launch.json`. Kaydet: `.playwright-mcp/patches/F0b-tools.patch`

```diff
--- a/tools/ui-preview-server.py
+++ b/tools/ui-preview-server.py
@@ -1,6 +1,7 @@
 """MacCare arayüz önizleme sunucusu (yalnız geliştirme; uygulama paketine girmez).

-Depo kökünü önbelleksiz sunar, böylece düzenlenen ui/*.js her yüklemede yeniden okunur:
+Yalnız /ui/ ve IPC taslağını (/tools/ui-preview-stub.js) önbelleksiz sunar; .git, target, .claude gibi
+dizinler açılmaz, düzenlenen ui/*.js her yüklemede yeniden okunur:
     python3 tools/ui-preview-server.py [port]        (varsayılan 8766)
     http://127.0.0.1:8766/ui/index.html#disk-haritasi
     http://127.0.0.1:8766/tools/ui-preview-stub.js   (IPC taslağı)
@@ -12,16 +13,25 @@

 ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
 PORT = int(sys.argv[1]) if len(sys.argv) > 1 else 8766
+ALLOWED = (os.path.join(ROOT, "ui") + os.sep, os.path.join(ROOT, "tools", "ui-preview-stub.js"))


 class NoStore(http.server.SimpleHTTPRequestHandler):
+    def send_head(self):
+        target = os.path.realpath(self.translate_path(self.path))
+        if not target.startswith(ALLOWED):
+            self.send_error(404)
+            return None
+        return super().send_head()
+
     def end_headers(self):
         self.send_header("Cache-Control", "no-store")
         super().end_headers()

-    def log_message(self, *args):
+    def log_request(self, *args):  # erişim günlüğü kapalı; hata satırları (log_error) görünür kalır
         pass


-handler = functools.partial(NoStore, directory=ROOT)
-http.server.ThreadingHTTPServer(("127.0.0.1", PORT), handler).serve_forever()
+if __name__ == "__main__":
+    handler = functools.partial(NoStore, directory=ROOT)
+    http.server.ThreadingHTTPServer(("127.0.0.1", PORT), handler).serve_forever()
--- a/tools/ui-preview-stub.js
+++ b/tools/ui-preview-stub.js
@@ -90,25 +90,35 @@
       `Klasor-${String(i + 1).padStart(2, '0')}`,
       Array.from({ length: 40 }, (__, j) => file(`dosya-${j + 1}.bin`, ((60 - i) * (41 - j) * 4 * MB) / 10)),
     ))),
-    // 12 büyük klasör × 60 dosya: iç hücre (INNER_MAX) en kötü durumu
+    // 12 büyük klasör × 60 dosya: iç hücrelerin en kötü çizim durumu
     deep: () => dir('~', Array.from({ length: 12 }, (_, i) => dir(
       `Klasor-${String(i + 1).padStart(2, '0')}`,
       Array.from({ length: 60 }, (__, j) => file(`dosya-${j + 1}.bin`, ((12 - i) * (61 - j) * 40 * MB) / 10)),
     ))),
-    // kökte 150 dosya: "Tüm öğeleri göster" + tümünü seç + 100+ öğe uyarısı
+    // kökte 150 dosya: ilk yüklemede 60 satır + "… diğer 90 öğe" özet satırı; "Tüm öğeleri göster" + tümünü seç + 100+ öğe uyarısı
     bulk: () => dir('~', Array.from({ length: 150 }, (_, i) => file(`dosya-${String(i + 1).padStart(3, '0')}.bin`, (150 - i) * 3 * MB))),
   };

   const state = { scenario: 'full', root: null, scanId: 0, cancelled: false };
   const scenarioBuilder = () => SCENARIOS[state.scenario === 'readonly' ? 'full' : state.scenario];

+  // Arka uç `to_dto` gibi: `limit` aşan çocuklar tek "… diğer N öğe" düğümünde (kind 'folded') toplanır.
   function toDto(node, depth, limit) {
-    const kids = depth > 0 ? (limit > 0 ? node.children.slice(0, limit) : node.children) : [];
+    const all = depth > 0 ? node.children : [];
+    const kept = limit > 0 ? all.slice(0, limit) : all;
+    const children = kept.map((child) => toDto(child, depth - 1, 60));
+    const rest = all.slice(kept.length);
+    if (rest.length) {
+      const sum = (key) => rest.reduce((total, child) => total + child[key], 0);
+      children.push({
+        name: `… diğer ${rest.length} öğe`, kind: 'folded', logical: sum('logical'), allocated: sum('allocated'),
+        files: sum('files'), dirs: sum('dirs'), modifiedUnixSeconds: 0, protected: false, childCount: 0, children: [],
+      });
+    }
     return {
       name: node.name, kind: node.kind, logical: node.logical, allocated: node.allocated,
       files: node.files, dirs: node.dirs, modifiedUnixSeconds: node.modifiedUnixSeconds,
-      protected: node.protected, childCount: node.children.length,
-      children: kids.map((child) => toDto(child, depth - 1, 60)),
+      protected: node.protected, childCount: node.children.length, children,
     };
   }

@@ -181,7 +191,7 @@
       if (scanId !== state.scanId) throw new Error('Tarama durumu bulunamadı');
       const hit = find(path || []);
       if (!hit) throw new Error('Yol bulunamadı');
-      return toDto(hit.node, depth || 1, limit || 0);
+      return toDto(hit.node, Math.min(2, Math.max(1, depth || 1)), limit || 0); // arka uç depth'i 1..2'ye kelepçeler
     },

     async trash_disk_map_items({ scanId, paths }) {
--- a/.claude/launch.json
+++ b/.claude/launch.json
@@ -10,7 +10,7 @@
     {
       "name": "ui-preview-worktree",
       "runtimeExecutable": "python3",
-      "runtimeArgs": ["/Users/batuhan/Desktop/Projeler/ccleaner-pro-rebuild/.claude/worktrees/hareket-buton-disk-haritasi/tools/ui-preview-server.py", "8766"],
+      "runtimeArgs": ["tools/ui-preview-server.py", "8766"],
       "port": 8766
     }
   ]
```

Bütünlük — uygulamadan sonra `shasum -a 256 tools/ui-preview-server.py tools/ui-preview-stub.js .claude/launch.json` şunu vermeli:

```text
951ab60f8cdb51e55cc48236c4e73fd0774d25023a4cdbb8eb3baeb8c9f6a943  tools/ui-preview-server.py
5c6ac2705984276a8abd2f66ab6666eb6a62b6336a92bef685d7cbbbdb744ad0  tools/ui-preview-stub.js
f1e6d3754ab359281f983daf078267604723693e3709ed24552c6c455b9d0943  .claude/launch.json
```

- [ ] **Adım 2: Sunucuyu yeniden başlat ve doğrula:** çalışan önizleme sunucusunu durdur, yeniden başlat. Beklenen: `/ui/index.html` ve `/tools/ui-preview-stub.js` 200; `/.git/config`, `/tools/ui-preview-server.py`, `/` 404; Task 0.2 Adım 2'nin duman betiği yine `{ "title": "MacCare — Sistem Bakımı", "stub": 200 }` verir.
- [ ] **Adım 3: Taslak özet satırı üretiyor:** `.playwright-mcp/folded.js` olarak kaydedip çalıştır:

`.playwright-mcp/folded.js`:

```js
async (page) => {
  const BASE = 'http://127.0.0.1:8766';
  await page.goto(`${BASE}/ui/index.html#disk-haritasi`, { waitUntil: 'load' });
  await page.evaluate((src) => new Promise((res, rej) => {
    const s = document.createElement('script');
    s.src = src;
    s.onload = res;
    s.onerror = rej;
    document.head.appendChild(s);
  }), `${BASE}/tools/ui-preview-stub.js`);
  await page.evaluate(() => window.__MC_STUB__.setScenario('bulk'));
  const scan = await page.evaluate(() => window.__TAURI__.core.invoke('start_disk_map_scan', {}));
  const last = scan.root.children[scan.root.children.length - 1];
  // depth 1..2'ye kelepçelenir: Projeler (kökün çocuğu) altındaki çocukların çocuğu yoktur
  await page.evaluate(() => window.__MC_STUB__.setScenario('full'));
  const full = await page.evaluate(() => window.__TAURI__.core.invoke('start_disk_map_scan', {}));
  const deep = await page.evaluate((id) => window.__TAURI__.core.invoke('get_disk_map_children', { scanId: id, path: [], depth: 5, limit: 60 }), full.scanId);
  const projeler = deep.children.find((child) => child.name === 'Projeler');
  return {
    children: scan.root.children.length,
    childCount: scan.root.childCount,
    last: { name: last.name, kind: last.kind, children: last.children.length },
    depthIsClamped: projeler.children.length > 0 && projeler.children.every((child) => child.children.length === 0),
  };
}
```

Beklenen: `{ "children": 61, "childCount": 150, "last": { "name": "… diğer 90 öğe", "kind": "folded", "children": 0 }, "depthIsClamped": true }`.

- [ ] **Adım 4: Commit**

```bash
/usr/bin/git add tools/ui-preview-server.py tools/ui-preview-stub.js .claude/launch.json
/usr/bin/git commit -m "fix(tools): fold children in the preview stub like the backend and harden the preview server" -m "Co-Authored-By: Claude Sonnet 5.5 <noreply@anthropic.com>"
```

### Task 0.5: Önizleme sunucusunda ikinci tur düzeltmeleri

Task 0.4'ün yeniden incelemesi (bkz. "SDD kararları") beş küçük düzeltme istedi; `F0c-tools` bunları ayrı bir commit olarak uygular. Bu görev Task 0.4 uygulandıktan sonra eklendi; Faz 0'ı sıfırdan yürüten Task 0.4'ten hemen sonra uygular.

**Dosyalar:** Değiştir: `tools/ui-preview-server.py`, `tools/ui-preview-stub.js`

- Sunucu: izin denetimi tam eşleşmeye çevrilir (`startswith(tuple)` `tools/ui-preview-stub.js.bak` gibi önek komşularını da sunuyordu); `ROOT` `realpath` ile çözülür (betik sembolik bağ üzerinden başlatılınca her istek 404 oluyordu); `/ui` ve `/ui/` yeniden sunulur; 4xx/5xx günlük satırı istek yolunu içerir (başarılı istekler sessiz kalır); port `__main__` içinde okunur ve sınıf `PreviewHandler` adını alır.
- Taslak: başlık yorumu "depo kökünü sunar" diyordu; sunucu yalnız `/ui/` ile bu dosyayı sunar.

- [ ] **Adım 1: Yamayı uygula**

<!-- patch:F0c-tools -->
**Yama `F0c-tools`** — dosyalar: `tools/ui-preview-server.py`, `tools/ui-preview-stub.js`. Kaydet: `.playwright-mcp/patches/F0c-tools.patch`

```diff
--- a/tools/ui-preview-server.py
+++ b/tools/ui-preview-server.py
@@ -11,15 +11,15 @@
 import os
 import sys

-ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
-PORT = int(sys.argv[1]) if len(sys.argv) > 1 else 8766
-ALLOWED = (os.path.join(ROOT, "ui") + os.sep, os.path.join(ROOT, "tools", "ui-preview-stub.js"))
+ROOT = os.path.dirname(os.path.dirname(os.path.realpath(__file__)))
+UI = os.path.join(ROOT, "ui")
+STUB = os.path.join(ROOT, "tools", "ui-preview-stub.js")


-class NoStore(http.server.SimpleHTTPRequestHandler):
+class PreviewHandler(http.server.SimpleHTTPRequestHandler):
     def send_head(self):
         target = os.path.realpath(self.translate_path(self.path))
-        if not target.startswith(ALLOWED):
+        if target != STUB and not (target + os.sep).startswith(UI + os.sep):
             self.send_error(404)
             return None
         return super().send_head()
@@ -28,10 +28,12 @@
         self.send_header("Cache-Control", "no-store")
         super().end_headers()

-    def log_request(self, *args):  # erişim günlüğü kapalı; hata satırları (log_error) görünür kalır
-        pass
+    def log_request(self, code="-", size="-"):  # başarılı istekler sessiz; 4xx/5xx yolu ile görünür
+        if int(code) >= 400:
+            super().log_request(code, size)


 if __name__ == "__main__":
-    handler = functools.partial(NoStore, directory=ROOT)
-    http.server.ThreadingHTTPServer(("127.0.0.1", PORT), handler).serve_forever()
+    port = int(sys.argv[1]) if len(sys.argv) > 1 else 8766
+    handler = functools.partial(PreviewHandler, directory=ROOT)
+    http.server.ThreadingHTTPServer(("127.0.0.1", port), handler).serve_forever()
--- a/tools/ui-preview-stub.js
+++ b/tools/ui-preview-stub.js
@@ -1,7 +1,7 @@
 /**
  * MacCare web önizleme IPC taslağı — YALNIZ geliştirme doğrulaması içindir; uygulama paketine girmez.
  *
- * Kullanım: önizleme sunucusu (.claude/launch.json "ui-preview-worktree") depo kökünü sunar:
+ * Kullanım: önizleme sunucusu (tools/ui-preview-server.py; .claude/launch.json "ui-preview-worktree") yalnız /ui/ ile bu dosyayı sunar:
  *   http://127.0.0.1:8766/ui/index.html#disk-haritasi
  * Sayfa açıldıktan sonra (tarayıcı konsolu / javascript_tool / browser_evaluate):
  *   const s = document.createElement('script'); s.src = '/tools/ui-preview-stub.js'; document.head.appendChild(s);
```

Bütünlük — uygulamadan sonra `shasum -a 256 tools/ui-preview-server.py tools/ui-preview-stub.js` şunu vermeli:

```text
d35df51137d12c49378b37bee022af7468645d7e8924259221ac43af246bca98  tools/ui-preview-server.py
2a98a1edcce46f16149b594ecc9aad73bd5f388a0a5bf5d3e3daba63c9b45bbe  tools/ui-preview-stub.js
```

- [ ] **Adım 2: Sözdizimi**

```bash
node --check tools/ui-preview-stub.js
python3 -B -c "import ast; ast.parse(open('tools/ui-preview-server.py').read())"
```

Beklenen: çıktı yok.

- [ ] **Adım 3: Sunucuyu yeniden başlat ve doğrula** (ana oturum): çalışan önizleme sunucusunu durdur, yeniden başlat. Önek sızıntısını gerçekten sınamak için geçici bir `tools/ui-preview-stub.js.bak` dosyası oluştur (`Write`, içeriği `x`), betiği `.playwright-mcp/server.js` olarak kaydedip çalıştır, sonra geçici dosyayı sil (`rm tools/ui-preview-stub.js.bak`; `/usr/bin/git status --short` boş olmalı):

`.playwright-mcp/server.js`:

```js
async (page) => {
  const BASE = 'http://127.0.0.1:8766';
  await page.goto(`${BASE}/ui/index.html#genel-bakis`, { waitUntil: 'load' });
  // Beklenen durum kodları (fetch yönlendirmeyi izler: /ui → 301 → /ui/ → 200)
  const expected = {
    '/ui/index.html': 200,
    '/ui/': 200,
    '/ui': 200,
    '/tools/ui-preview-stub.js': 200,
    '/tools/ui-preview-stub.js.bak': 404,
    '/tools/ui-preview-server.py': 404,
    '/.git/config': 404,
    '/ui/..%2ftools/ui-preview-server.py': 404,
    '/': 404,
  };
  const got = await page.evaluate(
    async (paths) => Object.fromEntries(await Promise.all(paths.map(async (path) => [path, (await fetch(path)).status]))),
    Object.keys(expected),
  );
  const failed = Object.keys(expected).filter((path) => got[path] !== expected[path]);
  return { allPassed: failed.length === 0, failed, got };
}
```

Beklenen: `allPassed: true`. Sunucu çıktısında (`preview_logs` ya da arka plan görevinin çıktısı) yalnız 404'ler görünür: her biri bir `code 404, message Not Found` satırı ve yolu içeren istek satırıyla (`"GET /.git/config HTTP/1.1" 404 -`); 200, 301 ve 304 satırı yazılmaz.

- [ ] **Adım 4: Commit**

```bash
/usr/bin/git add tools/ui-preview-server.py tools/ui-preview-stub.js
/usr/bin/git commit -m "fix(tools): match the preview allow-list exactly and log rejected paths" -m "Co-Authored-By: Claude Sonnet 5.5 <noreply@anthropic.com>"
```

### G1 — Faz 0 sonu: kullanıcıya rapor

Raporda: taban kapı sayıları, önizleme araçlarının nasıl başlatıldığı (`ui-preview-worktree`, 8766), 30 görüntünün konumu, spec'ten farklar (IPC taslağı commit edilir, görüntüler edilmez; önizleme sunucusu yalnız `/ui/` ve taslağı sunar), kalite incelemesinin iki turunun bulguları ve Task 0.4–0.5 düzeltmeleri, 8766 portundaki bayat sürecin durumu. **Kullanıcı "devam" demeden Faz 1'e geçme.**

---

## Faz 1 — Ekran geçişleri

**Kabul:** sıralı çıkış → takas → giriş çalışır (toplam ≤ 300 ms; ölçüm gürültüsüyle ≤ 320 ms), 20 ardışık hızlı geçiş sonunda tek pane ve son hedef kazanır, hareketi azalt açıkken animasyon sınıfı eklenmez, başlık odağı ve sıfırlanan kaydırma korunur, gezinme tarama başlatmaz.

### Task 1.1: Sözleşme testleri (önce kırmızı)

**Dosyalar:** Değiştir: `tests/ui_contract.rs`

- [ ] **Adım 1: Yamayı uygula** — yeni yardımcı `js_function_body`, yeni test `view_transition_is_sequential_exit_swap_enter`, mevcut `switch_view_resets_scroll_and_focuses_heading` artık `swapToView` gövdesine bakar:

<!-- patch:F1-tests -->
**Yama `F1-tests`** — dosyalar: `tests/ui_contract.rs`. Kaydet: `.playwright-mcp/patches/F1-tests.patch`

```diff
--- a/tests/ui_contract.rs
+++ b/tests/ui_contract.rs
@@ -996,15 +996,14 @@
 /// başlık odaklanır (ekran okuyucu duyurusu).
 #[test]
 fn switch_view_resets_scroll_and_focuses_heading() {
-    let start = APP_JS.find("function switchView(").expect("switchView var");
-    let body = &APP_JS[start..start + 2500];
+    let body = js_function_body(APP_JS, "function swapToView(");
     assert!(
         body.contains("window.scrollTo("),
-        "switchView kaydırmayı sıfırlamalı"
+        "swapToView kaydırmayı sıfırlamalı"
     );
     assert!(
         body.contains("querySelector('h1')"),
-        "switchView hedef başlığa odaklanmalı"
+        "swapToView hedef başlığa odaklanmalı"
     );
 }

@@ -1134,5 +1133,112 @@
     assert!(
         tw.contains("\"ui/diskmap.js\""),
         "Tailwind içerik taraması diskmap.js'i kapsamalı"
+    );
+}
+
+// --- Hareket, düğme durumları ve Disk Haritası görselliği (plan 2026-10-17-hareket-buton-disk-haritasi) ---
+
+/// `signature` ile başlayan JS işlevinin gövdesi (`{` ... eşleşen `}`), parametre
+/// listesindeki süslü parantezler atlanır. Dize/şablon içinde dengesiz `{` taşıyan
+/// işlevlerde kullanma.
+fn js_function_body<'a>(source: &'a str, signature: &str) -> &'a str {
+    let start = source
+        .find(signature)
+        .unwrap_or_else(|| panic!("{signature} bulunamadı"));
+    let params = start
+        + source[start..]
+            .find('(')
+            .expect("işlev parametreleri olmalı");
+    let mut paren_depth = 0usize;
+    let mut open = None;
+    for (offset, character) in source[params..].char_indices() {
+        match character {
+            '(' => paren_depth += 1,
+            ')' => paren_depth -= 1,
+            '{' if paren_depth == 0 => {
+                open = Some(params + offset);
+                break;
+            }
+            _ => {}
+        }
+    }
+    let open = open.unwrap_or_else(|| panic!("{signature} gövdesi bulunamadı"));
+    let mut depth = 0usize;
+    for (offset, character) in source[open..].char_indices() {
+        match character {
+            '{' => depth += 1,
+            '}' => {
+                depth -= 1;
+                if depth == 0 {
+                    return &source[open..=open + offset];
+                }
+            }
+            _ => {}
+        }
+    }
+    panic!("{signature} gövdesi kapanmıyor");
+}
+
+/// Faz 1: ekran geçişi sıralı çıkış → takas → giriş; gezinme hiçbir koşulda tarama
+/// başlatmaz (AGENTS.md); toplam süre bütçesi 300 ms altında kalır.
+#[test]
+fn view_transition_is_sequential_exit_swap_enter() {
+    let switch_body = js_function_body(APP_JS, "function switchView(");
+    for needle in [
+        "exitingPane",
+        "pendingViewId",
+        "MacCareMotion.paneExit(",
+        "MacCareMotion.isReduceMotionActive()",
+        "immediate",
+    ] {
+        assert!(switch_body.contains(needle), "switchView {needle} içermeli");
+    }
+    let swap_body = js_function_body(APP_JS, "function swapToView(");
+    assert!(
+        swap_body.contains("MacCareMotion.motionScreenTransition("),
+        "takas giriş animasyonunu başlatmalı"
     );
+    let exit_body = js_function_body(APP_JS, "function paneExit(");
+    assert!(
+        exit_body.contains("_cachedReduceMotion"),
+        "reduce-motion çıkış animasyonunu atlar"
+    );
+    assert!(
+        exit_body.contains("setTimeout(resolve"),
+        "yedek zamanlayıcı: gezinme asla kilitlenmez"
+    );
+    assert!(
+        APP_JS.contains("switchView(initialHash, { immediate: true })"),
+        "ilk yükleme çıkış beklemeden takas eder"
+    );
+    for signature in [
+        "function updateNav(",
+        "function swapToView(",
+        "function switchView(",
+        "function paneExit(",
+    ] {
+        let body = js_function_body(APP_JS, signature);
+        for forbidden in ["invokeTauri", "runScanFlow", "startScan", "start_"] {
+            assert!(
+                !body.contains(forbidden),
+                "{signature} {forbidden} çağırmamalı: gezinme tarama başlatmaz"
+            );
+        }
+    }
+    // Bütçe: 50 ms çıkış + 200 ms giriş = 250 ms (hedef <= 300 ms).
+    let marker = "const PANE_EXIT_MS = ";
+    let at = APP_JS.find(marker).expect("PANE_EXIT_MS tanımlı olmalı") + marker.len();
+    let digits: String = APP_JS[at..]
+        .chars()
+        .take_while(|c| c.is_ascii_digit())
+        .collect();
+    let exit_ms: u32 = digits.parse().expect("PANE_EXIT_MS sayı olmalı");
+    assert!(exit_ms <= 60, "çıkış süresi 60 ms'yi geçmemeli: {exit_ms}");
+    assert!(
+        INDEX_HTML.contains("animation: viewSlideInSettle 200ms"),
+        "giriş animasyonu 200 ms"
+    );
+    // Hareketi azalt çift kilidi (işletim sistemi tercihi + body.reduce-motion) korunuyor.
+    assert!(INDEX_HTML.contains("@media (prefers-reduced-motion: reduce) {"));
+    assert!(INDEX_HTML.contains("body.reduce-motion *,"));
 }
```

- [ ] **Adım 2: Kırmızıyı gör**

```bash
rtk cargo test --test ui_contract
```

Beklenen: `switch_view_resets_scroll_and_focuses_heading` ve `view_transition_is_sequential_exit_swap_enter` **başarısız** (`function swapToView( bulunamadı` / `switchView` gövdesinde `exitingPane` yok); diğerleri geçer.

### Task 1.2: Sıralı ekran geçişi

**Dosyalar:** Değiştir: `ui/app.js` (`MacCareMotion.paneExit`, `updateNav`, `swapToView`, `switchView`, ilk yükleme), `ui/index.html` (giriş süresi 290 → 200 ms)

- [ ] **Adım 1: Yamayı uygula**

<!-- patch:F1-impl -->
**Yama `F1-impl`** — dosyalar: `ui/app.js`, `ui/index.html`. Kaydet: `.playwright-mcp/patches/F1-impl.patch`

```diff
--- a/ui/app.js
+++ b/ui/app.js
@@ -572,6 +572,25 @@
       setTimeout(() => targetPane.classList.remove('animate-view-settle'), 400);
     }

+    // (6b) EKRAN ÇIKIŞI: eski pane hızla solar (WAAPI). Promise HER durumda çözülür
+    // (animasyon olayı gelmezse yedek zamanlayıcı): gezinme asla kilitlenmez.
+    const PANE_EXIT_MS = 50;
+    function paneExit(pane) {
+      return new Promise((resolve) => {
+        if (!pane || _cachedReduceMotion || typeof pane.animate !== 'function') {
+          resolve();
+          return;
+        }
+        const animation = pane.animate(
+          [{ opacity: 1, transform: 'translateY(0)' }, { opacity: 0, transform: 'translateY(-4px)' }],
+          { duration: PANE_EXIT_MS, easing: 'ease-in', fill: 'forwards' }
+        );
+        animation.onfinish = () => resolve();
+        animation.oncancel = () => resolve();
+        setTimeout(resolve, PANE_EXIT_MS + 120);
+      });
+    }
+
     // (7) YENİLE: Gauge & Barların Dolumu
     function motionRefreshGauge(triggerButton, options = {}) {
       if (triggerButton && !_cachedReduceMotion) {
@@ -737,6 +756,7 @@
       motionSelectFolder,
       motionThemeChange,
       motionScreenTransition,
+      paneExit,
       motionRefreshGauge,
       motionOpenInFinder,
       motionError,
@@ -909,25 +929,23 @@
   }

   /**
-   * Switch active view by view ID
-   * @param {string} viewId e.g. 'genel-bakis', 'hizli-temizlik'
+   * Ekran geçişi (K4-A): sıralı çıkış → takas → giriş. Çıkış sürerken eski pane hâlâ
+   * TEK görünür pane'dir (`.view-pane:not(.hidden)` sinyaline güvenen yerler yanılmaz);
+   * takas tek hamlede olur. Hızlı tıklamada son hedef kazanır. Gezinme tarama başlatmaz.
    */
-  function switchView(viewId) {
-    if (!viewId) return;
+  let exitingPane = false;
+  let pendingViewId = null;

-    // Update Nav Links
+  function updateNav(viewId) {
     navItems.forEach((link) => {
-      const targetView = link.getAttribute('data-view');
-      if (targetView === viewId) {
-        link.classList.remove(...INACTIVE_NAV_CLASSES);
-        link.classList.add(...ACTIVE_NAV_CLASSES);
-      } else {
-        link.classList.remove(...ACTIVE_NAV_CLASSES);
-        link.classList.add(...INACTIVE_NAV_CLASSES);
-      }
+      const isTarget = link.getAttribute('data-view') === viewId;
+      link.classList.remove(...(isTarget ? INACTIVE_NAV_CLASSES : ACTIVE_NAV_CLASSES));
+      link.classList.add(...(isTarget ? ACTIVE_NAV_CLASSES : INACTIVE_NAV_CLASSES));
     });
+  }

-    // Update View Panes
+  /** Görünür pane'i değiştirir: hidden/flex, giriş animasyonu, adres, kaydırma, odak, başlık. */
+  function swapToView(viewId) {
     let targetPaneFound = false;
     viewPanes.forEach((pane) => {
       if (pane.id === `view-${viewId}`) {
@@ -941,21 +959,49 @@
         pane.classList.remove('flex');
       }
     });
+    if (!targetPaneFound) return;
+    window.location.hash = viewId;
+    // L2: önceki ekranın kaydırma konumu taşınmasın; başlık ekran okuyucuya duyurulsun.
+    window.scrollTo({ top: 0, left: 0, behavior: 'auto' });
+    const pane = document.getElementById(`view-${viewId}`);
+    const heading = pane ? pane.querySelector('h1') : null;
+    if (heading) {
+      if (!heading.hasAttribute('tabindex')) heading.setAttribute('tabindex', '-1');
+      heading.focus({ preventScroll: true });
+    }
+    const headerTitle = document.getElementById('headerViewTitle');
+    const navLabel = document.querySelector(`.nav-item[data-view="${viewId}"] span:last-child`);
+    if (headerTitle && navLabel) headerTitle.textContent = navLabel.textContent;
+  }

-    if (targetPaneFound) {
-      window.location.hash = viewId;
-      // L2: önceki ekranın kaydırma konumu taşınmasın; başlık ekran okuyucuya duyurulsun.
-      window.scrollTo({ top: 0, left: 0, behavior: 'auto' });
-      const pane = document.getElementById(`view-${viewId}`);
-      const heading = pane ? pane.querySelector('h1') : null;
-      if (heading) {
-        if (!heading.hasAttribute('tabindex')) heading.setAttribute('tabindex', '-1');
-        heading.focus({ preventScroll: true });
-      }
-      const headerTitle = document.getElementById('headerViewTitle');
-      const navLabel = document.querySelector(`.nav-item[data-view="${viewId}"] span:last-child`);
-      if (headerTitle && navLabel) headerTitle.textContent = navLabel.textContent;
+  /**
+   * Switch active view by view ID
+   * @param {string} viewId e.g. 'genel-bakis', 'hizli-temizlik'
+   * @param {{immediate?: boolean}} [options] immediate: çıkış animasyonsuz doğrudan takas (ilk yükleme)
+   */
+  function switchView(viewId, { immediate = false } = {}) {
+    const target = viewId ? document.getElementById(`view-${viewId}`) : null;
+    if (!target) return;
+    updateNav(viewId); // tıklama hissi: kenar çubuğu ANINDA son hedefi gösterir
+    if (exitingPane) {
+      pendingViewId = viewId; // çıkış sürüyor: son hedef kazanır
+      return;
     }
+    const from = document.querySelector('.view-pane:not(.hidden)');
+    if (!immediate && from === target) return; // aynı ekran: animasyon yeniden oynamaz
+    if (immediate || !from || MacCareMotion.isReduceMotionActive()) {
+      swapToView(viewId);
+      return;
+    }
+    exitingPane = true;
+    MacCareMotion.paneExit(from).then(() => {
+      exitingPane = false;
+      const next = pendingViewId || viewId;
+      pendingViewId = null;
+      swapToView(next);
+      // fill:forwards izi, eski pane yeniden görününce kalmasın
+      if (typeof from.getAnimations === 'function') from.getAnimations().forEach((animation) => animation.cancel());
+    });
   }

   // Bind Click Handlers to Navigation
@@ -969,8 +1015,9 @@

   // Handle Initial Route via Hash or Default to 'genel-bakis'
   window.addEventListener('DOMContentLoaded', () => {
-    const initialHash = window.location.hash.replace('#', '') || 'genel-bakis';
-    switchView(initialHash);
+    const requestedView = window.location.hash.replace('#', '');
+    const initialHash = document.getElementById(`view-${requestedView}`) ? requestedView : 'genel-bakis';
+    switchView(initialHash, { immediate: true });

     // Motion engine sync: body.reduce-motion kilidi + maskot boş durum salınımı
     setCachedReduceMotion(cachedReduceMotion);
--- a/ui/index.html
+++ b/ui/index.html
@@ -404,6 +404,6 @@
       100% { opacity: 1; transform: translateY(0) scale(1); }
     }
     .animate-view-settle {
-      animation: viewSlideInSettle 290ms var(--ease-spring) forwards;
+      animation: viewSlideInSettle 200ms var(--ease-spring) forwards;
       will-change: transform, opacity;
     }
```

Bütünlük — uygulamadan sonra `shasum -a 256 ui/app.js ui/index.html tests/ui_contract.rs` şunu vermeli:

```text
b32db2596e0a19cb183e6fba482df1ce8ab0119691786a7b6d749a9e461ff4b9  ui/app.js
27f5c026557b6cba93f56e8386ab9e77276c039b2d090c6dbc2ce21bc1d81fbb  ui/index.html
86ed5b4e5cdb74dc56e240d109e369d233f0bce2537d9d1d079c3011aa326145  tests/ui_contract.rs
```

- [ ] **Adım 2: Yeşili gör**

```bash
rtk cargo test --test ui_contract
node --check ui/app.js
```

Beklenen: ui_contract 33 test geçer; `node --check` sessiz.

- [ ] **Adım 3: Tarayıcı doğrulaması** — betiği `.playwright-mcp/v1.js` olarak kaydet ve çalıştır:

`.playwright-mcp/v1.js`:

```js
async (page) => {
  const BASE = 'http://127.0.0.1:8766'; // önizleme sunucusu, ör. http://127.0.0.1:8766
  const out = {};
  const open = async (hash) => {
    await page.goto(`${BASE}/ui/index.html?v=${Date.now()}#${hash}`, { waitUntil: 'load' });
    await page.waitForTimeout(500);
  };
  const visiblePanes = () => Array.from(document.querySelectorAll('.view-pane:not(.hidden)')).map((p) => p.id);
  await page.setViewportSize({ width: 1280, height: 800 });
  await open('genel-bakis');

  // 1) Tek geçiş: takas süresi, toplam süre (çıkış + giriş), tek görünür pane, adres, başlık, kaydırma, odak
  out.single = await page.evaluate(async () => {
    const t0 = performance.now();
    document.querySelector('.nav-item[data-view="hizli-temizlik"]').click();
    const pane = document.getElementById('view-hizli-temizlik');
    while (pane.classList.contains('hidden')) await new Promise((r) => requestAnimationFrame(r));
    const swapMs = performance.now() - t0;
    await Promise.all(pane.getAnimations().map((a) => a.finished.catch(() => {})));
    return {
      swapMs: Math.round(swapMs),
      totalMs: Math.round(performance.now() - t0),
      visible: Array.from(document.querySelectorAll('.view-pane:not(.hidden)')).map((p) => p.id),
      hash: location.hash,
      title: document.getElementById('headerViewTitle').textContent,
      scrollY: window.scrollY,
      focus: document.activeElement.tagName,
    };
  });

  // 2) 20 ardışık hızlı geçiş: sonunda tek pane; kenar çubuğu ve adres son hedefi gösterir
  out.rapid = await page.evaluate(async () => {
    const views = ['genel-bakis', 'disk-haritasi', 'uygulamalar', 'ayarlar', 'istatistikler'];
    for (let i = 0; i < 20; i += 1) {
      document.querySelector(`.nav-item[data-view="${views[i % views.length]}"]`).click();
      await new Promise((r) => setTimeout(r, 12));
    }
    await new Promise((r) => setTimeout(r, 700));
    return {
      visible: Array.from(document.querySelectorAll('.view-pane:not(.hidden)')).map((p) => p.id),
      activeNav: Array.from(document.querySelectorAll('.nav-item')).filter((n) => n.classList.contains('bg-primary-container')).map((n) => n.dataset.view),
      hash: location.hash,
    };
  });

  // 3) Aynı ekrana tıklama animasyonu yeniden oynatmaz
  out.sameView = await page.evaluate(async () => {
    const pane = document.getElementById('view-istatistikler');
    document.querySelector('.nav-item[data-view="istatistikler"]').click();
    await new Promise((r) => setTimeout(r, 30));
    return { animating: pane.getAnimations().length > 0, settleClass: pane.className.includes('animate-view-settle') };
  });

  // 4) Hareketi azalt: çıkış beklenmez, giriş sınıfı eklenmez
  await page.emulateMedia({ reducedMotion: 'reduce' });
  await open('genel-bakis');
  out.reduced = await page.evaluate(async () => {
    const t0 = performance.now();
    document.querySelector('.nav-item[data-view="ayarlar"]').click();
    const pane = document.getElementById('view-ayarlar');
    while (pane.classList.contains('hidden')) await new Promise((r) => requestAnimationFrame(r));
    return { swapMs: Math.round(performance.now() - t0), settleClass: pane.className.includes('animate-view-settle') };
  });
  await page.emulateMedia({ reducedMotion: 'no-preference' });

  // 5) İlk yükleme (hash): çıkış beklemeden doğrudan takas; geçersiz adres varsayılana düşer
  await open('ayarlar');
  out.initialHash = await page.evaluate(visiblePanes);
  await open('yok-boyle-bir-ekran');
  out.badHash = await page.evaluate(visiblePanes);

  const checks = {
    singleSwap: out.single.visible.join() === 'view-hizli-temizlik' && out.single.hash === '#hizli-temizlik',
    singleChrome: out.single.title === 'Hızlı Temizlik' && out.single.scrollY === 0 && out.single.focus === 'H1',
    swapFast: out.single.swapMs <= 150,
    totalWithinBudget: out.single.totalMs <= 320, // hedef 300 ms + ölçüm gürültüsü payı
    rapidLastWins: out.rapid.visible.join() === 'view-istatistikler' && out.rapid.activeNav.join() === 'istatistikler' && out.rapid.hash === '#istatistikler',
    sameViewNoReplay: !out.sameView.animating && !out.sameView.settleClass,
    reducedImmediate: out.reduced.swapMs < 60 && !out.reduced.settleClass,
    initialHashDirect: out.initialHash.join() === 'view-ayarlar',
    badHashFallsBack: out.badHash.join() === 'view-genel-bakis',
  };
  return { allPassed: Object.values(checks).every(Boolean), failed: Object.entries(checks).filter(([, ok]) => !ok).map(([name]) => name), checks, details: out };
}
```

Beklenen: `allPassed: true`. Tipik ölçüm: `single.swapMs` ≈ 70–90, `single.totalMs` ≈ 265–295 (bütçe ≤ 300 ms; kontrol 320 ms'ye kadar tolerans verir).

- [ ] **Adım 4: Kapılar** — Bölüm 0.3'teki komutların hepsi. Beklenen toplam: `595 passed (29 suites)`.

- [ ] **Adım 5: Commit**

```bash
/usr/bin/git add tests/ui_contract.rs ui/app.js ui/index.html
/usr/bin/git commit -m "feat(ui): sequential screen transition with pane exit" -m "Co-Authored-By: Claude Sonnet 5.5 <noreply@anthropic.com>"
```

### Task 1.3: Hareket sistemi belgesi

**Dosyalar:** Değiştir: `notes/motion/motion-system.md` (§2 #6, §3 giriş süresi, yeni §7.1)

- [ ] **Adım 1: Yamayı uygula**

<!-- patch:F1-docs -->
**Yama `F1-docs`** — dosyalar: `notes/motion/motion-system.md`. Kaydet: `.playwright-mcp/patches/F1-docs.patch`

```diff
--- a/notes/motion/motion-system.md
+++ b/notes/motion/motion-system.md
@@ -29,7 +29,7 @@
 | **3** | **Temizlik** | `qcCleanBtn`, `dupCleanBtn`, `photosCleanBtn`, `browserCleanBtn` onayından sonra | Temizlenen liste kartları ve Çöp Kutusu ikonu (`#trashCard`, `#trashOpenBtn`) | Seçili dosya/kategori kartları küçülerek ve dönerek çöp kutusu ikonuna doğru kavisli uçar; çöp kutusu hafifçe yutma refleksi yapar; temizlik butonu yeşil/turkuaz "Temizlendi ✓" rozetine dönüşür. | `animate-card-fly`, `animate-trash-swallow`, `animate-btn-success`, `cardFlyToTrash` | `applyOperationMotion('clean', cleanBtn, { cardSelector: '.selected-clean-card', trashTarget: '#trashCard' })` | Kartlar uçar yerine anında DOM'dan kaybolur; buton anında "Temizlendi ✓" olur. | Buton başarı durumu `#7CF6EC` zemin ve `#141C29` yazı ile yüksek kontrast verir. |
 | **4** | **Klasör Seçme** | `dupSelectFolderBtn`, klasör önayar çipleri (`dupPresetDownloads`, `dupPresetDocuments` vb.) | Tıklanan çip veya Finder buton container | Neo-brutalist basma ve yaylanma (`micro-press`), kart kenarında 2px mürekkep halka atımı ve köşede `[SEÇİLDİ]` pulunun belirmesi. | `animate-chip-select`, `animate-pul-pop`, `chipSelectSpring` | `applyOperationMotion('select_folder', clickedChip, { label: '~/Downloads' })` | Anında aktif sınıfı eklenir, yaylanma/ölçekleme yapılmaz. | Çip aktif zemini `#FF8A8A` / `#3A2E2A` ve beyaz/fildişi kontur. |
 | **5** | **Tema Değişimi** | `themeLight`, `themeDark`, `themeSystem` radyo seçimleri | `document.documentElement` (`html.dark`) | Ekran genelinde tüm renklerin, arka planların ve ofset gölgelerin 320ms akıcı morfolojik yumuşak geçişi (`theme-transitioning`). | `.theme-transitioning`, `themeSmoothTransition` | `applyOperationMotion('theme_change', document.documentElement, { mode: 'Koyu' })` | Anında koyu/açık sınıfları değişir; geçiş süresi 0ms. | Renk değişkenleri anında dark token'lara kilitlenir. |
-| **6** | **Ekran Geçişi** | Kenar çubuğu nav bağlantıları (`[data-view]`) | `#view-${viewId}` (`.view-pane`) | Yeni ekran aşağıdan 16px yukarı kayarak ve hafifçe yaylanarak yerine oturur (`Slide & Settle`). Mekanik kart indeksleme hissi verir. | `animate-view-settle`, `viewSlideInSettle` | `applyOperationMotion('screen_transition', targetPane, { direction: 'forward' })` | Ekran anında görünür (`hidden` sınıfı kalkar, kayma yok). | Koyu zemin `#1B212C` üzerinde yırtılma veya titreme olmadan oturur. |
+| **6** | **Ekran Geçişi** | Kenar çubuğu nav bağlantıları (`[data-view]`) | `#view-${viewId}` (`.view-pane`) | Önce eski ekran 50 ms içinde solar (`paneExit`: opacity 1→0, translateY 0→-4px), ardından yeni ekran aşağıdan 16px yukarı kayarak ve hafifçe yaylanarak 200 ms'de yerine oturur (`Slide & Settle`). Sıralı çıkış → takas → giriş; hızlı tıklamada son hedef kazanır; toplam ≤ 300 ms. | `animate-view-settle`, `viewSlideInSettle` | `switchView(viewId)` → `paneExit(eskiPane)` → `swapToView` → `applyOperationMotion('screen_transition', targetPane)`; `direction` seçeneği uygulanmadı (yön-farkındalığı kapsam dışı) | Çıkış ve giriş animasyonu atlanır: ekran anında görünür (`hidden` sınıfı kalkar, kayma yok). | Koyu zemin `#1B212C` üzerinde yırtılma veya titreme olmadan oturur. |
 | **7** | **Yenile (Gauge)** | `sysMonitorRefreshBtn`, istatistik yenile butonu | `#sysCpuBar`, `#sysRamBar`, `#sysSsdBar`, `#thermalBar`, sayaçlar | Yenile ikonu mekanik 360° döner; ibre ve bar göstergeleri 0'dan hedefe yaylanarak dolar; bar üzerinde neon parlama çizgisi kayar. | `animate-gauge-fill`, `animate-gauge-shimmer`, `gaugeFillElastic` | `applyOperationMotion('refresh_gauge', refreshBtn, { gauges: ['sysCpuBar', 'sysRamBar', 'sysSsdBar'] })` | Barlar doğrudan hedef yüzdesine uzanır; parıltı ve döngü kalkar. | Bar arka planı `#232B39`, dolguları parlak neon korall/turkuaz. |
 | **8** | **Finder'da Aç** | `trashOpenBtn`, `dupShowInFinder` butonları | Tıklanan buton veya dosya satırı | Buton merkezinden dışa doğru genişleyen çift retro mürekkep halkası (finder radar ping); buton "Açıldı ✓" durumuna sıçrar. | `animate-finder-launch`, `finderRingExpand` | `applyOperationMotion('open_in_finder', openBtn, { path: '~/.Trash' })` | Buton metni doğrudan güncellenir; halka dalgası oluşmaz. | Dalga halkası `rgba(242, 237, 227, 0.35)` ile görünür kalır. |
 | **9** | **Hata (Sarsıntı)** | IPC hatası, yetkisiz erişim, boş seçim uyarısı | Hatalı buton ve hemen altına açılan satır içi uyarı bandı | Buton şiddetli mekanik sarsıntı yapar (`animate-shake`); altına 2px mürekkep konturlu ve ofset gölgeli **Satır İçi Uyarı Bandı** akordeon gibi açılır (Toast YOK). | `animate-shake`, `animate-inline-alert`, `inlineAlertDrop` | `applyOperationMotion('error', triggerBtn, { message: 'Önce bir hedef seçin', autoDismissMs: 4000 })` | Sarsıntı iptal; uyarı bandı animasyonsuz anında açılır. | Uyarı bandı zemin `#5C2A2A`, yazı `#FFB4AB`, kontur `#FFB4AB`. |
@@ -323,7 +323,7 @@
 }

 .animate-view-settle {
-  animation: viewSlideInSettle 290ms var(--ease-spring) forwards;
+  animation: viewSlideInSettle 200ms var(--ease-spring) forwards;
   will-change: transform, opacity;
 }

@@ -1201,3 +1201,17 @@
 - [x] **Erişilebilirlik & Reduced Motion:** `cachedReduceMotion` ve `@media (prefers-reduced-motion: reduce)` altında animasyonlar anında son kareye geçer, sonsuz döngüler durdurulur.
 - [x] **Dark Mod (`maccare-dark`):** `#1B212C` koyu zemin ve `#F2EDE3` açık mürekkep konturları ile tüm elemanlar eksiksiz görsel kontrasta sahiptir.
 - [x] **Dokunulmazlık:** `ui/` dizinindeki hiçbir dosya düzenlenmemiş, repo temizliği ve branch kuralları muhafaza edilmiştir.
+
+---
+
+## 7. 2026-10-17 Eklentileri: Ekran Çıkışı, Düğme Durumları, Sonuç Yanıtı, Disk Haritası
+
+Bu bölüm, yukarıdaki §2–§4 kod kopyalarının ardından eklenen davranışların **gerçek kaynağını** (`ui/index.html` içindeki adlandırılmış CSS blokları ve `ui/app.js` / `ui/diskmap.js` işlevleri) özetler; kod kopyası tutmaz. Tasarım belgesi: `docs/superpowers/specs/2026-10-17-hareket-buton-disk-haritasi-design.md`.
+
+### 7.1 Ekran geçişi (§2 #6)
+
+- Sıra: `updateNav` (kenar çubuğu ANINDA son hedefi gösterir) → `MacCareMotion.paneExit(eskiPane)` (50 ms, WAAPI) → `swapToView` (hidden/flex, adres, kaydırma 0, h1 odağı, header başlığı) → `motionScreenTransition` (giriş, 200 ms `viewSlideInSettle`).
+- Çıkış sürerken eski pane hâlâ **tek** görünür pane'dir (`.view-pane:not(.hidden)` sinyaline güvenen yerler yanılmaz); takas tek hamlede olur. Hızlı tıklamada son hedef kazanır (`exitingPane`, `pendingViewId`); aynı ekrana tıklama animasyonu yeniden oynatmaz; ilk yükleme `{ immediate: true }` ile çıkışsızdır.
+- Hareketi azalt: çıkış ve giriş animasyonu atlanır (`isReduceMotionActive`). Gezinme hiçbir IPC/tarama çağırmaz (`tests/ui_contract.rs` doğrular).
+- `direction` seçeneği **uygulanmadı**: yön-farkındalığı kapsam dışıdır; §2 #6'daki JS çağrısında yer alan ibare tarihseldir.
+- Ölçüm (Chromium, 1280×800): takas ≈ 70–80 ms, toplam ≈ 270–290 ms (bütçe ≤ 300 ms).
```

- [ ] **Adım 2: Commit**

```bash
/usr/bin/git add notes/motion/motion-system.md
/usr/bin/git commit -m "docs(motion): document sequential screen transition" -m "Co-Authored-By: Claude Sonnet 5.5 <noreply@anthropic.com>"
```

### Task 1.4: Faz 1 inceleme düzeltmeleri (F1b)

Faz 1'in spec uyum incelemesi (bkz. "SDD kararları") üç gerçek kusur buldu; üçü de tarayıcıda yeniden üretildi (`v1b` kırmızı): (1) kayıtlı uygulama tercihi (`reduceMotion: false`) işletim sisteminin "hareketi azalt" ayarını eziyor, yeni WAAPI çıkışı yine oynuyor; (2) `animate()` fırlatırsa `exitingPane` true kalıyor ve gezinme kalıcı kilitleniyor; (3) `swapToView`'in kendi adres yazımının `hashchange` yankısı çıkış sürerken kullanıcının son tıklamasını eziyor. Bu görev Faz 1 ilk kez uygulanıp incelendikten sonra eklendi; Faz 1'i sıfırdan yürüten Task 1.3'ten hemen sonra uygular.

**Dosyalar:** Değiştir: `tests/ui_contract.rs` (+2 test), `ui/app.js` (`MacCareMotion.osReducesMotion` ve `setReduceMotion`, `paneExit`, `swapToView`, `hashchange` dinleyicisi), `notes/motion/motion-system.md` (§2 #6, §7.1)

- [ ] **Adım 1: Testleri uygula (önce kırmızı)**

<!-- patch:F1b-tests -->
**Yama `F1b-tests`** — dosyalar: `tests/ui_contract.rs`. Kaydet: `.playwright-mcp/patches/F1b-tests.patch`

```diff
--- a/tests/ui_contract.rs
+++ b/tests/ui_contract.rs
@@ -1179,6 +1179,49 @@
     panic!("{signature} gövdesi kapanmıyor");
 }

+/// Faz 1 incelemesi: JS ile sürülen animasyonlar `@media`'ya bakmaz. Etkin bayrak uygulama
+/// tercihi YA DA işletim sistemi tercihi olmalı; kayıtlı tercih işletim sistemini ezmemeli.
+#[test]
+fn reduce_motion_flag_honors_os_preference() {
+    let os = js_function_body(APP_JS, "function osReducesMotion(");
+    assert!(
+        os.contains("prefers-reduced-motion: reduce"),
+        "işletim sistemi tercihi matchMedia ile okunmalı"
+    );
+    let setter = js_function_body(APP_JS, "function setReduceMotion(");
+    assert!(
+        setter.contains("osReducesMotion()"),
+        "setReduceMotion işletim sistemi tercihini de içermeli"
+    );
+}
+
+/// Faz 1 incelemesi: çıkış animasyonu başlatılamazsa gezinme kilitlenmez; takasın kendi adres
+/// yazımının `hashchange` yankısı çıkış sürerken kullanıcının son tıklamasını ezmez.
+#[test]
+fn view_transition_cannot_lock_or_misroute() {
+    let exit_body = js_function_body(APP_JS, "function paneExit(");
+    assert!(
+        exit_body.contains("try {") && exit_body.contains("catch"),
+        "paneExit animate() fırlatırsa da çözülmeli"
+    );
+    let swap_body = js_function_body(APP_JS, "function swapToView(");
+    assert!(
+        swap_body.contains("shownViewId = viewId"),
+        "takas gösterilen ekranı kaydetmeli"
+    );
+    let listener: String = APP_JS
+        .split("window.addEventListener('hashchange'")
+        .nth(1)
+        .expect("hashchange dinleyicisi olmalı")
+        .chars()
+        .take(400)
+        .collect();
+    assert!(
+        listener.contains("hash !== shownViewId"),
+        "hashchange yankısı (gösterilen ekran) yok sayılmalı"
+    );
+}
+
 /// Faz 1: ekran geçişi sıralı çıkış → takas → giriş; gezinme hiçbir koşulda tarama
 /// başlatmaz (AGENTS.md); toplam süre bütçesi 300 ms altında kalır.
 #[test]
```

```bash
rtk cargo test --test ui_contract
```

Beklenen: `reduce_motion_flag_honors_os_preference` (`function osReducesMotion( bulunamadı`) ve `view_transition_cannot_lock_or_misroute` **başarısız**; diğer 33 test geçer.

- [ ] **Adım 2: Tarayıcıda kırmızıyı gör** (önizleme sunucusu çalışırken; `ui/app.js` hâlâ Faz 1 hâlinde). Betiği `.playwright-mcp/v1b.js` olarak kaydet ve çalıştır (her senaryo kendi sayfasında koşar, ortak sayfaya `addInitScript`/`emulateMedia` sızmaz):

`.playwright-mcp/v1b.js`:

```js
async (page) => {
  const BASE = 'http://127.0.0.1:8766'; // önizleme sunucusu, ör. http://127.0.0.1:8766
  const out = {};
  const context = page.context();
  const stubSource = await (await page.request.get(`${BASE}/tools/ui-preview-stub.js`)).text();
  // Her senaryo kendi sayfasında çalışır: addInitScript ve emulateMedia ortak sayfaya sızmaz
  const open = async (hash, setup) => {
    const tab = await context.newPage();
    await tab.setViewportSize({ width: 1280, height: 800 });
    if (setup) await setup(tab);
    await tab.goto(`${BASE}/ui/index.html?v=${Date.now()}#${hash}`, { waitUntil: 'load' });
    await tab.waitForTimeout(700);
    return tab;
  };
  const tabs = [];
  try {
    // 1) Çıkış gerçekten oynar: takas alt sınırı (senkron takas bu denetimi kırar)
    const exitTab = await open('genel-bakis');
    tabs.push(exitTab);
    out.exit = await exitTab.evaluate(async () => {
      const t0 = performance.now();
      document.querySelector('.nav-item[data-view="hizli-temizlik"]').click();
      const pane = document.getElementById('view-hizli-temizlik');
      while (pane.classList.contains('hidden')) await new Promise((r) => requestAnimationFrame(r));
      return { swapMs: Math.round(performance.now() - t0) };
    });

    // 2) Takasın kendi adres yazımının hashchange yankısı son tıklamayı ezmez:
    //    takas biter bitmez (mikro görevde, hashchange olayından önce) başka bir ekrana tıkla
    const raceTab = await open('genel-bakis');
    tabs.push(raceTab);
    out.hashRace = await raceTab.evaluate(async () => {
      const paneB = document.getElementById('view-uygulamalar');
      const observer = new MutationObserver(() => {
        if (paneB.classList.contains('hidden')) return;
        observer.disconnect();
        document.querySelector('.nav-item[data-view="ayarlar"]').click();
      });
      observer.observe(paneB, { attributes: true, attributeFilter: ['class'] });
      document.querySelector('.nav-item[data-view="uygulamalar"]').click();
      await new Promise((r) => setTimeout(r, 700));
      return {
        visible: Array.from(document.querySelectorAll('.view-pane:not(.hidden)')).map((p) => p.id),
        activeNav: Array.from(document.querySelectorAll('.nav-item')).filter((n) => n.classList.contains('bg-primary-container')).map((n) => n.dataset.view),
        hash: location.hash,
      };
    });

    // 3) Çıkış animasyonu başlatılamazsa gezinme kilitlenmez (animate fırlatır)
    const lockTab = await open('genel-bakis');
    tabs.push(lockTab);
    out.exitFailure = await lockTab.evaluate(async () => {
      const visible = () => Array.from(document.querySelectorAll('.view-pane:not(.hidden)')).map((p) => p.id);
      document.querySelector('.view-pane:not(.hidden)').animate = () => { throw new Error('animate başlatılamadı'); };
      document.querySelector('.nav-item[data-view="ayarlar"]').click();
      await new Promise((r) => setTimeout(r, 400));
      const first = visible();
      document.querySelector('.nav-item[data-view="istatistikler"]').click();
      await new Promise((r) => setTimeout(r, 400));
      return { first, second: visible() };
    });

    // 4) İşletim sistemi "hareketi azalt" açıkken kayıtlı uygulama tercihi (false) onu ezmez
    const reducedTab = await open('genel-bakis', async (tab) => {
      await tab.emulateMedia({ reducedMotion: 'reduce' });
      await tab.addInitScript(stubSource);
      await tab.addInitScript(() => {
        const core = window.__TAURI__.core;
        const invoke = core.invoke;
        core.invoke = (command, args) => (command === 'get_preferences' ? Promise.resolve({ reduceMotion: false }) : invoke(command, args));
      });
    });
    tabs.push(reducedTab);
    out.reduced = await reducedTab.evaluate(async () => {
      const t0 = performance.now();
      document.querySelector('.nav-item[data-view="ayarlar"]').click();
      const pane = document.getElementById('view-ayarlar');
      while (pane.classList.contains('hidden')) await new Promise((r) => requestAnimationFrame(r));
      return {
        swapMs: Math.round(performance.now() - t0),
        settleClass: pane.className.includes('animate-view-settle'),
        bodyLock: document.body.classList.contains('reduce-motion'),
      };
    });
  } finally {
    await Promise.all(tabs.map((tab) => tab.close()));
  }

  const checks = {
    exitPlays: out.exit.swapMs >= 40,
    hashRaceLastWins: out.hashRace.visible.join() === 'view-ayarlar' && out.hashRace.activeNav.join() === 'ayarlar' && out.hashRace.hash === '#ayarlar',
    exitFailureDoesNotLock: out.exitFailure.first.join() === 'view-ayarlar' && out.exitFailure.second.join() === 'view-istatistikler',
    reducedWithSavedPref: out.reduced.swapMs < 60 && !out.reduced.settleClass && out.reduced.bodyLock,
  };
  return { allPassed: Object.values(checks).every(Boolean), failed: Object.entries(checks).filter(([, ok]) => !ok).map(([name]) => name), checks, details: out };
}
```

Beklenen (düzeltmeden önce): `allPassed: false`, `failed` = `["hashRaceLastWins","exitFailureDoesNotLock","reducedWithSavedPref"]`; `exitPlays` geçer (takas ≈ 70 ms). Tipik ayrıntı: `hashRace.visible` = `view-uygulamalar` (son tıklama `ayarlar` ezildi), `exitFailure` iki adımda da `view-genel-bakis` (kilit), `reduced` = `{ swapMs: 45, settleClass: true, bodyLock: false }`.

- [ ] **Adım 3: Düzeltmeyi uygula**

<!-- patch:F1b-impl -->
**Yama `F1b-impl`** — dosyalar: `ui/app.js`. Kaydet: `.playwright-mcp/patches/F1b-impl.patch`

```diff
--- a/ui/app.js
+++ b/ui/app.js
@@ -309,12 +309,18 @@
    * buton durum dönüşümü, damga efekti, kart uçuşu. Toast ÜRETİMEZ.
    * ======================================================================== */
   const MacCareMotion = (function () {
-    let _cachedReduceMotion = typeof window !== 'undefined'
-      && window.matchMedia
-      && window.matchMedia('(prefers-reduced-motion: reduce)').matches;
+    // Çift kilit: uygulama tercihi YA DA işletim sistemi tercihi. JS ile sürülen animasyonlar CSS
+    // @media'ya bakmaz; kayıtlı uygulama tercihi işletim sistemi ayarını ezmemeli.
+    function osReducesMotion() {
+      return typeof window !== 'undefined'
+        && !!window.matchMedia
+        && window.matchMedia('(prefers-reduced-motion: reduce)').matches;
+    }
+
+    let _cachedReduceMotion = osReducesMotion();

     function setReduceMotion(enabled) {
-      _cachedReduceMotion = !!enabled;
+      _cachedReduceMotion = !!enabled || osReducesMotion();
       if (typeof document !== 'undefined' && document.body) {
         document.body.classList.toggle('reduce-motion', _cachedReduceMotion);
       }
@@ -573,7 +579,7 @@
     }

     // (6b) EKRAN ÇIKIŞI: eski pane hızla solar (WAAPI). Promise HER durumda çözülür
-    // (animasyon olayı gelmezse yedek zamanlayıcı): gezinme asla kilitlenmez.
+    // (animasyon olayı gelmezse yedek zamanlayıcı, animate() fırlatırsa catch): gezinme asla kilitlenmez.
     const PANE_EXIT_MS = 50;
     function paneExit(pane) {
       return new Promise((resolve) => {
@@ -581,13 +587,17 @@
           resolve();
           return;
         }
-        const animation = pane.animate(
-          [{ opacity: 1, transform: 'translateY(0)' }, { opacity: 0, transform: 'translateY(-4px)' }],
-          { duration: PANE_EXIT_MS, easing: 'ease-in', fill: 'forwards' }
-        );
-        animation.onfinish = () => resolve();
-        animation.oncancel = () => resolve();
-        setTimeout(resolve, PANE_EXIT_MS + 120);
+        try {
+          const animation = pane.animate(
+            [{ opacity: 1, transform: 'translateY(0)' }, { opacity: 0, transform: 'translateY(-4px)' }],
+            { duration: PANE_EXIT_MS, easing: 'ease-in', fill: 'forwards' }
+          );
+          animation.onfinish = () => resolve();
+          animation.oncancel = () => resolve();
+          setTimeout(resolve, PANE_EXIT_MS + 120);
+        } catch (error) {
+          resolve(); // animasyon başlatılamadı: beklemeden takas
+        }
       });
     }

@@ -935,6 +945,7 @@
    */
   let exitingPane = false;
   let pendingViewId = null;
+  let shownViewId = null; // son takas edilen ekran: kendi adres yazımımızın hashchange yankısını ayırt eder

   function updateNav(viewId) {
     navItems.forEach((link) => {
@@ -960,6 +971,7 @@
       }
     });
     if (!targetPaneFound) return;
+    shownViewId = viewId;
     window.location.hash = viewId;
     // L2: önceki ekranın kaydırma konumu taşınmasın; başlık ekran okuyucuya duyurulsun.
     window.scrollTo({ top: 0, left: 0, behavior: 'auto' });
@@ -1054,7 +1066,9 @@

   window.addEventListener('hashchange', () => {
     const hash = window.location.hash.replace('#', '');
-    if (hash) {
+    // swapToView'in kendi adres yazımının yankısı (hash === shownViewId) yok sayılır: çıkış
+    // sürerken gelen bayat yankı, kullanıcının son tıklamasını ezmesin.
+    if (hash && hash !== shownViewId) {
       switchView(hash);
     }
   });
```

Bütünlük — uygulamadan sonra `shasum -a 256 ui/app.js tests/ui_contract.rs` şunu vermeli:

```text
d00ef981354440547c2d9613567294c4f400d2525d9b210901591cd75fd78f27  ui/app.js
343c1c85e318c4e72bf4f3ede63713b2c09803a9b7b60fc1661facfe416d9394  tests/ui_contract.rs
```

- [ ] **Adım 4: Yeşili gör**

```bash
rtk cargo test --test ui_contract
node --check ui/app.js
```

Beklenen: ui_contract 35 test geçer; `node --check` sessiz.

- [ ] **Adım 5: Tarayıcıda yeşil:** `.playwright-mcp/v1b.js` dosyasını yeniden çalıştır. Beklenen: `allPassed: true` (tipik: `exit.swapMs` ≈ 65–75, `hashRace.visible` = `view-ayarlar`, `exitFailure` = `{ first: view-ayarlar, second: view-istatistikler }`, `reduced` = `{ swapMs: 2–8, settleClass: false, bodyLock: true }`). Ardından `.playwright-mcp/v1.js` hâlâ `allPassed: true` vermeli (gerileme yok).

- [ ] **Adım 6: Kapılar** — Bölüm 0.3'teki komutların hepsi. Beklenen toplam: `597 passed (29 suites)`.

- [ ] **Adım 7: Commit**

```bash
/usr/bin/git add tests/ui_contract.rs ui/app.js
/usr/bin/git commit -m "fix(ui): honor the OS reduce-motion setting and keep screen navigation from locking or misrouting" -m "Co-Authored-By: Claude Sonnet 5.5 <noreply@anthropic.com>"
```

- [ ] **Adım 8: Belge düzeltmeleri** (giriş adımının `swapToView` içinde başladığı, `direction` notu, 18 px, ölçüm aralığı, hareketi azalt tanımı):

<!-- patch:F1b-docs -->
**Yama `F1b-docs`** — dosyalar: `notes/motion/motion-system.md`. Kaydet: `.playwright-mcp/patches/F1b-docs.patch`

```diff
--- a/notes/motion/motion-system.md
+++ b/notes/motion/motion-system.md
@@ -29,7 +29,7 @@
 | **3** | **Temizlik** | `qcCleanBtn`, `dupCleanBtn`, `photosCleanBtn`, `browserCleanBtn` onayından sonra | Temizlenen liste kartları ve Çöp Kutusu ikonu (`#trashCard`, `#trashOpenBtn`) | Seçili dosya/kategori kartları küçülerek ve dönerek çöp kutusu ikonuna doğru kavisli uçar; çöp kutusu hafifçe yutma refleksi yapar; temizlik butonu yeşil/turkuaz "Temizlendi ✓" rozetine dönüşür. | `animate-card-fly`, `animate-trash-swallow`, `animate-btn-success`, `cardFlyToTrash` | `applyOperationMotion('clean', cleanBtn, { cardSelector: '.selected-clean-card', trashTarget: '#trashCard' })` | Kartlar uçar yerine anında DOM'dan kaybolur; buton anında "Temizlendi ✓" olur. | Buton başarı durumu `#7CF6EC` zemin ve `#141C29` yazı ile yüksek kontrast verir. |
 | **4** | **Klasör Seçme** | `dupSelectFolderBtn`, klasör önayar çipleri (`dupPresetDownloads`, `dupPresetDocuments` vb.) | Tıklanan çip veya Finder buton container | Neo-brutalist basma ve yaylanma (`micro-press`), kart kenarında 2px mürekkep halka atımı ve köşede `[SEÇİLDİ]` pulunun belirmesi. | `animate-chip-select`, `animate-pul-pop`, `chipSelectSpring` | `applyOperationMotion('select_folder', clickedChip, { label: '~/Downloads' })` | Anında aktif sınıfı eklenir, yaylanma/ölçekleme yapılmaz. | Çip aktif zemini `#FF8A8A` / `#3A2E2A` ve beyaz/fildişi kontur. |
 | **5** | **Tema Değişimi** | `themeLight`, `themeDark`, `themeSystem` radyo seçimleri | `document.documentElement` (`html.dark`) | Ekran genelinde tüm renklerin, arka planların ve ofset gölgelerin 320ms akıcı morfolojik yumuşak geçişi (`theme-transitioning`). | `.theme-transitioning`, `themeSmoothTransition` | `applyOperationMotion('theme_change', document.documentElement, { mode: 'Koyu' })` | Anında koyu/açık sınıfları değişir; geçiş süresi 0ms. | Renk değişkenleri anında dark token'lara kilitlenir. |
-| **6** | **Ekran Geçişi** | Kenar çubuğu nav bağlantıları (`[data-view]`) | `#view-${viewId}` (`.view-pane`) | Önce eski ekran 50 ms içinde solar (`paneExit`: opacity 1→0, translateY 0→-4px), ardından yeni ekran aşağıdan 16px yukarı kayarak ve hafifçe yaylanarak 200 ms'de yerine oturur (`Slide & Settle`). Sıralı çıkış → takas → giriş; hızlı tıklamada son hedef kazanır; toplam ≤ 300 ms. | `animate-view-settle`, `viewSlideInSettle` | `switchView(viewId)` → `paneExit(eskiPane)` → `swapToView` → `applyOperationMotion('screen_transition', targetPane)`; `direction` seçeneği uygulanmadı (yön-farkındalığı kapsam dışı) | Çıkış ve giriş animasyonu atlanır: ekran anında görünür (`hidden` sınıfı kalkar, kayma yok). | Koyu zemin `#1B212C` üzerinde yırtılma veya titreme olmadan oturur. |
+| **6** | **Ekran Geçişi** | Kenar çubuğu nav bağlantıları (`[data-view]`) | `#view-${viewId}` (`.view-pane`) | Önce eski ekran 50 ms içinde solar (`paneExit`: opacity 1→0, translateY 0→-4px), ardından yeni ekran aşağıdan 18px yukarı kayarak ve hafifçe yaylanarak 200 ms'de yerine oturur (`Slide & Settle`). Sıralı çıkış → takas → giriş; hızlı tıklamada son hedef kazanır; toplam ≤ 300 ms. | `animate-view-settle`, `viewSlideInSettle` | `switchView(viewId)` → `paneExit(eskiPane)` → `swapToView` → `applyOperationMotion('screen_transition', targetPane)`; `direction` seçeneği uygulanmadı (yön-farkındalığı kapsam dışı) | Çıkış ve giriş animasyonu atlanır: ekran anında görünür (`hidden` sınıfı kalkar, kayma yok). | Koyu zemin `#1B212C` üzerinde yırtılma veya titreme olmadan oturur. |
 | **7** | **Yenile (Gauge)** | `sysMonitorRefreshBtn`, istatistik yenile butonu | `#sysCpuBar`, `#sysRamBar`, `#sysSsdBar`, `#thermalBar`, sayaçlar | Yenile ikonu mekanik 360° döner; ibre ve bar göstergeleri 0'dan hedefe yaylanarak dolar; bar üzerinde neon parlama çizgisi kayar. | `animate-gauge-fill`, `animate-gauge-shimmer`, `gaugeFillElastic` | `applyOperationMotion('refresh_gauge', refreshBtn, { gauges: ['sysCpuBar', 'sysRamBar', 'sysSsdBar'] })` | Barlar doğrudan hedef yüzdesine uzanır; parıltı ve döngü kalkar. | Bar arka planı `#232B39`, dolguları parlak neon korall/turkuaz. |
 | **8** | **Finder'da Aç** | `trashOpenBtn`, `dupShowInFinder` butonları | Tıklanan buton veya dosya satırı | Buton merkezinden dışa doğru genişleyen çift retro mürekkep halkası (finder radar ping); buton "Açıldı ✓" durumuna sıçrar. | `animate-finder-launch`, `finderRingExpand` | `applyOperationMotion('open_in_finder', openBtn, { path: '~/.Trash' })` | Buton metni doğrudan güncellenir; halka dalgası oluşmaz. | Dalga halkası `rgba(242, 237, 227, 0.35)` ile görünür kalır. |
 | **9** | **Hata (Sarsıntı)** | IPC hatası, yetkisiz erişim, boş seçim uyarısı | Hatalı buton ve hemen altına açılan satır içi uyarı bandı | Buton şiddetli mekanik sarsıntı yapar (`animate-shake`); altına 2px mürekkep konturlu ve ofset gölgeli **Satır İçi Uyarı Bandı** akordeon gibi açılır (Toast YOK). | `animate-shake`, `animate-inline-alert`, `inlineAlertDrop` | `applyOperationMotion('error', triggerBtn, { message: 'Önce bir hedef seçin', autoDismissMs: 4000 })` | Sarsıntı iptal; uyarı bandı animasyonsuz anında açılır. | Uyarı bandı zemin `#5C2A2A`, yazı `#FFB4AB`, kontur `#FFB4AB`. |
@@ -1210,8 +1210,9 @@

 ### 7.1 Ekran geçişi (§2 #6)

-- Sıra: `updateNav` (kenar çubuğu ANINDA son hedefi gösterir) → `MacCareMotion.paneExit(eskiPane)` (50 ms, WAAPI) → `swapToView` (hidden/flex, adres, kaydırma 0, h1 odağı, header başlığı) → `motionScreenTransition` (giriş, 200 ms `viewSlideInSettle`).
+- Sıra: `updateNav` (kenar çubuğu ANINDA son hedefi gösterir) → `MacCareMotion.paneExit(eskiPane)` (50 ms, WAAPI) → `swapToView` (hidden/flex ve giriş animasyonu `motionScreenTransition`, 200 ms `viewSlideInSettle`; adres, kaydırma 0, h1 odağı, header başlığı).
 - Çıkış sürerken eski pane hâlâ **tek** görünür pane'dir (`.view-pane:not(.hidden)` sinyaline güvenen yerler yanılmaz); takas tek hamlede olur. Hızlı tıklamada son hedef kazanır (`exitingPane`, `pendingViewId`); aynı ekrana tıklama animasyonu yeniden oynatmaz; ilk yükleme `{ immediate: true }` ile çıkışsızdır.
-- Hareketi azalt: çıkış ve giriş animasyonu atlanır (`isReduceMotionActive`). Gezinme hiçbir IPC/tarama çağırmaz (`tests/ui_contract.rs` doğrular).
-- `direction` seçeneği **uygulanmadı**: yön-farkındalığı kapsam dışıdır; §2 #6'daki JS çağrısında yer alan ibare tarihseldir.
-- Ölçüm (Chromium, 1280×800): takas ≈ 70–80 ms, toplam ≈ 270–290 ms (bütçe ≤ 300 ms).
+- Hareketi azalt: çıkış ve giriş animasyonu atlanır (`isReduceMotionActive`). Etkin bayrak uygulama tercihi YA DA işletim sistemi tercihidir (`osReducesMotion`): JS ile sürülen animasyonlar CSS `@media`'ya bakmaz ve kayıtlı uygulama tercihi işletim sistemini ezmez. Gezinme hiçbir IPC/tarama çağırmaz (`tests/ui_contract.rs` doğrular).
+- Sağlamlık: `paneExit` `animate()` fırlatsa da çözülür (gezinme kilitlenmez); `swapToView`'in kendi adres yazımının `hashchange` yankısı (`shownViewId`) çıkış sürerken son tıklamayı ezmez. Davranışı, plan belgesindeki (`docs/superpowers/plans/2026-10-17-hareket-buton-disk-haritasi.md`) `v1` ve `v1b` tarayıcı betikleri sınar.
+- `direction` seçeneği **uygulanmadı**: yön-farkındalığı kapsam dışıdır; §2 #6 satırındaki JS çağrısı seçeneği artık geçmez.
+- Ölçüm (Chromium, 1280×800): takas ≈ 65–90 ms, toplam ≈ 265–300 ms (CPU yüklüyken bütçeye dayanır; bütçe ≤ 300 ms, `v1` 320 ms'ye kadar tolerans verir).
```

```bash
/usr/bin/git add notes/motion/motion-system.md
/usr/bin/git commit -m "docs(motion): correct sequential transition notes" -m "Co-Authored-By: Claude Sonnet 5.5 <noreply@anthropic.com>"
```

### Task 1.5: Faz 1 kalite incelemesi düzeltmeleri (F1c)

Faz 1'in kod kalitesi incelemesi (bkz. "SDD kararları") iki davranışsal, birkaç okunabilirlik ve belge bulgusu çıkardı; davranışsal ikisi tarayıcıda yeniden üretildi (`v1c` kırmızı): (1) giriş animasyonu sürerken (ilk ≈ 100 ms) başka ekrana geçince WAAPI çıkışı CSS girişinin üstüne binip bir kare tam opaklığa parlatıyor (`flash`: `before: 0`, `max: 1`); (2) çıkış sürerken ilk ekrana dönülünce (A→B→A) `getAnimations().cancel()` takastan SONRA çalıştığı için A'nın yeni girişi de iptal oluyor (`aba.firstOpacity: 1`). Düzeltme: giriş sürerken çıkış oynatılmaz (doğrudan takas); çıkışın `fill: forwards` izi takastan ÖNCE temizlenir (takas fırlatsa da kalıcı opaklık 0 izi kalmaz). Bu görev Faz 1 ilk kez uygulanıp incelendikten sonra eklendi; Faz 1'i sıfırdan yürüten Task 1.4'ten hemen sonra uygular.

**Dosyalar:** Değiştir: `tests/ui_contract.rs` (bir test güçlenir, kırılgan pencere kalkar, yardımcı belgesi genişler; test sayısı değişmez), `ui/app.js` (`switchView`; iki "hareketi azalt" bayrağının yorumları), `notes/motion/motion-system.md` (§2 #6 çağrı zinciri, §4 kod kopyası notu, §7.1)

- [ ] **Adım 1: Testleri uygula (önce kırmızı)**

<!-- patch:F1c-tests -->
**Yama `F1c-tests`** — dosyalar: `tests/ui_contract.rs`. Kaydet: `.playwright-mcp/patches/F1c-tests.patch`

```diff
--- a/tests/ui_contract.rs
+++ b/tests/ui_contract.rs
@@ -1139,8 +1139,8 @@
 // --- Hareket, düğme durumları ve Disk Haritası görselliği (plan 2026-10-17-hareket-buton-disk-haritasi) ---

 /// `signature` ile başlayan JS işlevinin gövdesi (`{` ... eşleşen `}`), parametre
-/// listesindeki süslü parantezler atlanır. Dize/şablon içinde dengesiz `{` taşıyan
-/// işlevlerde kullanma.
+/// listesindeki süslü parantezler atlanır. Dize/şablon, yorum ya da düzenli ifade içinde
+/// dengesiz `{`/`}` ya da varsayılan parametre dizesinde `)` taşıyan işlevlerde kullanma.
 fn js_function_body<'a>(source: &'a str, signature: &str) -> &'a str {
     let start = source
         .find(signature)
@@ -1209,13 +1209,13 @@
         swap_body.contains("shownViewId = viewId"),
         "takas gösterilen ekranı kaydetmeli"
     );
-    let listener: String = APP_JS
+    let listener = APP_JS
         .split("window.addEventListener('hashchange'")
         .nth(1)
         .expect("hashchange dinleyicisi olmalı")
-        .chars()
-        .take(400)
-        .collect();
+        .split("\n  });")
+        .next()
+        .expect("dinleyici kapanmalı");
     assert!(
         listener.contains("hash !== shownViewId"),
         "hashchange yankısı (gösterilen ekran) yok sayılmalı"
@@ -1236,6 +1236,20 @@
     ] {
         assert!(switch_body.contains(needle), "switchView {needle} içermeli");
     }
+    assert!(
+        switch_body.contains("from.classList.contains('animate-view-settle')"),
+        "giriş sürerken çıkış oynatılmamalı (parlama)"
+    );
+    let cancel_at = switch_body
+        .find("getAnimations()")
+        .expect("çıkışın fill:forwards izi temizlenmeli");
+    let swap_at = switch_body
+        .find("swapToView(next)")
+        .expect("çıkıştan sonra takas olmalı");
+    assert!(
+        cancel_at < swap_at,
+        "iz takastan ÖNCE temizlenmeli (A→B→A girişi, fırlatan takas)"
+    );
     let swap_body = js_function_body(APP_JS, "function swapToView(");
     assert!(
         swap_body.contains("MacCareMotion.motionScreenTransition("),
```

```bash
rtk cargo test --test ui_contract
```

Beklenen: yalnız `view_transition_is_sequential_exit_swap_enter` **başarısız** (`giriş sürerken çıkış oynatılmamalı (parlama)`); diğer 34 test geçer.

- [ ] **Adım 2: Tarayıcıda kırmızıyı gör** (önizleme sunucusu çalışırken; `ui/app.js` hâlâ F1b hâlinde). Betiği `.playwright-mcp/v1c.js` olarak kaydet ve çalıştır:

`.playwright-mcp/v1c.js`:

```js
async (page) => {
  const BASE = 'http://127.0.0.1:8766'; // önizleme sunucusu, ör. http://127.0.0.1:8766
  const out = {};
  const context = page.context();
  const tabs = [];
  const open = async (hash) => {
    const tab = await context.newPage();
    await tab.setViewportSize({ width: 1280, height: 800 });
    await tab.goto(`${BASE}/ui/index.html?v=${Date.now()}#${hash}`, { waitUntil: 'load' });
    await tab.waitForTimeout(700); // açılışın giriş sınıfı kalksın (≈ 200 ms; en çok 400 ms)
    tabs.push(tab);
    return tab;
  };
  try {
    // 1) Giriş sürerken ayrılınca parlama yok: ayrılan pane'in opaklığı, tıklama anındaki değerini aşmaz
    const flashTab = await open('genel-bakis');
    out.flash = await flashTab.evaluate(async () => {
      const nextFrame = () => new Promise((resolve) => requestAnimationFrame(resolve));
      const paneB = document.getElementById('view-uygulamalar');
      document.querySelector('.nav-item[data-view="uygulamalar"]').click();
      while (paneB.classList.contains('hidden')) await nextFrame();
      await new Promise((resolve) => setTimeout(resolve, 12)); // giriş sürüyor (≈ 10 ms)
      const before = Number(getComputedStyle(paneB).opacity);
      document.querySelector('.nav-item[data-view="ayarlar"]').click();
      let max = 0;
      const started = performance.now();
      while (!paneB.classList.contains('hidden') && performance.now() - started < 400) {
        max = Math.max(max, Number(getComputedStyle(paneB).opacity));
        await nextFrame();
      }
      return { before: Number(before.toFixed(2)), max: Number(max.toFixed(2)), hiddenAfterMs: Math.round(performance.now() - started) };
    });

    // 2) A→B→A: çıkış sürerken ilk ekrana dönülünce A'nın girişi oynar (çıkış izi takastan önce temizlenir)
    const abaTab = await open('genel-bakis');
    out.aba = await abaTab.evaluate(async () => {
      const nextFrame = () => new Promise((resolve) => requestAnimationFrame(resolve));
      const paneA = document.getElementById('view-genel-bakis');
      document.querySelector('.nav-item[data-view="uygulamalar"]').click(); // A→B: çıkış başlar
      await new Promise((resolve) => setTimeout(resolve, 10));
      document.querySelector('.nav-item[data-view="genel-bakis"]').click(); // son hedef A
      const started = performance.now();
      while (!paneA.classList.contains('animate-view-settle') && performance.now() - started < 600) await nextFrame();
      const swapped = paneA.classList.contains('animate-view-settle');
      const firstOpacity = Number(getComputedStyle(paneA).opacity);
      await new Promise((resolve) => setTimeout(resolve, 600));
      return {
        swapped,
        firstOpacity: Number(firstOpacity.toFixed(2)),
        visible: Array.from(document.querySelectorAll('.view-pane:not(.hidden)')).map((p) => p.id),
        finalOpacity: Number(getComputedStyle(paneA).opacity),
        leftover: paneA.getAnimations().length,
      };
    });
  } finally {
    await Promise.all(tabs.map((tab) => tab.close()));
  }

  const checks = {
    noFlashOnMidEntryExit: out.flash.max <= out.flash.before + 0.05,
    abaEntrancePlays: out.aba.swapped && out.aba.firstOpacity < 0.8 && out.aba.visible.join() === 'view-genel-bakis' && out.aba.finalOpacity === 1 && out.aba.leftover === 0,
  };
  return { allPassed: Object.values(checks).every(Boolean), failed: Object.entries(checks).filter(([, ok]) => !ok).map(([name]) => name), checks, details: out };
}
```

Beklenen (düzeltmeden önce): `allPassed: false`, `failed` = `["noFlashOnMidEntryExit","abaEntrancePlays"]`. Tipik ayrıntı: `flash` = `{ before: 0, max: 1, hiddenAfterMs: ≈ 85 }`, `aba` = `{ swapped: true, firstOpacity: 1, … }`.

- [ ] **Adım 3: Düzeltmeyi uygula**

<!-- patch:F1c-impl -->
**Yama `F1c-impl`** — dosyalar: `ui/app.js`. Kaydet: `.playwright-mcp/patches/F1c-impl.patch`

```diff
--- a/ui/app.js
+++ b/ui/app.js
@@ -28,7 +28,10 @@
   ];

   /**
-   * Cached Reduce Motion setting from preferences
+   * Kayıtlı uygulama tercihi "hareketi azalt" (Ayarlar onay kutusu ve kaydetme yolu bunu okur;
+   * tercih yüklenene dek başlangıç değeri işletim sistemi sorgusudur).
+   * ETKİN bayrak değildir: JS ile sürülen animasyonlar `MacCareMotion.isReduceMotionActive()` okur
+   * (uygulama tercihi YA DA işletim sistemi tercihi).
    */
   let cachedReduceMotion = typeof window !== 'undefined' && window.matchMedia && window.matchMedia('(prefers-reduced-motion: reduce)').matches;

@@ -309,7 +312,7 @@
    * buton durum dönüşümü, damga efekti, kart uçuşu. Toast ÜRETİMEZ.
    * ======================================================================== */
   const MacCareMotion = (function () {
-    // Çift kilit: uygulama tercihi YA DA işletim sistemi tercihi. JS ile sürülen animasyonlar CSS
+    // Etkin bayrak: uygulama tercihi YA DA işletim sistemi tercihi. JS ile sürülen animasyonlar CSS
     // @media'ya bakmaz; kayıtlı uygulama tercihi işletim sistemi ayarını ezmemeli.
     function osReducesMotion() {
       return typeof window !== 'undefined'
@@ -775,8 +778,8 @@
   })();

   /**
-   * Central setter for the cached reduce-motion flag: keeps the module
-   * state and the body.reduce-motion class in sync with preferences.
+   * Kayıtlı uygulama tercihini günceller ve motion modülüne bildirir; modül, etkin bayrağı
+   * (tercih YA DA işletim sistemi) ile body.reduce-motion sınıfını kendisi kurar.
    */
   function setCachedReduceMotion(enabled) {
     cachedReduceMotion = !!enabled;
@@ -1001,17 +1004,20 @@
     }
     const from = document.querySelector('.view-pane:not(.hidden)');
     if (!immediate && from === target) return; // aynı ekran: animasyon yeniden oynamaz
-    if (immediate || !from || MacCareMotion.isReduceMotionActive()) {
+    // Giriş sürerken (animate-view-settle: ≈ 200 ms, animationend gelmezse en çok 400 ms) çıkış
+    // oynatılmaz: WAAPI çıkışı CSS girişinin üstüne binip bir kare tam opaklığa parlatırdı;
+    // doğrudan takas bunu önler.
+    if (immediate || !from || MacCareMotion.isReduceMotionActive() || from.classList.contains('animate-view-settle')) {
       swapToView(viewId);
       return;
     }
     exitingPane = true;
     MacCareMotion.paneExit(from).then(() => {
       exitingPane = false;
+      // fill:forwards izi takastan ÖNCE temizlenir: A→B→A'da A'nın girişi oynar, takas fırlatsa da iz kalmaz
+      if (typeof from.getAnimations === 'function') from.getAnimations().forEach((animation) => animation.cancel());
       const next = pendingViewId || viewId;
       pendingViewId = null;
       swapToView(next);
-      // fill:forwards izi, eski pane yeniden görününce kalmasın
-      if (typeof from.getAnimations === 'function') from.getAnimations().forEach((animation) => animation.cancel());
     });
   }
```

Bütünlük — uygulamadan sonra `shasum -a 256 ui/app.js tests/ui_contract.rs` şunu vermeli:

```text
efeca9a021ee68a6c53b2abbc62c2b8247806155c381eaa253016efcb2a75b6e  ui/app.js
97f5ce02c939a6a196fbed92119e34dbe73fd055a29beaa72ef35c7b9d396cbd  tests/ui_contract.rs
```

- [ ] **Adım 4: Yeşili gör**

```bash
rtk cargo test --test ui_contract
node --check ui/app.js
```

Beklenen: ui_contract 35 test geçer; `node --check` sessiz.

- [ ] **Adım 5: Tarayıcıda yeşil:** `.playwright-mcp/v1c.js` dosyasını yeniden çalıştır. Beklenen: `allPassed: true` (tipik: `flash` = `{ before ≈ 0, max: 0, hiddenAfterMs: 0 }`, `aba` = `{ swapped: true, firstOpacity < 0.5, visible: ["view-genel-bakis"], finalOpacity: 1, leftover: 0 }`). Ardından `.playwright-mcp/v1b.js` ve `.playwright-mcp/v1.js` hâlâ `allPassed: true` vermeli (gerileme yok).

- [ ] **Adım 6: Kapılar** — Bölüm 0.3'teki komutların hepsi. Beklenen toplam: `597 passed (29 suites)` (test sayısı değişmedi).

- [ ] **Adım 7: Commit**

```bash
/usr/bin/git add tests/ui_contract.rs ui/app.js
/usr/bin/git commit -m "fix(ui): skip the exit fade while a pane is still entering and clear exit traces before the swap" -m "Co-Authored-By: Claude Sonnet 5.5 <noreply@anthropic.com>"
```

- [ ] **Adım 8: Belge düzeltmeleri** (çağrı zinciri `motionScreenTransition`, §4 kod kopyasına güncel davranış notu, §7.1 giriş/çıkış kuralı):

<!-- patch:F1c-docs -->
**Yama `F1c-docs`** — dosyalar: `notes/motion/motion-system.md`. Kaydet: `.playwright-mcp/patches/F1c-docs.patch`

```diff
--- a/notes/motion/motion-system.md
+++ b/notes/motion/motion-system.md
@@ -29,7 +29,7 @@
 | **3** | **Temizlik** | `qcCleanBtn`, `dupCleanBtn`, `photosCleanBtn`, `browserCleanBtn` onayından sonra | Temizlenen liste kartları ve Çöp Kutusu ikonu (`#trashCard`, `#trashOpenBtn`) | Seçili dosya/kategori kartları küçülerek ve dönerek çöp kutusu ikonuna doğru kavisli uçar; çöp kutusu hafifçe yutma refleksi yapar; temizlik butonu yeşil/turkuaz "Temizlendi ✓" rozetine dönüşür. | `animate-card-fly`, `animate-trash-swallow`, `animate-btn-success`, `cardFlyToTrash` | `applyOperationMotion('clean', cleanBtn, { cardSelector: '.selected-clean-card', trashTarget: '#trashCard' })` | Kartlar uçar yerine anında DOM'dan kaybolur; buton anında "Temizlendi ✓" olur. | Buton başarı durumu `#7CF6EC` zemin ve `#141C29` yazı ile yüksek kontrast verir. |
 | **4** | **Klasör Seçme** | `dupSelectFolderBtn`, klasör önayar çipleri (`dupPresetDownloads`, `dupPresetDocuments` vb.) | Tıklanan çip veya Finder buton container | Neo-brutalist basma ve yaylanma (`micro-press`), kart kenarında 2px mürekkep halka atımı ve köşede `[SEÇİLDİ]` pulunun belirmesi. | `animate-chip-select`, `animate-pul-pop`, `chipSelectSpring` | `applyOperationMotion('select_folder', clickedChip, { label: '~/Downloads' })` | Anında aktif sınıfı eklenir, yaylanma/ölçekleme yapılmaz. | Çip aktif zemini `#FF8A8A` / `#3A2E2A` ve beyaz/fildişi kontur. |
 | **5** | **Tema Değişimi** | `themeLight`, `themeDark`, `themeSystem` radyo seçimleri | `document.documentElement` (`html.dark`) | Ekran genelinde tüm renklerin, arka planların ve ofset gölgelerin 320ms akıcı morfolojik yumuşak geçişi (`theme-transitioning`). | `.theme-transitioning`, `themeSmoothTransition` | `applyOperationMotion('theme_change', document.documentElement, { mode: 'Koyu' })` | Anında koyu/açık sınıfları değişir; geçiş süresi 0ms. | Renk değişkenleri anında dark token'lara kilitlenir. |
-| **6** | **Ekran Geçişi** | Kenar çubuğu nav bağlantıları (`[data-view]`) | `#view-${viewId}` (`.view-pane`) | Önce eski ekran 50 ms içinde solar (`paneExit`: opacity 1→0, translateY 0→-4px), ardından yeni ekran aşağıdan 18px yukarı kayarak ve hafifçe yaylanarak 200 ms'de yerine oturur (`Slide & Settle`). Sıralı çıkış → takas → giriş; hızlı tıklamada son hedef kazanır; toplam ≤ 300 ms. | `animate-view-settle`, `viewSlideInSettle` | `switchView(viewId)` → `paneExit(eskiPane)` → `swapToView` → `applyOperationMotion('screen_transition', targetPane)`; `direction` seçeneği uygulanmadı (yön-farkındalığı kapsam dışı) | Çıkış ve giriş animasyonu atlanır: ekran anında görünür (`hidden` sınıfı kalkar, kayma yok). | Koyu zemin `#1B212C` üzerinde yırtılma veya titreme olmadan oturur. |
+| **6** | **Ekran Geçişi** | Kenar çubuğu nav bağlantıları (`[data-view]`) | `#view-${viewId}` (`.view-pane`) | Önce eski ekran 50 ms içinde solar (`paneExit`: opacity 1→0, translateY 0→-4px), ardından yeni ekran aşağıdan 18px yukarı kayarak ve hafifçe yaylanarak 200 ms'de yerine oturur (`Slide & Settle`). Sıralı çıkış → takas → giriş; hızlı tıklamada son hedef kazanır; toplam ≤ 300 ms. | `animate-view-settle`, `viewSlideInSettle` | `switchView(viewId)` → `paneExit(eskiPane)` → `swapToView` → `motionScreenTransition(targetPane)`; `direction` seçeneği uygulanmadı (yön-farkındalığı kapsam dışı) | Çıkış ve giriş animasyonu atlanır: ekran anında görünür (`hidden` sınıfı kalkar, kayma yok). | Koyu zemin `#1B212C` üzerinde yırtılma veya titreme olmadan oturur. |
 | **7** | **Yenile (Gauge)** | `sysMonitorRefreshBtn`, istatistik yenile butonu | `#sysCpuBar`, `#sysRamBar`, `#sysSsdBar`, `#thermalBar`, sayaçlar | Yenile ikonu mekanik 360° döner; ibre ve bar göstergeleri 0'dan hedefe yaylanarak dolar; bar üzerinde neon parlama çizgisi kayar. | `animate-gauge-fill`, `animate-gauge-shimmer`, `gaugeFillElastic` | `applyOperationMotion('refresh_gauge', refreshBtn, { gauges: ['sysCpuBar', 'sysRamBar', 'sysSsdBar'] })` | Barlar doğrudan hedef yüzdesine uzanır; parıltı ve döngü kalkar. | Bar arka planı `#232B39`, dolguları parlak neon korall/turkuaz. |
 | **8** | **Finder'da Aç** | `trashOpenBtn`, `dupShowInFinder` butonları | Tıklanan buton veya dosya satırı | Buton merkezinden dışa doğru genişleyen çift retro mürekkep halkası (finder radar ping); buton "Açıldı ✓" durumuna sıçrar. | `animate-finder-launch`, `finderRingExpand` | `applyOperationMotion('open_in_finder', openBtn, { path: '~/.Trash' })` | Buton metni doğrudan güncellenir; halka dalgası oluşmaz. | Dalga halkası `rgba(242, 237, 227, 0.35)` ile görünür kalır. |
 | **9** | **Hata (Sarsıntı)** | IPC hatası, yetkisiz erişim, boş seçim uyarısı | Hatalı buton ve hemen altına açılan satır içi uyarı bandı | Buton şiddetli mekanik sarsıntı yapar (`animate-shake`); altına 2px mürekkep konturlu ve ofset gölgeli **Satır İçi Uyarı Bandı** akordeon gibi açılır (Toast YOK). | `animate-shake`, `animate-inline-alert`, `inlineAlertDrop` | `applyOperationMotion('error', triggerBtn, { message: 'Önce bir hedef seçin', autoDismissMs: 4000 })` | Sarsıntı iptal; uyarı bandı animasyonsuz anında açılır. | Uyarı bandı zemin `#5C2A2A`, yazı `#FFB4AB`, kontur `#FFB4AB`. |
@@ -602,6 +602,7 @@

   /**
    * Dışarıdan veya app.js preferences yüklemesinden reduceMotion bayrağını günceller
+   * (GÜNCEL: etkin bayrak `!!enabled || osReducesMotion()`; bkz. §7.1)
    */
   function setReduceMotion(enabled) {
     _cachedReduceMotion = !!enabled;
@@ -1212,7 +1213,8 @@

 - Sıra: `updateNav` (kenar çubuğu ANINDA son hedefi gösterir) → `MacCareMotion.paneExit(eskiPane)` (50 ms, WAAPI) → `swapToView` (hidden/flex ve giriş animasyonu `motionScreenTransition`, 200 ms `viewSlideInSettle`; adres, kaydırma 0, h1 odağı, header başlığı).
 - Çıkış sürerken eski pane hâlâ **tek** görünür pane'dir (`.view-pane:not(.hidden)` sinyaline güvenen yerler yanılmaz); takas tek hamlede olur. Hızlı tıklamada son hedef kazanır (`exitingPane`, `pendingViewId`); aynı ekrana tıklama animasyonu yeniden oynatmaz; ilk yükleme `{ immediate: true }` ile çıkışsızdır.
+- Giriş sürerken (`animate-view-settle`: ≈ 200 ms, `animationend` gelmezse en çok 400 ms) ayrılınca çıkış oynatılmaz, doğrudan takas olur: WAAPI çıkışı CSS girişinin üstüne binip bir kare tam opaklığa parlatırdı. Çıkışın `fill: forwards` izi takastan ÖNCE temizlenir: A→B→A'da A'nın girişi oynar, takas fırlatsa da iz kalmaz.
 - Hareketi azalt: çıkış ve giriş animasyonu atlanır (`isReduceMotionActive`). Etkin bayrak uygulama tercihi YA DA işletim sistemi tercihidir (`osReducesMotion`): JS ile sürülen animasyonlar CSS `@media`'ya bakmaz ve kayıtlı uygulama tercihi işletim sistemini ezmez. Gezinme hiçbir IPC/tarama çağırmaz (`tests/ui_contract.rs` doğrular).
-- Sağlamlık: `paneExit` `animate()` fırlatsa da çözülür (gezinme kilitlenmez); `swapToView`'in kendi adres yazımının `hashchange` yankısı (`shownViewId`) çıkış sürerken son tıklamayı ezmez. Davranışı, plan belgesindeki (`docs/superpowers/plans/2026-10-17-hareket-buton-disk-haritasi.md`) `v1` ve `v1b` tarayıcı betikleri sınar.
+- Sağlamlık: `paneExit` `animate()` fırlatsa da çözülür (gezinme kilitlenmez); `swapToView`'in kendi adres yazımının `hashchange` yankısı (`shownViewId`) çıkış sürerken son tıklamayı ezmez. Davranışı, plan belgesindeki (`docs/superpowers/plans/2026-10-17-hareket-buton-disk-haritasi.md`) `v1`, `v1b` ve `v1c` tarayıcı betikleri sınar.
 - `direction` seçeneği **uygulanmadı**: yön-farkındalığı kapsam dışıdır; §2 #6 satırındaki JS çağrısı seçeneği artık geçmez.
 - Ölçüm (Chromium, 1280×800): takas ≈ 65–90 ms, toplam ≈ 265–300 ms (CPU yüklüyken bütçeye dayanır; bütçe ≤ 300 ms, `v1` 320 ms'ye kadar tolerans verir).
```

```bash
/usr/bin/git add notes/motion/motion-system.md
/usr/bin/git commit -m "docs(motion): sync transition notes with the code" -m "Co-Authored-By: Claude Sonnet 5.5 <noreply@anthropic.com>"
```

---

## Faz 2 — Buton aktivasyon durumları

**Kabul:** tüm düğmeler için tek kural kümesi (basma, klavye halkası, devre dışı, çalışıyor); temizleme/taşıma akışları tek durum makinesinden (`setButtonBusy`) geçer; çalışırken ikinci tıklama IPC üretmez; hareketi azalt açıkken basma yer değiştirmez (gölge/renk anında değişir).

### Task 2.1: Sözleşme testi (önce kırmızı)

**Dosyalar:** Değiştir: `tests/ui_contract.rs`

- [ ] **Adım 1: Yamayı uygula**

<!-- patch:F2-tests -->
**Yama `F2-tests`** — dosyalar: `tests/ui_contract.rs`. Kaydet: `.playwright-mcp/patches/F2-tests.patch`

```diff
--- a/tests/ui_contract.rs
+++ b/tests/ui_contract.rs
@@ -1299,3 +1299,64 @@
     assert!(INDEX_HTML.contains("@media (prefers-reduced-motion: reduce) {"));
     assert!(INDEX_HTML.contains("body.reduce-motion *,"));
 }
+
+/// Faz 2: düğme durumları tek kural kümesidir (basma, klavye odağı, devre dışı,
+/// çalışıyor); temizleme/taşıma düğmeleri tek durum makinesinden geçer.
+#[test]
+fn button_states_have_one_rule_set_and_one_state_machine() {
+    for needle in [
+        "(14) DÜĞME DURUMLARI",
+        "--focus-ring",
+        ":focus-visible {",
+        "button:disabled {",
+        "button[aria-busy=\"true\"] { cursor: progress; }",
+        "transform: translate(2px, 2px);",
+        "transform: scale(0.96);",
+        "@media (prefers-reduced-motion: reduce) {\n      button:hover, button:active { transform: none !important; }",
+        "body.reduce-motion button:hover, body.reduce-motion button:active { transform: none !important; }",
+        "html.dark { --focus-ring: #FF8A8A; }",
+        ":not([class*=\"hover:\"]):hover",
+    ] {
+        assert!(INDEX_HTML.contains(needle), "index.html {needle} içermeli");
+    }
+    let block_start = INDEX_HTML
+        .find("(14) DÜĞME DURUMLARI")
+        .expect("(14) bloğu olmalı");
+    let block_end = INDEX_HTML[block_start..]
+        .find("</style>")
+        .map_or(INDEX_HTML.len(), |offset| block_start + offset);
+    assert!(
+        !INDEX_HTML[block_start..block_end].contains("outline: none"),
+        "düğme durum kuralları odak halkasını kapatmamalı"
+    );
+    for signature in [
+        "function buttonCapture(",
+        "function setButtonBusy(",
+        "function buttonReset(",
+    ] {
+        assert!(APP_JS.contains(signature), "app.js {signature} tanımlamalı");
+    }
+    assert!(
+        APP_JS.contains("paneExit,\n      setButtonBusy,\n      buttonReset,"),
+        "MacCareMotion setButtonBusy ve buttonReset dışa açmalı"
+    );
+    // Temizleme/taşıma akışlarında elle yazılmış döndürücü ve geri yazma kalmadı.
+    for leftover in [
+        "cleanBtn.innerHTML = origHtml",
+        "cleanBtn.innerHTML = originalHtml",
+        "triggerButton.innerHTML = origBtnHtml",
+    ] {
+        assert!(!APP_JS.contains(leftover), "app.js {leftover} içermemeli");
+    }
+    assert!(
+        APP_JS.matches("MacCareMotion.setButtonBusy(").count() >= 12,
+        "6 akış x (aç + kapat)"
+    );
+    assert!(DISKMAP_JS.contains("ui().motion.setButtonBusy(button, true, 'Taşınıyor…')"));
+    assert!(DISKMAP_JS.contains("ui().motion.setButtonBusy(button, false)"));
+    let trash = js_function_body(DISKMAP_JS, "async function trashSelected(");
+    assert!(
+        trash.contains("state.busy"),
+        "çalışırken ikinci tıklama taşımayı yeniden başlatmaz"
+    );
+}
```

- [ ] **Adım 2: Kırmızıyı gör**

```bash
rtk cargo test --test ui_contract
```

Beklenen: yalnız `button_states_have_one_rule_set_and_one_state_machine` başarısız (`(14) DÜĞME DURUMLARI` yok).

### Task 2.2: Düğme durumları ve tek durum makinesi

**Dosyalar:** Değiştir: `ui/index.html` ((14) DÜĞME DURUMLARI), `ui/app.js` (`setButtonBusy`, `buttonReset`; 6 akış), `ui/diskmap.js` (taşıma düğmesi)

- [ ] **Adım 1: Yamayı uygula**

<!-- patch:F2-impl -->
**Yama `F2-impl`** — dosyalar: `ui/app.js`, `ui/index.html`, `ui/diskmap.js`. Kaydet: `.playwright-mcp/patches/F2-impl.patch`

```diff
--- a/ui/app.js
+++ b/ui/app.js
@@ -602,8 +602,65 @@
           resolve(); // animasyon başlatılamadı: beklemeden takas
         }
       });
+    }
+
+    // (11) DÜĞME DURUMU: çalışıyor ↔ boşta. Özgün içerik ilk geçişte saklanır;
+    // buttonReset (ya da setButtonBusy(false)) geri yazar. Tek durum makinesi (spec Faz 2-3).
+    const _buttonStore = new WeakMap(); // button → { orig, timer, minWidth }
+
+    function buttonEntry(button) {
+      let entry = _buttonStore.get(button);
+      if (!entry) {
+        entry = { orig: null, timer: null, minWidth: '' };
+        _buttonStore.set(button, entry);
+      }
+      return entry;
     }

+    function buttonCapture(button, entry) {
+      if (entry.orig !== null) return;
+      entry.orig = button.innerHTML;
+      entry.minWidth = button.style.minWidth;
+      const width = button.offsetWidth;
+      if (width > 0) button.style.minWidth = `${width}px`; // etiket değişince düğme zıplamasın
+    }
+
+    function buttonContentHtml(icon, label, spin) {
+      return `<span class="material-symbols-outlined text-[18px]${spin ? ' animate-spin' : ''}" aria-hidden="true">${icon}</span>`
+        + `<span class="maccare-btn-label">${escapeHtml(label)}</span>`;
+    }
+
+    /** busy=true: aria-busy + (label verilirse) dönen ikonlu "Taşınıyor…" içeriği; busy=false: eski hâline döner. */
+    function setButtonBusy(button, busy, label) {
+      if (!button) return;
+      if (!busy) {
+        buttonReset(button);
+        return;
+      }
+      const entry = buttonEntry(button);
+      if (entry.timer) {
+        clearTimeout(entry.timer);
+        entry.timer = null;
+      }
+      buttonCapture(button, entry);
+      button.setAttribute('aria-busy', 'true');
+      delete button.dataset.state;
+      if (label) button.innerHTML = buttonContentHtml('refresh', label, true);
+    }
+
+    /** Düğmeyi boşta durumuna döndürür: aria-busy/state kalkar, özgün içerik ve genişlik geri yazılır. */
+    function buttonReset(button) {
+      if (!button) return;
+      button.removeAttribute('aria-busy');
+      delete button.dataset.state;
+      const entry = _buttonStore.get(button);
+      if (!entry) return;
+      if (entry.timer) clearTimeout(entry.timer);
+      if (entry.orig !== null) button.innerHTML = entry.orig;
+      button.style.minWidth = entry.minWidth;
+      _buttonStore.delete(button);
+    }
+
     // (7) YENİLE: Gauge & Barların Dolumu
     function motionRefreshGauge(triggerButton, options = {}) {
       if (triggerButton && !_cachedReduceMotion) {
@@ -770,6 +827,8 @@
       motionThemeChange,
       motionScreenTransition,
       paneExit,
+      setButtonBusy,
+      buttonReset,
       motionRefreshGauge,
       motionOpenInFinder,
       motionError,
@@ -1365,14 +1424,13 @@
     });
     if (!confirmed) return;

-    const originalHtml = cleanBtn.innerHTML;
-    cleanBtn.innerHTML = '<span class="material-symbols-outlined text-[16px] animate-spin" aria-hidden="true">refresh</span> Taşınıyor...';
+    MacCareMotion.setButtonBusy(cleanBtn, true, 'Taşınıyor…');
     setOverviewBusy(true);
     let res;
     try {
       res = await invokeTauriDetailed('perform_quick_clean', { categories });
     } finally {
-      cleanBtn.innerHTML = originalHtml;
+      MacCareMotion.setButtonBusy(cleanBtn, false);
       setOverviewBusy(false);
     }
     const scanBtn = document.getElementById('quickScanBtn');
@@ -1619,14 +1677,13 @@
       });
       if (!confirmed) return;

-      const origHtml = cleanBtn.innerHTML;
-      cleanBtn.innerHTML = '<span class="material-symbols-outlined text-[18px] animate-spin" aria-hidden="true">refresh</span><span>Taşınıyor...</span>';
+      MacCareMotion.setButtonBusy(cleanBtn, true, 'Taşınıyor…');
       setQcBusy(true);
       let res;
       try {
         res = await invokeTauriDetailed('perform_quick_clean', { categories: selected });
       } finally {
-        cleanBtn.innerHTML = origHtml;
+        MacCareMotion.setButtonBusy(cleanBtn, false);
         setQcBusy(false);
       }

@@ -1866,14 +1923,13 @@
       });
       if (!confirmed) return;

-      const origHtml = cleanBtn.innerHTML;
-      cleanBtn.innerHTML = '<span class="material-symbols-outlined text-[18px] animate-spin" aria-hidden="true">refresh</span><span>Taşınıyor...</span>';
+      MacCareMotion.setButtonBusy(cleanBtn, true, 'Taşınıyor…');
       setBrowserBusy(true);
       let res;
       try {
         res = await invokeTauriDetailed('clean_browser', { selection });
       } finally {
-        cleanBtn.innerHTML = origHtml;
+        MacCareMotion.setButtonBusy(cleanBtn, false);
         setBrowserBusy(false);
       }

@@ -2135,14 +2191,13 @@
     });
     if (!confirmed) return;

-    const origHtml = cleanBtn.innerHTML;
-    cleanBtn.innerHTML = '<span class="material-symbols-outlined text-[18px] animate-spin" aria-hidden="true">refresh</span><span>Taşınıyor...</span>';
+    MacCareMotion.setButtonBusy(cleanBtn, true, 'Taşınıyor…');
     setDupBusy(true);
     let res;
     try {
       res = await invokeTauriDetailed('clean_duplicates', { stateId, groups: selection });
     } finally {
-      cleanBtn.innerHTML = origHtml;
+      MacCareMotion.setButtonBusy(cleanBtn, false);
       setDupBusy(false);
     }
     const scanBtn = document.getElementById('dupScanBtn');
@@ -2758,9 +2813,8 @@

         if (!confirmed) return;

-        const origHtml = cleanBtn.innerHTML;
-        syncCtaPulse(cleanBtn, false);
-        cleanBtn.innerHTML = '<span class="material-symbols-outlined text-[20px] animate-spin" aria-hidden="true">refresh</span><span>Taşınıyor...</span>';
+        syncCtaPulse(cleanBtn, false);
+        MacCareMotion.setButtonBusy(cleanBtn, true, 'Taşınıyor…');
         setPhotosBusy(true);
         let res;
         try {
@@ -2769,7 +2823,7 @@
             selection: selectedIndexes
           });
         } finally {
-          cleanBtn.innerHTML = origHtml;
+          MacCareMotion.setButtonBusy(cleanBtn, false);
           setPhotosBusy(false);
         }

@@ -2904,14 +2958,13 @@
     const confirmed = await showLeftoverModal(app, leftovers, triggerButton);
     if (!confirmed) return;

-    const origBtnHtml = triggerButton.innerHTML;
+    MacCareMotion.setButtonBusy(triggerButton, true, 'Kaldırılıyor…');
     triggerButton.disabled = true;
-    triggerButton.innerHTML = '<span class="material-symbols-outlined text-[16px] animate-spin" aria-hidden="true">refresh</span><span>Kaldırılıyor...</span>';
     const removed = await invokeTauriDetailed('uninstall_apps', { selection: [app.path] });
     const report = removed.ok ? readCleanReport(removed.data || {}) : null;
     if (!report || report.moved === 0) {
       triggerButton.disabled = false;
-      triggerButton.innerHTML = origBtnHtml;
+      MacCareMotion.setButtonBusy(triggerButton, false);
       // Uygulama yerinde kaldı: backend kalıntı temizliğini zaten reddeder, çağrı yapılmaz.
       if (!removed.ok) showInvokeError(triggerButton, removed);
       else showResultMotion(triggerButton, false, `Uygulama kaldırılamadı: ${report.issues[0] || 'bilinmiyor'}`);
--- a/ui/index.html
+++ b/ui/index.html
@@ -659,6 +659,43 @@
     .dm-bar { display: inline-block; height: 6px; border-radius: 9999px; background: #2C3442; opacity: .85; min-width: 2px; max-width: 45%; }
     .dm-row.is-hover { background: #FFF4DC; }
     @media (max-width: 940px) { .dm-split { grid-template-columns: minmax(0, 1fr) !important; } }
+
+    /* (14) DÜĞME DURUMLARI (spec 2026-10-17 Faz 2): basma, klavye odağı, devre dışı, çalışıyor.
+            İşaretlemeye dokunmadan tek kural kümesi. */
+    :root { --focus-ring: #FF6B6B; --dur-press: 110ms; }
+    html.dark { --focus-ring: #FF8A8A; }
+    /* Basma: gölgeli düğmeler mekanik olarak çöker; hover davranışı olmayanlar 1 px yükselir */
+    button[class*="shadow-["]:not([class*="hover:"]):hover:not(:active):not(:disabled):not([aria-busy="true"]) {
+      transform: translate(-1px, -1px);
+      transition: transform var(--dur-press) var(--ease-smooth);
+    }
+    button[class*="shadow-["]:active:not(:disabled):not([aria-busy="true"]) {
+      transform: translate(2px, 2px);
+      box-shadow: none;
+      transition: transform var(--dur-press) var(--ease-smooth), box-shadow var(--dur-press) var(--ease-smooth);
+    }
+    /* Gölgesiz küçük düğmeler (ikon, çip, sekme, chevron) hafifçe küçülür */
+    button:not([class*="shadow-["]):not(.maccare-switch):active:not(:disabled):not([aria-busy="true"]) {
+      transform: scale(0.96);
+      transition: transform var(--dur-press) var(--ease-smooth);
+    }
+    /* Klavye odağı: 3 px mercan halka (.maccare-switch ile aynı renk); programatik h1 odağı hariç */
+    :where(button, a[href], input, select, textarea, summary, [role="tab"], [tabindex]:not([tabindex="-1"])):focus-visible {
+      outline: 3px solid var(--focus-ring);
+      outline-offset: 2px;
+    }
+    /* Hareketi azalt (çift kilit): basma ve hover yer değiştirmez; yalnız gölge/renk anında değişir */
+    @media (prefers-reduced-motion: reduce) {
+      button:hover, button:active { transform: none !important; }
+      button:not([class*="shadow-["]):not(.maccare-switch):active:not(:disabled):not([aria-busy="true"]) { filter: brightness(0.92); }
+    }
+    body.reduce-motion button:hover, body.reduce-motion button:active { transform: none !important; }
+    body.reduce-motion button:not([class*="shadow-["]):not(.maccare-switch):active:not(:disabled):not([aria-busy="true"]) { filter: brightness(0.92); }
+    /* Devre dışı: tek standart (.maccare-disableable:disabled ile birebir) */
+    button:disabled { opacity: 0.5; cursor: not-allowed; box-shadow: none; transform: none; }
+    /* Çalışıyor: soluklaşmaz, ilerleme imleci */
+    button[aria-busy="true"] { cursor: progress; }
+    button[aria-busy="true"]:disabled:not(.maccare-switch) { opacity: 1; }
   </style>
 </head>
 <body class="bg-[#FFF8EC] font-body-md text-body-md text-on-surface antialiased min-h-screen">
--- a/ui/diskmap.js
+++ b/ui/diskmap.js
@@ -540,9 +540,11 @@
       confirmText: 'Onayla ve Çöpe Taşı',
     });
     if (!confirmed) return;
+    ui().motion.setButtonBusy(button, true, 'Taşınıyor…');
     setBusy(true);
     try {
       const res = await ui().invokeTauriDetailed('trash_disk_map_items', { scanId: state.scanId, paths: entries.map((entry) => entry.segments) });
+      ui().motion.setButtonBusy(button, false);
       if (!res.ok) {
         ui().showInvokeError(button, res);
         return;
```

Bütünlük — uygulamadan sonra `shasum -a 256 ui/app.js ui/index.html ui/diskmap.js tests/ui_contract.rs` şunu vermeli:

```text
edd7bfbdab2db66be15e08eb961ddb077e92b35452abc40b9e5fb382ef540c8d  ui/app.js
3e92696899f53022e66c2109d6c3f6a0ea0dbf1699c845bd9bf93e4202a163f2  ui/index.html
69dad9bf282fa01ca157d81e167638a01d0bb289829eb294fc7df011ec6d8b29  ui/diskmap.js
f7e321ac2da0342524f12c89865aa5554bfb6370433515be9f39dcdf5c27ff5c  tests/ui_contract.rs
```

- [ ] **Adım 2: Yeşili gör**

```bash
rtk cargo test --test ui_contract
node --check ui/app.js
node --check ui/diskmap.js
```

Beklenen: ui_contract 36 test geçer.

- [ ] **Adım 3: Tarayıcı doğrulaması** — `.playwright-mcp/v2.js`:

`.playwright-mcp/v2.js`:

```js
async (page) => {
  const BASE = 'http://127.0.0.1:8766'; // önizleme sunucusu, ör. http://127.0.0.1:8766
  const out = {};
  const style = (sel) => page.evaluate((s) => {
    const c = getComputedStyle(document.querySelector(s));
    return { transform: c.transform, boxShadow: c.boxShadow, opacity: c.opacity, cursor: c.cursor };
  }, sel);
  const loadStub = () => page.evaluate((src) => new Promise((res, rej) => {
    const s = document.createElement('script');
    s.src = src;
    s.onload = res;
    s.onerror = rej;
    document.head.appendChild(s);
  }), `${BASE}/tools/ui-preview-stub.js`);
  await page.setViewportSize({ width: 1280, height: 800 });
  await page.goto(`${BASE}/ui/index.html?v=${Date.now()}#hizli-temizlik`, { waitUntil: 'load' });
  await page.waitForTimeout(600);

  // 1) Gölgeli düğme: basılıyken 2 px çöker, gölge kalkar (fare düğmenin dışında bırakılır: tıklama olmaz)
  out.shadowedIdle = await style('#qcScanBtn');
  await page.locator('#qcScanBtn').hover();
  await page.mouse.down();
  await page.waitForTimeout(220);
  out.shadowedPressed = await style('#qcScanBtn');
  await page.mouse.move(2, 2);
  await page.mouse.up();

  // 2) Klavye odağı: Tab ile bir düğmeye gelince 3 px mercan halka (koyu temada açık mercan)
  await page.keyboard.press('Tab'); // son etkileşimi klavye yap: :focus-visible devreye girer
  await page.locator('#qcScanBtn').focus();
  out.focusButton = await page.evaluate(() => `${document.activeElement.id} ${document.activeElement.matches(':focus-visible') ? 'focus-visible' : 'odak-görünmez'}`);
  out.focusRing = await page.evaluate(() => {
    const c = getComputedStyle(document.activeElement);
    return `${c.outlineWidth} ${c.outlineStyle} ${c.outlineColor} offset ${c.outlineOffset}`;
  });
  await page.evaluate(() => document.documentElement.classList.add('dark'));
  out.focusRingDark = await page.evaluate(() => getComputedStyle(document.activeElement).outlineColor);
  await page.evaluate(() => document.documentElement.classList.remove('dark'));

  // 3) Devre dışı: soluk, yasak imleç, gölgesiz, basma kuralı yok
  out.disabled = await page.evaluate(() => {
    const b = document.getElementById('qcScanBtn');
    b.disabled = true;
    const c = getComputedStyle(b);
    const r = { opacity: c.opacity, cursor: c.cursor, boxShadow: c.boxShadow, transform: c.transform };
    b.disabled = false;
    return r;
  });

  // 4) Çalışıyor: aria-busy + döner ikon + etiket, genişlik kilitli; sıfırlayınca özgün içerik birebir
  out.busy = await page.evaluate(() => {
    const b = document.getElementById('qcScanBtn');
    const before = { html: b.innerHTML, minWidth: b.style.minWidth, width: b.offsetWidth };
    window.MacCareUI.motion.setButtonBusy(b, true, 'Taşınıyor…');
    const busy = {
      ariaBusy: b.getAttribute('aria-busy'),
      spin: !!b.querySelector('.animate-spin'),
      label: b.querySelector('.maccare-btn-label') && b.querySelector('.maccare-btn-label').textContent,
      minWidth: b.style.minWidth,
      width: b.offsetWidth,
      cursor: getComputedStyle(b).cursor,
    };
    window.MacCareUI.motion.setButtonBusy(b, false);
    return {
      width: before.width,
      busy,
      restored: b.innerHTML === before.html && b.style.minWidth === before.minWidth && b.getAttribute('aria-busy') === null,
    };
  });

  // 5) Gölgesiz küçük düğme (sekme): basılıyken 0.96 ölçek — Disk Haritası sonuçlarında (IPC taslağıyla)
  await page.goto(`${BASE}/ui/index.html?v=${Date.now()}#disk-haritasi`, { waitUntil: 'load' });
  await loadStub();
  await page.click('#dmScanBtn');
  await page.waitForSelector('#dmBreadcrumb button', { timeout: 8000 });
  await page.waitForTimeout(500);
  await page.locator('#dmTabs [data-tab="top"]').hover();
  await page.mouse.down();
  await page.waitForTimeout(220);
  out.smallPressed = await style('#dmTabs [data-tab="top"]');
  await page.mouse.move(2, 2);
  await page.mouse.up();

  // 6) Hareketi azalt: basma yer değiştirmez (gölge anında kalkar)
  await page.emulateMedia({ reducedMotion: 'reduce' });
  await page.goto(`${BASE}/ui/index.html?v=${Date.now()}#hizli-temizlik`, { waitUntil: 'load' });
  await page.waitForTimeout(500);
  await page.locator('#qcScanBtn').hover();
  await page.mouse.down();
  await page.waitForTimeout(80);
  out.reducedPressed = await style('#qcScanBtn');
  await page.mouse.move(2, 2);
  await page.mouse.up();
  await page.emulateMedia({ reducedMotion: 'no-preference' });

  const checks = {
    reducedMotionPressDoesNotMove: out.reducedPressed.transform === 'none' && out.reducedPressed.boxShadow === 'none',
    shadowedPress: out.shadowedIdle.boxShadow !== 'none' && out.shadowedPressed.transform === 'matrix(1, 0, 0, 1, 2, 2)' && out.shadowedPressed.boxShadow === 'none',
    smallPress: out.smallPressed.transform === 'matrix(0.96, 0, 0, 0.96, 0, 0)',
    focusRing: out.focusButton === 'qcScanBtn focus-visible' && out.focusRing === '3px solid rgb(255, 107, 107) offset 2px',
    focusRingDark: out.focusRingDark === 'rgb(255, 138, 138)',
    disabledStyle: out.disabled.opacity === '0.5' && out.disabled.cursor === 'not-allowed' && out.disabled.boxShadow === 'none' && out.disabled.transform === 'none',
    busyState: out.busy.busy.ariaBusy === 'true' && out.busy.busy.spin && out.busy.busy.label === 'Taşınıyor…' && out.busy.busy.cursor === 'progress',
    busyKeepsWidth: out.busy.busy.minWidth === `${out.busy.width}px` && out.busy.busy.width === out.busy.width,
    busyRestores: out.busy.restored === true,
  };
  return { allPassed: Object.values(checks).every(Boolean), failed: Object.entries(checks).filter(([, ok]) => !ok).map(([name]) => name), checks, details: out };
}
```

Beklenen: `allPassed: true` (basma matrisleri `matrix(1, 0, 0, 1, 2, 2)` / `matrix(0.96, 0, 0, 0.96, 0, 0)`, halka `3px solid rgb(255, 107, 107)`, koyu temada `rgb(255, 138, 138)`).

- [ ] **Adım 4: Görsel kontrol** — Hızlı Temizlik ekranında (`http://127.0.0.1:8766/ui/index.html#hizli-temizlik`) Tab'a basarak ilk üç düğmeye odak halkasını getir ve geniş + dar boyutta (1280×800, 800×600) birer görüntü al (`browser_take_screenshot`); koyu modda (`document.documentElement.classList.add('dark')`) tekrarla. Halka düğmeden kopuk görünmemeli, kırpılmamalı.

- [ ] **Adım 5: Kapılar** — Bölüm 0.3. Beklenen toplam: `598 passed (29 suites)`.

- [ ] **Adım 6: Commit**

```bash
/usr/bin/git add tests/ui_contract.rs ui/index.html ui/app.js ui/diskmap.js
/usr/bin/git commit -m "feat(ui): unified button states and busy state machine" -m "Co-Authored-By: Claude Sonnet 5.5 <noreply@anthropic.com>"
```

### Task 2.3: Hareket sistemi belgesi

**Dosyalar:** Değiştir: `notes/motion/motion-system.md` (§2 #11, §7.2)

- [ ] **Adım 1: Yamayı uygula**

<!-- patch:F2-docs -->
**Yama `F2-docs`** — dosyalar: `notes/motion/motion-system.md`. Kaydet: `.playwright-mcp/patches/F2-docs.patch`

```diff
--- a/notes/motion/motion-system.md
+++ b/notes/motion/motion-system.md
@@ -20,7 +20,7 @@

 ---

-## 2. 10 İşlem → Animasyon Eşleme Tablosu
+## 2. İşlem → Animasyon Eşleme Tablosu

 | # | İşlem (Operation) | Tetikleyici / UI Kaynağı | Hedef Element / ID Sözleşmesi | Animasyon & Görsel Karakter | CSS Sınıfları & Keyframe | JS Çağrısı (`applyOperationMotion`) | Hareketi Azaltma (`reduceMotion`) | Karanlık Tema (`html.dark`) |
 |---|---|---|---|---|---|---|---|---|
@@ -34,6 +34,7 @@
 | **8** | **Finder'da Aç** | `trashOpenBtn`, `dupShowInFinder` butonları | Tıklanan buton veya dosya satırı | Buton merkezinden dışa doğru genişleyen çift retro mürekkep halkası (finder radar ping); buton "Açıldı ✓" durumuna sıçrar. | `animate-finder-launch`, `finderRingExpand` | `applyOperationMotion('open_in_finder', openBtn, { path: '~/.Trash' })` | Buton metni doğrudan güncellenir; halka dalgası oluşmaz. | Dalga halkası `rgba(242, 237, 227, 0.35)` ile görünür kalır. |
 | **9** | **Hata (Sarsıntı)** | IPC hatası, yetkisiz erişim, boş seçim uyarısı | Hatalı buton ve hemen altına açılan satır içi uyarı bandı | Buton şiddetli mekanik sarsıntı yapar (`animate-shake`); altına 2px mürekkep konturlu ve ofset gölgeli **Satır İçi Uyarı Bandı** akordeon gibi açılır (Toast YOK). | `animate-shake`, `animate-inline-alert`, `inlineAlertDrop` | `applyOperationMotion('error', triggerBtn, { message: 'Önce bir hedef seçin', autoDismissMs: 4000 })` | Sarsıntı iptal; uyarı bandı animasyonsuz anında açılır. | Uyarı bandı zemin `#5C2A2A`, yazı `#FFB4AB`, kontur `#FFB4AB`. |
 | **10** | **Boş Durum** | `#dupEmptyState`, `#appsEmptyState`, boştaki maskotlar | Maskot görselleri (`.mascot-character`, hero logoları) | Boş durum maskotu ve robot konuşma balonu sakin nefes alma ve hafif salınım (`gentle bobbing & breathing`) yapar. | `animate-mascot-bob`, `mascotGentleBob` | `applyOperationMotion('empty_idle', mascotElement, { active: true })` | Maskot tamamen statik durur (`transform: none`). | Maskot koyu zemin üzerinde konturlarıyla net seçilir. |
+| **11** | **Düğme Durumları** (basma, klavye odağı, devre dışı, çalışıyor) | Tüm `<button>` öğeleri (global kural; işaretleme değişmez) | `button`, `button[aria-busy="true"]`, `button:disabled` | Gölgeli düğme basılınca 2 px çöker ve gölgesi kalkar; gölgesiz küçük düğme (ikon, çip, sekme) 0.96 ölçeklenir; klavye odağında 3 px mercan halka; devre dışı düğme %50 soluk ve `not-allowed`; çalışan düğme `progress` imleci, dönen ikon ve kısa etiket ("Taşınıyor…") gösterir, genişliği kilitlenir. | `--focus-ring`, `--dur-press`, `.maccare-btn-label` | `MacCareMotion.setButtonBusy(btn, true, 'Taşınıyor…')` / `setButtonBusy(btn, false)` / `buttonReset(btn)` | Basma ve hover yer değiştirmez (`transform: none`); gölge anında kalkar, gölgesiz düğme `brightness(0.92)` olur. | Odak halkası `#FF8A8A`; diğer kurallar aynı. |

 ---

@@ -1218,3 +1219,18 @@
 - Sağlamlık: `paneExit` `animate()` fırlatsa da çözülür (gezinme kilitlenmez); `swapToView`'in kendi adres yazımının `hashchange` yankısı (`shownViewId`) çıkış sürerken son tıklamayı ezmez. Davranışı, plan belgesindeki (`docs/superpowers/plans/2026-10-17-hareket-buton-disk-haritasi.md`) `v1`, `v1b` ve `v1c` tarayıcı betikleri sınar.
 - `direction` seçeneği **uygulanmadı**: yön-farkındalığı kapsam dışıdır; §2 #6 satırındaki JS çağrısı seçeneği artık geçmez.
 - Ölçüm (Chromium, 1280×800): takas ≈ 65–90 ms, toplam ≈ 265–300 ms (CPU yüklüyken bütçeye dayanır; bütçe ≤ 300 ms, `v1` 320 ms'ye kadar tolerans verir).
+
+### 7.2 Düğme durumları (§2 #11)
+
+`ui/index.html` içinde tek blok: **(14) DÜĞME DURUMLARI**. İşaretlemeye dokunmaz; yalnız odak kuralı `:where` ile sıfır özgüllüktedir (yardımcı sınıflar ezebilir).
+
+| Durum | Kural |
+|---|---|
+| Basma (gölgeli) | `button[class*="shadow-["]:active` → `translate(2px, 2px)` ve `box-shadow: none`; hover davranışı olmayan gölgeli düğmeler hover'da 1 px yükselir |
+| Basma (gölgesiz küçük) | ikon, çip, sekme, chevron → `scale(0.96)` |
+| Klavye odağı | `:focus-visible` → 3 px `var(--focus-ring)` halka, 2 px boşluk (`#FF6B6B`; `html.dark` `#FF8A8A`) |
+| Devre dışı | `button:disabled` → `opacity: .5`, `not-allowed`, gölge ve dönüşüm yok |
+| Çalışıyor | `button[aria-busy="true"]` → `cursor: progress`, soluklaşmaz |
+| Hareketi azalt | `prefers-reduced-motion` ve `body.reduce-motion`: hover/basma `transform: none`; gölgesiz düğme `brightness(0.92)` |
+
+JS: `MacCareMotion.setButtonBusy(button, busy, label)` — `busy=true` özgün içeriği bir kez saklar (`WeakMap`), genişliği kilitler, `aria-busy="true"` verir ve etiket verilirse dönen `refresh` ikonu + etiket yazar; `busy=false` (ya da `buttonReset`) özgün içeriği ve genişliği birebir geri yazar. Temizleme/taşıma akışlarının (Genel Bakış, Hızlı Temizlik, Tarayıcı, Çift Dosyalar, Fotoğraflar, Uygulamalar kaldırma, Disk Haritası taşıma) hepsi bu tek durum makinesinden geçer.
```

- [ ] **Adım 2: Commit**

```bash
/usr/bin/git add notes/motion/motion-system.md
/usr/bin/git commit -m "docs(motion): document button states" -m "Co-Authored-By: Claude Sonnet 5.5 <noreply@anthropic.com>"
```

### Task 2.4: Faz 2 inceleme düzeltmeleri (F2b)

Faz 2'nin spec uyum incelemesi dört, kalite incelemesi bir Önemli kusur buldu (bkz. "SDD kararları"); hepsi tarayıcıda yeniden üretildi (`v2b` kırmızı: on bir kontrolün on biri düşer): (1) koyu temada basılan ve devre dışı düğmenin gölgesi kalkmıyor (koyu gölge kuralları `!important`); (2) akışlar `aria-busy` ile birlikte `disabled` da verdiğinden "çalışıyor" imleci `not-allowed` kalıyor (`.maccare-disableable:disabled` özgüllüğü); (3) `focus:outline-none` taşıyan iki `<select>` klavye halkası göstermiyor; (4) `.btn-pulse` animasyonu basma dönüşümünü eziyor; (5) devre dışı düğme hover'da hâlâ basılıyor ve gölgesi geri geliyor (Tailwind `hover:translate-*`/`hover:shadow-*` ve koyu hover gölgesi `button:disabled`ı geçiyor; Genel Bakış taramasında devre dışı kalan `#quickScanBtn`/`#deepScanBtn` bunun gerçek örneği). Aynı turda üç küçük kusur da CSS'te kapanır: geniş gölgesiz düğmeler (grup başlığı) 0.96 ölçeklenmez; anahtar halkası koyuda `--focus-ring` kullanır; etiketli "çalışıyor" içeriği düz düğmelerde hizalı ve aralıklı. Düzeltme yalnız CSS'tir (`ui/index.html`); işaretleme ve JS değişmez, test sayısı değişmez. Bu görev Faz 2 ilk kez uygulanıp incelendikten sonra eklendi; Faz 2'yi sıfırdan yürüten Task 2.3'ten hemen sonra uygular.

**Dosyalar:** Değiştir: `tests/ui_contract.rs` (yeni needle'lar, zayıf needle sıkılaşır), `ui/index.html` ((14) bloğu ve anahtar halkası), `notes/motion/motion-system.md` (§2 #11, §7.2)

- [ ] **Adım 1: Testi güçlendir (önce kırmızı)**

<!-- patch:F2b-tests -->
**Yama `F2b-tests`** — dosyalar: `tests/ui_contract.rs`. Kaydet: `.playwright-mcp/patches/F2b-tests.patch`

```diff
--- a/tests/ui_contract.rs
+++ b/tests/ui_contract.rs
@@ -1307,7 +1307,7 @@
     for needle in [
         "(14) DÜĞME DURUMLARI",
         "--focus-ring",
-        ":focus-visible {",
+        "summary, [role=\"tab\"], [tabindex]:not([tabindex=\"-1\"])):focus-visible {",
         "button:disabled {",
         "button[aria-busy=\"true\"] { cursor: progress; }",
         "transform: translate(2px, 2px);",
@@ -1316,6 +1316,15 @@
         "body.reduce-motion button:hover, body.reduce-motion button:active { transform: none !important; }",
         "html.dark { --focus-ring: #FF8A8A; }",
         ":not([class*=\"hover:\"]):hover",
+        "button[aria-busy=\"true\"]:disabled:not(.maccare-switch) { opacity: 1; cursor: progress; }",
+        "html.dark button[class*=\"shadow-[\"]:active:not(:disabled):not([aria-busy=\"true\"]),\n    html.dark button:disabled { box-shadow: none !important; }",
+        "button:disabled:hover { box-shadow: none; transform: none; }",
+        "html.dark button:disabled:hover { box-shadow: none !important; }",
+        "html [class*=\"focus:outline-none\"]:focus-visible { outline: 3px solid var(--focus-ring); outline-offset: 2px; }",
+        "button.btn-pulse:active:not(:disabled) { animation: none; }",
+        ":is(.flex-1, .w-full):active",
+        "button[aria-busy=\"true\"]:not(.hidden):has(> .maccare-btn-label) {",
+        ".maccare-switch:focus-visible { outline: 3px solid var(--focus-ring); outline-offset: 2px; }",
     ] {
         assert!(INDEX_HTML.contains(needle), "index.html {needle} içermeli");
     }
```

```bash
rtk cargo test --test ui_contract
```

Beklenen: yalnız `button_states_have_one_rule_set_and_one_state_machine` **başarısız** (`index.html button[aria-busy="true"]:disabled:not(.maccare-switch) { opacity: 1; cursor: progress; } içermeli`); diğer 35 test geçer.

- [ ] **Adım 2: Tarayıcıda kırmızıyı gör** (önizleme sunucusu çalışırken; `ui/index.html` hâlâ Faz 2 hâlinde). Betiği `.playwright-mcp/v2b.js` olarak kaydet ve çalıştır (kendi sayfasında koşar; koordinatla basar, çünkü nabızlı düğme `hover()` için "kararsız" sayılır):

`.playwright-mcp/v2b.js`:

```js
async (page) => {
  const BASE = 'http://127.0.0.1:8766'; // önizleme sunucusu, ör. http://127.0.0.1:8766
  const out = {};
  const tab = await page.context().newPage(); // karanlık tema ve emulateMedia ortak sayfaya sızmasın
  // `active`, aynı çağrıda ölçülür: fare durumu iki çağrı arasında düşse de ölçüm tutarlı kalır
  const style = (selector) => tab.evaluate((s) => {
    const el = document.querySelector(s);
    const c = getComputedStyle(el);
    return { transform: c.transform, boxShadow: c.boxShadow, filter: c.filter, cursor: c.cursor, opacity: c.opacity, active: el.matches(':active') };
  }, selector);
  // Koordinatla basar (hover() nabız gibi sürekli animasyonlu öğeyi "kararsız" sayıp bekler). Fare olayı
  // ortam yüzünden `:active` kurmazsa en çok üç kez yeniden dener; CSS yanlışsa `:active` olsa da kontrol düşer.
  const press = async (selector, ms = 220) => {
    let result;
    for (let attempt = 0; attempt < 3; attempt += 1) {
      const point = await tab.evaluate(async (s) => {
        const el = document.querySelector(s);
        el.scrollIntoView({ block: 'center', behavior: 'instant' }); // yumuşak kaydırma konumu bayatlatmasın
        await new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve)));
        const r = el.getBoundingClientRect();
        return { x: r.x + r.width / 2, y: r.y + r.height / 2 };
      }, selector);
      await tab.mouse.move(2, 2);
      await tab.mouse.move(point.x, point.y, { steps: 3 });
      await tab.mouse.down();
      await tab.waitForTimeout(ms);
      result = await style(selector);
      await tab.mouse.move(2, 2);
      await tab.mouse.up();
      if (result.active) break;
    }
    return result;
  };
  // Fareyi düğmenin üstüne getirir (basmaz): `:hover` kurulmazsa en çok üç kez yeniden dener
  const hoverOver = async (selector) => {
    let result;
    for (let attempt = 0; attempt < 3; attempt += 1) {
      const point = await tab.evaluate(async (s) => {
        const el = document.querySelector(s);
        el.scrollIntoView({ block: 'center', behavior: 'instant' });
        await new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve)));
        const r = el.getBoundingClientRect();
        return { x: r.x + r.width / 2, y: r.y + r.height / 2 };
      }, selector);
      await tab.mouse.move(2, 2);
      await tab.mouse.move(point.x, point.y, { steps: 3 });
      await tab.waitForTimeout(220);
      result = await tab.evaluate((s) => {
        const el = document.querySelector(s);
        const c = getComputedStyle(el);
        return { transform: c.transform, boxShadow: c.boxShadow, hover: el.matches(':hover') };
      }, selector);
      await tab.mouse.move(2, 2);
      if (result.hover) break;
    }
    return result;
  };
  // Sınama düğmesini etkin ekrana ekler (kendi sınıflarıyla), açıkça kaldırılır
  const addButton = (id, className, html) => tab.evaluate(({ id, className, html }) => {
    const host = document.querySelector('.view-pane:not(.hidden)');
    const b = document.createElement('button');
    b.id = id;
    b.type = 'button';
    b.className = className;
    b.innerHTML = html;
    b.style.margin = '8px';
    host.appendChild(b);
  }, { id, className, html });
  try {
    await tab.setViewportSize({ width: 1280, height: 800 });
    await tab.goto(`${BASE}/ui/index.html?v=${Date.now()}#hizli-temizlik`, { waitUntil: 'load' });
    await tab.waitForTimeout(700);

    // 1) Koyu tema: basılan gölgeli düğmenin gölgesi kalkar (koyu gölge kuralları !important'tır)
    await tab.evaluate(() => document.documentElement.classList.add('dark'));
    out.darkPressed = await press('#qcScanBtn');
    out.darkDisabled = await tab.evaluate(() => {
      const b = document.getElementById('qcScanBtn');
      b.disabled = true;
      const c = getComputedStyle(b);
      const r = { boxShadow: c.boxShadow, opacity: c.opacity };
      b.disabled = false;
      return r;
    });
    await tab.emulateMedia({ reducedMotion: 'reduce' });
    out.darkReducedPressed = await press('#qcScanBtn', 80);
    await tab.emulateMedia({ reducedMotion: 'no-preference' });
    await tab.evaluate(() => document.documentElement.classList.remove('dark'));

    // 2) Çalışıyor + disabled (akışların gerçek durumu): imleç `progress`, soluklaşmaz
    out.busyDisabled = await tab.evaluate(() => {
      const b = document.getElementById('qcScanBtn');
      b.disabled = true;
      window.MacCareUI.motion.setButtonBusy(b, true, 'Taşınıyor…');
      const c = getComputedStyle(b);
      const r = { cursor: c.cursor, opacity: c.opacity };
      window.MacCareUI.motion.setButtonBusy(b, false);
      b.disabled = false;
      return r;
    });

    // 3) Yardımcı sınıf halkayı kapatsa da (focus:outline-none: iki <select>) klavye halkası görünür
    const selectClass = await tab.evaluate(() => document.getElementById('dupSortSelect').className);
    await tab.evaluate((className) => {
      const select = document.createElement('select');
      select.id = 'v2bSelect';
      select.className = className; // gerçek sıralama seçicisiyle aynı sınıflar (focus:outline-none dahil)
      select.innerHTML = '<option>a</option>';
      document.querySelector('.view-pane:not(.hidden)').appendChild(select);
    }, selectClass);
    await tab.keyboard.press('Tab'); // son etkileşimi klavye yap
    await tab.locator('#v2bSelect').focus();
    out.selectRing = await tab.evaluate((className) => {
      const select = document.getElementById('v2bSelect');
      const c = getComputedStyle(select);
      return { hasUtility: className.includes('focus:outline-none'), focusVisible: select.matches(':focus-visible'), ring: `${c.outlineWidth} ${c.outlineStyle} ${c.outlineColor} offset ${c.outlineOffset}` };
    }, selectClass);

    // 4) Anahtar (.maccare-switch) halkası koyu temada `--focus-ring` rengini kullanır
    await addButton('v2bSwitch', 'maccare-switch', '<span class="maccare-switch-knob"></span>');
    await tab.evaluate(() => document.documentElement.classList.add('dark'));
    out.switchRingDark = await tab.evaluate(() => {
      const b = document.getElementById('v2bSwitch');
      b.focus();
      return { focusVisible: b.matches(':focus-visible'), color: getComputedStyle(b).outlineColor };
    });
    await tab.evaluate(() => document.documentElement.classList.remove('dark'));

    // 5) CTA nabzı (.btn-pulse) basma dönüşümünü ezmez
    await tab.evaluate(() => document.getElementById('qcScanBtn').classList.add('btn-pulse'));
    out.pulsePressed = await press('#qcScanBtn');
    await tab.evaluate(() => document.getElementById('qcScanBtn').classList.remove('btn-pulse'));

    // 6) Geniş gölgesiz düğme (grup başlığı gibi) 0.96 ölçeklenmez, yalnız koyulaşır
    await addButton('v2bWide', 'flex-1 text-left cursor-pointer', 'Geniş düğme');
    out.widePressed = await press('#v2bWide');

    // 6b) Devre dışı düğme hover'da da basılmaz, gölgesi geri gelmez (Tailwind hover yardımcıları ve koyu hover gölgesi geçmemeli)
    await addButton('v2bDisabled', 'px-4 py-2 rounded-xl border-2 border-[#2C3442] shadow-[3px_3px_0px_#2C3442] hover:translate-x-[2px] hover:translate-y-[2px] hover:shadow-[1px_1px_0px_#2C3442]', 'Devre dışı');
    await tab.evaluate(() => { document.getElementById('v2bDisabled').disabled = true; });
    out.disabledHoverLight = await hoverOver('#v2bDisabled');
    await tab.evaluate(() => document.documentElement.classList.add('dark'));
    out.disabledHoverDark = await hoverOver('#v2bDisabled');
    await tab.evaluate(() => document.documentElement.classList.remove('dark'));

    // 7) Çalışıyor + etiket: düz bir düğmede (Genel Bakış "Çöpe Taşı" gibi) ikon ve etiket hizalı, 8 px aralıklı
    await addButton('v2bPlain', 'px-5 py-3 rounded-xl border-2 border-[#2C3442]', 'Çöpe Taşı');
    out.busyLayout = await tab.evaluate(() => {
      const b = document.getElementById('v2bPlain');
      window.MacCareUI.motion.setButtonBusy(b, true, 'Taşınıyor…');
      // offset* ölçüleri yerleşimi verir (dönen ikonun ve Faz 3'ün etiket girişinin dönüşümünden etkilenmez)
      const icon = b.querySelector('.material-symbols-outlined');
      const label = b.querySelector('.maccare-btn-label');
      const r = {
        display: getComputedStyle(b).display,
        gap: label.offsetLeft - (icon.offsetLeft + icon.offsetWidth),
        centerOffset: Math.round(Math.abs(icon.offsetTop + icon.offsetHeight / 2 - (label.offsetTop + label.offsetHeight / 2))),
      };
      window.MacCareUI.motion.setButtonBusy(b, false);
      return r;
    });
  } finally {
    await tab.close();
  }

  const checks = {
    darkPressRemovesShadow: out.darkPressed.boxShadow === 'none' && out.darkPressed.transform === 'matrix(1, 0, 0, 1, 2, 2)',
    darkDisabledRemovesShadow: out.darkDisabled.boxShadow === 'none' && out.darkDisabled.opacity === '0.5',
    darkReducedPressDoesNotMove: out.darkReducedPressed.transform === 'none' && out.darkReducedPressed.boxShadow === 'none',
    busyDisabledCursor: out.busyDisabled.cursor === 'progress' && out.busyDisabled.opacity === '1',
    selectRing: out.selectRing.hasUtility && out.selectRing.focusVisible && out.selectRing.ring === '3px solid rgb(255, 107, 107) offset 2px',
    switchRingDark: out.switchRingDark.focusVisible && out.switchRingDark.color === 'rgb(255, 138, 138)',
    pulsePressStillPresses: out.pulsePressed.transform === 'matrix(1, 0, 0, 1, 2, 2)' && out.pulsePressed.boxShadow === 'none',
    wideButtonDoesNotScale: out.widePressed.transform === 'none' && out.widePressed.filter === 'brightness(0.94)',
    disabledHoverLight: out.disabledHoverLight.transform === 'none' && out.disabledHoverLight.boxShadow === 'none',
    disabledHoverDark: out.disabledHoverDark.transform === 'none' && out.disabledHoverDark.boxShadow === 'none',
    busyLabelLayout: /flex/.test(out.busyLayout.display) && out.busyLayout.gap >= 6 && out.busyLayout.gap <= 10 && out.busyLayout.centerOffset <= 2,
  };
  return { allPassed: Object.values(checks).every(Boolean), failed: Object.entries(checks).filter(([, ok]) => !ok).map(([name]) => name), checks, details: out };
}
```

Beklenen (düzeltmeden önce): `allPassed: false`, on bir kontrolün hepsi `failed` listesinde. Tipik ayrıntı: `darkPressed.boxShadow` = `rgba(242, 237, 227, 0.18) 3px 3px 0px 0px`, `busyDisabled.cursor` = `not-allowed`, `selectRing.ring` = `2px solid rgba(0, 0, 0, 0) offset 2px`, `pulsePressed.transform` = `matrix(1.00…, …)`, `widePressed.transform` = `matrix(0.96, 0, 0, 0.96, 0, 0)`, `disabledHoverLight` = `{ transform: "matrix(1, 0, 0, 1, 2, 2)", boxShadow: "…1px 1px 0px 0px" }`, `busyLayout` = `{ display: "block", gap: 0, centerOffset: 4 }`.

- [ ] **Adım 3: Düzeltmeyi uygula**

<!-- patch:F2b-impl -->
**Yama `F2b-impl`** — dosyalar: `ui/index.html`. Kaydet: `.playwright-mcp/patches/F2b-impl.patch`

```diff
--- a/ui/index.html
+++ b/ui/index.html
@@ -648,7 +648,7 @@
       transition: transform 160ms ease;
     }
     .maccare-switch.is-on .maccare-switch-knob { transform: translateX(24px); }
-    .maccare-switch:focus-visible { outline: 3px solid #FF6B6B; outline-offset: 2px; }
+    .maccare-switch:focus-visible { outline: 3px solid var(--focus-ring); outline-offset: 2px; }
     .maccare-switch:disabled { opacity: 0.6; cursor: progress; }
     /* L2: ekran geçişinde programatik başlık odağı görsel halka çizmesin */
     .view-pane h1[tabindex="-1"]:focus { outline: none; }
@@ -693,9 +693,33 @@
     body.reduce-motion button:not([class*="shadow-["]):not(.maccare-switch):active:not(:disabled):not([aria-busy="true"]) { filter: brightness(0.92); }
     /* Devre dışı: tek standart (.maccare-disableable:disabled ile birebir) */
     button:disabled { opacity: 0.5; cursor: not-allowed; box-shadow: none; transform: none; }
-    /* Çalışıyor: soluklaşmaz, ilerleme imleci */
+    /* Çalışıyor: soluklaşmaz, ilerleme imleci (akışlar aria-busy ile birlikte disabled da verir: imleç disabled kuralını geçmeli) */
     button[aria-busy="true"] { cursor: progress; }
-    button[aria-busy="true"]:disabled:not(.maccare-switch) { opacity: 1; }
+    button[aria-busy="true"]:disabled:not(.maccare-switch) { opacity: 1; cursor: progress; }
+    /* Koyu tema: koyu gölge yardımcı kuralları !important'tır; basma ve devre dışı gölgesi onları geçmeli */
+    html.dark button[class*="shadow-["]:active:not(:disabled):not([aria-busy="true"]),
+    html.dark button:disabled { box-shadow: none !important; }
+    /* Devre dışı düğme hover'da da basılmaz, gölgesi geri gelmez: Tailwind hover:translate-* ve hover:shadow-* (0,2,0)
+       ile koyu hover gölgesi (0,3,1) `button:disabled`ı (0,1,1 ve 0,2,2) geçiyordu */
+    button:disabled:hover { box-shadow: none; transform: none; }
+    html.dark button:disabled:hover { box-shadow: none !important; }
+    /* Yardımcı sınıf halkayı kapatsa da (focus:outline-none) klavye halkası görünür kalır; html öneki
+       özgüllüğü (0,2,1)'e çıkarıp Tailwind'in focus:outline-none yardımcısını (0,2,0) geçirir */
+    html [class*="focus:outline-none"]:focus-visible { outline: 3px solid var(--focus-ring); outline-offset: 2px; }
+    /* CTA nabzı basma dönüşümünü ezmesin: basılırken nabız durur */
+    button.btn-pulse:active:not(:disabled) { animation: none; }
+    /* Geniş gölgesiz düğmeler (grup başlığı gibi) 0.96 ölçeklenmez; basılınca yalnız koyulaşır */
+    button:not([class*="shadow-["]):not(.maccare-switch):is(.flex-1, .w-full):active:not(:disabled):not([aria-busy="true"]) {
+      transform: none;
+      filter: brightness(0.94);
+    }
+    /* Çalışıyor + etiket: ikon ve etiket, düğmenin görüntüleme türünden bağımsız hizalı ve aralıklı */
+    button[aria-busy="true"]:not(.hidden):has(> .maccare-btn-label) {
+      display: inline-flex;
+      align-items: center;
+      justify-content: center;
+      gap: 0.5rem;
+    }
   </style>
 </head>
 <body class="bg-[#FFF8EC] font-body-md text-body-md text-on-surface antialiased min-h-screen">
```

Bütünlük — uygulamadan sonra `shasum -a 256 ui/index.html tests/ui_contract.rs` şunu vermeli:

```text
e479616038feeff4f901e5953f4b9f7f3fb55b410668e2e9c05e186784ed88cf  ui/index.html
6ee82627c86c34fbb34a7a91b879b56fdaf41c28bada34f9b6e5028b5da5be7c  tests/ui_contract.rs
```

- [ ] **Adım 4: Yeşili gör**

```bash
rtk cargo test --test ui_contract
```

Beklenen: ui_contract 36 test geçer.

- [ ] **Adım 5: Tarayıcıda yeşil:** `.playwright-mcp/v2b.js` dosyasını yeniden çalıştır. Beklenen: `allPassed: true`. Ardından `.playwright-mcp/v2.js` ve (gerileme yok) `.playwright-mcp/v1.js`, `.playwright-mcp/v1b.js`, `.playwright-mcp/v1c.js` hâlâ `allPassed: true` vermeli.

- [ ] **Adım 6: Kapılar** — Bölüm 0.3. Beklenen toplam: `598 passed (29 suites)` (test sayısı değişmedi).

- [ ] **Adım 7: Commit**

```bash
/usr/bin/git add tests/ui_contract.rs ui/index.html
/usr/bin/git commit -m "fix(ui): make the button press, busy cursor, keyboard ring and pulse rules win over utility and dark-theme overrides" -m "Co-Authored-By: Claude Sonnet 5.5 <noreply@anthropic.com>"
```

- [ ] **Adım 8: Belge düzeltmeleri** (koyu tema, çalışıyor imleci, `<select>` halkası, nabız, geniş düğmeler; "genişliği kilitlenir" → küçülmez):

<!-- patch:F2b-docs -->
**Yama `F2b-docs`** — dosyalar: `notes/motion/motion-system.md`. Kaydet: `.playwright-mcp/patches/F2b-docs.patch`

```diff
--- a/notes/motion/motion-system.md
+++ b/notes/motion/motion-system.md
@@ -34,7 +34,7 @@
 | **8** | **Finder'da Aç** | `trashOpenBtn`, `dupShowInFinder` butonları | Tıklanan buton veya dosya satırı | Buton merkezinden dışa doğru genişleyen çift retro mürekkep halkası (finder radar ping); buton "Açıldı ✓" durumuna sıçrar. | `animate-finder-launch`, `finderRingExpand` | `applyOperationMotion('open_in_finder', openBtn, { path: '~/.Trash' })` | Buton metni doğrudan güncellenir; halka dalgası oluşmaz. | Dalga halkası `rgba(242, 237, 227, 0.35)` ile görünür kalır. |
 | **9** | **Hata (Sarsıntı)** | IPC hatası, yetkisiz erişim, boş seçim uyarısı | Hatalı buton ve hemen altına açılan satır içi uyarı bandı | Buton şiddetli mekanik sarsıntı yapar (`animate-shake`); altına 2px mürekkep konturlu ve ofset gölgeli **Satır İçi Uyarı Bandı** akordeon gibi açılır (Toast YOK). | `animate-shake`, `animate-inline-alert`, `inlineAlertDrop` | `applyOperationMotion('error', triggerBtn, { message: 'Önce bir hedef seçin', autoDismissMs: 4000 })` | Sarsıntı iptal; uyarı bandı animasyonsuz anında açılır. | Uyarı bandı zemin `#5C2A2A`, yazı `#FFB4AB`, kontur `#FFB4AB`. |
 | **10** | **Boş Durum** | `#dupEmptyState`, `#appsEmptyState`, boştaki maskotlar | Maskot görselleri (`.mascot-character`, hero logoları) | Boş durum maskotu ve robot konuşma balonu sakin nefes alma ve hafif salınım (`gentle bobbing & breathing`) yapar. | `animate-mascot-bob`, `mascotGentleBob` | `applyOperationMotion('empty_idle', mascotElement, { active: true })` | Maskot tamamen statik durur (`transform: none`). | Maskot koyu zemin üzerinde konturlarıyla net seçilir. |
-| **11** | **Düğme Durumları** (basma, klavye odağı, devre dışı, çalışıyor) | Tüm `<button>` öğeleri (global kural; işaretleme değişmez) | `button`, `button[aria-busy="true"]`, `button:disabled` | Gölgeli düğme basılınca 2 px çöker ve gölgesi kalkar; gölgesiz küçük düğme (ikon, çip, sekme) 0.96 ölçeklenir; klavye odağında 3 px mercan halka; devre dışı düğme %50 soluk ve `not-allowed`; çalışan düğme `progress` imleci, dönen ikon ve kısa etiket ("Taşınıyor…") gösterir, genişliği kilitlenir. | `--focus-ring`, `--dur-press`, `.maccare-btn-label` | `MacCareMotion.setButtonBusy(btn, true, 'Taşınıyor…')` / `setButtonBusy(btn, false)` / `buttonReset(btn)` | Basma ve hover yer değiştirmez (`transform: none`); gölge anında kalkar, gölgesiz düğme `brightness(0.92)` olur. | Odak halkası `#FF8A8A`; diğer kurallar aynı. |
+| **11** | **Düğme Durumları** (basma, klavye odağı, devre dışı, çalışıyor) | Tüm `<button>` öğeleri (global kural; işaretleme değişmez) | `button`, `button[aria-busy="true"]`, `button:disabled` | Gölgeli düğme basılınca 2 px çöker ve gölgesi kalkar; gölgesiz küçük düğme (ikon, çip, sekme) 0.96 ölçeklenir (geniş olanlar yalnız koyulaşır); klavye odağında 3 px mercan halka; devre dışı düğme %50 soluk ve `not-allowed`; çalışan düğme `progress` imleci, dönen ikon ve kısa etiket ("Taşınıyor…") gösterir, genişliği küçülmez (`min-width` kilidi). | `--focus-ring`, `--dur-press`, `.maccare-btn-label` | `MacCareMotion.setButtonBusy(btn, true, 'Taşınıyor…')` / `setButtonBusy(btn, false)` / `buttonReset(btn)` | Basma ve hover yer değiştirmez (`transform: none`); gölge anında kalkar, gölgesiz düğme `brightness(0.92)` (geniş olanlar `0.94`) olur. | Odak halkası `#FF8A8A`; basma ve devre dışı gölgesi, koyu gölge kuralları (`!important`) geçilerek kalkar. |

 ---

@@ -1222,15 +1222,17 @@

 ### 7.2 Düğme durumları (§2 #11)

-`ui/index.html` içinde tek blok: **(14) DÜĞME DURUMLARI**. İşaretlemeye dokunmaz; yalnız odak kuralı `:where` ile sıfır özgüllüktedir (yardımcı sınıflar ezebilir).
+`ui/index.html` içinde tek blok: **(14) DÜĞME DURUMLARI**. İşaretlemeye dokunmaz; odak kuralı `:where(…)` içindedir ama `:focus-visible` (0,1,0) özgüllük taşır: tek sınıflı yardımcıları (`outline-none`) kaynak sırasıyla geçer, `focus:outline-none` (0,2,0) ise ezer; ikincisi için aşağıdaki ek kural vardır.

 | Durum | Kural |
 |---|---|
 | Basma (gölgeli) | `button[class*="shadow-["]:active` → `translate(2px, 2px)` ve `box-shadow: none`; hover davranışı olmayan gölgeli düğmeler hover'da 1 px yükselir |
-| Basma (gölgesiz küçük) | ikon, çip, sekme, chevron → `scale(0.96)` |
-| Klavye odağı | `:focus-visible` → 3 px `var(--focus-ring)` halka, 2 px boşluk (`#FF6B6B`; `html.dark` `#FF8A8A`) |
-| Devre dışı | `button:disabled` → `opacity: .5`, `not-allowed`, gölge ve dönüşüm yok |
-| Çalışıyor | `button[aria-busy="true"]` → `cursor: progress`, soluklaşmaz |
-| Hareketi azalt | `prefers-reduced-motion` ve `body.reduce-motion`: hover/basma `transform: none`; gölgesiz düğme `brightness(0.92)` |
+| Basma (gölgesiz küçük) | ikon, çip, sekme, chevron → `scale(0.96)`; geniş olanlar (`.flex-1`, `.w-full`: grup başlığı gibi) ölçeklenmez, yalnız `brightness(0.94)` olur |
+| Klavye odağı | `:focus-visible` → 3 px `var(--focus-ring)` halka, 2 px boşluk (`#FF6B6B`; `html.dark` `#FF8A8A`); `focus:outline-none` yardımcı sınıfı halkayı kapatamaz (`html [class*="focus:outline-none"]:focus-visible`) |
+| Devre dışı | `button:disabled` → `opacity: .5`, `not-allowed`, gölge ve dönüşüm yok; hover'da da basılmaz, gölge geri gelmez (`button:disabled:hover`; koyu temada `html.dark button:disabled` ve `html.dark button:disabled:hover`) |
+| Çalışıyor | `button[aria-busy="true"]` → `cursor: progress`, soluklaşmaz. Akışlar `aria-busy` ile birlikte `disabled` da verir: `button[aria-busy="true"]:disabled` imleci `.maccare-disableable:disabled` kuralının üstüne çıkarır. Etiketli içerik (`:has(> .maccare-btn-label)`) `inline-flex` ve 8 px aralıkla hizalanır |
+| Hareketi azalt | `prefers-reduced-motion` ve `body.reduce-motion`: hover/basma `transform: none`; gölgesiz düğme `brightness(0.92)` (geniş olanlar `0.94`) |
+| Koyu tema | koyu gölge kuralları (`html.dark .shadow-[…]`) `!important` olduğundan basılan gölgeli düğmenin ve devre dışı düğmenin gölgesi `html.dark button… { box-shadow: none !important; }` ile kalkar |
+| CTA nabzı | `button.btn-pulse:active` → `animation: none`: nabız basma dönüşümünü ezmez |

-JS: `MacCareMotion.setButtonBusy(button, busy, label)` — `busy=true` özgün içeriği bir kez saklar (`WeakMap`), genişliği kilitler, `aria-busy="true"` verir ve etiket verilirse dönen `refresh` ikonu + etiket yazar; `busy=false` (ya da `buttonReset`) özgün içeriği ve genişliği birebir geri yazar. Temizleme/taşıma akışlarının (Genel Bakış, Hızlı Temizlik, Tarayıcı, Çift Dosyalar, Fotoğraflar, Uygulamalar kaldırma, Disk Haritası taşıma) hepsi bu tek durum makinesinden geçer.
+JS: `MacCareMotion.setButtonBusy(button, busy, label)` — `busy=true` özgün içeriği bir kez saklar (`WeakMap`), genişliğini küçülmeyecek biçimde kilitler (`min-width`; etiket daha genişse düğme büyür), `aria-busy="true"` verir ve etiket verilirse dönen `refresh` ikonu + etiket yazar; `busy=false` (ya da `buttonReset`) özgün içeriği ve genişliği birebir geri yazar. Temizleme/taşıma akışlarının (Genel Bakış, Hızlı Temizlik, Tarayıcı, Çift Dosyalar, Fotoğraflar, Uygulamalar kaldırma, Disk Haritası taşıma) hepsi bu tek durum makinesinden geçer.
```

```bash
/usr/bin/git add notes/motion/motion-system.md
/usr/bin/git commit -m "docs(motion): record the button state fixes" -m "Co-Authored-By: Claude Sonnet 5.5 <noreply@anthropic.com>"
```

---

## Faz 3 — Buton sonrası yanıt animasyonları (G2)

**Kabul:** başarıda düğme mint dolgu + "N öğe · X ✓" sayacı gösterir ve `RESULT_HOLD_MS` sonra özgün içeriğine **birebir** döner; hatada başarı asla gösterilmez; geç gelen `busy=false` sonucu bozmaz; eski `btn-status-success` kaldırıldı; envanterdeki her uzun eylem için geri bildirim var ya da gerekçeli "gerekmez" kaydı; satır içi bant yatay kartta bile kendi satırında açılır (dar pencerede dikey şeride sıkışmaz) ve tetikleyici düğmeyi yerinden oynatmaz; koyu temada başarı yazısı okunur (≥ 4,5:1); elle yazılmış döndürücü kalmaz (dört kısa eylem de tek durum makinesinden geçer); sayaç düğme genişliğini oynatmaz (birim son değerinki, rakamlar eşit genişlikte) ve eksiye düşmez; kart uçuşu 620 ms sürer (son dört madde Task 3.5 ve 3.6'da, inceleme düzeltmeleriyle gelir).

### Task 3.1: Düğme geri bildirim envanteri

**Dosyalar:** Oluştur: `notes/motion/button-feedback-inventory.md`

- [ ] **Adım 1: Yamayı uygula** (68 tıklama işleyicisi tarandı; gruplanmış envanter)

<!-- patch:F3-inventory -->
**Yama `F3-inventory`** — dosyalar: `notes/motion/button-feedback-inventory.md`. Kaydet: `.playwright-mcp/patches/F3-inventory.patch`

```diff
--- /dev/null
+++ b/notes/motion/button-feedback-inventory.md
@@ -0,0 +1,66 @@
+# Düğme Geri Bildirim Envanteri
+
+**Tarih:** 2026-10-17 (Faz 3 sonu) · **Kaynak:** `ui/app.js` ve `ui/diskmap.js` içindeki tüm `addEventListener('click', …)` işleyicileri (68 yer) ve bağlandıkları düğmeler.
+**Sözlük:** *Süre* — **anlık** (arayüz durumu), **kısa** (< 1 sn IPC / Finder), **uzun** (tarama, taşıma). *Geri bildirim* — **var** (mevcut), **eklenecek (Faz 6)** (elle yazılmış değişim `setButtonBusy` / `buttonResult` sistemine taşınabilir), **gerekmez** (gerekçeyle).
+**Kural:** Sıfır Toast — geri bildirim tetikleyicinin yanında (düğme durumu + satır içi bant). Taşıma/silme düğmeleri her zaman ayrı onaydan sonra çalışır.
+
+## Taşıma ve kaldırma eylemleri (uzun, onaylı)
+
+Hepsi: onay penceresi → `MacCareMotion.setButtonBusy(btn, true, 'Taşınıyor…')` (Faz 2) → IPC → `showResultMotion(btn, ok, message, { metrics })` → `buttonResult` (Faz 3: "N öğe · X ✓", 2,4 sn sonra özgün içerik) ya da hata durumunda sarsıntı + uyarı bandı.
+
+| Düğme | Ekran | Süre | Geri bildirim |
+|---|---|---|---|
+| `cleanBtn` | Genel Bakış | uzun | var |
+| `qcCleanBtn` | Hızlı Temizlik | uzun | var |
+| `browserCleanBtn` | Tarayıcı Temizliği | uzun | var |
+| `dupCleanBtn` | Çift Dosyalar | uzun | var |
+| `photosCleanBtn` | Fotoğraflar | uzun | var |
+| `.app-uninstall-btn` | Uygulamalar | uzun | var (kalıntı penceresi + "Kaldırılıyor…" + sonuç) |
+| `dmTrashBtn` | Disk Haritası | uzun | var (Faz 2 + 3; ≥ 100 öğede ek uyarı) |
+
+## Tarama başlatma (uzun) ve yeniden tarama (anlık)
+
+| Düğme | Süre | Geri bildirim | Gerekçe |
+|---|---|---|---|
+| `quickScanBtn`, `deepScanBtn`, `qcScanBtn`, `browserScanBtn`, `dupScanBtn`, `photosScanBtn`, `appsScanBtn`, `startupScanBtn`, `dmScanBtn` | uzun | var | `runScanFlow`: ilerleme paneli (gerçek sayaçlar) ve hata bandı; tarama yalnız bu düğmelerle başlar |
+| `dmCancelBtn` | anlık | var | ilerleme paneli kapanır; iptal metni satır içi bantta |
+| `overviewRescanBtn`, `qcRescanBtn`, `browserRescanBtn`, `dupRescanBtn`, `photosRescanBtn`, `appsRescanBtn`, `startupRescanBtn`, `dmRescanBtn` | anlık | gerekmez | ekran anında boşta durumuna döner; durum değişimi geri bildirimdir |
+
+## Klasör seçme, Finder ve sistem ayarları (kısa)
+
+| Düğme | Süre | Geri bildirim | Gerekçe |
+|---|---|---|---|
+| `dupSelectFolderBtn`, `photosSelectFolderBtn`, `dmSelectFolderBtn` | kısa | var | seçilen yol çipe/etikete yazılır; "Klasör seçilmedi" satır içi bant |
+| Klasör çipleri (`[data-folder]`, Çift Dosyalar / Fotoğraflar / Disk Haritası) | anlık | var | `applyOperationMotion('select_folder')` çip yaylanması + "SEÇİLDİ" pulu |
+| `dmRevealBtn`, satırlardaki "Finder'da göster", Çift Dosyalar "Finder'da göster" | kısa | var | `applyOperationMotion('open_in_finder')` |
+| `trashOpenBtn` | kısa | eklenecek (Faz 6) | elle yazılmış "Açılıyor…" değişimi + `open_in_finder`; `setButtonBusy`'e taşınabilir |
+| `trashMeasureBtn` | kısa | eklenecek (Faz 6) | elle yazılmış "Ölçülüyor…" değişimi + sonuç bandı |
+| `fdaOpenSettingsBtn`, `startupOpenLoginItemsBtn` | kısa | gerekmez | Sistem Ayarları açılır (uygulama odağı değişir); bant/pano kapanması yeterli |
+
+## Yenile ve kaydet (kısa)
+
+| Düğme | Süre | Geri bildirim | Gerekçe |
+|---|---|---|---|
+| `sysMonitorRefreshBtn` | kısa | eklenecek (Faz 6) | elle yazılmış "Güncelleniyor…" değişimi + `refresh_gauge`; `setButtonBusy`'e taşınabilir |
+| `statsRefreshBtn` | kısa | var | `animate-spin` + `refresh_gauge`; içerik değişmediği için ayrı iş yok |
+| `settingsSaveBtn` | kısa | eklenecek (Faz 6) | elle yazılmış "Kaydediliyor…" değişimi + `showResultMotion`; `setButtonBusy` + `buttonResult`'a taşınabilir |
+
+## Başlangıç öğeleri
+
+| Düğme | Süre | Geri bildirim | Gerekçe |
+|---|---|---|---|
+| `[role="switch"][data-startup-index]` | kısa | var | kapatırken onay penceresi; çalışırken `aria-busy` + `disabled`; hata satır içi bantta |
+
+## Anlık arayüz durumu düğmeleri (geri bildirim gerekmez)
+
+| Düğme | Gerekçe |
+|---|---|
+| Kenar çubuğu bağlantıları (`.nav-item[data-view]`), `goBrowserCleanBtn` | ekran geçişi (çıkış → takas → giriş) geri bildirimdir |
+| Filtre/kategori çipleri (Tarayıcı, Çift Dosyalar türü, Fotoğraflar, İstatistik kategorileri), `appsFilterAll` / `appsFilterUser` / `appsFilterSystem`, `statsRangeAll` / `statsRange30` | seçili durum anında görünür (`syncChipGroupActive`, aktif sınıf) |
+| `dupSelectRecommendedBtn`, `dupSelectNoneBtn`, liste içi `[data-more]` / `[data-toggle]`, fotoğraf onay kutusu ve küçük resim | liste anında yeniden çizilir |
+| Işık kutusu (`photoLightboxClose`, arka plan), kalıntı penceresi arka planı, onay penceresi (`modalConfirmBtn`, `modalCancelBtn`, arka plan), satır içi uyarı kapatma | pencere/bant kapanması geri bildirimdir |
+| Disk Haritası: kırıntı yolu, sekmeler, karo ve satır dokunuşu, "Tümünü seç", "Seçimi temizle" | seçim/gezinme durumu karo, satır ve özet çubuğunda anında görünür |
+
+## Sonuç
+
+Uzun işlemlerin tamamında (7 taşıma/kaldırma, 9 tarama) geri bildirim vardır. Elle yazılmış döndürücü/etiket değişimi kalan 4 düğme (`trashOpenBtn`, `trashMeasureBtn`, `sysMonitorRefreshBtn`, `settingsSaveBtn`) Faz 6 (isteğe bağlı, G3'te sorulur) kapsamındadır; bu planda dokunulmaz.
```

- [ ] **Adım 2: Doğrula:** işleyici sayısını say (RTK kancası parantezli kalıpları bozduğu için `-F -e` kullan):

```bash
grep -F -c -e "addEventListener('click'" ui/app.js ui/diskmap.js
```

Beklenen: `ui/app.js:57` ve `ui/diskmap.js:11` (toplam 68 = envanterin kaynağı). Envanterde adı geçmeyen yeni bir düğme bulursan ilgili tabloya satır ekle.

- [ ] **Adım 3: Commit**

```bash
/usr/bin/git add notes/motion/button-feedback-inventory.md
/usr/bin/git commit -m "docs(motion): add button feedback inventory" -m "Co-Authored-By: Claude Sonnet 5.5 <noreply@anthropic.com>"
```

### Task 3.2: Sözleşme testleri (önce kırmızı)

**Dosyalar:** Değiştir: `tests/ui_contract.rs`

- [ ] **Adım 1: Yamayı uygula**

<!-- patch:F3-tests -->
**Yama `F3-tests`** — dosyalar: `tests/ui_contract.rs`. Kaydet: `.playwright-mcp/patches/F3-tests.patch`

```diff
--- a/tests/ui_contract.rs
+++ b/tests/ui_contract.rs
@@ -1367,5 +1367,89 @@
     assert!(
         trash.contains("state.busy"),
         "çalışırken ikinci tıklama taşımayı yeniden başlatmaz"
+    );
+}
+
+/// Faz 3: sonuç yanıtı tek durum makinesinden geçer; hata asla başarı göstermez,
+/// süre sabitleri tek kaynakta, eski başarı animasyonu kaldırıldı.
+#[test]
+fn result_feedback_uses_the_button_state_machine() {
+    for constant in [
+        "const RESULT_HOLD_MS",
+        "const BAND_SUCCESS_MS",
+        "const BAND_ERROR_MS",
+        "const COUNT_UP_MS",
+    ] {
+        assert!(APP_JS.contains(constant), "app.js {constant} tanımlamalı");
+    }
+    let result = js_function_body(APP_JS, "function buttonResult(");
+    let failure = result.find("if (!ok) {").expect("hata dalı olmalı");
+    let success = result
+        .find("dataset.state = 'success'")
+        .expect("başarı durumu olmalı");
+    assert!(failure < success, "hata dalı başarıdan önce çıkmalı");
+    assert!(
+        result[failure..success].contains("buttonReset(button)"),
+        "hata: düğme boşta durumuna döner, başarı gösterilmez"
+    );
+    assert!(result.contains("RESULT_HOLD_MS"));
+    assert!(
+        result.contains("_cachedReduceMotion"),
+        "reduce-motion sayaç animasyonunu atlar"
+    );
+    let busy = js_function_body(APP_JS, "function setButtonBusy(");
+    assert!(
+        busy.contains("dataset.state !== 'success'"),
+        "geç gelen busy=false başarıyı bozmamalı"
+    );
+    for needle in [
+        "(15) SONUÇ YANITI",
+        "button[data-state=\"success\"] {",
+        "@keyframes btnFillSweep",
+        ".maccare-btn-label {",
+        "section:has(> .maccare-inline-alert), .maccare-sticky-bar:has(> .maccare-inline-alert) { flex-wrap: wrap; }",
+        ".maccare-inline-alert { grid-column: 1 / -1; }",
+    ] {
+        assert!(INDEX_HTML.contains(needle), "index.html {needle} içermeli");
+    }
+    for gone in ["btn-status-success", "buttonSuccessPop"] {
+        assert!(!INDEX_HTML.contains(gone), "index.html {gone} içermemeli");
+        assert!(!APP_JS.contains(gone), "app.js {gone} içermemeli");
+    }
+    // Sonuç yollarında süre sabitleri gömülü değil (tek kaynak: MacCareMotion tepesi).
+    for signature in [
+        "function showResultMotion(",
+        "function buttonResult(",
+        "function motionClean(",
+    ] {
+        let body = js_function_body(APP_JS, signature);
+        for literal in ["2000", "2200", "2600", "4000", "4500"] {
+            assert!(
+                !body.contains(literal),
+                "{signature} {literal} ms sabitini gömmemeli"
+            );
+        }
+    }
+    // Bant erişilebilirliği: başarıda status, hatada alert (mevcut davranış, regresyon koruması).
+    assert!(APP_JS.contains("'status' : 'alert'"));
+}
+
+/// Faz 3: temizleme akışları düğmeye "N öğe · X ✓" sayacı verir; showResultMotion
+/// geriye uyumlu kalır (dördüncü parametre isteğe bağlı).
+#[test]
+fn clean_flows_report_item_and_byte_metrics() {
+    assert!(APP_JS.contains("function showResultMotion(triggerButton, ok, message, opts = {})"));
+    assert_eq!(
+        APP_JS.matches("{ metrics: { items:").count(),
+        6,
+        "6 temizleme akışı sayaç verir"
     );
+    assert!(
+        DISKMAP_JS.contains(
+            "{ metrics: { items: report.movedCount || 0, bytes: report.freedBytes || 0 } }"
+        )
+    );
+    let label = js_function_body(APP_JS, "function metricsLabel(");
+    assert!(label.contains("toLocaleString('tr-TR')"));
+    assert!(label.contains("öğe") && label.contains('✓'));
 }
```

- [ ] **Adım 2: Kırmızıyı gör**

```bash
rtk cargo test --test ui_contract
```

Beklenen: `result_feedback_uses_the_button_state_machine` ve `clean_flows_report_item_and_byte_metrics` başarısız.

### Task 3.3: `buttonResult`, sayaç ve `showResultMotion` genişlemesi

**Dosyalar:** Değiştir: `ui/app.js` (süre sabitleri, `buttonResult`, `showResultMotion`, `motionClean`), `ui/index.html` ((15) SONUÇ YANITI; eski `btn-status-success` silinir; yatay kartta bandın kendi satırında açılması için genel `flex-wrap` kuralı; Task 3.5'te kaldırılıp işaretleme düzeltmesiyle değişir), `ui/diskmap.js` (metrik)

- [ ] **Adım 1: Yamayı uygula**

<!-- patch:F3-impl -->
**Yama `F3-impl`** — dosyalar: `ui/app.js`, `ui/index.html`, `ui/diskmap.js`. Kaydet: `.playwright-mcp/patches/F3-impl.patch`

```diff
--- a/ui/app.js
+++ b/ui/app.js
@@ -311,6 +311,12 @@
    * Tüm bildirimler eylemin bağlamına kenetlenir: satır içi uyarı bandı,
    * buton durum dönüşümü, damga efekti, kart uçuşu. Toast ÜRETİMEZ.
    * ======================================================================== */
+  // Sonuç animasyonu zamanlamaları (spec Faz 3): tek kaynak; başka yerde sabit süre yok.
+  const RESULT_HOLD_MS = 2400; // başarı sonrası düğmenin eski hâline dönme süresi
+  const BAND_SUCCESS_MS = 4000; // başarı bandının kendiliğinden kapanması
+  const BAND_ERROR_MS = 4500; // hata bandının kendiliğinden kapanması
+  const COUNT_UP_MS = 520; // düğme etiketindeki sayaç animasyonu
+
   const MacCareMotion = (function () {
     // Etkin bayrak: uygulama tercihi YA DA işletim sistemi tercihi. JS ile sürülen animasyonlar CSS
     // @media'ya bakmaz; kayıtlı uygulama tercihi işletim sistemi ayarını ezmemeli.
@@ -513,19 +519,8 @@
         });
       });

-      // Buton Başarıya Dönüşür ("Temizlendi ✓")
-      if (cleanButton) {
-        const originalHtml = cleanButton.innerHTML;
-        cleanButton.classList.add('btn-status-success');
-        cleanButton.innerHTML = `
-          <span class="material-symbols-outlined text-[18px]" aria-hidden="true">check_circle</span>
-          <span>${escapeHtml(options.successLabel || 'Temizlendi ✓')}</span>
-        `;
-        setTimeout(() => {
-          cleanButton.classList.remove('btn-status-success');
-          cleanButton.innerHTML = originalHtml;
-        }, options.resetDelay || 2600);
-      }
+      // Buton Başarıya Dönüşür ("Temizlendi ✓"): tek durum makinesi (buttonResult)
+      if (cleanButton) buttonResult(cleanButton, true, { label: options.successLabel || 'Temizlendi ✓' });

       return flyDone;
     }
@@ -634,7 +629,8 @@
     function setButtonBusy(button, busy, label) {
       if (!button) return;
       if (!busy) {
-        buttonReset(button);
+        // Sonuç gösterilirken (başarı) geç gelen bir "busy=false" onu bozmasın.
+        if (button.dataset.state !== 'success') buttonReset(button);
         return;
       }
       const entry = buttonEntry(button);
@@ -659,6 +655,52 @@
       if (entry.orig !== null) button.innerHTML = entry.orig;
       button.style.minWidth = entry.minWidth;
       _buttonStore.delete(button);
+    }
+
+    function metricsLabel(metrics, progress) {
+      const items = Math.round((metrics.items || 0) * progress);
+      const size = formatBytes(Math.round((metrics.bytes || 0) * progress));
+      return `${items.toLocaleString('tr-TR')} öğe · ${size} ✓`;
+    }
+
+    function animateButtonMetrics(button, entry, metrics) {
+      const label = button.querySelector('.maccare-btn-label');
+      if (!label) return;
+      const start = performance.now();
+      const step = (now) => {
+        if (_buttonStore.get(button) !== entry || !label.isConnected) return; // sıfırlandı
+        const progress = Math.min(1, (now - start) / COUNT_UP_MS);
+        const eased = progress === 1 ? 1 : 1 - Math.pow(2, -10 * progress);
+        label.textContent = metricsLabel(metrics, eased);
+        if (progress < 1) requestAnimationFrame(step);
+      };
+      requestAnimationFrame(step);
+    }
+
+    /**
+     * Sonuç: başarıda etiket "N öğe · X ✓"e (ya da opts.label'a, varsayılan "Tamamlandı ✓") döner,
+     * mint dolgu soldan süpürür (CSS: button[data-state="success"]); RESULT_HOLD_MS sonra boşta
+     * durumuna dönülür. Hatada etiket değişmez (sarsıntı + bant motionError'dan gelir); varsa
+     * çalışıyor içeriği geri yazılır.
+     * @param {{label?: string, metrics?: {items: number, bytes: number}}} [opts]
+     */
+    function buttonResult(button, ok, opts = {}) {
+      if (!button || button.tagName !== 'BUTTON') return;
+      if (!ok) {
+        buttonReset(button);
+        return;
+      }
+      const entry = buttonEntry(button);
+      if (entry.timer) clearTimeout(entry.timer);
+      buttonCapture(button, entry);
+      button.removeAttribute('aria-busy');
+      button.dataset.state = 'success';
+      const metrics = opts.metrics || null;
+      const animate = !!metrics && !_cachedReduceMotion;
+      const label = metrics ? metricsLabel(metrics, animate ? 0 : 1) : (opts.label || 'Tamamlandı ✓');
+      button.innerHTML = buttonContentHtml('check_circle', label, false);
+      if (animate) animateButtonMetrics(button, entry, metrics);
+      entry.timer = setTimeout(() => buttonReset(button), RESULT_HOLD_MS);
     }

     // (7) YENİLE: Gauge & Barların Dolumu
@@ -701,7 +743,7 @@
         setTimeout(() => triggerElement.classList.remove('animate-shake'), 540);
       }

-      showInlineAlert(triggerElement, message, alertType, options.autoDismissMs === undefined ? 4500 : options.autoDismissMs);
+      showInlineAlert(triggerElement, message, alertType, options.autoDismissMs === undefined ? BAND_ERROR_MS : options.autoDismissMs);
     }

     /**
@@ -710,7 +752,7 @@
      * kart yoksa aktif görünümün ilk bölümüne, o da yoksa tetikleyicinin
      * ebeveynine eklenir.
      */
-    function showInlineAlert(anchorElement, message, type = 'error', autoDismissMs = 4500) {
+    function showInlineAlert(anchorElement, message, type = 'error', autoDismissMs = BAND_ERROR_MS) {
       // Yapışkan çubuk ya da bölüm: rastgele bir flex satırı (ör. `shrink-0`) uyarıyı
       // metin genişliğine büyütüp pencereyi taşırıyordu.
       const mount = (anchorElement
@@ -829,6 +871,7 @@
       paneExit,
       setButtonBusy,
       buttonReset,
+      buttonResult,
       motionRefreshGauge,
       motionOpenInFinder,
       motionError,
@@ -847,19 +890,21 @@

   /**
    * Motion feedback system for Action Buttons — TOAST-FREE (Sıfır Toast).
-   * - Success: triggerButton ikonu 2 sn check_circle'a dönüşür + nane yeşili
-   *   kontur; bilgi metni tetikleyicinin kartına SATIR İÇİ başarı bandı
+   * - Success: tetikleyici düğme tek durum makinesinden geçer (buttonResult): mint dolgu
+   *   soldan süpürür, etiket "N öğe · X ✓"e (ya da opts.label'a) döner, RESULT_HOLD_MS
+   *   sonra eski hâline döner; bilgi metni tetikleyicinin kartına SATIR İÇİ başarı bandı
    *   olarak kenetlenir (motion-system.md §5.1).
-   * - Failure: tetikleyici mekanik sarsıntı yapar ve hemen altına 2px mürekkep
-   *   çerçeveli Satır İçi Uyarı Bandı açılır (Toast YOK).
+   * - Failure: çalışıyor içeriği geri yazılır; tetikleyici mekanik sarsıntı yapar ve hemen
+   *   altına 2px mürekkep çerçeveli Satır İçi Uyarı Bandı açılır (Toast YOK).
    * - If window.__TAURI__ is missing, always failure with dedicated message.
    * - If reduceMotion is active, animation classes are skipped (color + text only).
    *
    * @param {HTMLElement|null} triggerButton Button element that triggered the action
    * @param {boolean} ok Success (true) or Failure (false)
    * @param {string} message Feedback description or report text
+   * @param {{label?: string, metrics?: {items: number, bytes: number}}} [opts] Düğme etiketi: metrics varsa sayaçlı "N öğe · X ✓"
    */
-  function showResultMotion(triggerButton, ok, message) {
+  function showResultMotion(triggerButton, ok, message, opts = {}) {
     const hasTauri = typeof window !== 'undefined' && !!window.__TAURI__;
     if (!hasTauri) {
       ok = false;
@@ -867,36 +912,19 @@
     }

     if (ok) {
-      // 1. Trigger Button Feedback: check dönüşümü + nane konturu
-      if (triggerButton) {
-        const iconEl = triggerButton.querySelector('.material-symbols-outlined');
-        if (iconEl) {
-          const origIcon = iconEl.textContent;
-          iconEl.textContent = 'check_circle';
-          iconEl.classList.remove('animate-spin');
-          if (!cachedReduceMotion) {
-            iconEl.classList.add('animate-pop-in');
-          }
-          setTimeout(() => {
-            iconEl.textContent = origIcon;
-            if (!cachedReduceMotion) {
-              iconEl.classList.remove('animate-pop-in');
-            }
-          }, 2000);
-        }
-        triggerButton.classList.add('border-[#4ECDC4]');
-        setTimeout(() => triggerButton.classList.remove('border-[#4ECDC4]'), 2200);
-      }
+      // 1. Tetikleyici düğme: mint dolgu süpürmesi + etiket dönüşümü
+      MacCareMotion.buttonResult(triggerButton, true, opts);
       // 2. Satır içi başarı bandı: bilgi metni bağlama kenetlenir
       if (message) {
-        MacCareMotion.showInlineAlert(triggerButton, message, 'success', 4000);
+        MacCareMotion.showInlineAlert(triggerButton, message, 'success', BAND_SUCCESS_MS);
       }
     } else {
-      // Hata: sarsıntı + satır içi uyarı bandı (TOAST YOK)
+      // Hata: çalışıyor içeriği geri yazılır; sarsıntı + satır içi uyarı bandı (TOAST YOK)
+      MacCareMotion.buttonResult(triggerButton, false);
       MacCareMotion.applyOperationMotion('error', triggerButton, {
         message: message || 'İşlem başarısız',
         type: 'error',
-        autoDismissMs: 4500
+        autoDismissMs: BAND_ERROR_MS
       });
     }
   }
@@ -1465,7 +1493,7 @@
       if (quoteEl) quoteEl.textContent = `"Harika! ${formatBytes(freed)} alan Çöp Sepeti'ne taşındı."`;
       const heroTitle = document.querySelector('#view-genel-bakis h1');
       if (heroTitle) MacCareMotion.applyStampEffect(heroTitle, 'TEMİZLENDİ');
-      showResultMotion(feedbackBtn, true, `Temizlik tamamlandı: ${moved} öğe (${formatBytes(freed)}) Çöp Sepeti'ne taşındı.`);
+      showResultMotion(feedbackBtn, true, `Temizlik tamamlandı: ${moved} öğe (${formatBytes(freed)}) Çöp Sepeti'ne taşındı.`, { metrics: { items: moved, bytes: freed } });
     }
     if (moved > 0) {
       initStatistics();
@@ -1719,7 +1747,7 @@
           ? `${moved} öğe taşındı, ${failed} öğe taşınamadı. İlk sorun: ${issues[0] || 'bilinmiyor'}`
           : 'Hiçbir öğe Çöp Sepeti\'ne taşınamadı.');
       } else {
-        showResultMotion(feedbackBtn, true, `Hızlı temizlik tamamlandı: ${moved} öğe (${formatBytes(freed)}) Çöp Sepeti'ne taşındı.`);
+        showResultMotion(feedbackBtn, true, `Hızlı temizlik tamamlandı: ${moved} öğe (${formatBytes(freed)}) Çöp Sepeti'ne taşındı.`, { metrics: { items: moved, bytes: freed } });
       }
       if (moved > 0) {
         initStatistics();
@@ -1949,7 +1977,7 @@
       } else if (moved === 0) {
         showResultMotion(cleanBtn, false, 'Hiçbir öğe Çöp Sepeti\'ne taşınamadı.');
       } else {
-        showResultMotion(cleanBtn, true, `Tarayıcı temizliği tamamlandı: ${moved} öğe (${formatBytes(freed)}) Çöp Sepeti'ne taşındı.`);
+        showResultMotion(cleanBtn, true, `Tarayıcı temizliği tamamlandı: ${moved} öğe (${formatBytes(freed)}) Çöp Sepeti'ne taşındı.`, { metrics: { items: moved, bytes: freed } });
       }

       // Tarayıcı taraması durumsuzdur: sonuçlar görünür kalır ve sessizce tazelenir.
@@ -2227,7 +2255,7 @@
           ? `${moved} dosya taşındı, ${failed} dosya taşınamadı. İlk sorun: ${issues[0] || 'bilinmiyor'}`
           : 'Hiçbir kopya Çöp Sepeti\'ne taşınamadı.');
     } else {
-      showResultMotion(scanBtn, true, `Kopyalar temizlendi: ${moved} dosya (${formatBytes(freed)}) Çöp Sepeti'ne taşındı.`);
+      showResultMotion(scanBtn, true, `Kopyalar temizlendi: ${moved} dosya (${formatBytes(freed)}) Çöp Sepeti'ne taşındı.`, { metrics: { items: moved, bytes: freed } });
     }
     if (moved > 0) {
       initStatistics();
@@ -2854,7 +2882,7 @@
               ? `${moved} fotoğraf taşındı, ${failed} fotoğraf taşınamadı. İlk sorun: ${issues[0] || 'bilinmiyor'}`
               : 'Hiçbir fotoğraf Çöp Sepeti\'ne taşınamadı.');
         } else {
-          showResultMotion(scanBtn, true, `${moved} fotoğraf (${formatBytes(freed)}) Çöp Sepeti'ne taşındı.`);
+          showResultMotion(scanBtn, true, `${moved} fotoğraf (${formatBytes(freed)}) Çöp Sepeti'ne taşındı.`, { metrics: { items: moved, bytes: freed } });
         }
         if (moved === 0) return;

@@ -3004,7 +3032,7 @@
     } else {
       showResultMotion(anchor, true, extra.moved
         ? `${app.name} ve ${extra.moved} kalıntı (${formatBytes(freed)}) Çöp Sepeti'ne taşındı.`
-        : `${app.name} (${formatBytes(freed)}) Çöp Sepeti'ne taşındı.`);
+        : `${app.name} (${formatBytes(freed)}) Çöp Sepeti'ne taşındı.`, { metrics: { items: 1 + extra.moved, bytes: freed } });
     }
     initStatistics();
     if (typeof fetchStatisticsDetailed === 'function') fetchStatisticsDetailed();
--- a/ui/index.html
+++ b/ui/index.html
@@ -344,11 +344,6 @@
       35% { transform: scale(1.18) rotate(-4deg); }
       70% { transform: scale(0.92) rotate(2deg); }
       100% { transform: scale(1) rotate(0deg); }
-    }
-    @keyframes buttonSuccessPop {
-      0% { transform: scale(0.95); background-color: #FF6B6B; }
-      50% { transform: scale(1.05); background-color: #4ECDC4; box-shadow: 4px 4px 0px #2C3442; }
-      100% { transform: scale(1); background-color: #7CF6EC; color: #141C29; }
     }
     .animate-card-fly {
       pointer-events: none;
@@ -356,17 +351,6 @@
       will-change: transform, opacity;
     }
     .animate-trash-swallow { animation: trashSwallow 450ms var(--ease-spring); }
-    .btn-status-success {
-      animation: buttonSuccessPop 380ms var(--ease-spring) forwards !important;
-      background-color: #7CF6EC !important;
-      color: #141C29 !important;
-      border-color: #2C3442 !important;
-    }
-    html.dark .btn-status-success {
-      background-color: #7CF6EC !important;
-      color: #141C29 !important;
-      border-color: #F2EDE3 !important;
-    }

     /* (4) KLASÖR SEÇME: Çip Yaylanması & Seçim Pulu Belirmesi */
     @keyframes chipSelectSpring {
@@ -719,7 +703,31 @@
       align-items: center;
       justify-content: center;
       gap: 0.5rem;
+    }
+
+    /* (15) SONUÇ YANITI (spec Faz 3): başarıda mint dolgu soldan süpürür, etiket dönüşür.
+            Hata sarsıntısı + satır içi bant mevcut sistemden gelir (Sıfır Toast). */
+    @keyframes btnFillSweep {
+      0% { background-size: 0% 100%; transform: scale(0.96); }
+      60% { transform: scale(1.04); }
+      100% { background-size: 100% 100%; transform: scale(1); }
     }
+    @keyframes btnLabelIn { from { opacity: 0; transform: translateY(4px); } to { opacity: 1; transform: none; } }
+    button[data-state="success"] {
+      background-image: linear-gradient(#7CF6EC, #7CF6EC);
+      background-repeat: no-repeat;
+      background-size: 100% 100%;
+      color: #141C29;
+      border-color: #2C3442;
+      animation: btnFillSweep 450ms var(--ease-smooth);
+    }
+    html.dark button[data-state="success"] { border-color: #F2EDE3; }
+    /* Temizlik sonrası seçim boşalınca düğme devre dışı kalır; sonuç yine de canlı görünmeli */
+    button[data-state="success"]:disabled { opacity: 1; }
+    /* Satır içi bant, yatay (flex satırı) kartta bile kendi satırında açılır; yoksa dar pencerede dikey şeride sıkışırdı */
+    section:has(> .maccare-inline-alert), .maccare-sticky-bar:has(> .maccare-inline-alert) { flex-wrap: wrap; }
+    .maccare-inline-alert { grid-column: 1 / -1; }
+    .maccare-btn-label { display: inline-block; animation: btnLabelIn 150ms var(--ease-smooth) both; }
   </style>
 </head>
 <body class="bg-[#FFF8EC] font-body-md text-body-md text-on-surface antialiased min-h-screen">
--- a/ui/diskmap.js
+++ b/ui/diskmap.js
@@ -557,7 +557,7 @@
         report.issues.forEach((issue) => ui().maybeShowTrashAccessHelp(issue));
         ui().showToast(`${report.issues.length} öğe taşınamadı: ${report.issues[0]}`, 'error');
       }
-      ui().showResultMotion(button, (report.movedCount || 0) > 0, `${report.movedCount || 0} öğe Çöp Sepeti'ne taşındı · ${bytes(report.freedBytes)} serbest`);
+      ui().showResultMotion(button, (report.movedCount || 0) > 0, `${report.movedCount || 0} öğe Çöp Sepeti'ne taşındı · ${bytes(report.freedBytes)} serbest`, { metrics: { items: report.movedCount || 0, bytes: report.freedBytes || 0 } });
       // Geçerli klasör ağaçta hâlâ var (yalnız çocuklar seçilebilir); yerinde yenile.
       const ok = await loadNode(state.path, state.showAll ? 0 : CHILD_LIMIT);
       if (!ok) await loadNode([], CHILD_LIMIT);
```

Bütünlük — uygulamadan sonra `shasum -a 256 ui/app.js ui/index.html ui/diskmap.js tests/ui_contract.rs` şunu vermeli:

```text
7af81f54e8a1493dbd3be9d8786f031e58c7ba2f3d532b198b65aab4228cde80  ui/app.js
c46a272bf0be4e24c20776cb3d68f4a4da0b326529f406e82d43722279d3f007  ui/index.html
610861ed9681ba13bbfbe8d00a033c1ea5271513e24f3afe8e894be011e0304c  ui/diskmap.js
a83c29dbaebf6f6738906cd57bf67d701ede41f4e175fd0571cd056038630852  tests/ui_contract.rs
```

- [ ] **Adım 2: Yeşili gör**

```bash
rtk cargo test --test ui_contract
node --check ui/app.js
node --check ui/diskmap.js
```

Beklenen: ui_contract 38 test geçer.

- [ ] **Adım 3: Tarayıcı doğrulaması** — `.playwright-mcp/v3.js`:

`.playwright-mcp/v3.js`:

```js
async (page) => {
  const BASE = 'http://127.0.0.1:8766'; // önizleme sunucusu, ör. http://127.0.0.1:8766
  const out = {};
  const load = async () => {
    await page.goto(`${BASE}/ui/index.html?v=${Date.now()}#hizli-temizlik`, { waitUntil: 'load' });
    await page.evaluate((src) => new Promise((res, rej) => {
      const s = document.createElement('script');
      s.src = src;
      s.onload = res;
      s.onerror = rej;
      document.head.appendChild(s);
    }), `${BASE}/tools/ui-preview-stub.js`);
    await page.waitForTimeout(500);
  };
  await page.setViewportSize({ width: 1280, height: 800 });
  await load();

  // 1) Başarı + sayaç: durum, mint dolgu, sayaç sonu etiketi, bant, geç busy=false, tutma süresi sonunda birebir geri dönüş
  out.success = await page.evaluate(async () => {
    const b = document.getElementById('qcScanBtn');
    const orig = { html: b.innerHTML, minWidth: b.style.minWidth };
    window.MacCareUI.motion.setButtonBusy(b, true, 'Taşınıyor…');
    window.MacCareUI.showResultMotion(b, true, 'Temizlik tamamlandı: 12 öğe', { metrics: { items: 12, bytes: 3 * 1024 ** 3 } });
    const state0 = b.dataset.state;
    const busyAfter = b.getAttribute('aria-busy');
    await new Promise((r) => setTimeout(r, 700));
    const label = b.querySelector('.maccare-btn-label');
    const icon = b.querySelector('.material-symbols-outlined');
    const mid = {
      label: label && label.textContent,
      icon: icon && icon.textContent,
      bg: getComputedStyle(b).backgroundImage.slice(0, 30),
      color: getComputedStyle(b).color,
    };
    const band = document.querySelector('.maccare-inline-alert');
    const bandInfo = band ? { role: band.getAttribute('role'), text: band.textContent.trim().replace(/\s+/g, ' ') } : null;
    window.MacCareUI.motion.setButtonBusy(b, false); // geç gelen busy=false başarıyı bozmamalı
    const stillSuccess = b.dataset.state;
    await new Promise((r) => setTimeout(r, 2000));
    const restored = {
      state: b.dataset.state || null,
      html: b.innerHTML === orig.html,
      minWidth: b.style.minWidth === orig.minWidth,
      ariaBusy: b.getAttribute('aria-busy'),
    };
    return { state0, busyAfter, mid, bandInfo, stillSuccess, restored };
  });

  // 2) Hata: başarı gösterilmez, içerik geri yazılır, sarsıntı + uyarı bandı
  out.error = await page.evaluate(async () => {
    const b = document.getElementById('qcScanBtn');
    const orig = b.innerHTML;
    window.MacCareUI.motion.setButtonBusy(b, true, 'Taşınıyor…');
    window.MacCareUI.showResultMotion(b, false, 'Hiçbir öğe taşınamadı');
    await new Promise((r) => setTimeout(r, 120));
    const band = document.querySelector('.maccare-inline-alert');
    return {
      state: b.dataset.state || null,
      ariaBusy: b.getAttribute('aria-busy'),
      html: b.innerHTML === orig,
      shake: b.classList.contains('animate-shake'),
      bandRole: band && band.getAttribute('role'),
    };
  });

  // 3) Hareketi azalt: sayaç yok, etiket anında son değerde
  await page.emulateMedia({ reducedMotion: 'reduce' });
  await load();
  out.reduced = await page.evaluate(() => {
    const b = document.getElementById('qcScanBtn');
    window.MacCareUI.showResultMotion(b, true, 'ok', { metrics: { items: 12, bytes: 3 * 1024 ** 3 } });
    const label = b.querySelector('.maccare-btn-label');
    return { labelNow: label && label.textContent, state: b.dataset.state };
  });
  await page.emulateMedia({ reducedMotion: 'no-preference' });

  // 4) Dar pencerede bant kendi satırında açılır (dikey şeride sıkışmaz): düğmenin altında ve kartı doldurur
  await page.setViewportSize({ width: 800, height: 600 });
  await load();
  out.band = await page.evaluate(async () => {
    const b = document.getElementById('qcScanBtn');
    window.MacCareUI.showResultMotion(b, true, 'Temizlik tamamlandı: 12 öğe', { metrics: { items: 12, bytes: 3 * 1024 ** 3 } });
    await new Promise((r) => setTimeout(r, 700));
    const band = document.querySelector('.maccare-inline-alert');
    const rb = b.getBoundingClientRect();
    const r = band.getBoundingClientRect();
    const card = band.parentElement.getBoundingClientRect();
    return { width: Math.round(r.width), cardWidth: Math.round(card.width), height: Math.round(r.height), below: r.top >= rb.bottom - 1 };
  });
  await page.setViewportSize({ width: 1280, height: 800 });

  const checks = {
    successState: out.success.state0 === 'success' && out.success.busyAfter === null,
    successMetricsLabel: out.success.mid.label === '12 öğe · 3,0 GB ✓' && out.success.mid.icon === 'check_circle',
    successLook: out.success.mid.bg.startsWith('linear-gradient') && out.success.mid.color === 'rgb(20, 28, 41)',
    successBandIsStatus: !!out.success.bandInfo && out.success.bandInfo.role === 'status',
    lateBusyFalseIgnored: out.success.stillSuccess === 'success',
    successRestoresExactly: out.success.restored.state === null && out.success.restored.html && out.success.restored.minWidth && out.success.restored.ariaBusy === null,
    errorNeverShowsSuccess: out.error.state === null && out.error.ariaBusy === null && out.error.html,
    errorShakesAndAlerts: out.error.shake && out.error.bandRole === 'alert',
    reducedMotionNoCountUp: out.reduced.labelNow === '12 öğe · 3,0 GB ✓' && out.reduced.state === 'success',
    bandOwnRowCompact: out.band.below && out.band.width >= out.band.cardWidth - 80 && out.band.height < 90,
  };
  return { allPassed: Object.values(checks).every(Boolean), failed: Object.entries(checks).filter(([, ok]) => !ok).map(([name]) => name), checks, details: out };
}
```

Beklenen: `allPassed: true` (etiket `12 öğe · 3,0 GB ✓`, mint gradyan, bant `role="status"` / hatada `alert`, 2,4 sn sonra DOM eşitliği; 800 px genişlikte bant düğmenin altında ve kartı dolduran tek satır: `band` ≈ `{ width: 460, height: 52, below: true }`).

- [ ] **Adım 4: Kapılar** — Bölüm 0.3. Beklenen toplam: `600 passed (29 suites)`.

- [ ] **Adım 5: Commit**

```bash
/usr/bin/git add tests/ui_contract.rs ui/app.js ui/index.html ui/diskmap.js
/usr/bin/git commit -m "feat(ui): button result feedback with metrics counter" -m "Co-Authored-By: Claude Sonnet 5.5 <noreply@anthropic.com>"
```

### Task 3.4: Hareket sistemi belgesi

**Dosyalar:** Değiştir: `notes/motion/motion-system.md` (§2 #12; §3'ten `buttonSuccessPop` / `.btn-status-success` kaldırılır; §4 `motionClean` örneği; §7.3)

- [ ] **Adım 1: Yamayı uygula**

<!-- patch:F3-docs -->
**Yama `F3-docs`** — dosyalar: `notes/motion/motion-system.md`. Kaydet: `.playwright-mcp/patches/F3-docs.patch`

```diff
--- a/notes/motion/motion-system.md
+++ b/notes/motion/motion-system.md
@@ -35,6 +35,7 @@
 | **9** | **Hata (Sarsıntı)** | IPC hatası, yetkisiz erişim, boş seçim uyarısı | Hatalı buton ve hemen altına açılan satır içi uyarı bandı | Buton şiddetli mekanik sarsıntı yapar (`animate-shake`); altına 2px mürekkep konturlu ve ofset gölgeli **Satır İçi Uyarı Bandı** akordeon gibi açılır (Toast YOK). | `animate-shake`, `animate-inline-alert`, `inlineAlertDrop` | `applyOperationMotion('error', triggerBtn, { message: 'Önce bir hedef seçin', autoDismissMs: 4000 })` | Sarsıntı iptal; uyarı bandı animasyonsuz anında açılır. | Uyarı bandı zemin `#5C2A2A`, yazı `#FFB4AB`, kontur `#FFB4AB`. |
 | **10** | **Boş Durum** | `#dupEmptyState`, `#appsEmptyState`, boştaki maskotlar | Maskot görselleri (`.mascot-character`, hero logoları) | Boş durum maskotu ve robot konuşma balonu sakin nefes alma ve hafif salınım (`gentle bobbing & breathing`) yapar. | `animate-mascot-bob`, `mascotGentleBob` | `applyOperationMotion('empty_idle', mascotElement, { active: true })` | Maskot tamamen statik durur (`transform: none`). | Maskot koyu zemin üzerinde konturlarıyla net seçilir. |
 | **11** | **Düğme Durumları** (basma, klavye odağı, devre dışı, çalışıyor) | Tüm `<button>` öğeleri (global kural; işaretleme değişmez) | `button`, `button[aria-busy="true"]`, `button:disabled` | Gölgeli düğme basılınca 2 px çöker ve gölgesi kalkar; gölgesiz küçük düğme (ikon, çip, sekme) 0.96 ölçeklenir (geniş olanlar yalnız koyulaşır); klavye odağında 3 px mercan halka; devre dışı düğme %50 soluk ve `not-allowed`; çalışan düğme `progress` imleci, dönen ikon ve kısa etiket ("Taşınıyor…") gösterir, genişliği küçülmez (`min-width` kilidi). | `--focus-ring`, `--dur-press`, `.maccare-btn-label` | `MacCareMotion.setButtonBusy(btn, true, 'Taşınıyor…')` / `setButtonBusy(btn, false)` / `buttonReset(btn)` | Basma ve hover yer değiştirmez (`transform: none`); gölge anında kalkar, gölgesiz düğme `brightness(0.92)` (geniş olanlar `0.94`) olur. | Odak halkası `#FF8A8A`; basma ve devre dışı gölgesi, koyu gölge kuralları (`!important`) geçilerek kalkar. |
+| **12** | **Sonuç Yanıtı** (buton sonrası geri dönüş) | `showResultMotion(btn, ok, message, opts)` çağıran temizleme/taşıma akışları | Tetikleyici düğme + hemen altındaki satır içi bant | Başarıda düğme `data-state="success"` olur: mint dolgu soldan süpürür (450 ms), etiket "N öğe · X ✓"e sayaçla (520 ms) döner ve 2,4 sn sonra özgün içeriğine birebir geri yazılır; hatada düğme başarı göstermez, sarsılır ve altına uyarı bandı açılır. | `button[data-state="success"]`, `btnFillSweep`, `btnLabelIn`, `.maccare-btn-label` | `MacCareMotion.buttonResult(btn, ok, { label, metrics: { items, bytes } })`; `showResultMotion(btn, ok, message, { metrics })` | Sayaç yok: etiket anında son değerde; dolgu süpürmesi anında biter. | Başarı dolgusu `#7CF6EC`, yazı `#141C29`, kontur `#F2EDE3`. |

 ---

@@ -217,23 +218,6 @@
   100% { transform: scale(1) rotate(0deg); }
 }

-@keyframes buttonSuccessPop {
-  0% {
-    transform: scale(0.95);
-    background-color: #FF6B6B;
-  }
-  50% {
-    transform: scale(1.05);
-    background-color: #4ECDC4;
-    box-shadow: 4px 4px 0px #2C3442;
-  }
-  100% {
-    transform: scale(1);
-    background-color: #7CF6EC;
-    color: #141C29;
-  }
-}
-
 .animate-card-fly {
   pointer-events: none;
   animation: cardFlyToTrash 620ms cubic-bezier(0.4, 0, 0.2, 1) forwards;
@@ -242,19 +226,6 @@

 .animate-trash-swallow {
   animation: trashSwallow 450ms var(--ease-spring);
-}
-
-.btn-status-success {
-  animation: buttonSuccessPop 380ms var(--ease-spring) forwards !important;
-  background-color: #7CF6EC !important;
-  color: #141C29 !important;
-  border-color: #2C3442 !important;
-}
-
-html.dark .btn-status-success {
-  background-color: #7CF6EC !important;
-  color: #141C29 !important;
-  border-color: #F2EDE3 !important;
 }

 /* --------------------------------------------------------------------------
@@ -801,19 +772,8 @@
       cards.forEach((card) => card.remove());
     }

-    // Buton Başarıya Dönüşür
-    if (cleanButton) {
-      const originalHtml = cleanButton.innerHTML;
-      cleanButton.classList.add('btn-status-success');
-      cleanButton.innerHTML = `
-        <span class="material-symbols-outlined text-[20px]">check_circle</span>
-        <span>${escapeHtml(options.successLabel || 'Temizlendi ✓')}</span>
-      `;
-      setTimeout(() => {
-        cleanButton.classList.remove('btn-status-success');
-        cleanButton.innerHTML = originalHtml;
-      }, options.resetDelay || 2600);
-    }
+    // Buton Başarıya Dönüşür: tek durum makinesi (buttonResult, bkz. §7.3)
+    if (cleanButton) buttonResult(cleanButton, true, { label: options.successLabel || 'Temizlendi ✓' });
   }

   // --------------------------------------------------------------------------
@@ -1236,3 +1196,13 @@
 | CTA nabzı | `button.btn-pulse:active` → `animation: none`: nabız basma dönüşümünü ezmez |

 JS: `MacCareMotion.setButtonBusy(button, busy, label)` — `busy=true` özgün içeriği bir kez saklar (`WeakMap`), genişliğini küçülmeyecek biçimde kilitler (`min-width`; etiket daha genişse düğme büyür), `aria-busy="true"` verir ve etiket verilirse dönen `refresh` ikonu + etiket yazar; `busy=false` (ya da `buttonReset`) özgün içeriği ve genişliği birebir geri yazar. Temizleme/taşıma akışlarının (Genel Bakış, Hızlı Temizlik, Tarayıcı, Çift Dosyalar, Fotoğraflar, Uygulamalar kaldırma, Disk Haritası taşıma) hepsi bu tek durum makinesinden geçer.
+
+### 7.3 Sonuç yanıtı (§2 #12)
+
+- `MacCareMotion.buttonResult(button, ok, { label, metrics })`: başarıda `data-state="success"` verilir, `aria-busy` kalkar; mint dolgu soldan süpürür (`btnFillSweep`, 450 ms), etiket `btnLabelIn` (150 ms) ile değişir. `metrics = { items, bytes }` varsa etiket `N öğe · X ✓` olur ve sayaç `COUNT_UP_MS` (520 ms, easeOutExpo) boyunca yukarı sayar; yoksa `label` (varsayılan "Tamamlandı ✓"). `RESULT_HOLD_MS` (2400 ms) sonra düğme özgün içeriğine birebir döner. Hatada başarı **gösterilmez**: düğme boşta durumuna döner; sarsıntı ve uyarı bandı `applyOperationMotion('error', …)` ile gelir.
+- Sonuç gösterilirken gelen geç bir `setButtonBusy(btn, false)` sonucu bozmaz (`data-state="success"` korunur).
+- `showResultMotion(triggerButton, ok, message, opts = {})`: dördüncü parametre isteğe bağlıdır ve geriye dönük uyumludur; metrik taşıyan temizleme akışları (Genel Bakış, Hızlı Temizlik, Tarayıcı, Çift Dosyalar, Fotoğraflar, Uygulamalar, Disk Haritası) `{ metrics: { items, bytes } }` geçer. Bant `role` değeri başarıda `status`, hatada `alert`'tir (mevcut davranış).
+- Süre sabitleri `MacCareMotion` tepesinde tek yerde: `RESULT_HOLD_MS`, `BAND_SUCCESS_MS` (4000), `BAND_ERROR_MS` (4500), `COUNT_UP_MS`.
+- Eski `btn-status-success` / `buttonSuccessPop` kaldırıldı; `motionClean` düğme kısmını `buttonResult`'a devreder (kart uçuşu aynen kalır).
+- Envanter: `notes/motion/button-feedback-inventory.md` — tüm tıklama işleyicileri için süre sınıfı ve geri bildirim kararı. Kalan elle yazılmış döndürücü değişimleri (Çöp ölçme/açma, Sistem İzleme/İstatistik yenileme, Ayarlar kaydet) orada "Faz 6 adayı" diye kayıtlıdır.
+- Satır içi bant, yatay (flex satırı) kartta bile kendi satırında açılır: `section:has(> .maccare-inline-alert)` ve `.maccare-sticky-bar:has(> .maccare-inline-alert)` `flex-wrap: wrap` alır, bant `grid-column: 1 / -1` ile tüm satırı kaplar. (Önceden vardı: Hızlı Temizlik kartında 800 px genişlikte bant 108 × 140 px dikey şeride sıkışıyor, mesaj harf harfe bölünüyordu; Faz 3 görsel kontrolünde bulundu.)
```

- [ ] **Adım 2: Commit**

```bash
/usr/bin/git add notes/motion/motion-system.md
/usr/bin/git commit -m "docs(motion): document button result feedback" -m "Co-Authored-By: Claude Sonnet 5.5 <noreply@anthropic.com>"
```

### Task 3.5: Faz 3 inceleme düzeltmeleri (F3b)

Faz 3'ün spec uyum ve kalite incelemeleri üç ortak Önemli kusur ile birkaç Minör kusur buldu (bkz. "SDD kararları"); hepsi tarayıcıda yeniden üretildi (`v3b` kırmızı: on dört kontrolün on ikisi düşer): (1) koyu temada başarı yazısı okunmuyor (`html.dark .text-on-surface { color … !important }` mint dolguda krem yazı bırakıyor: 92 düğmenin 54'ünde kontrast 1,11:1); (2) elle yazılmış dört düğmede (Çöp ölç/aç, Sistem İzleme yenile, Ayarlar kaydet) sonuç tutulurken yeniden basılınca iki yedek birbirinin geçici içeriğini yakalıyor ve etiket kalıcı "Tamamlandı ✓" kalıyor; (3) Task 3.3'ün genel `flex-wrap` kuralı tetikleyici düğmeyi yerinden sıçratıyor (Hızlı Temizlik, Tarayıcı, Uygulama ve Başlangıç tarama kartları; 1080 px'te `qcScanBtn` −524/+36 px) ve Disk Haritası liste bölümünü ikinci sütuna bölüyor; (4) kart uçuşu 620 ms yerine ≈ 170 ms sürüyor (içteki düğmenin başarı animasyonlarının `animationend`'i kabarıp kartı erken kaldırıyor); (5) sayaç sırasında düğme genişliği her karede değişiyor ve ilk karede etiket eksiye düşebiliyor; (6) `display: block` düğmelerde başarı içeriği hizasız (ikon–etiket aralığı 0, 5 px dikey kayma); (7) Finder halkası başarı animasyonu tarafından bastırılıyor. Düzeltmeler: dört düğme `setButtonBusy`/`buttonResult` durum makinesine alınır; `html.dark button[data-state="success"]` yazıyı `!important` verir; genel `flex-wrap` ve `grid-column` kuralları ile bandın `flex-basis: 100%` bildirimi kalkar, dört yatay tarama kartı `flex-wrap` + metin bloğu `flex-1 min-w-0` alır; `motionClean` `animationend`'i yalnız kartın kendisinden kabul eder; sayaç son etiketle ölçülen genişliğe kilitlenir ve eksiye düşmez; başarı içeriği çalışıyor içeriğinin yerleşim kuralını kullanır; Finder halkası ve dolgu birlikte çalışır; ölü `popIn` kaldırılır. Sözleşme testleri aynı turda güçlenir (yalnız mevcut üç testte; test sayısı değişmez). Bu görev Faz 3 ilk kez uygulanıp incelendikten sonra eklendi; Faz 3'ü sıfırdan yürüten Task 3.4'ten hemen sonra uygular.

**Dosyalar:** Değiştir: `tests/ui_contract.rs` (yeni needle'lar, eski bant kuralı needle'ları değişir), `ui/app.js` (dört işleyici, `buttonResult` genişlik kilidi, sayaç, `motionClean`, yorum, uygulama kaldırma sayacı), `ui/index.html` ((14) etiket yerleşimi, (15) koyu yazı ve Finder halkası, bant kuralları, ölü `popIn`, dört tarama kartı işaretlemesi), `notes/motion/motion-system.md` (§2 #12, §5.1, §7.2, §7.3), `notes/motion/button-feedback-inventory.md`

- [ ] **Adım 1: Testi güçlendir (önce kırmızı)**

<!-- patch:F3b-tests -->
**Yama `F3b-tests`** — dosyalar: `tests/ui_contract.rs`. Kaydet: `.playwright-mcp/patches/F3b-tests.patch`

```diff
--- a/tests/ui_contract.rs
+++ b/tests/ui_contract.rs
@@ -1323,7 +1323,7 @@
         "html [class*=\"focus:outline-none\"]:focus-visible { outline: 3px solid var(--focus-ring); outline-offset: 2px; }",
         "button.btn-pulse:active:not(:disabled) { animation: none; }",
         ":is(.flex-1, .w-full):active",
-        "button[aria-busy=\"true\"]:not(.hidden):has(> .maccare-btn-label) {",
+        "button:is([aria-busy=\"true\"], [data-state=\"success\"]):not(.hidden):has(> .maccare-btn-label) {",
         ".maccare-switch:focus-visible { outline: 3px solid var(--focus-ring); outline-offset: 2px; }",
     ] {
         assert!(INDEX_HTML.contains(needle), "index.html {needle} içermeli");
@@ -1349,18 +1349,32 @@
         APP_JS.contains("paneExit,\n      setButtonBusy,\n      buttonReset,"),
         "MacCareMotion setButtonBusy ve buttonReset dışa açmalı"
     );
-    // Temizleme/taşıma akışlarında elle yazılmış döndürücü ve geri yazma kalmadı.
+    // Elle yazılmış döndürücü ve geri yazma kalmadı: temizleme/taşıma akışları ile dört kısa eylem
+    // (Çöp ölç/aç, Sistem İzleme yenile, Ayarlar kaydet) aynı durum makinesinden geçer.
     for leftover in [
         "cleanBtn.innerHTML = origHtml",
         "cleanBtn.innerHTML = originalHtml",
         "triggerButton.innerHTML = origBtnHtml",
+        "const origHtml",
+        "trashMeasureBtn.innerHTML",
+        "trashOpenBtn.innerHTML",
+        "triggerBtn.innerHTML",
+        "saveBtn.innerHTML",
     ] {
         assert!(!APP_JS.contains(leftover), "app.js {leftover} içermemeli");
     }
     assert!(
-        APP_JS.matches("MacCareMotion.setButtonBusy(").count() >= 12,
-        "6 akış x (aç + kapat)"
+        APP_JS.matches("MacCareMotion.setButtonBusy(").count() >= 20,
+        "6 akış + 4 kısa eylem x (aç + kapat)"
     );
+    for label in [
+        "setButtonBusy(trashMeasureBtn, true, 'Ölçülüyor…')",
+        "setButtonBusy(trashOpenBtn, true, 'Açılıyor…')",
+        "setButtonBusy(triggerBtn, true, 'Güncelleniyor…')",
+        "setButtonBusy(saveBtn, true, 'Kaydediliyor…')",
+    ] {
+        assert!(APP_JS.contains(label), "app.js {label} içermeli");
+    }
     assert!(DISKMAP_JS.contains("ui().motion.setButtonBusy(button, true, 'Taşınıyor…')"));
     assert!(DISKMAP_JS.contains("ui().motion.setButtonBusy(button, false)"));
     let trash = js_function_body(DISKMAP_JS, "async function trashSelected(");
@@ -1375,14 +1389,40 @@
 #[test]
 fn result_feedback_uses_the_button_state_machine() {
     for constant in [
-        "const RESULT_HOLD_MS",
-        "const BAND_SUCCESS_MS",
-        "const BAND_ERROR_MS",
-        "const COUNT_UP_MS",
+        "const RESULT_HOLD_MS = 2400;",
+        "const BAND_SUCCESS_MS = 4000;",
+        "const BAND_ERROR_MS = 4500;",
+        "const COUNT_UP_MS = 520;",
     ] {
         assert!(APP_JS.contains(constant), "app.js {constant} tanımlamalı");
     }
     let result = js_function_body(APP_JS, "function buttonResult(");
+    // Başarıda düğme meşgul olmaktan çıkar, sayaç başlar ve genişlik son etiketle kilitlenir (sayaç boyunca oynamaz).
+    for needle in [
+        "button.removeAttribute('aria-busy')",
+        "animateButtonMetrics(button, entry, metrics)",
+        "getComputedStyle(button).width",
+        "button.style.minWidth",
+    ] {
+        assert!(result.contains(needle), "buttonResult {needle} içermeli");
+    }
+    let count = js_function_body(APP_JS, "function animateButtonMetrics(");
+    assert!(
+        count.contains("Math.max(0, Math.min(1,"),
+        "sayaç ilerlemesi eksiye düşmez (rAF zaman damgası start'tan önce olabilir)"
+    );
+    // Kart uçuşu: içteki düğmenin animasyonları kabarıp uçuşu kesmesin.
+    let clean = js_function_body(APP_JS, "function motionClean(");
+    assert!(clean.contains("event.target !== card"));
+    // Hata asla başarı göstermez; başarıda ve hatada bant türü doğru (status/polite, alert/assertive).
+    let show = js_function_body(APP_JS, "function showResultMotion(");
+    assert!(show.contains("MacCareMotion.buttonResult(triggerButton, true, opts)"));
+    assert!(show.contains("MacCareMotion.buttonResult(triggerButton, false)"));
+    assert!(
+        APP_JS.contains(
+            "banner.setAttribute('aria-live', type === 'success' ? 'polite' : 'assertive')"
+        )
+    );
     let failure = result.find("if (!ok) {").expect("hata dalı olmalı");
     let success = result
         .find("dataset.state = 'success'")
@@ -1407,15 +1447,51 @@
         "button[data-state=\"success\"] {",
         "@keyframes btnFillSweep",
         ".maccare-btn-label {",
-        "section:has(> .maccare-inline-alert), .maccare-sticky-bar:has(> .maccare-inline-alert) { flex-wrap: wrap; }",
-        ".maccare-inline-alert { grid-column: 1 / -1; }",
+        "background-image: linear-gradient(#7CF6EC, #7CF6EC);",
+        "color: #141C29;\n      border-color: #2C3442;\n      animation: btnFillSweep 450ms var(--ease-smooth);",
+        // Koyu temada `html.dark .text-on-surface` gibi !important metin renkleri mint dolguda okunmaz kılar
+        "html.dark button[data-state=\"success\"] { border-color: #F2EDE3; color: #141C29 !important; }",
+        "button[data-state=\"success\"].animate-finder-launch { animation: btnFillSweep 450ms var(--ease-smooth), finderOutwardRipple 480ms var(--ease-spring); }",
     ] {
         assert!(INDEX_HTML.contains(needle), "index.html {needle} içermeli");
     }
-    for gone in ["btn-status-success", "buttonSuccessPop"] {
+    for gone in [
+        "btn-status-success",
+        "buttonSuccessPop",
+        "@keyframes popIn",
+        "animate-pop-in",
+    ] {
         assert!(!INDEX_HTML.contains(gone), "index.html {gone} içermemeli");
         assert!(!APP_JS.contains(gone), "app.js {gone} içermemeli");
     }
+    // Satır içi bant kendi satırında açılır: genel `flex-wrap` kuralı yok (düğmeyi sıçratıyor, sütun kartları bozuyordu);
+    // dört yatay tarama kartı sarmalı ve metin bloğu `flex-1 min-w-0` (düğmeyle aynı satırda kalır), bant `width: 100%` ile alta iner.
+    assert!(!INDEX_HTML.contains("section:has(> .maccare-inline-alert)"));
+    assert!(!INDEX_HTML.contains(".maccare-inline-alert { grid-column"));
+    assert!(!INDEX_HTML.contains("flex-basis: 100%"));
+    for label in [
+        "Hızlı tarama",
+        "Tarayıcı taraması",
+        "Uygulama taraması",
+        "Başlangıç taraması",
+    ] {
+        let start = INDEX_HTML
+            .find(&format!("<section aria-label=\"{label}\""))
+            .expect("tarama kartı olmalı");
+        let tag_end = INDEX_HTML[start..].find('>').expect("açılış etiketi");
+        assert!(
+            INDEX_HTML[start..start + tag_end].contains("sm:flex-row flex-wrap items-center"),
+            "{label} kartı sarmalı"
+        );
+    }
+    assert_eq!(
+        INDEX_HTML
+            .matches("text-body-md text-on-surface flex-1 min-w-0\">")
+            .count(),
+        3,
+        "metin bloğu düğmeyle aynı satırda kalır (Hızlı Temizlik, Tarayıcı, Başlangıç)"
+    );
+    assert!(INDEX_HTML.contains("<div class=\"flex items-center gap-3 flex-1 min-w-0\">"));
     // Sonuç yollarında süre sabitleri gömülü değil (tek kaynak: MacCareMotion tepesi).
     for signature in [
         "function showResultMotion(",
@@ -1444,7 +1520,16 @@
         6,
         "6 temizleme akışı sayaç verir"
     );
+    assert_eq!(
+        APP_JS.matches("bytes: freed } }").count(),
+        6,
+        "sayaç bayt değeri serbest kalan alandır"
+    );
     assert!(
+        APP_JS.contains("{ metrics: { items: report.moved + extra.moved, bytes: freed } }"),
+        "uygulama kaldırma: taşınan uygulama + kalıntı sayısı"
+    );
+    assert!(
         DISKMAP_JS.contains(
             "{ metrics: { items: report.movedCount || 0, bytes: report.freedBytes || 0 } }"
         )
```

```bash
rtk cargo test --test ui_contract
```

Beklenen: `button_states_have_one_rule_set_and_one_state_machine`, `result_feedback_uses_the_button_state_machine` ve `clean_flows_report_item_and_byte_metrics` **başarısız** (örneğin `index.html button:is([aria-busy="true"], [data-state="success"]):not(.hidden):has(> .maccare-btn-label) { içermeli`, `buttonResult getComputedStyle(button).width içermeli`); diğer 35 test geçer.

- [ ] **Adım 2: Tarayıcıda kırmızıyı gör** (önizleme sunucusu çalışırken; `ui/` hâlâ Faz 3 hâlinde). Betiği `.playwright-mcp/v3b.js` olarak kaydet ve çalıştır (kendi sayfasında koşar; IPC taklidini sayfa betiklerinden önce kurar, böylece Ayarlar tercihleri yüklenir; yaklaşık 40 sn sürer):

`.playwright-mcp/v3b.js`:

```js
async (page) => {
  const BASE = 'http://127.0.0.1:8766'; // önizleme sunucusu, ör. http://127.0.0.1:8766
  const out = {};
  const tab = await page.context().newPage(); // IPC taklidi ve koyu tema ortak sayfaya sızmasın
  // IPC taklidi: sayfa betiklerinden ÖNCE kurulur (açılışta tercihler yüklensin); kısa eylemlerin gecikmesi window.__lag ile ayarlanır
  await tab.addInitScript(() => {
    window.__lag = {};
    const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
    const prefs = {
      appearance: 'Açık', reduceMotion: false, keepLocalStatistics: true, ignoreHiddenFiles: true,
      quickCleanAgeDays: 30, clutterMinimumBytes: 524288000, clutterMinimumAgeDays: 30,
      duplicateMinimumBytes: 1048576, largeAppBytes: 104857600, diskWarningPercent: 85, protectedCookieDomains: [],
    };
    const handlers = {
      get_preferences: () => prefs,
      save_preferences: () => ({ ok: true }),
      get_trash_size: () => ({ bytes: 1234567 }),
      open_in_finder: () => ({ ok: true }),
      get_system_metrics: () => ({ cpuPercent: 12, ramUsedGb: 8, ramTotalGb: 16, diskUsedGb: 100, diskTotalGb: 500 }),
    };
    window.__TAURI__ = {
      core: {
        Channel: class { constructor() { this.onmessage = null; } },
        invoke: async (command, args) => {
          const lag = window.__lag[command];
          if (lag) await sleep(lag);
          return Object.prototype.hasOwnProperty.call(handlers, command) ? handlers[command](args || {}) : null;
        },
      },
    };
  });
  const load = async (width, hash = 'hizli-temizlik') => {
    await tab.setViewportSize({ width, height: 800 });
    await tab.goto(`${BASE}/ui/index.html?v=${Date.now()}#${hash}`, { waitUntil: 'load' });
    await tab.waitForTimeout(700);
  };
  try {
    // 1) Başarı etiketi okunur: her düğmede, açık ve koyu temada (koyu temada yardımcı sınıfların !important rengi mint dolguda okunmaz kılıyordu)
    await load(1280);
    out.contrast = await tab.evaluate(() => {
      const lum = (rgb) => {
        const f = (v) => { const s = v / 255; return s <= 0.03928 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4; };
        return 0.2126 * f(rgb[0]) + 0.7152 * f(rgb[1]) + 0.0722 * f(rgb[2]);
      };
      const ratio = (a, b) => { const [hi, lo] = [lum(a), lum(b)].sort((x, y) => y - x); return (hi + 0.05) / (lo + 0.05); };
      const parse = (css) => css.match(/\d+(\.\d+)?/g).slice(0, 3).map(Number);
      const mint = [124, 246, 236];
      const motion = window.MacCareUI.motion;
      const buttons = Array.from(document.querySelectorAll('button'))
        .filter((b) => !b.classList.contains('maccare-switch') && !b.classList.contains('maccare-inline-alert-dismiss'));
      const result = {};
      ['light', 'dark'].forEach((theme) => {
        document.documentElement.classList.toggle('dark', theme === 'dark');
        const bad = [];
        let worst = 99;
        buttons.forEach((b) => {
          motion.buttonResult(b, true, { label: 'Tamamlandı ✓' });
          const parts = [b, b.querySelector('.maccare-btn-label'), b.querySelector('.material-symbols-outlined')];
          const r = Math.min(...parts.map((el) => ratio(parse(getComputedStyle(el).color), mint)));
          worst = Math.min(worst, r);
          if (r < 4.5) bad.push(b.id || b.className.split(/\s+/).slice(0, 3).join('.'));
          motion.buttonReset(b);
        });
        result[theme] = { count: buttons.length, worst: Math.round(worst * 100) / 100, bad: bad.slice(0, 6), badCount: bad.length };
      });
      document.documentElement.classList.remove('dark');
      return result;
    });

    // 2) Elle yazılmış döndürücülü dört düğme (Çöp ölç/aç, Ayarlar kaydet, Sistem İzleme yenile) tek durum makinesinden geçer:
    //    sonuç tutulurken yeniden basılınca ilk tutma zamanlayıcısı çalışmayı bozmaz ve etiket kalıcı bozulmaz.
    //    Zaman çizelgesi: t0 tıklama (100 ms yanıt) → başarı; t≈1700 ikinci tıklama (1500 ms yanıt; ilk tutma ≈ 2550'de dolardı)
    out.spinners = await tab.evaluate(async () => {
      const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
      const cases = [
        { id: 'trashMeasureBtn', command: 'get_trash_size' },
        { id: 'trashOpenBtn', command: 'open_in_finder' },
        { id: 'settingsSaveBtn', command: 'save_preferences' },
        { id: 'sysMonitorRefreshBtn', command: 'get_system_metrics' },
      ];
      const run = async ({ id, command }) => {
        const b = document.getElementById(id);
        if (!b) return { id, missing: true };
        const pristine = b.innerHTML;
        const pristineMin = b.style.minWidth;
        const s = { id };
        window.__lag[command] = 100;
        b.click();
        await sleep(260);
        s.ring = getComputedStyle(b).animationName;
        await sleep(190); // t ≈ 450
        s.first = { state: b.dataset.state || null, disabled: b.disabled };
        await sleep(1250); // t ≈ 1700: tutma süresi (2400) dolmadan
        window.__lag[command] = 1500;
        b.click();
        await sleep(1200); // t ≈ 2900: ilk tutma zamanlayıcısının dolacağı an geçti
        s.mid = { ariaBusy: b.getAttribute('aria-busy'), spinner: !!b.querySelector('.animate-spin'), state: b.dataset.state || null, disabled: b.disabled };
        await sleep(800); // t ≈ 3700: ikinci sonuç gelmiş
        s.second = { state: b.dataset.state || null };
        await sleep(2700); // t ≈ 6400: ikinci tutma süresi dolmuş
        s.end = { state: b.dataset.state || null, ariaBusy: b.getAttribute('aria-busy'), disabled: b.disabled, restored: b.innerHTML === pristine, minWidth: b.style.minWidth === pristineMin };
        return s;
      };
      return Promise.all(cases.map(run));
    });

    // 3) Satır içi bant kendi satırında açılır: bağlandığı kartın öğeleri kaymaz/daralmaz, bant sıkışmaz (4 pencere genişliği, tüm düğme bağlama noktaları)
    out.band = {};
    for (const width of [1280, 1080, 960, 800]) {
      await load(width);
      out.band[width] = await tab.evaluate(async () => {
        const describe = (el) => `${el.tagName.toLowerCase()}${el.id ? `#${el.id}` : ''}${el.getAttribute('aria-label') ? `[${el.getAttribute('aria-label')}]` : ''}`;
        const rectOf = (c) => { const r = c.getBoundingClientRect(); return [Math.round(r.left), Math.round(r.top), Math.round(r.width)]; };
        const panes = Array.from(document.querySelectorAll('.view-pane'));
        const moved = [];
        const squeezed = [];
        let mounts = 0;
        for (const pane of panes) {
          panes.forEach((p) => p.classList.toggle('hidden', p !== pane));
          pane.querySelectorAll('[data-scan-idle], [data-scan-results], [data-scan-progress]').forEach((el) => { el.hidden = false; });
          await new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve)));
          const set = new Set();
          pane.querySelectorAll('button').forEach((b) => {
            const mount = b.closest('.maccare-sticky-bar') || b.closest('section');
            if (mount && !b.classList.contains('maccare-inline-alert-dismiss')) set.add(mount);
          });
          for (const mount of Array.from(set).filter((m) => m.offsetParent !== null && m.children.length)) {
            mounts += 1;
            const kids = Array.from(mount.children).filter((c) => !c.classList.contains('absolute') && !c.classList.contains('maccare-inline-alert'));
            const before = kids.map(rectOf);
            const band = document.createElement('div');
            band.className = 'maccare-inline-alert alert-success';
            band.innerHTML = '<div class="flex items-center gap-2.5 min-w-0"><span class="material-symbols-outlined shrink-0" style="font-size:20px;">check_circle</span><span class="font-bold break-words">Temizlik tamamlandı: 12 öğe (3,0 GB) Çöp Sepeti\'ne taşındı.</span></div><button type="button" class="maccare-inline-alert-dismiss"><span class="material-symbols-outlined" style="font-size:16px;">close</span></button>';
            mount.appendChild(band);
            await new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve)));
            const after = kids.map(rectOf);
            const br = band.getBoundingClientRect();
            const mr = mount.getBoundingClientRect();
            band.remove();
            const diffs = before.map((b, i) => (Math.abs(b[0] - after[i][0]) > 1 || Math.abs(b[1] - after[i][1]) > 1 || Math.abs(b[2] - after[i][2]) > 1 ? { child: describe(kids[i]), before: b, after: after[i] } : null)).filter(Boolean);
            if (diffs.length) moved.push({ pane: pane.id, mount: describe(mount), diffs });
            if (br.width < mr.width - 80 || br.height > 100) squeezed.push({ pane: pane.id, mount: describe(mount), band: [Math.round(br.width), Math.round(br.height)], mountWidth: Math.round(mr.width) });
          }
        }
        return { mounts, moved, squeezed };
      });
    }

    // 4) Gerçek yolda: temizlik sonucu `qcScanBtn`'e düşünce bant açılır; düğme yerinden oynamaz, bant düğmenin altında ve kartı doldurur
    out.trigger = {};
    for (const width of [1280, 1080, 960, 800]) {
      await load(width);
      out.trigger[width] = await tab.evaluate(async () => {
        const b = document.getElementById('qcScanBtn');
        const before = b.getBoundingClientRect();
        window.MacCareUI.showResultMotion(b, true, 'Temizlik tamamlandı: 12 öğe (3,0 GB) Çöp Sepeti\'ne taşındı.', { metrics: { items: 12, bytes: 3 * 1024 ** 3 } });
        await new Promise((resolve) => setTimeout(resolve, 800));
        const after = b.getBoundingClientRect();
        const card = b.closest('section');
        const band = card.querySelector(':scope > .maccare-inline-alert');
        const rb = band.getBoundingClientRect();
        const cr = card.getBoundingClientRect();
        return {
          dRight: Math.round(after.right - before.right),
          dTop: Math.round(after.top - before.top),
          bandBelow: rb.top >= after.bottom - 1,
          bandFillsCard: rb.width >= cr.width - 80,
          bandHeight: Math.round(rb.height),
        };
      });
    }

    // 5) Sayaç boyunca düğme genişliği oynamaz (kısa etiketli düğme ve gerçek qcScanBtn)
    await load(1280);
    out.width = await tab.evaluate(async () => {
      const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
      const host = document.querySelector('.view-pane:not(.hidden)');
      const short = document.createElement('button');
      short.id = 'v3bShort';
      short.type = 'button';
      short.className = 'px-3 py-2 rounded-xl border-2 border-[#2C3442]';
      short.textContent = 'Tara';
      short.style.cssText = 'display:inline-block; align-self:flex-start; width:auto'; // pane esnek sütunsa tam genişliğe uzamasın
      host.appendChild(short);
      // Simge yazı tipi önce yüklensin (gerçek uygulamada ilk sonuçtan çok önce yüklüdür); yoksa yükleme anı genişliği oynatır
      window.MacCareUI.motion.buttonResult(short, true, { label: 'Tamamlandı ✓' });
      await document.fonts.ready;
      await sleep(150);
      window.MacCareUI.motion.buttonReset(short);
      const result = {};
      for (const b of [short, document.getElementById('qcScanBtn')]) {
        const widths = [];
        window.MacCareUI.motion.buttonResult(b, true, { metrics: { items: 1234, bytes: 5 * 1024 ** 3 } });
        for (let i = 0; i < 24; i += 1) {
          widths.push(b.offsetWidth);
          await sleep(30);
        }
        result[b.id] = { distinct: new Set(widths).size, min: Math.min(...widths), max: Math.max(...widths) };
        window.MacCareUI.motion.buttonReset(b);
      }
      short.remove();
      return result;
    });

    // 6) Esnek olmayan (display: block) düğmelerde başarı içeriği de hizalı ve aralıklı; düğme yüksekliği oynamaz
    out.align = await tab.evaluate(async () => {
      const panes = Array.from(document.querySelectorAll('.view-pane'));
      const result = {};
      for (const id of ['cleanBtn', 'appsRescanBtn']) {
        const b = document.getElementById(id);
        const pane = b.closest('.view-pane');
        panes.forEach((p) => p.classList.toggle('hidden', p !== pane));
        pane.querySelectorAll('[data-scan-idle], [data-scan-results], [data-scan-progress]').forEach((el) => { el.hidden = false; });
        b.hidden = false;
        b.classList.remove('hidden');
        await new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve)));
        const heightBefore = b.offsetHeight;
        window.MacCareUI.motion.buttonResult(b, true, { label: 'Tamamlandı ✓' });
        await new Promise((resolve) => setTimeout(resolve, 250));
        const icon = b.querySelector('.material-symbols-outlined');
        const label = b.querySelector('.maccare-btn-label');
        result[id] = {
          display: getComputedStyle(b).display,
          gap: label.offsetLeft - (icon.offsetLeft + icon.offsetWidth),
          centerOffset: Math.round(Math.abs(icon.offsetTop + icon.offsetHeight / 2 - (label.offsetTop + label.offsetHeight / 2))),
          heightDelta: Math.abs(b.offsetHeight - heightBefore),
        };
        window.MacCareUI.motion.buttonReset(b);
      }
      return result;
    });

    // 7) Kart uçuşu (motionClean) kısalmaz: içindeki düğmenin başarı animasyonları `animationend` ile kabarıp kartı erken kaldırmamalı (Uygulamalar satırı gibi)
    await load(1280);
    out.fly = await tab.evaluate(async () => {
      const trash = document.createElement('div');
      trash.style.cssText = 'position:fixed;right:20px;bottom:20px;width:40px;height:40px';
      document.body.appendChild(trash);
      const card = document.createElement('div');
      card.className = 'cleanable-card-item';
      card.style.cssText = 'position:fixed;left:300px;top:200px;width:200px;height:60px';
      const btn = document.createElement('button');
      btn.type = 'button';
      btn.className = 'px-3 py-2 rounded-xl border-2 border-[#2C3442]';
      btn.textContent = 'Kaldır';
      card.appendChild(btn);
      document.body.appendChild(card);
      const t0 = performance.now();
      await window.MacCareUI.motion.applyOperationMotion('clean', btn, { cards: [card], trashTarget: trash, successLabel: 'Taşındı ✓' });
      const ms = Math.round(performance.now() - t0);
      const removed = !card.isConnected;
      trash.remove();
      return { ms, removed };
    });

    // 8) Sayaç etiketi hiçbir karede eksi olmaz (rAF zaman damgası sayacın başlangıcından önce gelirse bile)
    await load(1280);
    out.negative = await tab.evaluate(async () => {
      const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
      const nativeRaf = window.requestAnimationFrame;
      window.requestAnimationFrame = (cb) => nativeRaf((t) => cb(t - 120)); // zaman damgası start'ın 120 ms gerisinde
      const b = document.getElementById('qcScanBtn');
      window.MacCareUI.motion.buttonResult(b, true, { metrics: { items: 12, bytes: 3 * 1024 ** 3 } });
      const seen = [];
      for (let i = 0; i < 40; i += 1) {
        seen.push(b.querySelector('.maccare-btn-label').textContent);
        await sleep(16);
      }
      window.requestAnimationFrame = nativeRaf;
      window.MacCareUI.motion.buttonReset(b);
      return { negative: seen.filter((t) => t.startsWith('-')).length, first: seen[0] };
    });

    // 9) Art arda iki sonuçta ilk tutma zamanlayıcısı sızmaz: ikincisi ilkinin zamanlayıcısını iptal eder
    await load(1280);
    out.leak = await tab.evaluate(async () => {
      const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
      const b = document.getElementById('qcScanBtn');
      const pristine = b.innerHTML;
      const motion = window.MacCareUI.motion;
      motion.buttonResult(b, true, { label: 'Tamamlandı ✓' }); // ilk tutma ≈ 2400
      await sleep(1500);
      motion.buttonResult(b, true, { label: 'Tamamlandı ✓' }); // ikinci sonuç ilkinin zamanlayıcısını iptal etmeli
      await sleep(1100); // t ≈ 2600: sızan ilk zamanlayıcı düğmeyi sıfırlamış olurdu
      const stillSuccess = b.dataset.state === 'success';
      await sleep(1500); // t ≈ 4100: ikinci tutma (≈ 3900) dolmuş
      return { stillSuccess, reset: !b.dataset.state, restored: b.innerHTML === pristine };
    });
  } finally {
    await tab.close();
  }

  const spin = (id) => out.spinners.find((s) => s.id === id) || {};
  const spinnerOk = (s) => !s.missing
    && s.first.state === 'success'
    && s.mid.ariaBusy === 'true' && s.mid.spinner && s.mid.state === null
    && s.second.state === 'success'
    && s.end.state === null && s.end.ariaBusy === null && s.end.disabled === false && s.end.restored && s.end.minWidth;
  const bandWidths = Object.values(out.band);
  const triggers = Object.values(out.trigger);
  const checks = {
    darkSuccessLabelReadable: out.contrast.dark.badCount === 0 && out.contrast.dark.worst >= 4.5,
    lightSuccessLabelReadable: out.contrast.light.badCount === 0 && out.contrast.light.worst >= 4.5,
    trashMeasureRecovers: spinnerOk(spin('trashMeasureBtn')),
    trashOpenRecovers: spinnerOk(spin('trashOpenBtn')),
    settingsSaveRecovers: spinnerOk(spin('settingsSaveBtn')),
    sysRefreshRecovers: spinnerOk(spin('sysMonitorRefreshBtn')),
    finderRingSurvivesSuccess: /btnFillSweep/.test(spin('trashOpenBtn').ring || '') && /finderOutwardRipple/.test(spin('trashOpenBtn').ring || ''),
    bandKeepsMountLayout: bandWidths.every((w) => w.mounts >= 15 && w.moved.length === 0 && w.squeezed.length === 0),
    qcTriggerStaysPut: triggers.every((t) => Math.abs(t.dRight) <= 1 && Math.abs(t.dTop) <= 1 && t.bandBelow && t.bandFillsCard && t.bandHeight < 90),
    // 1 px'e kadar tolerans: simge yazı tipi yüklenirken oluşan alt piksel oynaması sayılmaz; kusurlu hâlde aralık 13–50 px'tir
    countUpKeepsWidth: out.width.v3bShort.max - out.width.v3bShort.min <= 1 && out.width.qcScanBtn.max - out.width.qcScanBtn.min <= 1,
    cardFlightKeepsDuration: out.fly.removed && out.fly.ms >= 560 && out.fly.ms <= 900,
    countUpNeverNegative: out.negative.negative === 0,
    consecutiveResultsNoTimerLeak: out.leak.stillSuccess && out.leak.reset && out.leak.restored,
    successContentAligned: ['cleanBtn', 'appsRescanBtn'].every((id) => /flex/.test(out.align[id].display) && out.align[id].gap >= 6 && out.align[id].gap <= 10 && out.align[id].centerOffset <= 2 && out.align[id].heightDelta <= 3),
  };
  return { allPassed: Object.values(checks).every(Boolean), failed: Object.entries(checks).filter(([, ok]) => !ok).map(([name]) => name), checks, details: out };
}
```

Beklenen (düzeltmeden önce): `allPassed: false`; `lightSuccessLabelReadable` ve `consecutiveResultsNoTimerLeak` (iki kayıt tutan korumalar) geçer, kalan on iki kontrol `failed` listesindedir. Tipik ayrıntı: `contrast.dark` = `{ worst: 1.11, badCount: 54 }`; dört düğmenin hepsinde `mid` = `{ ariaBusy: null, spinner: false }` ve `end.restored` = `false`; `band[1080].moved` içinde `section[Hızlı tarama]`, `section[Tarayıcı taraması]`, `section[Uygulama taraması]`, `section[Başlangıç taraması]` ve `section[Öğe listesi]`; `trigger[1080]` = `{ dRight: -524, dTop: 36 }`; `width.qcScanBtn` = `{ min: 200, max: 213 }`; `fly.ms` ≈ 170; `negative.negative` > 0; `align.cleanBtn` = `{ display: "block", gap: 0, centerOffset: 5, heightDelta: 5 }`.

- [ ] **Adım 3: Düzeltmeyi uygula**

<!-- patch:F3b-impl -->
**Yama `F3b-impl`** — dosyalar: `ui/app.js`, `ui/index.html`. Kaydet: `.playwright-mcp/patches/F3b-impl.patch`

```diff
--- a/ui/app.js
+++ b/ui/app.js
@@ -311,7 +311,8 @@
    * Tüm bildirimler eylemin bağlamına kenetlenir: satır içi uyarı bandı,
    * buton durum dönüşümü, damga efekti, kart uçuşu. Toast ÜRETİMEZ.
    * ======================================================================== */
-  // Sonuç animasyonu zamanlamaları (spec Faz 3): tek kaynak; başka yerde sabit süre yok.
+  // Sonuç yanıtı (düğme + bant) süreleri yalnız bu dört sabitten gelir (spec Faz 3); kart uçuşu, damga gibi
+  // diğer animasyonların süreleri kendi işlevlerinde kalır.
   const RESULT_HOLD_MS = 2400; // başarı sonrası düğmenin eski hâline dönme süresi
   const BAND_SUCCESS_MS = 4000; // başarı bandının kendiliğinden kapanması
   const BAND_ERROR_MS = 4500; // hata bandının kendiliğinden kapanması
@@ -501,12 +502,15 @@

           setTimeout(() => {
             card.classList.add('animate-card-fly');
-            const onEnd = () => {
+            const onEnd = (event) => {
+              // Kartın İÇİNDEKİ öğelerin animasyonları (ör. başarı gösteren düğme) kabarıp uçuşu kesmesin
+              if (event.target !== card) return;
+              card.removeEventListener('animationend', onEnd);
               card.remove();
               pending -= 1;
               if (pending <= 0) resolve();
             };
-            card.addEventListener('animationend', onEnd, { once: true });
+            card.addEventListener('animationend', onEnd);
             // Animasyon olayı her webview'de garantili değil: süre bazlı yedek
             setTimeout(() => {
               if (card.parentElement) {
@@ -669,7 +673,7 @@
       const start = performance.now();
       const step = (now) => {
         if (_buttonStore.get(button) !== entry || !label.isConnected) return; // sıfırlandı
-        const progress = Math.min(1, (now - start) / COUNT_UP_MS);
+        const progress = Math.max(0, Math.min(1, (now - start) / COUNT_UP_MS)); // rAF zaman damgası start'tan önce olabilir
         const eased = progress === 1 ? 1 : 1 - Math.pow(2, -10 * progress);
         label.textContent = metricsLabel(metrics, eased);
         if (progress < 1) requestAnimationFrame(step);
@@ -697,9 +701,14 @@
       button.dataset.state = 'success';
       const metrics = opts.metrics || null;
       const animate = !!metrics && !_cachedReduceMotion;
-      const label = metrics ? metricsLabel(metrics, animate ? 0 : 1) : (opts.label || 'Tamamlandı ✓');
-      button.innerHTML = buttonContentHtml('check_circle', label, false);
-      if (animate) animateButtonMetrics(button, entry, metrics);
+      button.innerHTML = buttonContentHtml('check_circle', metrics ? metricsLabel(metrics, 1) : (opts.label || 'Tamamlandı ✓'), false);
+      if (animate) {
+        // Sayaç boyunca düğme genişliği oynamasın (komşular kaymasın): son etiketle ölç, min-width'i ona kilitle, sonra 0'dan say
+        const width = Math.ceil(parseFloat(getComputedStyle(button).width)) || 0; // kesirli yerleşim genişliği (dönüşümlerden etkilenmez)
+        if (width > 0) button.style.minWidth = `${width}px`;
+        button.querySelector('.maccare-btn-label').textContent = metricsLabel(metrics, 0);
+        animateButtonMetrics(button, entry, metrics);
+      }
       entry.timer = setTimeout(() => buttonReset(button), RESULT_HOLD_MS);
     }

@@ -1623,13 +1632,12 @@

     if (trashMeasureBtn) {
       trashMeasureBtn.addEventListener('click', async () => {
-        const origHtml = trashMeasureBtn.innerHTML;
         trashMeasureBtn.disabled = true;
-        trashMeasureBtn.innerHTML = '<span class="material-symbols-outlined text-[18px] animate-spin" aria-hidden="true">refresh</span><span>Ölçülüyor...</span>';
+        MacCareMotion.setButtonBusy(trashMeasureBtn, true, 'Ölçülüyor…');

         const res = await invokeTauriDetailed('get_trash_size');
         trashMeasureBtn.disabled = false;
-        trashMeasureBtn.innerHTML = origHtml;
+        MacCareMotion.setButtonBusy(trashMeasureBtn, false);

         if (!res.ok) {
           showInvokeError(trashMeasureBtn, res);
@@ -1646,13 +1654,12 @@

     if (trashOpenBtn) {
       trashOpenBtn.addEventListener('click', async () => {
-        const origHtml = trashOpenBtn.innerHTML;
         trashOpenBtn.disabled = true;
-        trashOpenBtn.innerHTML = '<span class="material-symbols-outlined text-[18px] animate-spin" aria-hidden="true">refresh</span><span>Açılıyor...</span>';
+        MacCareMotion.setButtonBusy(trashOpenBtn, true, 'Açılıyor…');

         const res = await invokeTauriDetailed('open_in_finder', { path: '~/.Trash' });
         trashOpenBtn.disabled = false;
-        trashOpenBtn.innerHTML = origHtml;
+        MacCareMotion.setButtonBusy(trashOpenBtn, false);

         if (res.ok && res.data?.ok) {
           // Finder'da aç: radar halka atımı + buton geri bildirimi
@@ -3032,7 +3039,7 @@
     } else {
       showResultMotion(anchor, true, extra.moved
         ? `${app.name} ve ${extra.moved} kalıntı (${formatBytes(freed)}) Çöp Sepeti'ne taşındı.`
-        : `${app.name} (${formatBytes(freed)}) Çöp Sepeti'ne taşındı.`, { metrics: { items: 1 + extra.moved, bytes: freed } });
+        : `${app.name} (${formatBytes(freed)}) Çöp Sepeti'ne taşındı.`, { metrics: { items: report.moved + extra.moved, bytes: freed } });
     }
     initStatistics();
     if (typeof fetchStatisticsDetailed === 'function') fetchStatisticsDetailed();
@@ -3392,7 +3399,7 @@
   async function refreshSystemMonitorTelemetry(triggerBtn = null) {
     if (triggerBtn) {
       triggerBtn.disabled = true;
-      triggerBtn.innerHTML = '<span class="material-symbols-outlined text-[20px] animate-spin" aria-hidden="true">refresh</span><span>Güncelleniyor...</span>';
+      MacCareMotion.setButtonBusy(triggerBtn, true, 'Güncelleniyor…');
       // Yenile: ibre ve bar göstergeleri mekanik döner + parlama kayar
       MacCareMotion.applyOperationMotion('refresh_gauge', triggerBtn, {
         gauges: ['sysCpuBar', 'sysRamBar', 'sysSsdBar', 'thermalBar']
@@ -3410,7 +3417,7 @@

     if (triggerBtn) {
       triggerBtn.disabled = false;
-      triggerBtn.innerHTML = '<span class="material-symbols-outlined text-[20px]" aria-hidden="true">refresh</span><span>Verileri Güncelle</span>';
+      MacCareMotion.setButtonBusy(triggerBtn, false);
     }

     const anyBackendError = [metricsRes, batteryRes, sysInfoRes].some((r) => !r.ok && r.reason === 'backend');
@@ -3921,9 +3928,8 @@
           return;
         }

-        const origHtml = saveBtn.innerHTML;
         saveBtn.disabled = true;
-        saveBtn.innerHTML = '<span class="material-symbols-outlined text-[20px] animate-spin" aria-hidden="true">refresh</span><span>Kaydediliyor...</span>';
+        MacCareMotion.setButtonBusy(saveBtn, true, 'Kaydediliyor…');

         // Read the full DTO from the form; carry the remaining fields over from the prefs cache
         const appearanceFromForm = themeDarkRadio?.checked
@@ -3963,7 +3969,7 @@

         const saveRes = await invokeTauriDetailed('save_preferences', { preferences: updatedPrefs });
         saveBtn.disabled = false;
-        saveBtn.innerHTML = origHtml;
+        MacCareMotion.setButtonBusy(saveBtn, false);

         if (saveRes.ok && saveRes.data?.ok) {
           currentPrefs = updatedPrefs;
--- a/ui/index.html
+++ b/ui/index.html
@@ -40,19 +40,6 @@
     }
     ::-webkit-scrollbar {
       display: none;
-    }
-    @keyframes popIn {
-      0% {
-        transform: scale(0.8);
-        opacity: 0;
-      }
-      100% {
-        transform: scale(1);
-        opacity: 1;
-      }
-    }
-    .animate-pop-in {
-      animation: popIn 240ms ease-out forwards;
     }
   </style>

@@ -467,7 +454,7 @@
       box-sizing: border-box;
       margin-top: 0.75rem;
     }
-    .maccare-inline-alert { box-sizing: border-box; max-width: 100%; min-width: 0; flex-basis: 100%; }
+    .maccare-inline-alert { box-sizing: border-box; max-width: 100%; min-width: 0; }
     .maccare-inline-alert > :first-child { flex: 1 1 auto; min-width: 0; }
     .maccare-inline-alert > :first-child > span:last-child { overflow-wrap: anywhere; }
     html.dark .maccare-inline-alert {
@@ -697,8 +684,8 @@
       transform: none;
       filter: brightness(0.94);
     }
-    /* Çalışıyor + etiket: ikon ve etiket, düğmenin görüntüleme türünden bağımsız hizalı ve aralıklı */
-    button[aria-busy="true"]:not(.hidden):has(> .maccare-btn-label) {
+    /* Çalışıyor ve başarı + etiket: ikon ve etiket, düğmenin görüntüleme türünden bağımsız hizalı ve aralıklı */
+    button:is([aria-busy="true"], [data-state="success"]):not(.hidden):has(> .maccare-btn-label) {
       display: inline-flex;
       align-items: center;
       justify-content: center;
@@ -721,12 +708,12 @@
       border-color: #2C3442;
       animation: btnFillSweep 450ms var(--ease-smooth);
     }
-    html.dark button[data-state="success"] { border-color: #F2EDE3; }
+    /* Koyu tema: `html.dark .text-on-surface` gibi yardımcılar !important metin rengi verir; mint dolgunun üstünde ink kalmalı */
+    html.dark button[data-state="success"] { border-color: #F2EDE3; color: #141C29 !important; }
     /* Temizlik sonrası seçim boşalınca düğme devre dışı kalır; sonuç yine de canlı görünmeli */
     button[data-state="success"]:disabled { opacity: 1; }
-    /* Satır içi bant, yatay (flex satırı) kartta bile kendi satırında açılır; yoksa dar pencerede dikey şeride sıkışırdı */
-    section:has(> .maccare-inline-alert), .maccare-sticky-bar:has(> .maccare-inline-alert) { flex-wrap: wrap; }
-    .maccare-inline-alert { grid-column: 1 / -1; }
+    /* Finder'da aç düğmesi başarı da gösterirse halka yayılımı kaybolmaz: iki animasyon birlikte çalışır */
+    button[data-state="success"].animate-finder-launch { animation: btnFillSweep 450ms var(--ease-smooth), finderOutwardRipple 480ms var(--ease-spring); }
     .maccare-btn-label { display: inline-block; animation: btnLabelIn 150ms var(--ease-smooth) both; }
   </style>
 </head>
@@ -1075,8 +1062,8 @@

         <!-- Boş durum: tarama düğmesi (tarama yalnız kullanıcı tıklamasıyla başlar) -->
         <div data-scan-idle class="flex flex-col gap-4">
-          <section aria-label="Hızlı tarama" class="w-full bg-surface-container-lowest border-2 border-[#2C3442] rounded-2xl p-6 shadow-[3px_3px_0px_#2C3442] flex flex-col sm:flex-row items-center justify-between gap-4">
-            <p class="font-body-md text-body-md text-on-surface">Uygulama önbelleklerini, eski günlükleri ve geliştirici artıklarını tarar. Tarayıcı verisi bu taramaya dahil değildir.</p>
+          <section aria-label="Hızlı tarama" class="w-full bg-surface-container-lowest border-2 border-[#2C3442] rounded-2xl p-6 shadow-[3px_3px_0px_#2C3442] flex flex-col sm:flex-row flex-wrap items-center justify-between gap-4">
+            <p class="font-body-md text-body-md text-on-surface flex-1 min-w-0">Uygulama önbelleklerini, eski günlükleri ve geliştirici artıklarını tarar. Tarayıcı verisi bu taramaya dahil değildir.</p>
             <button id="qcScanBtn" type="button" aria-label="Hızlı taramayı başlat" class="maccare-disableable flex items-center gap-2 px-6 py-3 rounded-xl bg-primary-container text-on-surface font-label-lg text-label-lg uppercase border-2 border-[#2C3442] shadow-[3px_3px_0px_#2C3442] hover:translate-x-[1px] hover:translate-y-[1px] cursor-pointer whitespace-nowrap shrink-0">
               <span class="material-symbols-outlined text-[20px]" aria-hidden="true">bolt</span>
               <span>Taramayı Başlat</span>
@@ -1371,8 +1358,8 @@

         <!-- Boş durum: tarama düğmesi (tarama yalnız kullanıcı tıklamasıyla başlar) -->
         <div data-scan-idle class="flex flex-col gap-4">
-          <section aria-label="Tarayıcı taraması" class="w-full bg-surface-container-lowest border-2 border-[#2C3442] rounded-2xl p-6 shadow-[3px_3px_0px_#2C3442] flex flex-col sm:flex-row items-center justify-between gap-4">
-            <p class="font-body-md text-body-md text-on-surface">Safari, Chrome ve Firefox'un önbellek, çerez ve geçmiş dosyalarını bulur. Çerezler varsayılan olarak seçilmez.</p>
+          <section aria-label="Tarayıcı taraması" class="w-full bg-surface-container-lowest border-2 border-[#2C3442] rounded-2xl p-6 shadow-[3px_3px_0px_#2C3442] flex flex-col sm:flex-row flex-wrap items-center justify-between gap-4">
+            <p class="font-body-md text-body-md text-on-surface flex-1 min-w-0">Safari, Chrome ve Firefox'un önbellek, çerez ve geçmiş dosyalarını bulur. Çerezler varsayılan olarak seçilmez.</p>
             <button id="browserScanBtn" type="button" aria-label="Tarayıcı verilerini tara" class="maccare-disableable flex items-center gap-2 px-6 py-3 rounded-xl bg-primary-container text-on-surface font-label-lg text-label-lg uppercase border-2 border-[#2C3442] shadow-[3px_3px_0px_#2C3442] cursor-pointer whitespace-nowrap shrink-0">
               <span class="material-symbols-outlined text-[20px]" aria-hidden="true">travel_explore</span>
               <span>Tarayıcıları Tara</span>
@@ -1969,8 +1956,8 @@

         <!-- Boş durum: tarama düğmesi (tarama yalnız kullanıcı tıklamasıyla başlar) -->
         <div data-scan-idle class="flex flex-col gap-4">
-          <section aria-label="Uygulama taraması" class="w-full bg-surface-container-lowest border-2 border-[#2C3442] rounded-2xl p-6 shadow-[3px_3px_0px_#2C3442] flex flex-col sm:flex-row items-center justify-between gap-4">
-            <div class="flex items-center gap-3 min-w-0">
+          <section aria-label="Uygulama taraması" class="w-full bg-surface-container-lowest border-2 border-[#2C3442] rounded-2xl p-6 shadow-[3px_3px_0px_#2C3442] flex flex-col sm:flex-row flex-wrap items-center justify-between gap-4">
+            <div class="flex items-center gap-3 flex-1 min-w-0">
               <span class="material-symbols-outlined text-secondary text-[32px] shrink-0" aria-hidden="true">apps</span>
               <p class="font-body-md text-body-md text-on-surface">Uygulamalar klasöründeki ve kişisel Uygulamalar klasöründeki paketleri listeler. Kaldırırken ardında kalan dosyaları da gösterir.</p>
             </div>
@@ -2064,8 +2051,8 @@

         <!-- Boş durum: tek satır açıklama + tarama düğmesi (tarama yalnız kullanıcı tıklamasıyla başlar) -->
         <div data-scan-idle class="flex flex-col gap-4">
-          <section aria-label="Başlangıç taraması" class="w-full bg-surface-container-lowest border-2 border-[#2C3442] rounded-2xl p-6 shadow-[3px_3px_0px_#2C3442] flex flex-col sm:flex-row items-center justify-between gap-4">
-            <p class="font-body-md text-body-md text-on-surface">MacCare yalnız LaunchAgent/Daemon alt kümesini gösterir; kapattığın öğe bir sonraki oturum açılışında başlamaz.</p>
+          <section aria-label="Başlangıç taraması" class="w-full bg-surface-container-lowest border-2 border-[#2C3442] rounded-2xl p-6 shadow-[3px_3px_0px_#2C3442] flex flex-col sm:flex-row flex-wrap items-center justify-between gap-4">
+            <p class="font-body-md text-body-md text-on-surface flex-1 min-w-0">MacCare yalnız LaunchAgent/Daemon alt kümesini gösterir; kapattığın öğe bir sonraki oturum açılışında başlamaz.</p>
             <button id="startupScanBtn" type="button" aria-label="Başlangıç öğelerini tara" class="maccare-disableable flex items-center gap-2 px-6 py-3 rounded-xl bg-primary-container text-on-surface font-label-lg text-label-lg uppercase border-2 border-[#2C3442] shadow-[3px_3px_0px_#2C3442] hover:translate-x-[1px] hover:translate-y-[1px] cursor-pointer whitespace-nowrap shrink-0">
               <span class="material-symbols-outlined text-[20px]" aria-hidden="true">rocket_launch</span>
               <span>Öğeleri Tara</span>
```

Bütünlük — uygulamadan sonra `shasum -a 256 ui/app.js ui/index.html tests/ui_contract.rs` şunu vermeli:

```text
d5afed5082338044d42e6762ea214a78d1f136f8a7928cff81748764bc4ddddb  ui/app.js
23131017b3cc1f8b4aaaade92f08c384e674183b35229abd7bc8981fd74a6712  ui/index.html
c3bcd454da5fa7da41fe858bfb506ccedf70086b9b4be1bc9d66a28bb04fca81  tests/ui_contract.rs
```

- [ ] **Adım 4: Yeşili gör**

```bash
rtk cargo test --test ui_contract
node --check ui/app.js
```

Beklenen: ui_contract 38 test geçer.

- [ ] **Adım 5: Tarayıcıda yeşil:** `.playwright-mcp/v3b.js` dosyasını yeniden çalıştır. Beklenen: `allPassed: true` (on dört kontrolün hepsi; `band` dört genişlikte 20 bağlama noktasında `moved: []`, `squeezed: []`; `trigger` her genişlikte `dRight: 0`, `dTop` ≤ 1). Ardından `.playwright-mcp/v3.js` ve (gerileme yok) `.playwright-mcp/v1.js`, `.playwright-mcp/v1b.js`, `.playwright-mcp/v1c.js`, `.playwright-mcp/v2.js`, `.playwright-mcp/v2b.js` hâlâ `allPassed: true` vermeli.

- [ ] **Adım 6: Kapılar** — Bölüm 0.3. Beklenen toplam: `600 passed (29 suites)` (test sayısı değişmedi). Tailwind çıktısı da değişmez: F3 ile F3b'nin yeniden derlemesi bayt bayt aynıdır (kullanılan sınıflar zaten derlemede; derleme dosyası Task 4.4'te yenilenir).

- [ ] **Adım 7: Commit**

```bash
/usr/bin/git add tests/ui_contract.rs ui/app.js ui/index.html
/usr/bin/git commit -m "fix(ui): keep result feedback from moving its card, run short actions through the button state machine and make the success label readable in the dark theme" -m "Co-Authored-By: Claude Sonnet 5.5 <noreply@anthropic.com>"
```

- [ ] **Adım 8: Belge düzeltmeleri** (koyu tema yazısı, dört düğmenin durum makinesine alınması, bant yerleşimi, kart uçuşu, sayaç; §5.1 "GÜNCEL" işareti; envanter: "Faz 6 adayı" kalktı, Faz 5 öğeleri çıkarıldı, `appLeftover*` düğmeleri ve "Sonuç" sütunu eklendi):

<!-- patch:F3b-docs -->
**Yama `F3b-docs`** — dosyalar: `notes/motion/motion-system.md`, `notes/motion/button-feedback-inventory.md`. Kaydet: `.playwright-mcp/patches/F3b-docs.patch`

```diff
--- a/notes/motion/motion-system.md
+++ b/notes/motion/motion-system.md
@@ -35,7 +35,7 @@
 | **9** | **Hata (Sarsıntı)** | IPC hatası, yetkisiz erişim, boş seçim uyarısı | Hatalı buton ve hemen altına açılan satır içi uyarı bandı | Buton şiddetli mekanik sarsıntı yapar (`animate-shake`); altına 2px mürekkep konturlu ve ofset gölgeli **Satır İçi Uyarı Bandı** akordeon gibi açılır (Toast YOK). | `animate-shake`, `animate-inline-alert`, `inlineAlertDrop` | `applyOperationMotion('error', triggerBtn, { message: 'Önce bir hedef seçin', autoDismissMs: 4000 })` | Sarsıntı iptal; uyarı bandı animasyonsuz anında açılır. | Uyarı bandı zemin `#5C2A2A`, yazı `#FFB4AB`, kontur `#FFB4AB`. |
 | **10** | **Boş Durum** | `#dupEmptyState`, `#appsEmptyState`, boştaki maskotlar | Maskot görselleri (`.mascot-character`, hero logoları) | Boş durum maskotu ve robot konuşma balonu sakin nefes alma ve hafif salınım (`gentle bobbing & breathing`) yapar. | `animate-mascot-bob`, `mascotGentleBob` | `applyOperationMotion('empty_idle', mascotElement, { active: true })` | Maskot tamamen statik durur (`transform: none`). | Maskot koyu zemin üzerinde konturlarıyla net seçilir. |
 | **11** | **Düğme Durumları** (basma, klavye odağı, devre dışı, çalışıyor) | Tüm `<button>` öğeleri (global kural; işaretleme değişmez) | `button`, `button[aria-busy="true"]`, `button:disabled` | Gölgeli düğme basılınca 2 px çöker ve gölgesi kalkar; gölgesiz küçük düğme (ikon, çip, sekme) 0.96 ölçeklenir (geniş olanlar yalnız koyulaşır); klavye odağında 3 px mercan halka; devre dışı düğme %50 soluk ve `not-allowed`; çalışan düğme `progress` imleci, dönen ikon ve kısa etiket ("Taşınıyor…") gösterir, genişliği küçülmez (`min-width` kilidi). | `--focus-ring`, `--dur-press`, `.maccare-btn-label` | `MacCareMotion.setButtonBusy(btn, true, 'Taşınıyor…')` / `setButtonBusy(btn, false)` / `buttonReset(btn)` | Basma ve hover yer değiştirmez (`transform: none`); gölge anında kalkar, gölgesiz düğme `brightness(0.92)` (geniş olanlar `0.94`) olur. | Odak halkası `#FF8A8A`; basma ve devre dışı gölgesi, koyu gölge kuralları (`!important`) geçilerek kalkar. |
-| **12** | **Sonuç Yanıtı** (buton sonrası geri dönüş) | `showResultMotion(btn, ok, message, opts)` çağıran temizleme/taşıma akışları | Tetikleyici düğme + hemen altındaki satır içi bant | Başarıda düğme `data-state="success"` olur: mint dolgu soldan süpürür (450 ms), etiket "N öğe · X ✓"e sayaçla (520 ms) döner ve 2,4 sn sonra özgün içeriğine birebir geri yazılır; hatada düğme başarı göstermez, sarsılır ve altına uyarı bandı açılır. | `button[data-state="success"]`, `btnFillSweep`, `btnLabelIn`, `.maccare-btn-label` | `MacCareMotion.buttonResult(btn, ok, { label, metrics: { items, bytes } })`; `showResultMotion(btn, ok, message, { metrics })` | Sayaç yok: etiket anında son değerde; dolgu süpürmesi anında biter. | Başarı dolgusu `#7CF6EC`, yazı `#141C29`, kontur `#F2EDE3`. |
+| **12** | **Sonuç Yanıtı** (buton sonrası geri dönüş) | `showResultMotion(btn, ok, message, opts)` çağıran temizleme/taşıma akışları | Tetikleyici düğme + hemen altındaki satır içi bant | Başarıda düğme `data-state="success"` olur: mint dolgu soldan süpürür (450 ms), etiket "N öğe · X ✓"e sayaçla (520 ms) döner ve 2,4 sn sonra özgün içeriğine birebir geri yazılır; hatada düğme başarı göstermez, sarsılır ve altına uyarı bandı açılır. | `button[data-state="success"]`, `btnFillSweep`, `btnLabelIn`, `.maccare-btn-label` | `MacCareMotion.buttonResult(btn, ok, { label, metrics: { items, bytes } })`; `showResultMotion(btn, ok, message, { metrics })` | Sayaç yok: etiket anında son değerde; dolgu süpürmesi anında biter. | Başarı dolgusu `#7CF6EC`, yazı `#141C29` (`!important`: `html.dark .text-on-surface` gibi koyu tema yardımcıları mint dolguda yazıyı okunmaz kılıyordu), kontur `#F2EDE3`. |

 ---

@@ -1074,6 +1074,8 @@

 ### 5.1. `showResultMotion` Toast Üreten Dalın Satır İçi Uyarılara Dönüşümü

+> **GÜNCEL (Faz 3):** Aşağıdaki başarı dalı (ikon değişimi, `animate-pop-in`, `border-[#4ECDC4]`, 2200 ms) tarihseldir ve kodda yoktur: güncel `showResultMotion` tetikleyici düğmeyi `buttonResult` ile dönüştürür ve bilgi metnini satır içi başarı bandına kenetler (bkz. §7.3).
+
 Mevcut `ui/app.js` içerisindeki satır 185–245 aralığı:
 ```javascript
 // --- ESKİ DURUM (ui/app.js) ---
@@ -1190,19 +1192,21 @@
 | Basma (gölgesiz küçük) | ikon, çip, sekme, chevron → `scale(0.96)`; geniş olanlar (`.flex-1`, `.w-full`: grup başlığı gibi) ölçeklenmez, yalnız `brightness(0.94)` olur |
 | Klavye odağı | `:focus-visible` → 3 px `var(--focus-ring)` halka, 2 px boşluk (`#FF6B6B`; `html.dark` `#FF8A8A`); `focus:outline-none` yardımcı sınıfı halkayı kapatamaz (`html [class*="focus:outline-none"]:focus-visible`) |
 | Devre dışı | `button:disabled` → `opacity: .5`, `not-allowed`, gölge ve dönüşüm yok; hover'da da basılmaz, gölge geri gelmez (`button:disabled:hover`; koyu temada `html.dark button:disabled` ve `html.dark button:disabled:hover`) |
-| Çalışıyor | `button[aria-busy="true"]` → `cursor: progress`, soluklaşmaz. Akışlar `aria-busy` ile birlikte `disabled` da verir: `button[aria-busy="true"]:disabled` imleci `.maccare-disableable:disabled` kuralının üstüne çıkarır. Etiketli içerik (`:has(> .maccare-btn-label)`) `inline-flex` ve 8 px aralıkla hizalanır |
+| Çalışıyor | `button[aria-busy="true"]` → `cursor: progress`, soluklaşmaz. Akışlar `aria-busy` ile birlikte `disabled` da verir: `button[aria-busy="true"]:disabled` imleci `.maccare-disableable:disabled` kuralının üstüne çıkarır. Etiketli içerik (`:has(> .maccare-btn-label)`) `inline-flex` ve 8 px aralıkla hizalanır; başarı içeriği (`[data-state="success"]`) aynı kuralı kullanır (`button:is([aria-busy="true"], [data-state="success"])`), yoksa düz (`display: block`) düğmelerde ikon ile etiket hizasız kalıp düğme 5 px uzardı |
 | Hareketi azalt | `prefers-reduced-motion` ve `body.reduce-motion`: hover/basma `transform: none`; gölgesiz düğme `brightness(0.92)` (geniş olanlar `0.94`) |
 | Koyu tema | koyu gölge kuralları (`html.dark .shadow-[…]`) `!important` olduğundan basılan gölgeli düğmenin ve devre dışı düğmenin gölgesi `html.dark button… { box-shadow: none !important; }` ile kalkar |
 | CTA nabzı | `button.btn-pulse:active` → `animation: none`: nabız basma dönüşümünü ezmez |

-JS: `MacCareMotion.setButtonBusy(button, busy, label)` — `busy=true` özgün içeriği bir kez saklar (`WeakMap`), genişliğini küçülmeyecek biçimde kilitler (`min-width`; etiket daha genişse düğme büyür), `aria-busy="true"` verir ve etiket verilirse dönen `refresh` ikonu + etiket yazar; `busy=false` (ya da `buttonReset`) özgün içeriği ve genişliği birebir geri yazar. Temizleme/taşıma akışlarının (Genel Bakış, Hızlı Temizlik, Tarayıcı, Çift Dosyalar, Fotoğraflar, Uygulamalar kaldırma, Disk Haritası taşıma) hepsi bu tek durum makinesinden geçer.
+JS: `MacCareMotion.setButtonBusy(button, busy, label)` — `busy=true` özgün içeriği bir kez saklar (`WeakMap`), genişliğini küçülmeyecek biçimde kilitler (`min-width`; etiket daha genişse düğme büyür), `aria-busy="true"` verir ve etiket verilirse dönen `refresh` ikonu + etiket yazar; `busy=false` (ya da `buttonReset`) özgün içeriği ve genişliği birebir geri yazar. Temizleme/taşıma akışlarının (Genel Bakış, Hızlı Temizlik, Tarayıcı, Çift Dosyalar, Fotoğraflar, Uygulamalar kaldırma, Disk Haritası taşıma) ve dört kısa eylemin (Çöp Sepeti ölçme/açma, Sistem İzleme yenileme, Ayarlar kaydetme; F3b) hepsi bu tek durum makinesinden geçer: elle `innerHTML` yedeği ve geri yazması kalmadı (sonuç gösterilirken yeniden basılınca iki yedek birbirinin geçici içeriğini yakalayıp etiketi kalıcı bozuyordu).

 ### 7.3 Sonuç yanıtı (§2 #12)

-- `MacCareMotion.buttonResult(button, ok, { label, metrics })`: başarıda `data-state="success"` verilir, `aria-busy` kalkar; mint dolgu soldan süpürür (`btnFillSweep`, 450 ms), etiket `btnLabelIn` (150 ms) ile değişir. `metrics = { items, bytes }` varsa etiket `N öğe · X ✓` olur ve sayaç `COUNT_UP_MS` (520 ms, easeOutExpo) boyunca yukarı sayar; yoksa `label` (varsayılan "Tamamlandı ✓"). `RESULT_HOLD_MS` (2400 ms) sonra düğme özgün içeriğine birebir döner. Hatada başarı **gösterilmez**: düğme boşta durumuna döner; sarsıntı ve uyarı bandı `applyOperationMotion('error', …)` ile gelir.
+- `MacCareMotion.buttonResult(button, ok, { label, metrics })`: başarıda `data-state="success"` verilir, `aria-busy` kalkar; mint dolgu soldan süpürür (`btnFillSweep`, 450 ms), etiket `btnLabelIn` (150 ms) ile değişir. `metrics = { items, bytes }` varsa etiket `N öğe · X ✓` olur ve sayaç `COUNT_UP_MS` (520 ms, easeOutExpo) boyunca yukarı sayar; yoksa `label` (varsayılan "Tamamlandı ✓"). Sayaç başlamadan düğme son etiketle ölçülüp `min-width`'e kilitlenir (sayaç boyunca genişlik oynamaz) ve ilerleme `Math.max(0, …)` ile eksiye düşmez (rAF zaman damgası sayacın başlangıcından önce gelebilir). `RESULT_HOLD_MS` (2400 ms) sonra düğme özgün içeriğine birebir döner. Hatada başarı **gösterilmez**: düğme boşta durumuna döner; sarsıntı ve uyarı bandı `applyOperationMotion('error', …)` ile gelir.
 - Sonuç gösterilirken gelen geç bir `setButtonBusy(btn, false)` sonucu bozmaz (`data-state="success"` korunur).
 - `showResultMotion(triggerButton, ok, message, opts = {})`: dördüncü parametre isteğe bağlıdır ve geriye dönük uyumludur; metrik taşıyan temizleme akışları (Genel Bakış, Hızlı Temizlik, Tarayıcı, Çift Dosyalar, Fotoğraflar, Uygulamalar, Disk Haritası) `{ metrics: { items, bytes } }` geçer. Bant `role` değeri başarıda `status`, hatada `alert`'tir (mevcut davranış).
 - Süre sabitleri `MacCareMotion` tepesinde tek yerde: `RESULT_HOLD_MS`, `BAND_SUCCESS_MS` (4000), `BAND_ERROR_MS` (4500), `COUNT_UP_MS`.
-- Eski `btn-status-success` / `buttonSuccessPop` kaldırıldı; `motionClean` düğme kısmını `buttonResult`'a devreder (kart uçuşu aynen kalır).
-- Envanter: `notes/motion/button-feedback-inventory.md` — tüm tıklama işleyicileri için süre sınıfı ve geri bildirim kararı. Kalan elle yazılmış döndürücü değişimleri (Çöp ölçme/açma, Sistem İzleme/İstatistik yenileme, Ayarlar kaydet) orada "Faz 6 adayı" diye kayıtlıdır.
-- Satır içi bant, yatay (flex satırı) kartta bile kendi satırında açılır: `section:has(> .maccare-inline-alert)` ve `.maccare-sticky-bar:has(> .maccare-inline-alert)` `flex-wrap: wrap` alır, bant `grid-column: 1 / -1` ile tüm satırı kaplar. (Önceden vardı: Hızlı Temizlik kartında 800 px genişlikte bant 108 × 140 px dikey şeride sıkışıyor, mesaj harf harfe bölünüyordu; Faz 3 görsel kontrolünde bulundu.)
+- Eski `btn-status-success` / `buttonSuccessPop` kaldırıldı; `motionClean` düğme kısmını `buttonResult`'a devreder; kart uçuşu 620 ms sürer: `animationend` yalnız kartın kendisinden (`event.target === card`) kabul edilir, içteki düğmenin başarı animasyonları kabarıp uçuşu kesmez (Uygulamalar satırı gibi düğmeyi içeren kartlarda uçuş ≈ 150 ms'de bitiyordu).
+- Envanter: `notes/motion/button-feedback-inventory.md` — tüm tıklama işleyicileri için süre sınıfı ve geri bildirim kararı. Elle yazılmış döndürücü kalmadı: Çöp Sepeti ölçme/açma, Sistem İzleme yenileme ve Ayarlar kaydetme de `setButtonBusy` + `buttonResult` üzerinden geçer (F3b); İstatistik yenileme düğmenin kendi ikonunu döndürür, içerik değişmez. Sonuç (sayaç + bant) tıklanan düğme yeniden çizilir/kaybolursa kalıcı bir komşu düğmede gösterilir; hangisi olduğu envanterin son sütunundadır.
+- Satır içi bant, yatay (flex satırı) kartta bile kendi satırında açılır: dört yatay tarama kartı (Hızlı Temizlik, Tarayıcı, Uygulama, Başlangıç) `flex-wrap` taşır ve metin bloğu `flex-1 min-w-0` alır; metin ile düğme aynı satırda kalır, bant (`width: 100%`) alt satıra iner. Genel bir `flex-wrap` kuralı yoktur: tetikleyici düğmeyi yerinden sıçratıyor ve `max-height` taşıyan sütun kartını (Disk Haritası liste bölümü) iki sütuna bölüyordu; bandın `flex-basis: 100%` bildirimi de kalktı (sütun kartlarında yükseklik sayılıp bandı 350 px'e uzatıyordu). (Önceden vardı: Hızlı Temizlik kartında 800 px genişlikte bant 108 × 140 px dikey şeride sıkışıyor, mesaj harf harfe bölünüyordu; Faz 3 görsel kontrolünde bulundu, düzeltme F3b'de tamamlandı. `v3b` 20 bağlama noktasında 4 pencere genişliğinde bant açılınca öğelerin yerinden oynamadığını ölçer.)
+- Koyu tema: `html.dark .text-on-surface`, `.text-primary` gibi yardımcılar `!important` metin rengi verir; başarı yazısı mint dolguda okunsun diye `html.dark button[data-state="success"]` kuralı `color: #141C29 !important` taşır (`v3b` her düğmede kontrastı ölçer, ≥ 4,5:1).
+- Finder'da aç düğmesi başarı da gösterirse (`button[data-state="success"].animate-finder-launch`) dolgu süpürmesi ve halka yayılımı birlikte çalışır.
--- a/notes/motion/button-feedback-inventory.md
+++ b/notes/motion/button-feedback-inventory.md
@@ -1,22 +1,22 @@
 # Düğme Geri Bildirim Envanteri

-**Tarih:** 2026-10-17 (Faz 3 sonu) · **Kaynak:** `ui/app.js` ve `ui/diskmap.js` içindeki tüm `addEventListener('click', …)` işleyicileri (68 yer) ve bağlandıkları düğmeler.
-**Sözlük:** *Süre* — **anlık** (arayüz durumu), **kısa** (< 1 sn IPC / Finder), **uzun** (tarama, taşıma). *Geri bildirim* — **var** (mevcut), **eklenecek (Faz 6)** (elle yazılmış değişim `setButtonBusy` / `buttonResult` sistemine taşınabilir), **gerekmez** (gerekçeyle).
+**Tarih:** 2026-10-17 (Faz 3 ve düzeltmeleri F3b) · **Kaynak:** `ui/app.js` ve `ui/diskmap.js` içindeki tüm `addEventListener('click', …)` işleyicileri (68 yer) ve bağlandıkları düğmeler.
+**Sözlük:** *Süre* — **anlık** (arayüz durumu), **kısa** (< 1 sn IPC / Finder), **uzun** (tarama, taşıma). *Geri bildirim* — **var** (mevcut), **gerekmez** (gerekçeyle).
 **Kural:** Sıfır Toast — geri bildirim tetikleyicinin yanında (düğme durumu + satır içi bant). Taşıma/silme düğmeleri her zaman ayrı onaydan sonra çalışır.

 ## Taşıma ve kaldırma eylemleri (uzun, onaylı)

-Hepsi: onay penceresi → `MacCareMotion.setButtonBusy(btn, true, 'Taşınıyor…')` (Faz 2) → IPC → `showResultMotion(btn, ok, message, { metrics })` → `buttonResult` (Faz 3: "N öğe · X ✓", 2,4 sn sonra özgün içerik) ya da hata durumunda sarsıntı + uyarı bandı.
+Hepsi: onay penceresi → `MacCareMotion.setButtonBusy(btn, true, 'Taşınıyor…')` (Faz 2) → IPC → `showResultMotion(btn, ok, message, { metrics })` → `buttonResult` (Faz 3: "N öğe · X ✓", 2,4 sn sonra özgün içerik) ya da hata durumunda sarsıntı + uyarı bandı. Tıklanan düğme ya da satır yeniden çizilir/kaybolursa sonuç (sayaç + bant) kalıcı bir komşu düğmede gösterilir: son sütun hangi düğmede olduğunu söyler.

-| Düğme | Ekran | Süre | Geri bildirim |
-|---|---|---|---|
-| `cleanBtn` | Genel Bakış | uzun | var |
-| `qcCleanBtn` | Hızlı Temizlik | uzun | var |
-| `browserCleanBtn` | Tarayıcı Temizliği | uzun | var |
-| `dupCleanBtn` | Çift Dosyalar | uzun | var |
-| `photosCleanBtn` | Fotoğraflar | uzun | var |
-| `.app-uninstall-btn` | Uygulamalar | uzun | var (kalıntı penceresi + "Kaldırılıyor…" + sonuç) |
-| `dmTrashBtn` | Disk Haritası | uzun | var (Faz 2 + 3; ≥ 100 öğede ek uyarı) |
+| Düğme | Ekran | Süre | Geri bildirim | Sonuç (sayaç + bant) |
+|---|---|---|---|---|
+| `cleanBtn` | Genel Bakış | uzun | var | `cleanBtn`; seçilenlerin hepsi temizlendiyse `quickScanBtn` |
+| `qcCleanBtn` | Hızlı Temizlik | uzun | var | `qcCleanBtn`; kartların hepsi temizlendiyse `qcScanBtn` |
+| `browserCleanBtn` | Tarayıcı Temizliği | uzun | var | `browserCleanBtn` |
+| `dupCleanBtn` | Çift Dosyalar | uzun | var | `dupScanBtn` (ekran boş duruma döner) |
+| `photosCleanBtn` | Fotoğraflar | uzun | var | `photosScanBtn` (ekran boş duruma döner) |
+| `.app-uninstall-btn` | Uygulamalar | uzun | var (kalıntı penceresi + "Kaldırılıyor…" + "Taşındı ✓" ve satır uçuşu) | `appsRescanBtn` (satır kaybolur) |
+| `dmTrashBtn` | Disk Haritası | uzun | var (Faz 2 + 3) | `dmTrashBtn` |

 ## Tarama başlatma (uzun) ve yeniden tarama (anlık)

@@ -33,17 +33,17 @@
 | `dupSelectFolderBtn`, `photosSelectFolderBtn`, `dmSelectFolderBtn` | kısa | var | seçilen yol çipe/etikete yazılır; "Klasör seçilmedi" satır içi bant |
 | Klasör çipleri (`[data-folder]`, Çift Dosyalar / Fotoğraflar / Disk Haritası) | anlık | var | `applyOperationMotion('select_folder')` çip yaylanması + "SEÇİLDİ" pulu |
 | `dmRevealBtn`, satırlardaki "Finder'da göster", Çift Dosyalar "Finder'da göster" | kısa | var | `applyOperationMotion('open_in_finder')` |
-| `trashOpenBtn` | kısa | eklenecek (Faz 6) | elle yazılmış "Açılıyor…" değişimi + `open_in_finder`; `setButtonBusy`'e taşınabilir |
-| `trashMeasureBtn` | kısa | eklenecek (Faz 6) | elle yazılmış "Ölçülüyor…" değişimi + sonuç bandı |
+| `trashOpenBtn` | kısa | var | "Açılıyor…" (`setButtonBusy`) + `open_in_finder` halkası (`animate-finder-launch`) + `buttonResult` (F3b) |
+| `trashMeasureBtn` | kısa | var | "Ölçülüyor…" (`setButtonBusy`) + `buttonResult` + sonuç bandı (F3b) |
 | `fdaOpenSettingsBtn`, `startupOpenLoginItemsBtn` | kısa | gerekmez | Sistem Ayarları açılır (uygulama odağı değişir); bant/pano kapanması yeterli |

 ## Yenile ve kaydet (kısa)

 | Düğme | Süre | Geri bildirim | Gerekçe |
 |---|---|---|---|
-| `sysMonitorRefreshBtn` | kısa | eklenecek (Faz 6) | elle yazılmış "Güncelleniyor…" değişimi + `refresh_gauge`; `setButtonBusy`'e taşınabilir |
-| `statsRefreshBtn` | kısa | var | `animate-spin` + `refresh_gauge`; içerik değişmediği için ayrı iş yok |
-| `settingsSaveBtn` | kısa | eklenecek (Faz 6) | elle yazılmış "Kaydediliyor…" değişimi + `showResultMotion`; `setButtonBusy` + `buttonResult`'a taşınabilir |
+| `sysMonitorRefreshBtn` | kısa | var | "Güncelleniyor…" (`setButtonBusy`) + `refresh_gauge` + `buttonResult` (F3b) |
+| `statsRefreshBtn` | kısa | var | düğmenin kendisi `animate-spin` (önceden vardı) + `refresh_gauge`; sonuç `buttonResult` ("Tamamlandı ✓") ve bant |
+| `settingsSaveBtn` | kısa | var | "Kaydediliyor…" (`setButtonBusy`) + `buttonResult` + bant (F3b) |

 ## Başlangıç öğeleri

@@ -58,9 +58,9 @@
 | Kenar çubuğu bağlantıları (`.nav-item[data-view]`), `goBrowserCleanBtn` | ekran geçişi (çıkış → takas → giriş) geri bildirimdir |
 | Filtre/kategori çipleri (Tarayıcı, Çift Dosyalar türü, Fotoğraflar, İstatistik kategorileri), `appsFilterAll` / `appsFilterUser` / `appsFilterSystem`, `statsRangeAll` / `statsRange30` | seçili durum anında görünür (`syncChipGroupActive`, aktif sınıf) |
 | `dupSelectRecommendedBtn`, `dupSelectNoneBtn`, liste içi `[data-more]` / `[data-toggle]`, fotoğraf onay kutusu ve küçük resim | liste anında yeniden çizilir |
-| Işık kutusu (`photoLightboxClose`, arka plan), kalıntı penceresi arka planı, onay penceresi (`modalConfirmBtn`, `modalCancelBtn`, arka plan), satır içi uyarı kapatma | pencere/bant kapanması geri bildirimdir |
-| Disk Haritası: kırıntı yolu, sekmeler, karo ve satır dokunuşu, "Tümünü seç", "Seçimi temizle" | seçim/gezinme durumu karo, satır ve özet çubuğunda anında görünür |
+| Işık kutusu (`photoLightboxClose`, arka plan), kalıntı penceresi (`appLeftoverConfirm`, `appLeftoverCancel`, arka plan), onay penceresi (`modalConfirmBtn`, `modalCancelBtn`, arka plan), satır içi uyarı kapatma | pencere/bant kapanması geri bildirimdir |
+| Disk Haritası: kırıntı yolu, sekmeler, karo ve satır dokunuşu | seçim/gezinme durumu karo, satır ve özet çubuğunda anında görünür |

 ## Sonuç

-Uzun işlemlerin tamamında (7 taşıma/kaldırma, 9 tarama) geri bildirim vardır. Elle yazılmış döndürücü/etiket değişimi kalan 4 düğme (`trashOpenBtn`, `trashMeasureBtn`, `sysMonitorRefreshBtn`, `settingsSaveBtn`) Faz 6 (isteğe bağlı, G3'te sorulur) kapsamındadır; bu planda dokunulmaz.
+Uzun işlemlerin tamamında (7 taşıma/kaldırma, 9 tarama) geri bildirim vardır. Kısa eylemler de aynı durum makinesindedir: elle yazılmış döndürücü/etiket değişimi kalmadı (F3b: `trashOpenBtn`, `trashMeasureBtn`, `sysMonitorRefreshBtn`, `settingsSaveBtn` artık `setButtonBusy` + `buttonResult` kullanır; sonuç gösterilirken yeniden basılınca iki ayrı yedek birbirinin geçici içeriğini yakalayıp etiketi kalıcı bozuyordu).
```

```bash
/usr/bin/git add notes/motion/motion-system.md notes/motion/button-feedback-inventory.md
/usr/bin/git commit -m "docs(motion): record the result feedback fixes" -m "Co-Authored-By: Claude Sonnet 5.5 <noreply@anthropic.com>"
```

### Task 3.6: Faz 3 yeniden incelemesi düzeltmeleri (F3c)

F3b'nin spec uyum ve kalite yeniden incelemeleri (bkz. "SDD kararları") Kritik/Önemli bulgu bırakmadı; kalan Minör bulgular zorunlu iş sayıldı: (1) sayaç genişliği yalnız büyük değerlerde sabitti: ara etiketler küçük birimde yazılıyor ("1.012,7 MB") ve son etiketten ("1,1 GB") geniş olduğundan düğme kilidin üstüne çıkıyordu (30 birleşimde kısa etiketli düğmede 37 px'e, Hızlı Temizlik düğmesinde 28 px'e kadar; Uygulamalar'ın sonuç düğmesinde, kaldırmada en yaygın 1–2,5 GB aralığında 33 px'e kadar; komşu metin 30 birleşimin 7'sinde satır değiştiriyordu); rakamlar orantılı olduğundan ("1111" ≈ 21 px, "8888" ≈ 35 px) aynı birimde bile ara etiket birkaç px geniş olabiliyordu; bu yüzden `v3b` de kararsızdı (altı koşunun üçü yeşil); (2) sözleşme testleri üç mutasyonu kaçırıyordu (`motionClean` yedek zamanlayıcısını silmek, bant süresini gömmek, Hızlı Temizlik'te `items: failed`); (3) üç belge cümlesi koda uymuyordu (İstatistik yenileme; `quickScanBtn` / `qcScanBtn` yalnız hiç satır/kart kalmadıysa; "`flex-basis: 100%` bandı 350 px'e uzatıyordu" iddiası animasyonlu bantta 140 px'tir). Düzeltme: `formatBytes(bytes, unitBytes = bytes)` birimi `unitBytes`'a göre seçer, `metricsLabel` ara değerleri son değerin biriminde yazar; `.maccare-btn-label` `font-feature-settings: "tnum"` (eşit genişlikli rakamlar) alır. `font-variant-numeric: tabular-nums` yazılmaz: Tailwind taraması CSS metnindeki `tabular-nums`'u yardımcı sınıfa çevirip derleme dosyasını değiştirirdi (`tnum` bir yardımcı sınıf değildir; derleme çıktısı F3b ile bayt bayt aynıdır). Aynı turda `app.js` sabit-süre yorumu `showResultMotion` yoluna daraltılır (Tarayıcı kısmi sonuç bandı doğrudan `showInlineAlert` ile 6000 ms kullanır). Test sayısı değişmez. Bu görev F3b incelendikten sonra eklendi; Task 3.5'ten hemen sonra uygular.

**Dosyalar:** Değiştir: `tests/ui_contract.rs` (iki mevcut teste needle), `ui/app.js` (`formatBytes`, `metricsLabel`, yorum), `ui/index.html` (`.maccare-btn-label`), `notes/motion/motion-system.md` (§7.3), `notes/motion/button-feedback-inventory.md`

- [ ] **Adım 1: Testi güçlendir (önce kırmızı)**

<!-- patch:F3c-tests -->
**Yama `F3c-tests`** — dosyalar: `tests/ui_contract.rs`. Kaydet: `.playwright-mcp/patches/F3c-tests.patch`

```diff
--- a/tests/ui_contract.rs
+++ b/tests/ui_contract.rs
@@ -1414,6 +1414,10 @@
     // Kart uçuşu: içteki düğmenin animasyonları kabarıp uçuşu kesmesin.
     let clean = js_function_body(APP_JS, "function motionClean(");
     assert!(clean.contains("event.target !== card"));
+    assert!(
+        clean.contains("}, flyMs + 60);"),
+        "animationend gelmezse süre bazlı yedek"
+    );
     // Hata asla başarı göstermez; başarıda ve hatada bant türü doğru (status/polite, alert/assertive).
     let show = js_function_body(APP_JS, "function showResultMotion(");
     assert!(show.contains("MacCareMotion.buttonResult(triggerButton, true, opts)"));
@@ -1447,6 +1451,7 @@
         "button[data-state=\"success\"] {",
         "@keyframes btnFillSweep",
         ".maccare-btn-label {",
+        "animation: btnLabelIn 150ms var(--ease-smooth) both; font-feature-settings: \"tnum\"; }",
         "background-image: linear-gradient(#7CF6EC, #7CF6EC);",
         "color: #141C29;\n      border-color: #2C3442;\n      animation: btnFillSweep 450ms var(--ease-smooth);",
         // Koyu temada `html.dark .text-on-surface` gibi !important metin renkleri mint dolguda okunmaz kılar
@@ -1499,7 +1504,9 @@
         "function motionClean(",
     ] {
         let body = js_function_body(APP_JS, signature);
-        for literal in ["2000", "2200", "2600", "4000", "4500"] {
+        for literal in [
+            "2000", "2200", "2600", "3000", "3500", "4000", "4500", "5000", "6000",
+        ] {
             assert!(
                 !body.contains(literal),
                 "{signature} {literal} ms sabitini gömmemeli"
@@ -1519,6 +1526,13 @@
         APP_JS.matches("{ metrics: { items:").count(),
         6,
         "6 temizleme akışı sayaç verir"
+    );
+    assert_eq!(
+        APP_JS
+            .matches("{ metrics: { items: moved, bytes: freed } }")
+            .count(),
+        5,
+        "beş akış taşınan öğe sayısını verir"
     );
     assert_eq!(
         APP_JS.matches("bytes: freed } }").count(),
@@ -1537,4 +1551,10 @@
     let label = js_function_body(APP_JS, "function metricsLabel(");
     assert!(label.contains("toLocaleString('tr-TR')"));
     assert!(label.contains("öğe") && label.contains('✓'));
+    // Ara etiketler son değerin birimini kullanır (MB → GB geçişi düğmeyi genişletiyordu); tek bağımsız değişkenli çağrılar değişmez.
+    assert!(
+        label.contains("formatBytes(Math.round(total * progress), total)"),
+        "birim sayaç boyunca son değerinki"
+    );
+    assert!(APP_JS.contains("function formatBytes(bytes, unitBytes = bytes)"));
 }
```

```bash
rtk cargo test --test ui_contract
```

Beklenen: `result_feedback_uses_the_button_state_machine` ve `clean_flows_report_item_and_byte_metrics` **başarısız** (`index.html animation: btnLabelIn 150ms var(--ease-smooth) both; font-feature-settings: "tnum"; } içermeli`, `birim sayaç boyunca son değerinki`); diğer 36 test geçer.

- [ ] **Adım 2: Tarayıcıda kırmızıyı gör** (önizleme sunucusu çalışırken; `ui/` hâlâ F3b hâlinde). Betiği `.playwright-mcp/v3c.js` olarak kaydet ve çalıştır (kendi sayfasında koşar; 5 öğe sayısı × 6 bayt değeri = 30 birleşimi üç bağlamda (kısa düğme, Hızlı Temizlik 1280 ve 800 px) her karede ölçer; yaklaşık 70 sn sürer):

`.playwright-mcp/v3c.js`:

```js
async (page) => {
  const BASE = 'http://127.0.0.1:8766'; // önizleme sunucusu, ör. http://127.0.0.1:8766
  const tab = await page.context().newPage(); // koyu tema/emulateMedia ortak sayfaya sızmasın
  const out = {};
  // Sayaç boyunca her karede düğme genişliği, ara etiket birimi ve komşu metnin yüksekliği: 5 öğe sayısı × 6 bayt değeri = 30 birleşim
  const sweep = (selector, neighborSelector) => tab.evaluate(async ({ selector, neighborSelector }) => {
    const nextFrame = () => new Promise((resolve) => requestAnimationFrame(resolve));
    const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
    const button = document.querySelector(selector);
    const neighbor = neighborSelector ? document.querySelector(neighborSelector) : null;
    const unitOf = (text) => (text.match(/(TB|GB|MB|KB|B) ✓$/) || [])[1] || null;
    const motion = window.MacCareUI.motion;
    // Simge yazı tipi önce yüklensin (gerçek uygulamada ilk sonuçtan çok önce yüklüdür)
    motion.buttonResult(button, true, { label: 'Tamamlandı ✓' });
    await document.fonts.ready;
    await sleep(150);
    motion.buttonReset(button);
    const itemCounts = [1, 2, 12, 47, 1234];
    const byteCounts = [900 * 1024, 40 * 1024 ** 2, 1.3 * 1024 ** 3, 2.9 * 1024 ** 3, 5 * 1024 ** 3, 1.2 * 1024 ** 4];
    let worstRange = 0;
    let worstCombo = null;
    let unitFlips = 0;
    let neighborChanges = 0;
    let combos = 0;
    for (const items of itemCounts) {
      for (const bytes of byteCounts) {
        combos += 1;
        const widths = [];
        const heights = [];
        const units = new Set();
        motion.buttonResult(button, true, { metrics: { items, bytes } });
        const t0 = performance.now();
        while (performance.now() - t0 < 580) {
          const label = button.querySelector('.maccare-btn-label').textContent;
          widths.push(button.offsetWidth);
          if (neighbor) heights.push(Math.round(neighbor.getBoundingClientRect().height));
          if (!label.startsWith('0 öğe')) units.add(unitOf(label)); // ilk kare "0 öğe · 0 B" birimsizdir
          await nextFrame();
        }
        const finalUnit = unitOf(button.querySelector('.maccare-btn-label').textContent);
        const range = Math.max(...widths) - Math.min(...widths);
        if (range > worstRange) { worstRange = range; worstCombo = { items, bytes: Math.round(bytes) }; }
        if (units.size !== 1 || !units.has(finalUnit)) unitFlips += 1;
        if (neighbor && new Set(heights).size > 1) neighborChanges += 1;
        motion.buttonReset(button);
        await sleep(30);
      }
    }
    return { combos, worstRange, worstCombo, unitFlips, neighborChanges };
  }, { selector, neighborSelector });
  try {
    await tab.setViewportSize({ width: 1280, height: 800 });
    await tab.goto(`${BASE}/ui/index.html?v=${Date.now()}#hizli-temizlik`, { waitUntil: 'load' });
    await tab.waitForTimeout(700);

    // Kısa etiketli sentetik düğme: genişlik yalnız son etikete göre bir kez büyür, sayaç boyunca oynamaz
    await tab.evaluate(() => {
      const short = document.createElement('button');
      short.id = 'v3cShort';
      short.type = 'button';
      short.className = 'px-3 py-2 rounded-xl border-2 border-[#2C3442]';
      short.textContent = 'Tara';
      short.style.cssText = 'display:inline-block; align-self:flex-start; width:auto'; // pane esnek sütunsa tam genişliğe uzamasın
      document.querySelector('.view-pane:not(.hidden)').appendChild(short);
    });
    out.short = await sweep('#v3cShort');

    // Gerçek kart: Hızlı Temizlik düğmesi ve yanındaki metin (satır sayısı sayaç boyunca değişmez), geniş ve dar pencerede
    out.card1280 = await sweep('#qcScanBtn', '[aria-label="Hızlı tarama"] > p');
    await tab.setViewportSize({ width: 800, height: 600 });
    await tab.goto(`${BASE}/ui/index.html?v=${Date.now()}#hizli-temizlik`, { waitUntil: 'load' });
    await tab.waitForTimeout(700);
    out.card800 = await sweep('#qcScanBtn', '[aria-label="Hızlı tarama"] > p');

    // Rakamlar eşit genişlikte mi (Space Grotesk "tnum"): "1111" ile "8888" aynı genişlikte olmalı
    out.digits = await tab.evaluate(() => {
      const host = document.createElement('button');
      host.type = 'button';
      host.style.cssText = 'position:absolute; visibility:hidden';
      document.body.appendChild(host);
      host.innerHTML = '<span class="maccare-btn-label">1111</span>';
      const one = host.querySelector('.maccare-btn-label').getBoundingClientRect().width;
      host.innerHTML = '<span class="maccare-btn-label">8888</span>';
      const eight = host.querySelector('.maccare-btn-label').getBoundingClientRect().width;
      host.remove();
      return { one: Math.round(one * 100) / 100, eight: Math.round(eight * 100) / 100 };
    });
  } finally {
    await tab.close();
  }

  const contexts = [out.short, out.card1280, out.card800];
  const checks = {
    countUpWidthSteady: contexts.every((c) => c.worstRange <= 1),
    countUpUnitPinned: contexts.every((c) => c.unitFlips === 0),
    neighborTextKeepsLines: out.card1280.neighborChanges === 0 && out.card800.neighborChanges === 0,
    labelDigitsAreTabular: Math.abs(out.digits.one - out.digits.eight) <= 0.5,
  };
  return { allPassed: Object.values(checks).every(Boolean), failed: Object.entries(checks).filter(([, ok]) => !ok).map(([name]) => name), checks, details: out };
}
```

Beklenen (düzeltmeden önce): `allPassed: false`, dört kontrolün hepsi `failed` listesinde. Tipik ayrıntı: `short` = `{ worstRange: 37, unitFlips: 16 }`, `card1280` = `{ worstRange: 28, unitFlips: 15, neighborChanges: 7 }`, `card800` = `{ worstRange: 27, unitFlips: 17 }`; `digits` = `{ one: 21.37, eight: 35.24 }`.

- [ ] **Adım 3: Düzeltmeyi uygula**

<!-- patch:F3c-impl -->
**Yama `F3c-impl`** — dosyalar: `ui/app.js`, `ui/index.html`. Kaydet: `.playwright-mcp/patches/F3c-impl.patch`

```diff
--- a/ui/app.js
+++ b/ui/app.js
@@ -241,10 +241,11 @@
     parts.idle?.querySelector('button:not([disabled])')?.focus();
   }

-  function formatBytes(bytes) {
+  // unitBytes: birimi bu değere göre seçer (sayaç ara değerleri son değerin birimini kullansın diye); varsayılan bytes'ın kendisi.
+  function formatBytes(bytes, unitBytes = bytes) {
     if (!bytes || bytes <= 0) return '0 B';
     const units = ['B', 'KB', 'MB', 'GB', 'TB'];
-    const i = Math.min(Math.floor(Math.log(bytes) / Math.log(1024)), units.length - 1);
+    const i = Math.min(Math.floor(Math.log(Math.max(bytes, unitBytes)) / Math.log(1024)), units.length - 1);
     if (i === 0) return `${Math.round(bytes)} B`;
     const value = (bytes / Math.pow(1024, i)).toLocaleString('tr-TR', { minimumFractionDigits: 1, maximumFractionDigits: 1 });
     return `${value} ${units[i]}`;
@@ -311,8 +312,8 @@
    * Tüm bildirimler eylemin bağlamına kenetlenir: satır içi uyarı bandı,
    * buton durum dönüşümü, damga efekti, kart uçuşu. Toast ÜRETİMEZ.
    * ======================================================================== */
-  // Sonuç yanıtı (düğme + bant) süreleri yalnız bu dört sabitten gelir (spec Faz 3); kart uçuşu, damga gibi
-  // diğer animasyonların süreleri kendi işlevlerinde kalır.
+  // showResultMotion yolunun (düğme + bant) süreleri yalnız bu dört sabitten gelir (spec Faz 3); doğrudan
+  // showInlineAlert çağıran bildirimler, kart uçuşu ve damga gibi animasyonlar kendi sürelerini taşır.
   const RESULT_HOLD_MS = 2400; // başarı sonrası düğmenin eski hâline dönme süresi
   const BAND_SUCCESS_MS = 4000; // başarı bandının kendiliğinden kapanması
   const BAND_ERROR_MS = 4500; // hata bandının kendiliğinden kapanması
@@ -663,6 +664,7 @@

     function metricsLabel(metrics, progress) {
       const items = Math.round((metrics.items || 0) * progress);
-      const size = formatBytes(Math.round((metrics.bytes || 0) * progress));
+      const total = metrics.bytes || 0;
+      const size = formatBytes(Math.round(total * progress), total); // birim sayaç boyunca son değerinki: etiket MB → GB geçişinde genişlemez
       return `${items.toLocaleString('tr-TR')} öğe · ${size} ✓`;
     }
--- a/ui/index.html
+++ b/ui/index.html
@@ -714,7 +714,8 @@
     button[data-state="success"]:disabled { opacity: 1; }
     /* Finder'da aç düğmesi başarı da gösterirse halka yayılımı kaybolmaz: iki animasyon birlikte çalışır */
     button[data-state="success"].animate-finder-launch { animation: btnFillSweep 450ms var(--ease-smooth), finderOutwardRipple 480ms var(--ease-spring); }
-    .maccare-btn-label { display: inline-block; animation: btnLabelIn 150ms var(--ease-smooth) both; }
+    /* "tnum": rakamlar eşit genişlikte; sayaç ara etiketi (aynı birim, en çok aynı rakam sayısı) son etiketten geniş olamaz */
+    .maccare-btn-label { display: inline-block; animation: btnLabelIn 150ms var(--ease-smooth) both; font-feature-settings: "tnum"; }
   </style>
 </head>
 <body class="bg-[#FFF8EC] font-body-md text-body-md text-on-surface antialiased min-h-screen">
```

Bütünlük — uygulamadan sonra `shasum -a 256 ui/app.js ui/index.html tests/ui_contract.rs` şunu vermeli:

```text
e50c52f5fef84903b13690eb7d87d64ad920d416c47384afc06fb59ecb0b99a0  ui/app.js
941d73131f8c5dd061b4994405f119acc0d965634718f4490c9a24af5e39711e  ui/index.html
59e836e287fc6a2ad153d357912695728d0ec3f38a85d174fc17c8b34bbc58f7  tests/ui_contract.rs
```

- [ ] **Adım 4: Yeşili gör**

```bash
rtk cargo test --test ui_contract
node --check ui/app.js
```

Beklenen: ui_contract 38 test geçer.

- [ ] **Adım 5: Tarayıcıda yeşil:** `.playwright-mcp/v3c.js` dosyasını yeniden çalıştır. Beklenen: `allPassed: true` (her bağlamda `worstRange: 0`, `unitFlips: 0`, `neighborChanges: 0`; `digits` eşit). Ardından `.playwright-mcp/v3b.js` (art arda en az üç koşuda yeşil) ve (gerileme yok) `.playwright-mcp/v3.js`, `.playwright-mcp/v2b.js`, `.playwright-mcp/v2.js`, `.playwright-mcp/v1.js`, `.playwright-mcp/v1b.js`, `.playwright-mcp/v1c.js` hâlâ `allPassed: true` vermeli.

- [ ] **Adım 6: Kapılar** — Bölüm 0.3. Beklenen toplam: `600 passed (29 suites)` (test sayısı değişmedi). Tailwind yeniden derlemesi F3b ile bayt bayt aynıdır.

- [ ] **Adım 7: Commit**

```bash
/usr/bin/git add tests/ui_contract.rs ui/app.js ui/index.html
/usr/bin/git commit -m "fix(ui): keep the result counter in one byte unit and use equal-width digits so the button never grows while counting" -m "Co-Authored-By: Claude Sonnet 5.5 <noreply@anthropic.com>"
```

- [ ] **Adım 8: Belge düzeltmeleri** (sayaç birimi ve rakam genişliği; İstatistik yenileme cümlesi; `flex-basis` ölçümü; envanterde `quickScanBtn` / `qcScanBtn` koşulu):

<!-- patch:F3c-docs -->
**Yama `F3c-docs`** — dosyalar: `notes/motion/motion-system.md`, `notes/motion/button-feedback-inventory.md`. Kaydet: `.playwright-mcp/patches/F3c-docs.patch`

```diff
--- a/notes/motion/motion-system.md
+++ b/notes/motion/motion-system.md
@@ -1201,12 +1201,12 @@

 ### 7.3 Sonuç yanıtı (§2 #12)

-- `MacCareMotion.buttonResult(button, ok, { label, metrics })`: başarıda `data-state="success"` verilir, `aria-busy` kalkar; mint dolgu soldan süpürür (`btnFillSweep`, 450 ms), etiket `btnLabelIn` (150 ms) ile değişir. `metrics = { items, bytes }` varsa etiket `N öğe · X ✓` olur ve sayaç `COUNT_UP_MS` (520 ms, easeOutExpo) boyunca yukarı sayar; yoksa `label` (varsayılan "Tamamlandı ✓"). Sayaç başlamadan düğme son etiketle ölçülüp `min-width`'e kilitlenir (sayaç boyunca genişlik oynamaz) ve ilerleme `Math.max(0, …)` ile eksiye düşmez (rAF zaman damgası sayacın başlangıcından önce gelebilir). `RESULT_HOLD_MS` (2400 ms) sonra düğme özgün içeriğine birebir döner. Hatada başarı **gösterilmez**: düğme boşta durumuna döner; sarsıntı ve uyarı bandı `applyOperationMotion('error', …)` ile gelir.
+- `MacCareMotion.buttonResult(button, ok, { label, metrics })`: başarıda `data-state="success"` verilir, `aria-busy` kalkar; mint dolgu soldan süpürür (`btnFillSweep`, 450 ms), etiket `btnLabelIn` (150 ms) ile değişir. `metrics = { items, bytes }` varsa etiket `N öğe · X ✓` olur ve sayaç `COUNT_UP_MS` (520 ms, easeOutExpo) boyunca yukarı sayar; yoksa `label` (varsayılan "Tamamlandı ✓"). Sayaç başlamadan düğme son etiketle ölçülüp `min-width`'e kilitlenir (sayaç boyunca genişlik oynamaz) ve ilerleme `Math.max(0, …)` ile eksiye düşmez (rAF zaman damgası sayacın başlangıcından önce gelebilir). Ara etiketler son değerin birimini kullanır (`formatBytes(bytes, unitBytes)`: "1.012,7 MB" → "1,1 GB" geçişi düğmeyi 11–33 px genişletiyordu) ve etiket rakamları eşit genişliktedir (`font-feature-settings: "tnum"`; Space Grotesk'te "1111" ≈ 21 px, "8888" ≈ 35 px idi); böylece hiçbir ara etiket kilitli genişliği aşmaz. `RESULT_HOLD_MS` (2400 ms) sonra düğme özgün içeriğine birebir döner. Hatada başarı **gösterilmez**: düğme boşta durumuna döner; sarsıntı ve uyarı bandı `applyOperationMotion('error', …)` ile gelir.
 - Sonuç gösterilirken gelen geç bir `setButtonBusy(btn, false)` sonucu bozmaz (`data-state="success"` korunur).
 - `showResultMotion(triggerButton, ok, message, opts = {})`: dördüncü parametre isteğe bağlıdır ve geriye dönük uyumludur; metrik taşıyan temizleme akışları (Genel Bakış, Hızlı Temizlik, Tarayıcı, Çift Dosyalar, Fotoğraflar, Uygulamalar, Disk Haritası) `{ metrics: { items, bytes } }` geçer. Bant `role` değeri başarıda `status`, hatada `alert`'tir (mevcut davranış).
 - Süre sabitleri `MacCareMotion` tepesinde tek yerde: `RESULT_HOLD_MS`, `BAND_SUCCESS_MS` (4000), `BAND_ERROR_MS` (4500), `COUNT_UP_MS`.
 - Eski `btn-status-success` / `buttonSuccessPop` kaldırıldı; `motionClean` düğme kısmını `buttonResult`'a devreder; kart uçuşu 620 ms sürer: `animationend` yalnız kartın kendisinden (`event.target === card`) kabul edilir, içteki düğmenin başarı animasyonları kabarıp uçuşu kesmez (Uygulamalar satırı gibi düğmeyi içeren kartlarda uçuş ≈ 150 ms'de bitiyordu).
-- Envanter: `notes/motion/button-feedback-inventory.md` — tüm tıklama işleyicileri için süre sınıfı ve geri bildirim kararı. Elle yazılmış döndürücü kalmadı: Çöp Sepeti ölçme/açma, Sistem İzleme yenileme ve Ayarlar kaydetme de `setButtonBusy` + `buttonResult` üzerinden geçer (F3b); İstatistik yenileme düğmenin kendi ikonunu döndürür, içerik değişmez. Sonuç (sayaç + bant) tıklanan düğme yeniden çizilir/kaybolursa kalıcı bir komşu düğmede gösterilir; hangisi olduğu envanterin son sütunundadır.
-- Satır içi bant, yatay (flex satırı) kartta bile kendi satırında açılır: dört yatay tarama kartı (Hızlı Temizlik, Tarayıcı, Uygulama, Başlangıç) `flex-wrap` taşır ve metin bloğu `flex-1 min-w-0` alır; metin ile düğme aynı satırda kalır, bant (`width: 100%`) alt satıra iner. Genel bir `flex-wrap` kuralı yoktur: tetikleyici düğmeyi yerinden sıçratıyor ve `max-height` taşıyan sütun kartını (Disk Haritası liste bölümü) iki sütuna bölüyordu; bandın `flex-basis: 100%` bildirimi de kalktı (sütun kartlarında yükseklik sayılıp bandı 350 px'e uzatıyordu). (Önceden vardı: Hızlı Temizlik kartında 800 px genişlikte bant 108 × 140 px dikey şeride sıkışıyor, mesaj harf harfe bölünüyordu; Faz 3 görsel kontrolünde bulundu, düzeltme F3b'de tamamlandı. `v3b` 20 bağlama noktasında 4 pencere genişliğinde bant açılınca öğelerin yerinden oynamadığını ölçer.)
+- Envanter: `notes/motion/button-feedback-inventory.md` — tüm tıklama işleyicileri için süre sınıfı ve geri bildirim kararı. Elle yazılmış döndürücü kalmadı: Çöp Sepeti ölçme/açma, Sistem İzleme yenileme ve Ayarlar kaydetme de `setButtonBusy` + `buttonResult` üzerinden geçer (F3b); İstatistik yenileme düğmenin kendisini döndürür (`animate-spin`, önceden vardı); sonuçta `buttonResult` etiketi "Tamamlandı ✓" yapar. Sonuç (sayaç + bant) tıklanan düğme yeniden çizilir/kaybolursa kalıcı bir komşu düğmede gösterilir; hangisi olduğu envanterin son sütunundadır.
+- Satır içi bant, yatay (flex satırı) kartta bile kendi satırında açılır: dört yatay tarama kartı (Hızlı Temizlik, Tarayıcı, Uygulama, Başlangıç) `flex-wrap` taşır ve metin bloğu `flex-1 min-w-0` alır; metin ile düğme aynı satırda kalır, bant (`width: 100%`) alt satıra iner. Genel bir `flex-wrap` kuralı yoktur: tetikleyici düğmeyi yerinden sıçratıyor ve `max-height` taşıyan sütun kartını (Disk Haritası liste bölümü) iki sütuna bölüyordu; bandın `flex-basis: 100%` bildirimi de kalktı (sütun kartlarında yükseklik sayılıp bandı uzatıyordu: animasyonlu bantta 140 px (`inlineAlertDrop`'un `max-height` sınırı), hareketi azaltta 350 px). (Önceden vardı: Hızlı Temizlik kartında 800 px genişlikte bant 108 × 140 px dikey şeride sıkışıyor, mesaj harf harfe bölünüyordu; Faz 3 görsel kontrolünde bulundu, düzeltme F3b'de tamamlandı. `v3b` 20 bağlama noktasında 4 pencere genişliğinde bant açılınca öğelerin yerinden oynamadığını ölçer.)
 - Koyu tema: `html.dark .text-on-surface`, `.text-primary` gibi yardımcılar `!important` metin rengi verir; başarı yazısı mint dolguda okunsun diye `html.dark button[data-state="success"]` kuralı `color: #141C29 !important` taşır (`v3b` her düğmede kontrastı ölçer, ≥ 4,5:1).
 - Finder'da aç düğmesi başarı da gösterirse (`button[data-state="success"].animate-finder-launch`) dolgu süpürmesi ve halka yayılımı birlikte çalışır.
--- a/notes/motion/button-feedback-inventory.md
+++ b/notes/motion/button-feedback-inventory.md
@@ -10,8 +10,8 @@

 | Düğme | Ekran | Süre | Geri bildirim | Sonuç (sayaç + bant) |
 |---|---|---|---|---|
-| `cleanBtn` | Genel Bakış | uzun | var | `cleanBtn`; seçilenlerin hepsi temizlendiyse `quickScanBtn` |
-| `qcCleanBtn` | Hızlı Temizlik | uzun | var | `qcCleanBtn`; kartların hepsi temizlendiyse `qcScanBtn` |
+| `cleanBtn` | Genel Bakış | uzun | var | `cleanBtn`; hiç satır kalmadıysa `quickScanBtn` |
+| `qcCleanBtn` | Hızlı Temizlik | uzun | var | `qcCleanBtn`; hiç kart kalmadıysa `qcScanBtn` |
 | `browserCleanBtn` | Tarayıcı Temizliği | uzun | var | `browserCleanBtn` |
 | `dupCleanBtn` | Çift Dosyalar | uzun | var | `dupScanBtn` (ekran boş duruma döner) |
 | `photosCleanBtn` | Fotoğraflar | uzun | var | `photosScanBtn` (ekran boş duruma döner) |
```

```bash
/usr/bin/git add notes/motion/motion-system.md notes/motion/button-feedback-inventory.md
/usr/bin/git commit -m "docs(motion): record the counter unit fix" -m "Co-Authored-By: Claude Sonnet 5.5 <noreply@anthropic.com>"
```

### G2 — Faz 3 sonu: kullanıcıya rapor

Raporda: Faz 1–3 özeti (ölçülen geçiş süreleri, düğme durumları, sonuç yanıtı), `v1`, `v1b`, `v1c`, `v2`, `v2b`, `v3`, `v3b`, `v3c` çıktıları (`allPassed`), Faz 2 odak halkası görüntüleri, spec sapmaları (çıkış 50 ms / giriş 200 ms; "Çalışıyor" durumu CSS halkası yerine `setButtonBusy` içerik değişimi; etiket çıkışı yok; hareketi azalt kuralı; bant yerleşimi genel kural yerine kart işaretlemesiyle), elle yazılmış dört düğmenin durum makinesine alınması (envanterde Faz 6 adayı kalmadı), Faz 3 incelemelerinin bulduğu kusurlar ve F3b düzeltmeleri. **Kullanıcı "devam" demeden Faz 4'e geçme.**

---

## Faz 4 — Disk Haritası SVG görselliği

**Kabul:** treemap `<svg role="listbox">` (canvas yok), tek Tab durağı + ok tuşlarıyla karolar gezilir, her karonun `aria-label`'ı ad + boyut + yüzde (+ "korunan konum"), çizim < 16 ms, sprite (12 sembol) ve iki yeni çizim kullanılıyor, tarama animasyonu SVG, hareketi azalt açıkken giriş kademesi ve tarama döngüsü yok; Node testleri `cargo test` içinden koşuyor.

### Task 4.1: Node birim testleri (önce kırmızı)

**Dosyalar:** Oluştur: `tests/js/diskmap_logic.test.mjs`, `tests/ui_logic.rs`

- [ ] **Adım 1: Yamayı uygula** (`squarify` ve `layoutCells` için 11 test; Rust sarmalayıcı `node --test` çalıştırır, Node yoksa kırmızıdır)

<!-- patch:F4-nodetests -->
**Yama `F4-nodetests`** — dosyalar: `tests/js/diskmap_logic.test.mjs`, `tests/ui_logic.rs`. Kaydet: `.playwright-mcp/patches/F4-nodetests.patch`

```diff
--- /dev/null
+++ b/tests/js/diskmap_logic.test.mjs
@@ -0,0 +1,111 @@
+// Disk Haritası saf mantığı (ui/diskmap-logic.js) — Node yerleşik test koşucusu.
+import test from 'node:test';
+import assert from 'node:assert/strict';
+import { createRequire } from 'node:module';
+
+const require = createRequire(import.meta.url);
+const { squarify, layoutCells } = require('../../ui/diskmap-logic.js');
+
+const area = (c) => c.w * c.h;
+const EPS = 1e-6;
+const overlap = (a, b) => {
+  const w = Math.min(a.x + a.w, b.x + b.w) - Math.max(a.x, b.x);
+  const h = Math.min(a.y + a.h, b.y + b.h) - Math.max(a.y, b.y);
+  return w > EPS && h > EPS ? w * h : 0;
+};
+
+/* ---------------------------------------------------------------- squarify */
+test('squarify: boş girdi boş çıktı verir', () => {
+  assert.deepEqual(squarify([], { x: 0, y: 0, w: 100, h: 50 }), []);
+});
+
+test('squarify: sıfır alanlı dikdörtgen boş çıktı verir', () => {
+  assert.deepEqual(squarify([{ value: 5 }], { x: 0, y: 0, w: 0, h: 50 }), []);
+});
+
+test('squarify: tek öğe tüm alanı kaplar', () => {
+  const item = { value: 7 };
+  const cells = squarify([item], { x: 10, y: 20, w: 100, h: 50 });
+  assert.equal(cells.length, 1);
+  assert.equal(cells[0].item, item);
+  assert.deepEqual([cells[0].x, cells[0].y, cells[0].w, cells[0].h], [10, 20, 100, 50]);
+});
+
+test('squarify: sıfır ve negatif değerli öğeler atlanır', () => {
+  const cells = squarify([{ value: 4 }, { value: 0 }, { value: -3 }, { value: 4 }], { x: 0, y: 0, w: 80, h: 40 });
+  assert.equal(cells.length, 2);
+});
+
+test('squarify: alanlar toplamı dikdörtgen alanına eşit, hücreler içeride ve çakışmaz', () => {
+  const rect = { x: 5, y: 7, w: 600, h: 400 };
+  const items = [6, 6, 4, 3, 2, 2, 1].map((value) => ({ value }));
+  const cells = squarify(items, rect);
+  assert.equal(cells.length, items.length);
+  const total = cells.reduce((s, c) => s + area(c), 0);
+  assert.ok(Math.abs(total - rect.w * rect.h) < 1e-3, `toplam alan ${total}`);
+  cells.forEach((c) => {
+    assert.ok(c.x >= rect.x - EPS && c.y >= rect.y - EPS, 'sol/üst taşma');
+    assert.ok(c.x + c.w <= rect.x + rect.w + EPS && c.y + c.h <= rect.y + rect.h + EPS, 'sağ/alt taşma');
+  });
+  for (let i = 0; i < cells.length; i += 1) {
+    for (let j = i + 1; j < cells.length; j += 1) assert.equal(overlap(cells[i], cells[j]), 0, `${i}/${j} çakışıyor`);
+  }
+});
+
+test('squarify: hücre alanı değerle orantılıdır', () => {
+  const rect = { x: 0, y: 0, w: 300, h: 200 };
+  const cells = squarify([{ value: 30 }, { value: 10 }], rect);
+  const big = cells.find((c) => c.item.value === 30);
+  const small = cells.find((c) => c.item.value === 10);
+  assert.ok(Math.abs(area(big) / area(small) - 3) < 1e-6);
+});
+
+test('squarify: aynı girdi aynı çıktıyı verir (deterministik)', () => {
+  const rect = { x: 0, y: 0, w: 500, h: 300 };
+  const make = () => [9, 7, 5, 3, 1].map((value) => ({ value }));
+  assert.deepEqual(
+    squarify(make(), rect).map((c) => [c.item.value, c.x, c.y, c.w, c.h]),
+    squarify(make(), rect).map((c) => [c.item.value, c.x, c.y, c.w, c.h]),
+  );
+});
+
+/* -------------------------------------------------------------- layoutCells */
+const file = (name, allocated) => ({ name, kind: 'file', allocated, logical: allocated, protected: false, children: [] });
+const dir = (name, children) => ({
+  name, kind: 'dir', allocated: children.reduce((s, c) => s + c.allocated, 0), logical: 0, protected: false, children,
+});
+
+test('layoutCells: her çocuk için bir hücre ve doğru indeks üretir', () => {
+  const children = [dir('A', [file('a1', 5)]), file('b', 3), file('c', 2)];
+  const cells = layoutCells(children, { x: 0, y: 0, w: 400, h: 300 });
+  assert.deepEqual(cells.map((c) => c.index).sort(), [0, 1, 2]);
+});
+
+test('layoutCells: tahsisi sıfır olan çocuk hücre almaz', () => {
+  const cells = layoutCells([file('a', 4), file('boş', 0)], { x: 0, y: 0, w: 100, h: 100 });
+  assert.deepEqual(cells.map((c) => c.index), [0]);
+});
+
+test('layoutCells: iç hücre yalnız yeterince büyük dizinlerde üretilir', () => {
+  const big = dir('Büyük', [file('x', 6), file('y', 4)]);
+  const bigCells = layoutCells([big], { x: 0, y: 0, w: 400, h: 300 });
+  assert.equal(bigCells[0].inner.length, 2);
+  const smallCells = layoutCells([big], { x: 0, y: 0, w: 80, h: 300 });
+  assert.equal(smallCells[0].inner.length, 0, 'dar hücrede iç hücre yok');
+  const flatCells = layoutCells([file('f', 5)], { x: 0, y: 0, w: 400, h: 300 });
+  assert.equal(flatCells[0].inner.length, 0, 'dosyada iç hücre yok');
+});
+
+test('layoutCells: iç hücre sayısı innerMax ile sınırlanır ve üst hücrenin içinde kalır', () => {
+  const grands = Array.from({ length: 40 }, (_, i) => file(`g${i}`, 100 - i));
+  const parent = dir('P', grands);
+  const [cell] = layoutCells([parent], { x: 0, y: 0, w: 500, h: 400 });
+  assert.equal(cell.inner.length, 24);
+  cell.inner.forEach((g) => {
+    assert.ok(g.index >= 0 && g.index < 24);
+    assert.ok(g.x >= cell.x - EPS && g.y >= cell.y - EPS);
+    assert.ok(g.x + g.w <= cell.x + cell.w + EPS && g.y + g.h <= cell.y + cell.h + EPS);
+  });
+  const capped = layoutCells([parent], { x: 0, y: 0, w: 500, h: 400 }, { innerMax: 5 });
+  assert.equal(capped[0].inner.length, 5);
+});
--- /dev/null
+++ b/tests/ui_logic.rs
@@ -0,0 +1,36 @@
+//! Saf mantık JavaScript birim testleri (`ui/diskmap-logic.js`): Node'un yerleşik
+//! test koşucusuyla çalışır. Node yoksa test KIRMIZI olur; sessiz atlama yoktur.
+
+use std::path::PathBuf;
+use std::process::Command;
+
+fn js_test_files() -> Vec<PathBuf> {
+    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/js");
+    let mut files: Vec<PathBuf> = std::fs::read_dir(&dir)
+        .unwrap_or_else(|error| panic!("{} okunamadı: {error}", dir.display()))
+        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
+        .filter(|path| path.extension().is_some_and(|extension| extension == "mjs"))
+        .collect();
+    files.sort();
+    files
+}
+
+#[test]
+fn diskmap_logic_js_unit_tests_pass() {
+    let files = js_test_files();
+    assert!(!files.is_empty(), "tests/js/*.mjs bulunamadı");
+    let output = Command::new("node")
+        .arg("--test")
+        .args(&files)
+        .current_dir(env!("CARGO_MANIFEST_DIR"))
+        .output()
+        .expect(
+            "Node.js gerekli: `node --test` başlatılamadı (UI mantık testleri sessizce atlanmaz)",
+        );
+    assert!(
+        output.status.success(),
+        "Node testleri başarısız:\n--- stdout ---\n{}\n--- stderr ---\n{}",
+        String::from_utf8_lossy(&output.stdout),
+        String::from_utf8_lossy(&output.stderr)
+    );
+}
```

- [ ] **Adım 2: Kırmızıyı gör**

```bash
rtk cargo test --test ui_logic
```

Beklenen: `diskmap_logic_js_unit_tests_pass` başarısız; çıktıda `Cannot find module '../../ui/diskmap-logic.js'`.

### Task 4.2: Saf mantık modülü (yerleşim)

**Dosyalar:** Oluştur: `ui/diskmap-logic.js` (`squarify`, `keyOf`, `layoutCells`; tarayıcıda `window.MacCareDiskMapLogic`, Node'da `module.exports`)

- [ ] **Adım 1: Yamayı uygula**

<!-- patch:F4-logic -->
**Yama `F4-logic`** — dosyalar: `ui/diskmap-logic.js`. Kaydet: `.playwright-mcp/patches/F4-logic.patch`

```diff
--- /dev/null
+++ b/ui/diskmap-logic.js
@@ -0,0 +1,126 @@
+/**
+ * MacCare Disk Haritası — saf mantık (DOM'suz).
+ * Tarayıcıda `window.MacCareDiskMapLogic`, Node'da `module.exports` olarak açılır;
+ * `tests/js/diskmap_logic.test.mjs` bunu `node --test` ile çalıştırır.
+ * CSP `script-src 'self'`: ayrı dosya, satır içi betik yok.
+ */
+(function (root, factory) {
+  const api = factory();
+  if (typeof module === 'object' && module && module.exports) module.exports = api;
+  if (root) root.MacCareDiskMapLogic = api;
+})(typeof window !== 'undefined' ? window : null, function () {
+  'use strict';
+
+  const INSET = 4;
+  const INNER_HEADER = 16;
+  const INNER_MAX = 24;
+  const INNER_MIN_W = 90;
+  const INNER_MIN_H = 60;
+
+  /* ----------------------------------------------------------------------
+   * Squarified treemap (Bruls, Huizing, van Wijk). items: [{value, ...}]
+   * ---------------------------------------------------------------------- */
+  function squarify(items, rect) {
+    const total = items.reduce((sum, item) => sum + (item.value > 0 ? item.value : 0), 0);
+    const out = [];
+    if (!total || rect.w <= 0 || rect.h <= 0) return out;
+    const scale = (rect.w * rect.h) / total;
+    let rest = items.filter((item) => item.value > 0).map((item) => ({ item, area: item.value * scale }));
+    let x = rect.x;
+    let y = rect.y;
+    let w = rect.w;
+    let h = rect.h;
+    let row = [];
+    const worst = (candidates, length) => {
+      const sum = candidates.reduce((acc, r) => acc + r.area, 0);
+      if (!sum || !length) return Infinity;
+      let max = 0;
+      candidates.forEach((r) => {
+        const ratio = Math.max((length * length * r.area) / (sum * sum), (sum * sum) / (length * length * r.area));
+        if (ratio > max) max = ratio;
+      });
+      return max;
+    };
+    const layoutRow = () => {
+      const sum = row.reduce((acc, r) => acc + r.area, 0);
+      if (!sum) { row = []; return; }
+      if (w >= h) {
+        const rowW = sum / h;
+        let yy = y;
+        row.forEach((r) => {
+          const rh = r.area / rowW;
+          out.push({ item: r.item, x, y: yy, w: rowW, h: rh });
+          yy += rh;
+        });
+        x += rowW;
+        w -= rowW;
+      } else {
+        const rowH = sum / w;
+        let xx = x;
+        row.forEach((r) => {
+          const rw = r.area / rowH;
+          out.push({ item: r.item, x: xx, y, w: rw, h: rowH });
+          xx += rw;
+        });
+        y += rowH;
+        h -= rowH;
+      }
+      row = [];
+    };
+    while (rest.length || row.length) {
+      if (rest.length) {
+        const length = Math.min(w, h);
+        const next = rest[0];
+        if (!row.length || worst(row.concat(next), length) <= worst(row, length)) {
+          row.push(next);
+          rest = rest.slice(1);
+          continue;
+        }
+      }
+      layoutRow();
+    }
+    return out;
+  }
+
+  function keyOf(segments) {
+    return segments.join('/');
+  }
+
+  /**
+   * Dış + iç hücre yerleşimi. children: DiskNodeDto[]; rect: {x,y,w,h}.
+   * Dönen: [{ index, x, y, w, h, inner: [{ index, x, y, w, h }] }]
+   * `index`, `children` içindeki konumdur; `inner[].index` ilgili dizinin `children`'ındaki konumdur.
+   * İç hücre yalnız yeterince büyük dizinlerde ve en çok `innerMax` çocuk için üretilir.
+   */
+  function layoutCells(children, rect, opts) {
+    const o = Object.assign(
+      { inset: INSET, innerHeader: INNER_HEADER, innerMax: INNER_MAX, innerMinW: INNER_MIN_W, innerMinH: INNER_MIN_H },
+      opts || {},
+    );
+    const items = (children || []).map((child, index) => ({ value: child.allocated, index }));
+    return squarify(items, rect).map((cell) => {
+      const child = children[cell.item.index];
+      const out = { index: cell.item.index, x: cell.x, y: cell.y, w: cell.w, h: cell.h, inner: [] };
+      if (child.kind === 'dir' && Array.isArray(child.children) && child.children.length
+        && cell.w > o.innerMinW && cell.h > o.innerMinH) {
+        const box = {
+          x: cell.x + o.inset,
+          y: cell.y + o.innerHeader + o.inset,
+          w: cell.w - o.inset * 2,
+          h: cell.h - o.innerHeader - o.inset * 2,
+        };
+        const grands = child.children
+          .slice(0, o.innerMax)
+          .map((grand, index) => ({ value: grand.allocated, index }));
+        out.inner = squarify(grands, box).map((g) => ({ index: g.item.index, x: g.x, y: g.y, w: g.w, h: g.h }));
+      }
+      return out;
+    });
+  }
+
+  return {
+    squarify,
+    keyOf,
+    layoutCells,
+  };
+});
```

Bütünlük — uygulamadan sonra `shasum -a 256 ui/diskmap-logic.js tests/js/diskmap_logic.test.mjs tests/ui_logic.rs` şunu vermeli:

```text
0242cf0cb663c15fc815d7dd5dd7d44186e6d31ad2a1409ea05b9b81d0d1737f  ui/diskmap-logic.js
b59fab9978b43e0b2637799be5a994bfb0a9804ca6b4023644456af312311e92  tests/js/diskmap_logic.test.mjs
00f2328eec0af1ae73c627a1d74b11a1d94366e1985051224a0dc9902bc30fe1  tests/ui_logic.rs
```

- [ ] **Adım 2: Yeşili gör**

```bash
node --test tests/js/diskmap_logic.test.mjs
rtk cargo test --test ui_logic
node --check ui/diskmap-logic.js
```

Beklenen: `ℹ tests 11`, `ℹ pass 11`, `ℹ fail 0`; `ui_logic` testi geçer.

- [ ] **Adım 3: Commit**

```bash
/usr/bin/git add ui/diskmap-logic.js tests/js/diskmap_logic.test.mjs tests/ui_logic.rs
/usr/bin/git commit -m "feat(ui): extract disk map layout into a pure logic module with node tests" -m "Co-Authored-By: Claude Sonnet 5.5 <noreply@anthropic.com>"
```

### Task 4.3: Sözleşme testleri (önce kırmızı)

**Dosyalar:** Değiştir: `tests/ui_contract.rs` (script sayısı 2 → 3 ve sırası, `dmCanvas` → `dmTreemap`, yeni SVG/sprite/varlık/Tailwind testleri)

- [ ] **Adım 1: Yamayı uygula**

<!-- patch:F4-tests -->
**Yama `F4-tests`** — dosyalar: `tests/ui_contract.rs`. Kaydet: `.playwright-mcp/patches/F4-tests.patch`

```diff
--- a/tests/ui_contract.rs
+++ b/tests/ui_contract.rs
@@ -6,6 +6,8 @@

 const APP_JS: &str = include_str!("../ui/app.js");
 const DISKMAP_JS: &str = include_str!("../ui/diskmap.js");
+const DISKMAP_LOGIC_JS: &str = include_str!("../ui/diskmap-logic.js");
+const TAILWIND_CSS: &str = include_str!("../ui/assets/vendor/tailwind.css");
 const MAIN_RS: &str = include_str!("../src/main.rs");
 const INDEX_HTML: &str = include_str!("../ui/index.html");
 const TAURI_CONF: &str = include_str!("../tauri.conf.json");
@@ -861,11 +863,12 @@
     // Satır içi betik ve olay işleyici özniteliği olmadan CSP sıkı kalabilir.
     assert_eq!(
         INDEX_HTML.matches("<script").count(),
-        2,
-        "app.js + diskmap.js"
+        3,
+        "app.js + diskmap-logic.js + diskmap.js"
     );
-    assert_eq!(INDEX_HTML.matches("<script src=").count(), 2);
+    assert_eq!(INDEX_HTML.matches("<script src=").count(), 3);
     assert!(INDEX_HTML.contains("<script src=\"app.js\"></script>"));
+    assert!(INDEX_HTML.contains("<script src=\"diskmap-logic.js\"></script>"));
     assert!(INDEX_HTML.contains("<script src=\"diskmap.js\"></script>"));
     for handler in ["onclick=", "onerror=", "onload=", "onchange=", "oninput="] {
         assert!(
@@ -1093,7 +1096,7 @@
     let results = element_with_attr(pane, "data-scan-results");
     for id in [
         "dmBreadcrumb",
-        "dmCanvas",
+        "dmTreemap",
         "dmList",
         "dmTabs",
         "dmStickyBar",
@@ -1557,4 +1560,111 @@
         "birim sayaç boyunca son değerinki"
     );
     assert!(APP_JS.contains("function formatBytes(bytes, unitBytes = bytes)"));
+}
+
+/// Faz 4: Disk Haritası treemap'i erişilebilir bir SVG'dir (canvas yok): listbox + option
+/// karoları, sprite ikonları, varlıklar, DOM'suz saf mantık modülü, doğru yükleme sırası.
+#[test]
+fn disk_map_treemap_is_an_accessible_svg() {
+    let pane = pane_body(INDEX_HTML, "view-disk-haritasi");
+    assert!(!pane.contains("<canvas"), "Disk Haritası canvas kullanmaz");
+    assert!(!DISKMAP_JS.contains("getContext('2d')"));
+    let tree = opening_tag(INDEX_HTML, "dmTreemap");
+    assert!(tree.starts_with("<svg"), "treemap SVG olmalı: {tree}");
+    for attr in [
+        "role=\"listbox\"",
+        "aria-multiselectable=\"true\"",
+        "aria-label=",
+    ] {
+        assert!(tree.contains(attr), "treemap {attr} taşımalı: {tree}");
+    }
+    for needle in [
+        "role=\"option\"",
+        "aria-selected=",
+        "tabindex=\"${focusable ? 0 : -1}\"",
+        "function setRoving(",
+        "performance.mark('dm-render-start')",
+        "child.kind === 'folded' ? 'özet satırı'",
+    ] {
+        assert!(DISKMAP_JS.contains(needle), "diskmap.js {needle} içermeli");
+    }
+    for key in [
+        "ArrowRight",
+        "ArrowLeft",
+        "ArrowUp",
+        "ArrowDown",
+        "Home",
+        "End",
+        "Enter",
+    ] {
+        assert!(DISKMAP_JS.contains(&format!("'{key}'")), "klavye: {key}");
+    }
+    for id in [
+        "dir", "image", "video", "audio", "document", "archive", "code", "package", "other",
+        "folded", "lock", "check",
+    ] {
+        assert!(
+            INDEX_HTML.contains(&format!("<symbol id=\"dm-i-{id}\"")),
+            "sprite dm-i-{id} eksik"
+        );
+    }
+    for asset in [
+        "assets/icons/disk_map.svg",
+        "assets/illustrations/disk_map_empty.svg",
+    ] {
+        assert!(INDEX_HTML.contains(asset), "index.html {asset} kullanmalı");
+        let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
+            .join("ui")
+            .join(asset);
+        assert!(file.is_file(), "eksik varlık: {}", file.display());
+    }
+    let app = INDEX_HTML
+        .find("<script src=\"app.js\">")
+        .expect("app.js betiği");
+    let logic = INDEX_HTML
+        .find("<script src=\"diskmap-logic.js\">")
+        .expect("diskmap-logic.js betiği");
+    let disk = INDEX_HTML
+        .find("<script src=\"diskmap.js\">")
+        .expect("diskmap.js betiği");
+    assert!(
+        app < logic && logic < disk,
+        "yükleme sırası: app.js, diskmap-logic.js, diskmap.js"
+    );
+    for forbidden in [
+        "document.",
+        "getElementById",
+        "innerHTML",
+        "addEventListener",
+    ] {
+        assert!(
+            !DISKMAP_LOGIC_JS.contains(forbidden),
+            "diskmap-logic.js DOM'a dokunmamalı: {forbidden}"
+        );
+    }
+    assert!(
+        DISKMAP_LOGIC_JS.contains("module.exports"),
+        "Node testleri modülü yükler"
+    );
+    for needle in [
+        ".dm-tile {",
+        "#dmTreemap.enter .dm-tile",
+        ".dm-tile:focus-visible .dm-tile-bg",
+        "body.reduce-motion .dm-scan rect { animation: none !important; }",
+    ] {
+        assert!(INDEX_HTML.contains(needle), "index.html {needle} içermeli");
+    }
 }
+
+/// Faz 4: yeni işaretlemenin kullandığı Tailwind sınıfları derlenmiş CSS'te bulunur
+/// (statik derleme: ui/tw.config.js içindeki komutla yeniden derle).
+#[test]
+fn compiled_tailwind_covers_disk_map_markup() {
+    for rule in [
+        ".h-auto{height:auto}",
+        ".h-6{height:1.5rem}",
+        ".w-6{width:1.5rem}",
+    ] {
+        assert!(TAILWIND_CSS.contains(rule), "tailwind.css {rule} içermeli");
+    }
+}
```

- [ ] **Adım 2: Kırmızıyı gör**

```bash
rtk cargo test --test ui_contract
```

Beklenen: 4 test başarısız — `compiled_tailwind_covers_disk_map_markup`, `csp_script_src_forbids_inline_scripts`, `disk_map_treemap_is_an_accessible_svg`, `disk_map_pane_contract`.

### Task 4.4: SVG treemap, sprite, varlıklar ve Tailwind

**Dosyalar:** Değiştir: `ui/index.html` (sprite, hero, tarama SVG'si, `#dmTreemap`, `#dmMapEmpty`, betik etiketi, CSS), `ui/diskmap.js` (canvas kodu kalkar; SVG çizim, roving tabindex, ikonlar), `ui/assets/vendor/tailwind.css` (yeniden derleme). Oluştur: `ui/assets/icons/disk_map.svg`, `ui/assets/illustrations/disk_map_empty.svg`

- [ ] **Adım 1: Yamayı uygula** (`diskmap.js` farkı büyüktür: canvas bölümü silinir, SVG bölümü eklenir)

<!-- patch:F4-impl -->
**Yama `F4-impl`** — dosyalar: `ui/index.html`, `ui/diskmap.js`, `ui/assets/icons/disk_map.svg`, `ui/assets/illustrations/disk_map_empty.svg`. Kaydet: `.playwright-mcp/patches/F4-impl.patch`

```diff
--- a/ui/index.html
+++ b/ui/index.html
@@ -625,7 +625,28 @@
     .view-pane h1[tabindex="-1"]:focus { outline: none; }
     /* Disk Haritası (diskmap.js) */
     .dm-canvas-wrap { position: relative; min-height: 320px; }
-    #dmCanvas { display: block; width: 100%; height: 100%; border-radius: 12px; cursor: pointer; }
+    #dmTreemap { display: block; border-radius: 12px; user-select: none; -webkit-user-select: none; }
+    .dm-tile { cursor: pointer; touch-action: manipulation; outline: none; color: #2C3442; transform-box: fill-box; transform-origin: center; transition: transform 160ms var(--ease-spring); }
+    .dm-tile-bg { stroke: #2C3442; stroke-width: 1.5; }
+    .dm-tile:hover, .dm-tile.is-hover { transform: translate(-1px, -2px); }
+    .dm-tile:hover .dm-tile-bg, .dm-tile.is-hover .dm-tile-bg { fill: #FFD8A8; }
+    .dm-tile:focus-visible .dm-tile-bg { stroke: var(--focus-ring); stroke-width: 3.5; }
+    .dm-nm { font: 600 12px Inter, "Helvetica Neue", Arial, sans-serif; fill: #2C3442; }
+    .dm-sz { font: 500 11px Inter, "Helvetica Neue", Arial, sans-serif; fill: #2C3442; opacity: 0.75; }
+    .dm-ico { fill: none; stroke: currentColor; stroke-width: 2; stroke-linecap: round; stroke-linejoin: round; }
+    .dm-ring { fill: none; stroke: #FF6B6B; stroke-width: 3; opacity: 0; transition: opacity 150ms var(--ease-smooth); }
+    .dm-tile.is-selected .dm-ring { opacity: 1; }
+    .dm-check { opacity: 0; transform-box: fill-box; transform-origin: center; }
+    .dm-tile.is-selected .dm-check { opacity: 1; animation: pulPop 280ms var(--ease-spring) both; }
+    #dmTreemap.enter .dm-tile { animation: dmTileIn 400ms var(--ease-spring) backwards; animation-delay: calc(var(--i) * 30ms); }
+    @keyframes dmTileIn { from { opacity: 0; transform: scale(0.9); } }
+    .dm-scan rect { stroke: #2C3442; stroke-width: 2; transform-box: fill-box; transform-origin: center; animation: dmAssemble 2.8s var(--ease-spring) infinite; animation-delay: calc(var(--i) * 0.14s); }
+    @keyframes dmAssemble {
+      0% { opacity: 0; transform: translate(var(--dx, 0), -16px) scale(0.4); }
+      22%, 80% { opacity: 1; transform: none; }
+      100% { opacity: 0; transform: scale(0.96); }
+    }
+    body.reduce-motion .dm-scan rect { animation: none !important; }
     #dmTooltip { position: absolute; pointer-events: none; z-index: 20; max-width: 320px; }
     .dm-bar { display: inline-block; height: 6px; border-radius: 9999px; background: #2C3442; opacity: .85; min-width: 2px; max-width: 45%; }
     .dm-row.is-hover { background: #FFF4DC; }
@@ -719,6 +740,23 @@
   </style>
 </head>
 <body class="bg-[#FFF8EC] font-body-md text-body-md text-on-surface antialiased min-h-screen">
+  <!-- Disk Haritası tür ikonları (SVG sprite): liste satırı, Türler sekmesi ve treemap karoları tek kaynaktan kullanır -->
+  <svg width="0" height="0" style="position:absolute" aria-hidden="true" focusable="false">
+    <defs>
+      <symbol id="dm-i-dir" viewBox="0 0 24 24"><path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"></path></symbol>
+      <symbol id="dm-i-image" viewBox="0 0 24 24"><rect x="3" y="4" width="18" height="16" rx="2"></rect><circle cx="9" cy="9.5" r="1.6"></circle><path d="M3 17l5-5 4 4 3-3 6 6"></path></symbol>
+      <symbol id="dm-i-video" viewBox="0 0 24 24"><rect x="3" y="6" width="13" height="12" rx="2"></rect><path d="M16 10.5l5-3v9l-5-3z"></path></symbol>
+      <symbol id="dm-i-audio" viewBox="0 0 24 24"><path d="M9 18V6l10-2v12"></path><circle cx="6.5" cy="18" r="2.5"></circle><circle cx="16.5" cy="16" r="2.5"></circle></symbol>
+      <symbol id="dm-i-document" viewBox="0 0 24 24"><path d="M6 3h8l4 4v14H6z"></path><path d="M14 3v4h4M9 12h6M9 16h6"></path></symbol>
+      <symbol id="dm-i-archive" viewBox="0 0 24 24"><rect x="3" y="5" width="18" height="4" rx="1"></rect><path d="M5 9v10h14V9M10 13h4"></path></symbol>
+      <symbol id="dm-i-code" viewBox="0 0 24 24"><path d="M8 7l-5 5 5 5M16 7l5 5-5 5M14 5l-4 14"></path></symbol>
+      <symbol id="dm-i-package" viewBox="0 0 24 24"><path d="M12 3l8 4.5v9L12 21l-8-4.5v-9z"></path><path d="M4 7.5l8 4.5 8-4.5M12 12v9"></path></symbol>
+      <symbol id="dm-i-other" viewBox="0 0 24 24"><path d="M6 3h8l4 4v14H6z"></path><path d="M14 3v4h4"></path></symbol>
+      <symbol id="dm-i-folded" viewBox="0 0 24 24"><circle cx="6" cy="12" r="1.4"></circle><circle cx="12" cy="12" r="1.4"></circle><circle cx="18" cy="12" r="1.4"></circle></symbol>
+      <symbol id="dm-i-lock" viewBox="0 0 24 24"><rect x="5" y="11" width="14" height="10" rx="2"></rect><path d="M8 11V8a4 4 0 0 1 8 0v3"></path></symbol>
+      <symbol id="dm-i-check" viewBox="0 0 24 24"><path d="M5 12.5l4.5 4.5L19 7.5"></path></symbol>
+    </defs>
+  </svg>
   <!-- SIDEBAR NAVIGATION -->
   <aside class="fixed left-0 top-0 h-full w-60 bg-[#FFF8EC] border-r-2 border-[#2C3442] z-50 flex flex-col select-none">
     <div class="flex flex-col">
@@ -1225,7 +1263,7 @@
           <div class="absolute inset-0 z-0" data-tauri-drag-region aria-hidden="true"></div>
           <div class="flex items-center gap-5 min-w-0 relative z-10 flex-1">
             <div class="w-20 h-20 rounded-2xl bg-[#FFF8EC] border-2 border-[#2C3442] p-2 flex items-center justify-center shadow-[3px_3px_0px_#2C3442] shrink-0">
-              <img alt="Disk Haritası Maskotu" class="w-full h-full object-contain" src="assets/icons/system_monitor.svg">
+              <img alt="Disk Haritası Maskotu" class="w-full h-full object-contain" src="assets/icons/disk_map.svg">
             </div>
             <div class="min-w-0">
               <div class="flex items-center gap-2 flex-wrap">
@@ -1289,7 +1327,14 @@

         <!-- Tarama ilerlemesi: gerçek sayaçlar (Channel), sahte aşama metni yok -->
         <div data-scan-progress hidden role="status" aria-live="polite" class="flex flex-col items-center justify-center gap-4 p-6 rounded-2xl border-2 border-[#2C3442] bg-surface-container-lowest shadow-[4px_4px_0px_#2C3442]">
-          <div class="scan-orb" aria-hidden="true"></div>
+          <svg class="dm-scan" viewBox="0 0 120 80" width="132" height="88" aria-hidden="true" focusable="false">
+            <rect style="--i:0;--dx:-14px" x="4" y="4" width="56" height="40" rx="6" fill="#FF6B6B"></rect>
+            <rect style="--i:1;--dx:14px" x="62" y="4" width="54" height="24" rx="6" fill="#4ECDC4"></rect>
+            <rect style="--i:2;--dx:-10px" x="62" y="30" width="26" height="14" rx="5" fill="#FFC338"></rect>
+            <rect style="--i:3;--dx:10px" x="90" y="30" width="26" height="14" rx="5" fill="#C7B6FF"></rect>
+            <rect style="--i:4;--dx:-14px" x="4" y="46" width="40" height="30" rx="6" fill="#9ED8A3"></rect>
+            <rect style="--i:5;--dx:14px" x="46" y="46" width="70" height="30" rx="6" fill="#8FB8FF"></rect>
+          </svg>
           <div class="grid grid-cols-2 gap-x-8 gap-y-1 text-center">
             <span class="font-label-sm text-label-sm uppercase text-on-surface-variant font-bold">Taranan öğe</span>
             <span class="font-label-sm text-label-sm uppercase text-on-surface-variant font-bold">Toplanan</span>
@@ -1313,7 +1358,11 @@
           <p id="dmIssuesNote" hidden class="font-body-sm text-body-sm text-on-surface-variant"></p>
           <div class="dm-split grid gap-4" style="grid-template-columns: minmax(0, 3fr) minmax(0, 2fr);">
             <section aria-label="Klasör ağırlık haritası" class="bg-surface-container-lowest border-2 border-[#2C3442] rounded-2xl p-3 shadow-[3px_3px_0px_#2C3442] dm-canvas-wrap" style="height: 440px;">
-              <canvas id="dmCanvas" role="img" aria-label="Klasör ağırlık haritası: tıkla içine gir, sağ tık yukarı çık"></canvas>
+              <svg id="dmTreemap" role="listbox" aria-multiselectable="true" aria-label="Klasör ağırlık haritası: ok tuşlarıyla gez, Enter klasöre girer, sağ tık yukarı çıkar"></svg>
+              <div id="dmMapEmpty" hidden class="absolute inset-0 flex flex-col items-center justify-center gap-2 pointer-events-none">
+                <img alt="" aria-hidden="true" class="w-48 h-auto" src="assets/illustrations/disk_map_empty.svg">
+                <p class="font-body-sm text-body-sm text-on-surface-variant">Bu klasörde yer kaplayan öğe yok</p>
+              </div>
               <div id="dmTooltip" hidden class="px-2.5 py-1.5 rounded-lg bg-[#2C3442] text-[#FFF8EC] font-body-sm text-body-sm shadow"></div>
             </section>
             <section aria-label="Öğe listesi" class="bg-surface-container-lowest border-2 border-[#2C3442] rounded-2xl p-3 shadow-[3px_3px_0px_#2C3442] flex flex-col gap-3 min-w-0" style="max-height: 440px;">
@@ -2611,6 +2660,7 @@

   <!-- Application script linked at the bottom -->
   <script src="app.js"></script>
+  <script src="diskmap-logic.js"></script>
   <script src="diskmap.js"></script>

 </body>
--- a/ui/diskmap.js
+++ b/ui/diskmap.js
@@ -14,9 +14,10 @@
   const CHILD_LIMIT = 60;
   const MIN_LABEL_W = 56;
   const MIN_LABEL_H = 20;
-  const INSET = 4;
-  const INNER_HEADER = 16;
+  const SIZE_LINE_MIN_H = 36;

+  const { layoutCells, keyOf } = window.MacCareDiskMapLogic;
+
   const KIND_COLORS = {
     dir: '#FFE9C7',
     image: '#4ECDC4',
@@ -29,18 +30,6 @@
     other: '#E6DFD2',
     folded: '#D9D2C5',
   };
-  const KIND_ICONS = {
-    dir: 'folder',
-    image: 'image',
-    video: 'movie',
-    audio: 'music_note',
-    document: 'description',
-    archive: 'folder_zip',
-    code: 'code',
-    package: 'apps',
-    other: 'draft',
-    folded: 'more_horiz',
-  };
   const KIND_TITLES = {
     image: 'Görsel',
     video: 'Video',
@@ -77,7 +66,7 @@
     selection: new Map(),
     tab: 'folders',
     hover: -1,
-    rects: [],
+    focus: 0,
     busy: false,
     showAll: false,
   };
@@ -97,197 +86,150 @@
     return EXT_LOOKUP.get(ext) || 'other';
   }

-  function keyOf(segments) {
-    return segments.join('/');
-  }
-
   function selectable(node) {
     return state.writable && !node.protected && node.kind !== 'folded';
   }

   /* ----------------------------------------------------------------------
-   * Squarified treemap (Bruls, Huizing, van Wijk). items: [{value, ...}]
+   * SVG treemap (spec Faz 4): karo = <g role="option">; yerleşim saf mantıktan
+   * (diskmap-logic.js). Harita tek Tab durağıdır (roving tabindex).
    * ---------------------------------------------------------------------- */
-  function squarify(items, rect) {
-    const total = items.reduce((sum, item) => sum + (item.value > 0 ? item.value : 0), 0);
-    const out = [];
-    if (!total || rect.w <= 0 || rect.h <= 0) return out;
-    const scale = (rect.w * rect.h) / total;
-    let rest = items.filter((item) => item.value > 0).map((item) => ({ item, area: item.value * scale }));
-    let x = rect.x;
-    let y = rect.y;
-    let w = rect.w;
-    let h = rect.h;
-    let row = [];
-    const worst = (candidates, length) => {
-      const sum = candidates.reduce((acc, r) => acc + r.area, 0);
-      if (!sum || !length) return Infinity;
-      let max = 0;
-      candidates.forEach((r) => {
-        const ratio = Math.max((length * length * r.area) / (sum * sum), (sum * sum) / (length * length * r.area));
-        if (ratio > max) max = ratio;
-      });
-      return max;
-    };
-    const layoutRow = () => {
-      const sum = row.reduce((acc, r) => acc + r.area, 0);
-      if (!sum) { row = []; return; }
-      if (w >= h) {
-        const rowW = sum / h;
-        let yy = y;
-        row.forEach((r) => {
-          const rh = r.area / rowW;
-          out.push({ item: r.item, x, y: yy, w: rowW, h: rh });
-          yy += rh;
-        });
-        x += rowW;
-        w -= rowW;
-      } else {
-        const rowH = sum / w;
-        let xx = x;
-        row.forEach((r) => {
-          const rw = r.area / rowH;
-          out.push({ item: r.item, x: xx, y, w: rw, h: rowH });
-          xx += rw;
-        });
-        y += rowH;
-        h -= rowH;
-      }
-      row = [];
-    };
-    while (rest.length || row.length) {
-      if (rest.length) {
-        const length = Math.min(w, h);
-        const next = rest[0];
-        if (!row.length || worst(row.concat(next), length) <= worst(row, length)) {
-          row.push(next);
-          rest = rest.slice(1);
-          continue;
-        }
-      }
-      layoutRow();
-    }
-    return out;
+  function treemapBox() {
+    const svg = $('dmTreemap');
+    const wrap = svg ? svg.parentElement : null;
+    if (!svg || !wrap) return null;
+    return { svg, wrap, w: Math.max(10, wrap.clientWidth - 24), h: Math.max(10, wrap.clientHeight - 24) };
   }

-  /* ----------------------------------------------------------------------
-   * Canvas çizimi
-   * ---------------------------------------------------------------------- */
-  function truncateLabel(ctx, text, maxWidth) {
-    if (ctx.measureText(text).width <= maxWidth) return text;
-    let end = text.length;
-    while (end > 1 && ctx.measureText(`${text.slice(0, end)}…`).width > maxWidth) end -= 1;
-    return end > 1 ? `${text.slice(0, end)}…` : '';
+  function tileLabel(child, percent) {
+    const kind = kindOf(child);
+    const what = child.kind === 'dir' ? 'klasör' : (child.kind === 'package' ? 'paket' : (child.kind === 'folded' ? 'özet satırı' : (KIND_TITLES[kind] || 'dosya')));
+    return `${child.name}, ${bytes(child.allocated)}, yüzde ${percent}, ${what}${child.protected ? ', korunan konum' : ''}`;
   }

-  function drawCell(ctx, cell, color, stroke, labelText, subText) {
-    ctx.fillStyle = color;
-    ctx.fillRect(cell.x, cell.y, cell.w, cell.h);
-    ctx.strokeStyle = stroke;
-    ctx.lineWidth = 1;
-    ctx.strokeRect(cell.x + 0.5, cell.y + 0.5, Math.max(0, cell.w - 1), Math.max(0, cell.h - 1));
-    if (cell.w >= MIN_LABEL_W && cell.h >= MIN_LABEL_H) {
-      ctx.fillStyle = '#2C3442';
-      ctx.font = '600 12px Inter, "Helvetica Neue", Arial, sans-serif';
-      ctx.textBaseline = 'top';
-      const label = truncateLabel(ctx, labelText, cell.w - 10);
-      if (label) ctx.fillText(label, cell.x + 5, cell.y + 4);
-      if (cell.h >= 36 && subText) {
-        ctx.font = '500 11px Inter, "Helvetica Neue", Arial, sans-serif';
-        const sub = truncateLabel(ctx, subText, cell.w - 10);
-        if (sub) ctx.fillText(sub, cell.x + 5, cell.y + 20);
-      }
+  function tileSvg(child, cell, order, selected, focusable) {
+    const kind = kindOf(child);
+    const x = cell.x + 1;
+    const y = cell.y + 1;
+    const w = Math.max(0, cell.w - 2);
+    const h = Math.max(0, cell.h - 2);
+    const percent = state.node.allocated ? Math.round((child.allocated / state.node.allocated) * 100) : 0;
+    const showName = w >= MIN_LABEL_W && h >= MIN_LABEL_H;
+    const showSize = showName && h >= SIZE_LINE_MIN_H && !cell.inner.length;
+    const inner = [];
+    cell.inner.forEach((g) => {
+      const grand = child.children[g.index];
+      const gw = Math.max(0, g.w);
+      const gh = Math.max(0, g.h);
+      const gLabel = gw >= MIN_LABEL_W && gh >= MIN_LABEL_H ? `<text class="dm-nm" x="5" y="15">${esc(grand.name)}</text>` : '';
+      // İç içe <svg> kendi sınırında kırpar: uzun ad komşu hücreye taşmaz.
+      inner.push(`<svg x="${g.x}" y="${g.y}" width="${gw}" height="${gh}"><rect width="${gw}" height="${gh}" fill="${KIND_COLORS[kindOf(grand)] || KIND_COLORS.other}" stroke="rgba(44,52,66,0.35)" stroke-width="1"></rect>${gLabel}</svg>`);
+    });
+    if (w >= 24 && h >= 22) inner.push(`<use class="dm-ico" href="#dm-i-${kind}" x="${x + 5}" y="${y + 4}" width="14" height="14"></use>`);
+    if (showName) inner.push(`<text class="dm-nm" x="${x + 23}" y="${y + 15}">${esc(child.name)}</text>`);
+    if (showSize) inner.push(`<text class="dm-sz" x="${x + 5}" y="${y + 31}">${esc(bytes(child.allocated))} · %${percent}</text>`);
+    const parts = [
+      `<rect class="dm-tile-bg" x="${x}" y="${y}" width="${w}" height="${h}" rx="6" fill="${KIND_COLORS[kind] || KIND_COLORS.other}"></rect>`,
+      `<clipPath id="dm-clip-${cell.index}"><rect x="${x}" y="${y}" width="${w}" height="${h}" rx="6"></rect></clipPath>`,
+      `<g clip-path="url(#dm-clip-${cell.index})">${inner.join('')}</g>`,
+    ];
+    if (child.protected && w >= 40) parts.push(`<use class="dm-ico" href="#dm-i-lock" x="${x + w - 19}" y="${y + 4}" width="14" height="14"></use>`);
+    parts.push(`<rect class="dm-ring" x="${x + 1.5}" y="${y + 1.5}" width="${Math.max(0, w - 3)}" height="${Math.max(0, h - 3)}" rx="5"></rect>`);
+    if (w >= 36 && h >= 36) {
+      parts.push(`<g transform="translate(${x + w - 24} ${y + h - 24})"><g class="dm-check"><circle cx="9" cy="9" r="9" fill="#FF6B6B" stroke="#2C3442" stroke-width="2"></circle><use class="dm-ico" href="#dm-i-check" x="3" y="3" width="12" height="12" style="color:#141C29"></use></g></g>`);
     }
+    const classes = `dm-tile${selected ? ' is-selected' : ''}${child.protected ? ' is-protected' : ''}`;
+    return `<g class="${classes}" data-index="${cell.index}" style="--i:${Math.min(order, 30)}" role="option" aria-selected="${selected ? 'true' : 'false'}" aria-label="${esc(tileLabel(child, percent))}" tabindex="${focusable ? 0 : -1}">${parts.join('')}</g>`;
   }

-  function draw() {
-    const canvas = $('dmCanvas');
-    const wrap = canvas ? canvas.parentElement : null;
-    if (!canvas || !wrap || !state.node) return;
-    const cssW = Math.max(10, wrap.clientWidth - 24);
-    const cssH = Math.max(10, wrap.clientHeight - 24);
-    const dpr = window.devicePixelRatio || 1;
-    if (canvas.width !== Math.round(cssW * dpr) || canvas.height !== Math.round(cssH * dpr)) {
-      canvas.width = Math.round(cssW * dpr);
-      canvas.height = Math.round(cssH * dpr);
-    }
-    canvas.style.width = `${cssW}px`;
-    canvas.style.height = `${cssH}px`;
-    const ctx = canvas.getContext('2d');
-    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
-    ctx.clearRect(0, 0, cssW, cssH);
-    ctx.fillStyle = '#FFF8EC';
-    ctx.fillRect(0, 0, cssW, cssH);
-
+  function renderTreemap(animate) {
+    const box = treemapBox();
+    if (!box || !state.node) return;
+    // Ölçüm kancası: performance.getEntriesByName('dm-render') son çizimin süresini verir (bütçe < 16 ms).
+    performance.clearMeasures('dm-render');
+    performance.mark('dm-render-start');
     const children = state.node.children || [];
-    const items = children.map((child, index) => ({ value: child.allocated, index, child }));
-    const cells = squarify(items, { x: 0, y: 0, w: cssW, h: cssH });
-    state.rects = [];
-    cells.forEach((cell) => {
-      const child = cell.item.child;
-      const kind = kindOf(child);
-      const hovered = state.hover === cell.item.index;
-      const selected = state.selection.has(keyOf(state.path.concat(child.name)));
-      let color = KIND_COLORS[kind] || KIND_COLORS.other;
-      if (selected) color = '#FFB3B0';
-      if (hovered) color = '#FFD8A8';
-      const percent = state.node.allocated ? Math.round((child.allocated / state.node.allocated) * 100) : 0;
-      drawCell(ctx, cell, color, '#2C3442', child.name, `${bytes(child.allocated)} · %${percent}`);
-      if (child.kind === 'dir' && Array.isArray(child.children) && child.children.length && cell.w > 90 && cell.h > 60) {
-        const inner = { x: cell.x + INSET, y: cell.y + INNER_HEADER + INSET, w: cell.w - INSET * 2, h: cell.h - INNER_HEADER - INSET * 2 };
-        const innerCells = squarify(child.children.map((grand) => ({ value: grand.allocated, grand })), inner);
-        innerCells.forEach((innerCell) => {
-          const grand = innerCell.item.grand;
-          const innerKind = kindOf(grand);
-          drawCell(ctx, innerCell, KIND_COLORS[innerKind] || KIND_COLORS.other, 'rgba(44,52,66,0.35)', grand.name, null);
-        });
-      }
-      if (selected) {
-        ctx.strokeStyle = '#FF6B6B';
-        ctx.lineWidth = 3;
-        ctx.strokeRect(cell.x + 2, cell.y + 2, Math.max(0, cell.w - 4), Math.max(0, cell.h - 4));
-      }
-      if (child.protected) {
-        ctx.fillStyle = '#2C3442';
-        ctx.font = '11px "Material Symbols Outlined"';
-        ctx.textBaseline = 'top';
-        ctx.fillText('lock', cell.x + cell.w - 16, cell.y + 4);
-      }
-      state.rects.push({ index: cell.item.index, x: cell.x, y: cell.y, w: cell.w, h: cell.h });
+    const cells = layoutCells(children, { x: 0, y: 0, w: box.w, h: box.h });
+    if (!cells.some((cell) => cell.index === state.focus)) state.focus = cells.length ? cells[0].index : 0;
+    const keepFocus = box.svg.contains(document.activeElement);
+    const html = cells.map((cell, order) => {
+      const child = children[cell.index];
+      return tileSvg(child, cell, order, state.selection.has(keyOf(state.path.concat(child.name))), cell.index === state.focus);
+    }).join('');
+    box.svg.setAttribute('width', String(box.w));
+    box.svg.setAttribute('height', String(box.h));
+    box.svg.setAttribute('viewBox', `0 0 ${box.w} ${box.h}`);
+    box.svg.classList.toggle('enter', !!animate);
+    box.svg.innerHTML = html;
+    const empty = $('dmMapEmpty');
+    if (empty) empty.hidden = children.length > 0;
+    if (keepFocus) focusTile(state.focus);
+    performance.mark('dm-render-end');
+    performance.measure('dm-render', 'dm-render-start', 'dm-render-end');
+  }
+
+  /** Roving tabindex: yalnız odaktaki karo Tab durağıdır. */
+  function setRoving(index) {
+    state.focus = index;
+    document.querySelectorAll('#dmTreemap .dm-tile').forEach((tile) => {
+      tile.setAttribute('tabindex', Number(tile.dataset.index) === index ? '0' : '-1');
     });
-    if (!cells.length) {
-      ctx.fillStyle = '#697585';
-      ctx.font = '600 13px Inter, "Helvetica Neue", Arial, sans-serif';
-      ctx.textBaseline = 'middle';
-      ctx.textAlign = 'center';
-      ctx.fillText('Bu klasörde yer kaplayan öğe yok', cssW / 2, cssH / 2);
-      ctx.textAlign = 'start';
-    }
   }

-  function hitTest(event) {
-    const canvas = $('dmCanvas');
-    if (!canvas) return -1;
-    const box = canvas.getBoundingClientRect();
-    const x = event.clientX - box.left;
-    const y = event.clientY - box.top;
-    const hit = state.rects.find((r) => x >= r.x && x <= r.x + r.w && y >= r.y && y <= r.y + r.h);
-    return hit ? hit.index : -1;
+  function focusTile(index) {
+    setRoving(index);
+    const tile = document.querySelector(`#dmTreemap .dm-tile[data-index="${index}"]`);
+    if (tile && typeof tile.focus === 'function') tile.focus({ preventScroll: true });
   }

+  function neighbourTile(from, step) {
+    const indexes = Array.from(document.querySelectorAll('#dmTreemap .dm-tile')).map((tile) => Number(tile.dataset.index));
+    const at = indexes.indexOf(from);
+    if (!indexes.length) return -1;
+    if (step === 'first') return indexes[0];
+    if (step === 'last') return indexes[indexes.length - 1];
+    return indexes[Math.max(0, Math.min(indexes.length - 1, (at < 0 ? 0 : at) + step))];
+  }
+
+  function setHover(index) {
+    state.hover = index;
+    document.querySelectorAll('#dmTreemap .dm-tile.is-hover, #dmList .dm-row.is-hover').forEach((el) => el.classList.remove('is-hover'));
+    if (index < 0) return;
+    document.querySelector(`#dmTreemap .dm-tile[data-index="${index}"]`)?.classList.add('is-hover');
+    document.querySelector(`#dmList .dm-row[data-row="${index}"]`)?.classList.add('is-hover');
+  }
+
+  /** Seçim değişince karo ve satır durumunu yerinde günceller (yeniden çizim yok). */
+  function syncSelectionView() {
+    const children = state.node ? (state.node.children || []) : [];
+    document.querySelectorAll('#dmTreemap .dm-tile').forEach((tile) => {
+      const child = children[Number(tile.dataset.index)];
+      const on = !!child && state.selection.has(keyOf(state.path.concat(child.name)));
+      tile.classList.toggle('is-selected', on);
+      tile.setAttribute('aria-selected', on ? 'true' : 'false');
+    });
+    const entries = currentChildren();
+    document.querySelectorAll('#dmList .dm-row').forEach((row) => {
+      const entry = entries[Number(row.dataset.row)];
+      const box = row.querySelector('input[data-select]');
+      if (entry && box) box.checked = state.selection.has(keyOf(entry.segments));
+    });
+    renderSelection();
+  }
+
   function showTooltip(event, child) {
     const tip = $('dmTooltip');
-    const canvas = $('dmCanvas');
-    if (!tip || !canvas) return;
+    const svg = $('dmTreemap');
+    if (!tip || !svg) return;
     if (!child) { tip.setAttribute('hidden', ''); return; }
     const percent = state.node && state.node.allocated ? ((child.allocated / state.node.allocated) * 100).toFixed(1) : '0';
     const detail = child.kind === 'dir'
       ? `${child.files} dosya · ${child.dirs} klasör`
-      : (child.kind === 'package' ? `paket · ${child.files} dosya` : 'dosya');
+      : (child.kind === 'package' ? `paket · ${child.files} dosya` : (child.kind === 'folded' ? 'özet satırı' : 'dosya'));
     tip.textContent = `${child.name} — ${bytes(child.allocated)} (%${percent}) · ${detail}`;
     tip.removeAttribute('hidden');
-    const box = canvas.getBoundingClientRect();
-    const wrapBox = canvas.parentElement.getBoundingClientRect();
+    const box = svg.getBoundingClientRect();
+    const wrapBox = svg.parentElement.getBoundingClientRect();
     let left = event.clientX - wrapBox.left + 12;
     let top = event.clientY - wrapBox.top + 12;
     if (left + tip.offsetWidth > box.width) left = Math.max(0, left - tip.offsetWidth - 24);
@@ -333,7 +275,7 @@
     return [
       `<div role="listitem" data-row="${index}" class="dm-row flex items-center gap-2 p-2 rounded-xl border border-[#2C3442]/15 bg-surface-container-lowest">`,
       checkbox,
-      `<span class="w-7 h-7 rounded-lg border border-[#2C3442] flex items-center justify-center shrink-0" style="background:${KIND_COLORS[kind] || KIND_COLORS.other}"><span class="material-symbols-outlined text-[16px] text-on-surface" aria-hidden="true">${KIND_ICONS[kind] || KIND_ICONS.other}</span></span>`,
+      `<span class="w-7 h-7 rounded-lg border border-[#2C3442] flex items-center justify-center shrink-0" style="background:${KIND_COLORS[kind] || KIND_COLORS.other};color:#2C3442"><svg class="dm-ico" width="16" height="16" aria-hidden="true" focusable="false"><use href="#dm-i-${kind}"></use></svg></span>`,
       '<div class="flex-1 min-w-0">',
       `<div class="flex items-center justify-between gap-2 min-w-0"><span class="flex items-center gap-1.5 min-w-0"><span class="font-body-sm text-body-sm text-on-surface font-bold truncate">${esc(node.name)}</span>${lockBadge}</span><span class="font-label-md text-label-md text-on-surface font-bold whitespace-nowrap shrink-0">${esc(bytes(node.allocated))}</span></div>`,
       `<div class="flex items-center gap-2 mt-0.5 min-w-0 overflow-hidden"><span class="dm-bar shrink-0" style="width:${percent.toFixed(1)}%"></span><span class="font-label-sm text-label-sm text-on-surface-variant uppercase whitespace-nowrap truncate">%${percent.toFixed(percent < 10 ? 1 : 0)} · ${esc(meta)}</span></div>`,
@@ -370,7 +312,7 @@
         const percent = total ? (entry.allocated / total) * 100 : 0;
         return [
           '<div class="p-2.5 rounded-xl border border-[#2C3442]/15 bg-surface-container-lowest flex flex-col gap-1.5">',
-          `<div class="flex items-center justify-between gap-2"><span class="flex items-center gap-2 font-body-sm text-body-sm text-on-surface font-bold"><span class="w-3.5 h-3.5 rounded border border-[#2C3442]" style="background:${KIND_COLORS[entry.kind] || KIND_COLORS.other}"></span>${esc(entry.title)}</span><span class="font-label-md text-label-md font-bold">${esc(bytes(entry.allocated))}</span></div>`,
+          `<div class="flex items-center justify-between gap-2"><span class="flex items-center gap-2 font-body-sm text-body-sm text-on-surface font-bold"><span class="w-6 h-6 rounded-md border border-[#2C3442] flex items-center justify-center shrink-0" style="background:${KIND_COLORS[entry.kind] || KIND_COLORS.other};color:#2C3442"><svg class="dm-ico" width="14" height="14" aria-hidden="true" focusable="false"><use href="#dm-i-${entry.kind}"></use></svg></span>${esc(entry.title)}</span><span class="font-label-md text-label-md font-bold">${esc(bytes(entry.allocated))}</span></div>`,
           `<div class="w-full h-2.5 rounded-full bg-[#FFF8EC] border border-[#2C3442] overflow-hidden"><div class="h-full" style="width:${percent.toFixed(1)}%;background:${KIND_COLORS[entry.kind] || KIND_COLORS.other}"></div></div>`,
           `<span class="font-label-sm text-label-sm text-on-surface-variant uppercase">%${percent.toFixed(1)} · ${entry.count} öğe</span>`,
           '</div>',
@@ -411,7 +353,7 @@
     renderBreadcrumb();
     renderTabs();
     renderList();
-    draw();
+    renderTreemap(true);
     const note = $('dmIssuesNote');
     if (note) {
       if (state.issues && state.issues.length) {
@@ -436,8 +378,7 @@
     const key = keyOf(entry.segments);
     if (checked) state.selection.set(key, { segments: entry.segments, name: entry.node.name, bytes: entry.node.allocated || entry.node.logical || 0, isDir: entry.node.kind === 'dir' || entry.node.kind === 'package' });
     else state.selection.delete(key);
-    renderSelection();
-    draw();
+    syncSelectionView();
   }

   /* ----------------------------------------------------------------------
@@ -517,7 +458,7 @@
       renderAll();
       // Kök bir seviye derin gelir; iç içe harita dokusu için iki seviye iste.
       await loadNode([], CHILD_LIMIT);
-      ui().motion.applyOperationMotion('scan_complete', $('dmCanvas'), { active: true });
+      ui().motion.applyOperationMotion('scan_complete', $('dmTreemap'), { active: true });
       const heading = $('dmBreadcrumb');
       if (heading) heading.setAttribute('tabindex', '-1');
       if (heading) heading.focus({ preventScroll: true });
@@ -639,7 +580,6 @@
       state.path = [];
       state.topFiles = [];
       state.kinds = [];
-      state.rects = [];
       state.hover = -1;
       ui().resetScanFlow(PANE);
     });
@@ -681,38 +621,54 @@
     list?.addEventListener('mouseover', (event) => {
       const row = event.target.closest('[data-row]');
       if (!row || state.tab !== 'folders') return;
-      state.hover = Number(row.dataset.row);
-      draw();
+      setHover(Number(row.dataset.row));
     });
-    list?.addEventListener('mouseleave', () => { state.hover = -1; draw(); });
+    list?.addEventListener('mouseleave', () => setHover(-1));

-    const canvas = $('dmCanvas');
-    canvas?.addEventListener('mousemove', (event) => {
-      const index = hitTest(event);
-      if (index !== state.hover) {
-        state.hover = index;
-        draw();
-        document.querySelectorAll('#dmList .dm-row').forEach((row) => row.classList.toggle('is-hover', Number(row.dataset.row) === index));
-      }
+    const svg = $('dmTreemap');
+    svg?.addEventListener('mousemove', (event) => {
+      const tile = event.target.closest('.dm-tile');
+      const index = tile ? Number(tile.dataset.index) : -1;
+      if (index !== state.hover) setHover(index);
       showTooltip(event, index >= 0 ? state.node.children[index] : null);
     });
-    canvas?.addEventListener('mouseleave', () => {
-      state.hover = -1;
-      draw();
+    svg?.addEventListener('mouseleave', () => {
+      setHover(-1);
       showTooltip(null, null);
-      document.querySelectorAll('#dmList .dm-row.is-hover').forEach((row) => row.classList.remove('is-hover'));
     });
-    canvas?.addEventListener('click', (event) => {
-      const index = hitTest(event);
-      if (index < 0) return;
+    svg?.addEventListener('click', (event) => {
+      const tile = event.target.closest('.dm-tile');
+      if (!tile) return;
+      const index = Number(tile.dataset.index);
       const child = state.node.children[index];
+      setRoving(index);
+      // Faz 4: davranış canvas'takiyle aynı (klasör → gir, dosya/paket → seç); Faz 5 bunu değiştirir.
       if (child.kind === 'dir') drill(state.path.concat(child.name));
       else if (selectable(child) && state.tab === 'folders') toggleSelect(index, !state.selection.has(keyOf(state.path.concat(child.name))));
     });
-    canvas?.addEventListener('contextmenu', (event) => {
+    svg?.addEventListener('contextmenu', (event) => {
       event.preventDefault();
       if (state.path.length) drill(state.path.slice(0, -1));
     });
+    svg?.addEventListener('focusin', (event) => {
+      const tile = event.target.closest('.dm-tile');
+      if (tile) setRoving(Number(tile.dataset.index));
+    });
+    svg?.addEventListener('keydown', (event) => {
+      const tile = event.target.closest('.dm-tile');
+      if (!tile) return;
+      const index = Number(tile.dataset.index);
+      const moves = new Map([['ArrowRight', 1], ['ArrowDown', 1], ['ArrowLeft', -1], ['ArrowUp', -1], ['Home', 'first'], ['End', 'last']]);
+      if (moves.has(event.key)) {
+        event.preventDefault();
+        const next = neighbourTile(index, moves.get(event.key));
+        if (next >= 0) focusTile(next);
+      } else if (event.key === 'Enter') {
+        event.preventDefault();
+        const child = state.node.children[index];
+        if (child && child.kind === 'dir') drill(state.path.concat(child.name));
+      }
+    });

     document.addEventListener('keydown', (event) => {
       if (!paneVisible() || !state.node || state.busy) return;
@@ -723,15 +679,14 @@
         drill(state.path.slice(0, -1));
       } else if (event.key === 'Escape' && state.selection.size) {
         state.selection = new Map();
-        renderSelection();
-        draw();
+        syncSelectionView();
       }
     });

-    if (typeof ResizeObserver === 'function' && canvas) {
-      new ResizeObserver(() => { if (paneVisible()) draw(); }).observe(canvas.parentElement);
+    if (typeof ResizeObserver === 'function' && svg) {
+      new ResizeObserver(() => { if (paneVisible()) renderTreemap(false); }).observe(svg.parentElement);
     }
-    window.addEventListener('hashchange', () => { if (paneVisible()) setTimeout(draw, 50); });
+    window.addEventListener('hashchange', () => { if (paneVisible()) setTimeout(() => renderTreemap(false), 50); });

     updateDiskRing();
     renderSelection();
--- /dev/null
+++ b/ui/assets/icons/disk_map.svg
@@ -0,0 +1,23 @@
+<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 96 96" width="96" height="96">
+  <g id="background">
+    <rect x="8" y="8" width="80" height="80" rx="20" fill="#F4ECE1" stroke="#2C3442" stroke-width="2.5" />
+    <circle cx="48" cy="48" r="32" fill="#FFF8EC" />
+  </g>
+  <g id="subject">
+    <!-- Treemap karoları -->
+    <rect x="22" y="22" width="30" height="28" rx="5" fill="#FF6B6B" stroke="#2C3442" stroke-width="2.2" />
+    <rect x="54" y="22" width="20" height="16" rx="4" fill="#4ECDC4" stroke="#2C3442" stroke-width="2.2" />
+    <rect x="54" y="40" width="20" height="14" rx="4" fill="#FFC338" stroke="#2C3442" stroke-width="2.2" />
+    <rect x="22" y="52" width="22" height="22" rx="5" fill="#C7B6FF" stroke="#2C3442" stroke-width="2.2" />
+    <rect x="46" y="56" width="28" height="18" rx="5" fill="#9ED8A3" stroke="#2C3442" stroke-width="2.2" />
+  </g>
+  <g id="face">
+    <!-- Gözler ve gülümseme (kırmızı karoda) -->
+    <circle cx="31" cy="34" r="2.3" fill="#2C3442" />
+    <circle cx="43" cy="34" r="2.3" fill="#2C3442" />
+    <path d="M 31 41 Q 37 46 43 41" fill="none" stroke="#2C3442" stroke-width="2.2" stroke-linecap="round" />
+  </g>
+  <g id="sparkles">
+    <path d="M 70 14 C 70 17 72 18 75 18 C 72 18 70 19 70 22 C 70 19 68 18 65 18 C 68 18 70 17 70 14 Z" fill="#FFC338" stroke="#2C3442" stroke-width="1.5" stroke-linejoin="round" />
+  </g>
+</svg>
--- /dev/null
+++ b/ui/assets/illustrations/disk_map_empty.svg
@@ -0,0 +1,20 @@
+<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 480 300" width="480" height="300">
+  <g id="background">
+    <circle cx="240" cy="150" r="118" fill="#F4ECE1" opacity="0.6" />
+    <ellipse cx="240" cy="236" rx="96" ry="16" fill="#EAE0D2" />
+  </g>
+  <g id="subject">
+    <!-- Boş klasör: sekme + kesik çizgili gövde -->
+    <rect x="150" y="86" width="66" height="30" rx="9" fill="#FFE9C7" stroke="#2C3442" stroke-width="3" />
+    <rect x="150" y="104" width="180" height="120" rx="14" fill="#FFF3DE" stroke="#2C3442" stroke-width="3" stroke-dasharray="10 8" />
+  </g>
+  <g id="face">
+    <circle cx="214" cy="160" r="5" fill="#2C3442" />
+    <circle cx="266" cy="160" r="5" fill="#2C3442" />
+    <path d="M 220 184 Q 240 200 260 184" fill="none" stroke="#2C3442" stroke-width="3.5" stroke-linecap="round" />
+  </g>
+  <g id="sparkles">
+    <path d="M 362 78 C 362 86 367 90 375 90 C 367 90 362 94 362 102 C 362 94 357 90 349 90 C 357 90 362 86 362 78 Z" fill="#FFC338" stroke="#2C3442" stroke-width="2" stroke-linejoin="round" />
+    <path d="M 120 120 C 120 125 123 127 128 127 C 123 127 120 129 120 134 C 120 129 117 127 112 127 C 117 127 120 125 120 120 Z" fill="#4ECDC4" stroke="#2C3442" stroke-width="1.8" stroke-linejoin="round" />
+  </g>
+</svg>
```

- [ ] **Adım 2: Tailwind'i yeniden derle** (yeni yardımcı sınıflar `w-6`, `h-6`, `h-auto`). `ui/tw.config.js` başlığındaki komut `npx tailwindcss@3.4.17 -c ui/tw.config.js -i ui/tw-input.css -o ui/assets/vendor/tailwind.css --minify`'dir; çevrimdışıysa npx önbelleğindeki 3.4.17'yi kullan (`ls ~/.npm/_npx/*/node_modules/tailwindcss/package.json` ile bul; bu makinede `a040215083095e7d`):

```bash
node ~/.npm/_npx/a040215083095e7d/node_modules/tailwindcss/lib/cli.js -c ui/tw.config.js -i ui/tw-input.css -o ui/assets/vendor/tailwind.css --minify
```

Beklenen: `Done in …ms`. Sonuç taban CSS'ten yalnız şu kuralla ayrılır: eklenenler `.h-6`, `.h-auto`, `.w-6`, `.ease-in`; düşenler (artık kullanılmayan) `.h-3.5`, `.w-3.5`, `.border-[#4ECDC4]`.

Bütünlük — uygulamadan sonra `shasum -a 256 ui/index.html ui/diskmap.js ui/assets/icons/disk_map.svg ui/assets/illustrations/disk_map_empty.svg ui/assets/vendor/tailwind.css` şunu vermeli:

```text
576c2110d52cf9c083f72e3178c926bf69aae900db42ce2a5c9ba51139f72935  ui/index.html
a3d668b7cb1ed0f4481ff98bc0293b77de9c7628bc516bdb5fe7d820e7cee092  ui/diskmap.js
b7c60861ed9f532bca9db8567e965907aeae45351bdb6b7b24cefe26f1980ff2  ui/assets/icons/disk_map.svg
b055537d5703a8f8fdb9881f3cc5465e6ec7762edbd83dad4d7dc5a8962e0846  ui/assets/illustrations/disk_map_empty.svg
f70675d436a61892944e2cc22151f3ef363d90a0024587ffe3d0dd482267f355  ui/assets/vendor/tailwind.css
```

- [ ] **Adım 3: Yeşili gör**

```bash
rtk cargo test --test ui_contract
rtk cargo test --test ui_logic
node --check ui/diskmap.js
```

Beklenen: ui_contract 40 test geçer; ui_logic geçer.

- [ ] **Adım 4: Tarayıcı doğrulaması** — `.playwright-mcp/v4.js`:

`.playwright-mcp/v4.js`:

```js
async (page) => {
  const BASE = 'http://127.0.0.1:8766'; // önizleme sunucusu, ör. http://127.0.0.1:8766
  const out = { errors: [] };
  page.on('pageerror', (e) => out.errors.push(String(e)));
  page.on('console', (m) => { if (m.type() === 'error') out.errors.push(m.text()); });
  const stubUrl = `${BASE}/tools/ui-preview-stub.js`;
  const open = async (scenario) => {
    await page.goto(`${BASE}/ui/index.html?v=${Date.now()}#disk-haritasi`, { waitUntil: 'load' });
    await page.evaluate((src) => new Promise((res, rej) => {
      const s = document.createElement('script');
      s.src = src;
      s.onload = res;
      s.onerror = rej;
      document.head.appendChild(s);
    }), stubUrl);
    await page.evaluate((name) => window.__MC_STUB__.setScenario(name), scenario);
  };
  const scan = async () => {
    await page.click('#dmScanBtn');
    await page.waitForSelector('#dmBreadcrumb button', { timeout: 8000 });
    await page.waitForTimeout(700);
  };
  const snapshot = () => page.evaluate(() => {
    const measure = performance.getEntriesByName('dm-render').pop();
    return {
      tiles: document.querySelectorAll('#dmTreemap .dm-tile').length,
      emptyShown: !document.getElementById('dmMapEmpty').hidden,
      renderMs: measure ? Math.round(measure.duration * 10) / 10 : null,
      locks: document.querySelectorAll('#dmTreemap use[href="#dm-i-lock"]').length,
      foldedLabel: (document.querySelector('#dmTreemap .dm-tile[aria-label*="özet satırı"]') || { getAttribute: () => null }).getAttribute('aria-label'),
    };
  });
  await page.setViewportSize({ width: 1280, height: 800 });

  // 1) Tarama animasyonu: ilerleme panelinde SVG (6 karo animasyonu), eski orb yok
  await open('full');
  await page.click('#dmScanBtn');
  await page.waitForTimeout(250);
  out.scanSvg = await page.evaluate(() => {
    const rects = Array.from(document.querySelectorAll('[data-scan-progress] svg.dm-scan rect'));
    return {
      rects: rects.length,
      animating: rects.filter((r) => r.getAnimations().length > 0).length,
      orb: !!document.querySelector('#view-disk-haritasi .scan-orb'),
    };
  });
  await page.waitForSelector('#dmBreadcrumb button', { timeout: 8000 });
  await page.waitForTimeout(700);

  // 2) Dolu klasör: karo sayısı, çizim süresi, tek Tab durağı, aria-label biçimi, canvas yok, listbox
  out.full = await page.evaluate(() => {
    const tiles = Array.from(document.querySelectorAll('#dmTreemap .dm-tile'));
    const tree = document.getElementById('dmTreemap');
    return {
      tiles: tiles.length,
      tabStops: document.querySelectorAll('#dmTreemap [tabindex="0"]').length,
      labelsOk: tiles.every((t) => /^.+, .+, yüzde \d+, .+/.test(t.getAttribute('aria-label'))),
      canvas: !!document.querySelector('canvas'),
      roles: [tree.getAttribute('role'), tree.getAttribute('aria-multiselectable')],
    };
  });
  Object.assign(out.full, await snapshot());

  // 3) Klavye: haritaya gir, oklarla gez, Home/End
  await page.evaluate(() => document.querySelector('#dmTreemap .dm-tile[tabindex="0"]').focus());
  const name = () => page.evaluate(() => document.activeElement.getAttribute('aria-label').split(',')[0]);
  const first = await name();
  await page.keyboard.press('ArrowRight');
  const second = await name();
  await page.keyboard.press('End');
  const last = await name();
  await page.keyboard.press('Home');
  const home = await name();
  out.keyboard = { first, second, last, home };

  // 4) Boş, tek öğe, korumalı, derin (en kötü çizim süresi) ve 150 dosyalı kök (60 karo + "… diğer 90 öğe" özet karosu)
  for (const scenario of ['empty', 'single', 'protected', 'deep', 'bulk']) {
    await open(scenario);
    await scan();
    out[scenario] = await snapshot();
  }

  const checks = {
    noScriptErrors: out.errors.length === 0,
    scanAnimationIsSvg: out.scanSvg.rects === 6 && out.scanSvg.animating === 6 && out.scanSvg.orb === false,
    treemapIsListboxNotCanvas: out.full.canvas === false && out.full.roles.join() === 'listbox,true',
    fullTiles: out.full.tiles === 10 && out.full.labelsOk,
    singleTabStop: out.full.tabStops === 1,
    renderBudget: out.full.renderMs < 16 && out.deep.renderMs < 16,
    keyboardRoving: out.keyboard.first !== out.keyboard.second && out.keyboard.home === out.keyboard.first && out.keyboard.last !== out.keyboard.first,
    emptyShowsIllustration: out.empty.tiles === 0 && out.empty.emptyShown === true,
    singleTile: out.single.tiles === 1 && out.single.emptyShown === false,
    protectedLocks: out.protected.locks >= 1,
    foldedTileIsLabelled: out.bulk.tiles === 61 && !!out.bulk.foldedLabel && out.bulk.foldedLabel.startsWith('… diğer 90 öğe'),
  };
  return { allPassed: Object.values(checks).every(Boolean), failed: Object.entries(checks).filter(([, ok]) => !ok).map(([name]) => name), checks, details: out };
}
```

Beklenen: `allPassed: true` (çizim 0,1–2,5 ms; derin senaryoda 12 karo, ~2,3 ms).

- [ ] **Adım 5: Görsel doğrulama** — `shots.js` betiğinin `OUT` sabitini `.playwright-mcp/shots/f4` yap (`mkdir -p` ile oluştur), çalıştır; `disk-haritasi-full-wide`, `disk-haritasi-full-compact`, `disk-haritasi-empty-wide`, `disk-haritasi-protected-wide` görüntülerini `Read` ile aç ve Faz 0 tabanıyla kıyasla: karolar SVG, tür ikonları sprite'tan, korunan karoda kilit, boş klasörde çizim, hero maskotu yeni.

- [ ] **Adım 6: Kapılar** — Bölüm 0.3 (+ `node --check ui/diskmap-logic.js`). Beklenen toplam: `603 passed (30 suites)`.

- [ ] **Adım 7: Commit**

```bash
/usr/bin/git add tests/ui_contract.rs ui/index.html ui/diskmap.js ui/assets/icons/disk_map.svg ui/assets/illustrations/disk_map_empty.svg ui/assets/vendor/tailwind.css
/usr/bin/git commit -m "feat(ui): svg disk map treemap with sprite icons and illustrations" -m "Co-Authored-By: Claude Sonnet 5.5 <noreply@anthropic.com>"
```

### Task 4.5: Hareket sistemi belgesi

**Dosyalar:** Değiştir: `notes/motion/motion-system.md` (§2 #13, §7.4)

- [ ] **Adım 1: Yamayı uygula**

<!-- patch:F4-docs -->
**Yama `F4-docs`** — dosyalar: `notes/motion/motion-system.md`. Kaydet: `.playwright-mcp/patches/F4-docs.patch`

```diff
--- a/notes/motion/motion-system.md
+++ b/notes/motion/motion-system.md
@@ -36,6 +36,7 @@
 | **10** | **Boş Durum** | `#dupEmptyState`, `#appsEmptyState`, boştaki maskotlar | Maskot görselleri (`.mascot-character`, hero logoları) | Boş durum maskotu ve robot konuşma balonu sakin nefes alma ve hafif salınım (`gentle bobbing & breathing`) yapar. | `animate-mascot-bob`, `mascotGentleBob` | `applyOperationMotion('empty_idle', mascotElement, { active: true })` | Maskot tamamen statik durur (`transform: none`). | Maskot koyu zemin üzerinde konturlarıyla net seçilir. |
 | **11** | **Düğme Durumları** (basma, klavye odağı, devre dışı, çalışıyor) | Tüm `<button>` öğeleri (global kural; işaretleme değişmez) | `button`, `button[aria-busy="true"]`, `button:disabled` | Gölgeli düğme basılınca 2 px çöker ve gölgesi kalkar; gölgesiz küçük düğme (ikon, çip, sekme) 0.96 ölçeklenir (geniş olanlar yalnız koyulaşır); klavye odağında 3 px mercan halka; devre dışı düğme %50 soluk ve `not-allowed`; çalışan düğme `progress` imleci, dönen ikon ve kısa etiket ("Taşınıyor…") gösterir, genişliği küçülmez (`min-width` kilidi). | `--focus-ring`, `--dur-press`, `.maccare-btn-label` | `MacCareMotion.setButtonBusy(btn, true, 'Taşınıyor…')` / `setButtonBusy(btn, false)` / `buttonReset(btn)` | Basma ve hover yer değiştirmez (`transform: none`); gölge anında kalkar, gölgesiz düğme `brightness(0.92)` (geniş olanlar `0.94`) olur. | Odak halkası `#FF8A8A`; basma ve devre dışı gölgesi, koyu gölge kuralları (`!important`) geçilerek kalkar. |
 | **12** | **Sonuç Yanıtı** (buton sonrası geri dönüş) | `showResultMotion(btn, ok, message, opts)` çağıran temizleme/taşıma akışları | Tetikleyici düğme + hemen altındaki satır içi bant | Başarıda düğme `data-state="success"` olur: mint dolgu soldan süpürür (450 ms), etiket "N öğe · X ✓"e sayaçla (520 ms) döner ve 2,4 sn sonra özgün içeriğine birebir geri yazılır; hatada düğme başarı göstermez, sarsılır ve altına uyarı bandı açılır. | `button[data-state="success"]`, `btnFillSweep`, `btnLabelIn`, `.maccare-btn-label` | `MacCareMotion.buttonResult(btn, ok, { label, metrics: { items, bytes } })`; `showResultMotion(btn, ok, message, { metrics })` | Sayaç yok: etiket anında son değerde; dolgu süpürmesi anında biter. | Başarı dolgusu `#7CF6EC`, yazı `#141C29` (`!important`: `html.dark .text-on-surface` gibi koyu tema yardımcıları mint dolguda yazıyı okunmaz kılıyordu), kontur `#F2EDE3`. |
+| **13** | **Disk Haritası Görselliği** (karo girişi, tarama birleşimi) | Disk Haritası → "Haritayı Çıkar" | `#dmTreemap` (SVG), `[data-scan-progress] .dm-scan` | Tarama sürerken 6 renkli karo yukarıdan düşüp birleşir (2,8 sn döngü); sonuçta karolar 30 ms aralıkla yaylanarak belirir; hover'da karo 1–2 px yükselir; boş klasörde maskot çizimi görünür. | `dmTileIn`, `dmAssemble`, `.dm-tile`, `#dmTreemap.enter` | `renderTreemap(true)` (`ui/diskmap.js`) | Giriş kademesi ve tarama döngüsü yok (`body.reduce-motion .dm-scan rect`). | Karo renkleri aynı; seçim halkası mercan. |

 ---

@@ -1210,3 +1211,10 @@
 - Satır içi bant, yatay (flex satırı) kartta bile kendi satırında açılır: dört yatay tarama kartı (Hızlı Temizlik, Tarayıcı, Uygulama, Başlangıç) `flex-wrap` taşır ve metin bloğu `flex-1 min-w-0` alır; metin ile düğme aynı satırda kalır, bant (`width: 100%`) alt satıra iner. Genel bir `flex-wrap` kuralı yoktur: tetikleyici düğmeyi yerinden sıçratıyor ve `max-height` taşıyan sütun kartını (Disk Haritası liste bölümü) iki sütuna bölüyordu; bandın `flex-basis: 100%` bildirimi de kalktı (sütun kartlarında yükseklik sayılıp bandı uzatıyordu: animasyonlu bantta 140 px (`inlineAlertDrop`'un `max-height` sınırı), hareketi azaltta 350 px). (Önceden vardı: Hızlı Temizlik kartında 800 px genişlikte bant 108 × 140 px dikey şeride sıkışıyor, mesaj harf harfe bölünüyordu; Faz 3 görsel kontrolünde bulundu, düzeltme F3b'de tamamlandı. `v3b` 20 bağlama noktasında 4 pencere genişliğinde bant açılınca öğelerin yerinden oynamadığını ölçer.)
 - Koyu tema: `html.dark .text-on-surface`, `.text-primary` gibi yardımcılar `!important` metin rengi verir; başarı yazısı mint dolguda okunsun diye `html.dark button[data-state="success"]` kuralı `color: #141C29 !important` taşır (`v3b` her düğmede kontrastı ölçer, ≥ 4,5:1).
 - Finder'da aç düğmesi başarı da gösterirse (`button[data-state="success"].animate-finder-launch`) dolgu süpürmesi ve halka yayılımı birlikte çalışır.
+
+### 7.4 Disk Haritası görselliği (§2 #13)
+
+- Treemap `<svg id="dmTreemap" role="listbox" aria-multiselectable="true">`; her karo `<g class="dm-tile" role="option" aria-selected aria-label="ad, boyut, yüzde N, tür[, korunan konum]">`. Harita **tek Tab durağıdır** (roving tabindex): ok tuşları karolar arasında gezer, Home/End uçlara gider, Enter klasöre girer, Backspace üst klasöre çıkar.
+- Yerleşim saf modülde (`ui/diskmap-logic.js`: `squarify`, `layoutCells`; Node testleri `tests/js/diskmap_logic.test.mjs`). İç hücreler yalnız `w > 90 ∧ h > 60` dizinlerde ve en çok 24 çocuk için üretilir; iç etiketler iç içe `<svg>` ile kırpılır. Çizim bütçesi < 16 ms (`performance.measure('dm-render')`; ölçülen 0,2–2,5 ms).
+- Animasyonlar: karo girişi `dmTileIn` (400 ms, `--i` × 30 ms kademe, `#dmTreemap.enter`), tarama birleşimi `dmAssemble` (2,8 sn döngü, yalnız Disk Haritası ilerleme panelinde), karo hover'ı 160 ms yay eğrisi. Hareketi azalt: `body.reduce-motion .dm-scan rect { animation: none }`; giriş kademesi küresel 0,001 ms kuralıyla anında biter.
+- Varlıklar: `ui/assets/icons/disk_map.svg` (hero), `ui/assets/illustrations/disk_map_empty.svg` (boş klasör); tür ikonları tek SVG sprite'tan (`#dm-i-*`, 12 sembol, `currentColor`).
```

- [ ] **Adım 2: Commit**

```bash
/usr/bin/git add notes/motion/motion-system.md
/usr/bin/git commit -m "docs(motion): document svg disk map visuals" -m "Co-Authored-By: Claude Sonnet 5.5 <noreply@anthropic.com>"
```

---

## Faz 5 — Seçim: tümünü seç + dokununca seç (G3)

**Kabul:** tek tık seçer, çift tık klasöre girer (ilk tıkın seçimi geri alınır); ⌘A / "Tümünü seç (N)" / Shift aralığı / Space / Esc çalışır; "Tümünü seç" hiçbir koşulda korunan, `folded` ya da salt-okunur kök öğeyi seçmez; seçimden sonra onay penceresi yine açılır; ≥ 100 öğede ek uyarı; seçim yokken taşı düğmesi devre dışı.

### Task 5.1: Seçim mantığı testleri (önce kırmızı)

**Dosyalar:** Değiştir: `tests/js/diskmap_logic.test.mjs` (11 → 22 test)

- [ ] **Adım 1: Yamayı uygula**

<!-- patch:F5-nodetests -->
**Yama `F5-nodetests`** — dosyalar: `tests/js/diskmap_logic.test.mjs`. Kaydet: `.playwright-mcp/patches/F5-nodetests.patch`

```diff
--- a/tests/js/diskmap_logic.test.mjs
+++ b/tests/js/diskmap_logic.test.mjs
@@ -4,7 +4,10 @@
 import { createRequire } from 'node:module';

 const require = createRequire(import.meta.url);
-const { squarify, layoutCells } = require('../../ui/diskmap-logic.js');
+const {
+  squarify, keyOf, layoutCells, isSelectable, coveringKey,
+  normalizeSelection, selectAll, rangeSelect, selectionTotals,
+} = require('../../ui/diskmap-logic.js');

 const area = (c) => c.w * c.h;
 const EPS = 1e-6;
@@ -109,3 +112,103 @@
   const capped = layoutCells([parent], { x: 0, y: 0, w: 500, h: 400 }, { innerMax: 5 });
   assert.equal(capped[0].inner.length, 5);
 });
+
+/* ------------------------------------------------------------------ seçim */
+const entry = (path, kind = 'file', allocated = 10, extra = {}) => {
+  const segments = path.split('/');
+  return { node: { name: segments[segments.length - 1], kind, allocated, protected: false, ...extra }, segments };
+};
+
+test('isSelectable: korumalı, folded ve salt-okunur kök seçilemez', () => {
+  assert.equal(isSelectable({ kind: 'file', protected: false }, true), true);
+  assert.equal(isSelectable({ kind: 'dir', protected: false }, true), true);
+  assert.equal(isSelectable({ kind: 'package', protected: false }, true), true);
+  assert.equal(isSelectable({ kind: 'file', protected: true }, true), false);
+  assert.equal(isSelectable({ kind: 'folded', protected: false }, true), false);
+  assert.equal(isSelectable({ kind: 'file', protected: false }, false), false);
+});
+
+test('keyOf / coveringKey: yol anahtarı ve ata bulma', () => {
+  assert.equal(keyOf(['a', 'b']), 'a/b');
+  const selection = new Map([['Movies', {}]]);
+  assert.equal(coveringKey(selection, 'Movies/x.mov'), 'Movies');
+  assert.equal(coveringKey(selection, 'Movies2/x.mov'), null, 'önek eşleşmesi ata değildir');
+  assert.equal(coveringKey(selection, 'Movies'), null, 'kendisi kendini kapsamaz');
+});
+
+test('normalizeSelection: kardeşler eklenir, girdi Map değişmez', () => {
+  const start = new Map();
+  const result = normalizeSelection(start, [entry('a'), entry('b')]);
+  assert.equal(result.selection.size, 2);
+  assert.equal(result.added, 2);
+  assert.equal(start.size, 0);
+});
+
+test('normalizeSelection: atası seçiliyse alt öğe engellenir', () => {
+  const first = normalizeSelection(new Map(), [entry('a', 'dir')]);
+  const second = normalizeSelection(first.selection, [entry('a/b')]);
+  assert.equal(second.selection.size, 1);
+  assert.equal(second.added, 0);
+  assert.deepEqual(second.blocked, [{ key: 'a/b', by: 'a' }]);
+});
+
+test('normalizeSelection: ata eklenince seçili torunlar emilir', () => {
+  const first = normalizeSelection(new Map(), [entry('a/b', 'file', 5), entry('a/c', 'file', 7), entry('z', 'file', 1)]);
+  const second = normalizeSelection(first.selection, [entry('a', 'dir', 12)]);
+  assert.deepEqual([...second.selection.keys()].sort(), ['a', 'z']);
+  assert.equal(second.absorbed, 2);
+  assert.equal(second.added, 1);
+});
+
+test('normalizeSelection: zaten seçili öğe tekrar eklenmez', () => {
+  const first = normalizeSelection(new Map(), [entry('a')]);
+  const again = normalizeSelection(first.selection, [entry('a')]);
+  assert.equal(again.added, 0);
+  assert.equal(again.selection.size, 1);
+});
+
+test('selectAll: korumalı ve folded öğeler hiçbir koşulda seçilmez', () => {
+  const entries = [
+    entry('x'),
+    entry('Library', 'dir', 50, { protected: true }),
+    entry('… 143 küçük dosya', 'folded'),
+    entry('y', 'dir'),
+  ];
+  const result = selectAll(entries, true, new Map());
+  assert.deepEqual([...result.selection.keys()].sort(), ['x', 'y']);
+  assert.equal(result.added, 2);
+  assert.equal(result.skippedProtected, 2);
+});
+
+test('selectAll: salt-okunur kökte hiçbir öğe seçilmez', () => {
+  const result = selectAll([entry('x'), entry('y')], false, new Map());
+  assert.equal(result.selection.size, 0);
+  assert.equal(result.added, 0);
+  assert.equal(result.skippedProtected, 2);
+});
+
+test('selectAll: üst klasörü seçiliyken tüm çocuklar engellenir', () => {
+  const start = normalizeSelection(new Map(), [entry('a', 'dir')]).selection;
+  const result = selectAll([entry('a/x'), entry('a/y')], true, start);
+  assert.equal(result.selection.size, 1);
+  assert.equal(result.added, 0);
+  assert.equal(result.blocked.length, 2);
+});
+
+test('rangeSelect: kapsayıcı aralık, ters yönde de, korumalıyı atlayarak', () => {
+  const entries = [entry('a'), entry('b'), entry('c', 'file', 10, { protected: true }), entry('d'), entry('e')];
+  const forward = rangeSelect(entries, 1, 3, true, new Map());
+  assert.deepEqual([...forward.selection.keys()].sort(), ['b', 'd']);
+  const backward = rangeSelect(entries, 4, 3, true, new Map());
+  assert.deepEqual([...backward.selection.keys()].sort(), ['d', 'e']);
+  const clamped = rangeSelect(entries, -5, 99, true, new Map());
+  assert.equal(clamped.selection.size, 4);
+});
+
+test('selectionTotals: emilen torunlar çift sayılmaz', () => {
+  const first = normalizeSelection(new Map(), [entry('a/b', 'file', 5), entry('a/c', 'file', 7)]);
+  assert.deepEqual(selectionTotals(first.selection), { count: 2, bytes: 12 });
+  const second = normalizeSelection(first.selection, [entry('a', 'dir', 12)]);
+  assert.deepEqual(selectionTotals(second.selection), { count: 1, bytes: 12 });
+  assert.deepEqual(selectionTotals(new Map()), { count: 0, bytes: 0 });
+});
```

- [ ] **Adım 2: Kırmızıyı gör**

```bash
node --test tests/js/diskmap_logic.test.mjs
```

Beklenen: `ℹ tests 22`, `ℹ pass 11`, `ℹ fail 11`; başarısız 11 test `isSelectable`, `coveringKey`, `normalizeSelection`, `selectAll`, `rangeSelect` için `... is not a function` hatası verir

### Task 5.2: Seçim mantığı

**Dosyalar:** Değiştir: `ui/diskmap-logic.js` (`isSelectable`, `coveringKey`, `normalizeSelection`, `selectAll`, `rangeSelect`, `selectionTotals`)

- [ ] **Adım 1: Yamayı uygula**

<!-- patch:F5-logic -->
**Yama `F5-logic`** — dosyalar: `ui/diskmap-logic.js`. Kaydet: `.playwright-mcp/patches/F5-logic.patch`

```diff
--- a/ui/diskmap-logic.js
+++ b/ui/diskmap-logic.js
@@ -118,9 +118,92 @@
     });
   }

+  /* ----------------------------------------------------------------------
+   * Seçim mantığı (Faz 5). Seçim: Map<anahtar, { segments, name, bytes, isDir }>
+   * ---------------------------------------------------------------------- */
+  function isSelectable(node, writable) {
+    return !!writable && !node.protected && node.kind !== 'folded';
+  }
+
+  function isAncestorKey(ancestor, key) {
+    return key.length > ancestor.length && key.startsWith(`${ancestor}/`);
+  }
+
+  /** Seçili bir atası varsa onun anahtarı, yoksa null. */
+  function coveringKey(selection, key) {
+    for (const existing of selection.keys()) {
+      if (isAncestorKey(existing, key)) return existing;
+    }
+    return null;
+  }
+
+  function entryOf(node, segments) {
+    return {
+      segments,
+      name: node.name,
+      bytes: node.allocated || node.logical || 0,
+      isDir: node.kind === 'dir' || node.kind === 'package',
+    };
+  }
+
+  /**
+   * Adayları seçime ekler ve üst/alt çakışmasını normalleştirir. Girdi Map değişmez.
+   * candidates: [{ node, segments }] — hepsi seçilebilir varsayılır (çağıran süzer).
+   * Atası zaten seçiliyse aday ENGELLENİR; adayın seçili torunları varsa torunlar EMİLİR.
+   */
+  function normalizeSelection(selection, candidates) {
+    const next = new Map(selection);
+    const result = { selection: next, added: 0, absorbed: 0, blocked: [] };
+    candidates.forEach(({ node, segments }) => {
+      const key = keyOf(segments);
+      if (next.has(key)) return;
+      const cover = coveringKey(next, key);
+      if (cover) {
+        result.blocked.push({ key, by: cover });
+        return;
+      }
+      Array.from(next.keys()).forEach((existing) => {
+        if (isAncestorKey(key, existing)) {
+          next.delete(existing);
+          result.absorbed += 1;
+        }
+      });
+      next.set(key, entryOf(node, segments));
+      result.added += 1;
+    });
+    return result;
+  }
+
+  /** entries: [{ node, segments }] (görünen liste). Seçilemeyenler atlanır ve sayılır. */
+  function selectAll(entries, writable, selection) {
+    const selectable = entries.filter((entry) => isSelectable(entry.node, writable));
+    const result = normalizeSelection(selection, selectable);
+    result.skippedProtected = entries.length - selectable.length;
+    return result;
+  }
+
+  /** Shift+tık: anchor ile index arasındaki (kapsayıcı) aralığı seçer. */
+  function rangeSelect(entries, anchor, index, writable, selection) {
+    const lo = Math.max(0, Math.min(anchor, index));
+    const hi = Math.min(entries.length - 1, Math.max(anchor, index));
+    return selectAll(entries.slice(lo, hi + 1), writable, selection);
+  }
+
+  function selectionTotals(selection) {
+    let bytes = 0;
+    selection.forEach((entry) => { bytes += entry.bytes; });
+    return { count: selection.size, bytes };
+  }
+
   return {
     squarify,
     keyOf,
     layoutCells,
+    isSelectable,
+    coveringKey,
+    normalizeSelection,
+    selectAll,
+    rangeSelect,
+    selectionTotals,
   };
 });
```

Bütünlük — uygulamadan sonra `shasum -a 256 ui/diskmap-logic.js tests/js/diskmap_logic.test.mjs` şunu vermeli:

```text
79bd90ed7d1cc0337155453988c21e0f1b880a31bf9b0c457dfe0f2d31273ae0  ui/diskmap-logic.js
c3885c57375af07ec74e7c9e572fc29cb5e81e9c1c4c02cb9ff0bb9055135a53  tests/js/diskmap_logic.test.mjs
```

- [ ] **Adım 2: Yeşili gör**

```bash
node --test tests/js/diskmap_logic.test.mjs
rtk cargo test --test ui_logic
node --check ui/diskmap-logic.js
```

Beklenen: `ℹ tests 22`, `ℹ pass 22`, `ℹ fail 0`.

- [ ] **Adım 3: Commit**

```bash
/usr/bin/git add ui/diskmap-logic.js tests/js/diskmap_logic.test.mjs
/usr/bin/git commit -m "feat(ui): disk map selection logic with node tests" -m "Co-Authored-By: Claude Sonnet 5.5 <noreply@anthropic.com>"
```

### Task 5.3: Sözleşme testleri (önce kırmızı)

**Dosyalar:** Değiştir: `tests/ui_contract.rs`

- [ ] **Adım 1: Yamayı uygula**

<!-- patch:F5-tests -->
**Yama `F5-tests`** — dosyalar: `tests/ui_contract.rs`. Kaydet: `.playwright-mcp/patches/F5-tests.patch`

```diff
--- a/tests/ui_contract.rs
+++ b/tests/ui_contract.rs
@@ -1666,5 +1666,103 @@
         ".w-6{width:1.5rem}",
     ] {
         assert!(TAILWIND_CSS.contains(rule), "tailwind.css {rule} içermeli");
+    }
+}
+
+/// Faz 5: seçim dokununca olur (tek tık seçer, çift tık klasöre girer); "tümünü seç",
+/// "seçimi temizle" ve Shift+tık aralığı var; dokunma hedefi en az 44 px.
+#[test]
+fn disk_map_selection_is_tap_to_select() {
+    let pane = pane_body(INDEX_HTML, "view-disk-haritasi");
+    let results = element_with_attr(pane, "data-scan-results");
+    for id in [
+        "dmListHeader",
+        "dmSelectAll",
+        "dmSelectAllLabel",
+        "dmClearSelection",
+        "dmListHint",
+    ] {
+        assert!(
+            results.contains(&format!("id=\"{id}\"")),
+            "{id} sonuç içinde"
+        );
+    }
+    assert!(
+        results.contains("Tümünü seç"),
+        "başlıkta Tümünü seç etiketi olmalı"
+    );
+    for needle in [
+        ".dm-row { min-height: 44px;",
+        ".dm-row.is-selected {",
+        "html.dark .dm-row.is-selected {",
+    ] {
+        assert!(INDEX_HTML.contains(needle), "index.html {needle} içermeli");
+    }
+    // Harita karosu ve liste satırı aynı işlevden geçer.
+    assert!(DISKMAP_JS.contains("activateEntry(childEntries(), index, 'tile', event)"));
+    assert!(
+        DISKMAP_JS
+            .contains("activateEntry(currentChildren(), Number(row.dataset.row), 'row', event)")
+    );
+    let activate = js_function_body(DISKMAP_JS, "function activateEntry(");
+    assert!(
+        activate.contains("event.detail >= 2"),
+        "çift tık klasöre girer"
+    );
+    assert!(
+        activate.contains("tapUndo"),
+        "çift tığın ilk seçimi geri alınır"
+    );
+    assert!(activate.contains("rangeSelect("), "Shift+tık aralık seçer");
+    // Klavye kısayolları yazı alanlarını ve onay penceresini bozmaz.
+    for needle in [
+        "const isEditable",
+        "yalnız yüklü ${selectableEntries.length} öğe seçilir",
+        "$('confirmModal')",
+        "event.key.toLowerCase() === 'a'",
+        "paneVisible()",
+    ] {
+        assert!(DISKMAP_JS.contains(needle), "diskmap.js {needle} içermeli");
     }
 }
+
+/// Faz 5 güvenlik: seçim işlevleri yalnız seçimi değiştirir; taşıma tek yoldan ve ayrı
+/// onaydan sonra çalışır; korunan/folded öğeler tek karar noktasında elenir.
+#[test]
+fn disk_map_selection_never_skips_confirmation() {
+    for signature in [
+        "function activateEntry(",
+        "function toggleEntry(",
+        "function applySelection(",
+        "function selectAllVisible(",
+        "function deselectVisible(",
+        "function clearSelection(",
+    ] {
+        let body = js_function_body(DISKMAP_JS, signature);
+        for forbidden in ["invokeTauri", "trashSelected(", "showConfirmModal("] {
+            assert!(
+                !body.contains(forbidden),
+                "{signature} {forbidden} çağırmamalı"
+            );
+        }
+    }
+    assert_eq!(DISKMAP_JS.matches("'trash_disk_map_items'").count(), 1);
+    let trash = js_function_body(DISKMAP_JS, "async function trashSelected(");
+    let confirm = trash
+        .find("showConfirmModal(")
+        .expect("onay penceresi olmalı");
+    let invoke = trash
+        .find("'trash_disk_map_items'")
+        .expect("taşıma çağrısı olmalı");
+    assert!(confirm < invoke, "onay, taşıma çağrısından önce gelmeli");
+    assert!(trash.contains("BULK_WARN_COUNT"), "çok sayıda öğe uyarısı");
+    assert!(DISKMAP_JS.contains("const READONLY_MESSAGE"));
+    assert!(
+        DISKMAP_JS.contains("const FOLDED_MESSAGE"),
+        "özet satırı (… diğer N öğe) için ayrı mesaj olmalı"
+    );
+    assert!(
+        DISKMAP_LOGIC_JS.contains("!node.protected && node.kind !== 'folded'"),
+        "korunan/folded öğeler tek karar noktasında elenir"
+    );
+}
```

- [ ] **Adım 2: Kırmızıyı gör**

```bash
rtk cargo test --test ui_contract
```

Beklenen: `disk_map_selection_is_tap_to_select` ve `disk_map_selection_never_skips_confirmation` başarısız (`function activateEntry( bulunamadı`, `dmListHeader` yok).

### Task 5.4: Seçim arayüzü

**Dosyalar:** Değiştir: `ui/index.html` (liste başlığı, ipucu, satır stilleri, harita `aria-label`'ı), `ui/diskmap.js` (`activateEntry`, `toggleEntry`, `selectAllVisible`, `deselectVisible`, `clearSelection`, `applySelection`, klavye, onay uyarıları)

- [ ] **Adım 1: Yamayı uygula**

<!-- patch:F5-impl -->
**Yama `F5-impl`** — dosyalar: `ui/index.html`, `ui/diskmap.js`. Kaydet: `.playwright-mcp/patches/F5-impl.patch`

```diff
--- a/ui/index.html
+++ b/ui/index.html
@@ -649,7 +649,10 @@
     body.reduce-motion .dm-scan rect { animation: none !important; }
     #dmTooltip { position: absolute; pointer-events: none; z-index: 20; max-width: 320px; }
     .dm-bar { display: inline-block; height: 6px; border-radius: 9999px; background: #2C3442; opacity: .85; min-width: 2px; max-width: 45%; }
-    .dm-row.is-hover { background: #FFF4DC; }
+    .dm-row { min-height: 44px; cursor: pointer; touch-action: manipulation; transition: background-color 150ms var(--ease-smooth), border-color 150ms var(--ease-smooth); }
+    .dm-row:hover, .dm-row.is-hover { background: #FFF4DC; }
+    .dm-row.is-selected { background: #CFF7F3; border-color: #2C3442; }
+    html.dark .dm-row.is-selected { background: #17403D; border-color: #F2EDE3; }
     @media (max-width: 940px) { .dm-split { grid-template-columns: minmax(0, 1fr) !important; } }

     /* (14) DÜĞME DURUMLARI (spec 2026-10-17 Faz 2): basma, klavye odağı, devre dışı, çalışıyor.
@@ -1358,7 +1361,7 @@
           <p id="dmIssuesNote" hidden class="font-body-sm text-body-sm text-on-surface-variant"></p>
           <div class="dm-split grid gap-4" style="grid-template-columns: minmax(0, 3fr) minmax(0, 2fr);">
             <section aria-label="Klasör ağırlık haritası" class="bg-surface-container-lowest border-2 border-[#2C3442] rounded-2xl p-3 shadow-[3px_3px_0px_#2C3442] dm-canvas-wrap" style="height: 440px;">
-              <svg id="dmTreemap" role="listbox" aria-multiselectable="true" aria-label="Klasör ağırlık haritası: ok tuşlarıyla gez, Enter klasöre girer, sağ tık yukarı çıkar"></svg>
+              <svg id="dmTreemap" role="listbox" aria-multiselectable="true" aria-label="Klasör ağırlık haritası: tek tık seçer, çift tık ya da Enter klasöre girer, ok tuşlarıyla gez, sağ tık yukarı çıkar"></svg>
               <div id="dmMapEmpty" hidden class="absolute inset-0 flex flex-col items-center justify-center gap-2 pointer-events-none">
                 <img alt="" aria-hidden="true" class="w-48 h-auto" src="assets/illustrations/disk_map_empty.svg">
                 <p class="font-body-sm text-body-sm text-on-surface-variant">Bu klasörde yer kaplayan öğe yok</p>
@@ -1371,6 +1374,14 @@
                 <button type="button" role="tab" data-tab="top" aria-selected="false" class="px-2.5 py-1.5 rounded-lg bg-surface-container-lowest font-label-sm text-label-sm uppercase font-bold border border-[#2C3442]/30 hover:bg-[#FFF8EC] cursor-pointer">Büyük Dosyalar</button>
                 <button type="button" role="tab" data-tab="kinds" aria-selected="false" class="px-2.5 py-1.5 rounded-lg bg-surface-container-lowest font-label-sm text-label-sm uppercase font-bold border border-[#2C3442]/30 hover:bg-[#FFF8EC] cursor-pointer">Türler</button>
               </div>
+              <div id="dmListHeader" hidden class="flex items-center justify-between gap-2 flex-wrap px-1">
+                <label class="flex items-center gap-2 cursor-pointer font-label-sm text-label-sm uppercase font-bold text-on-surface">
+                  <input id="dmSelectAll" type="checkbox" aria-label="Görünen tüm öğeleri seç" class="w-4 h-4 accent-[#4ECDC4] border border-[#2C3442] shrink-0">
+                  <span id="dmSelectAllLabel">Tümünü seç</span>
+                </label>
+                <button id="dmClearSelection" type="button" disabled class="px-2.5 py-1.5 rounded-lg bg-surface-container-lowest font-label-sm text-label-sm uppercase font-bold border border-[#2C3442]/30 hover:bg-[#FFF8EC] cursor-pointer">Seçimi temizle</button>
+              </div>
+              <p id="dmListHint" class="px-1 font-body-sm text-body-sm text-on-surface-variant">Tek tık seçer · çift tık klasöre girer</p>
               <div id="dmList" role="list" class="flex flex-col gap-1.5 overflow-y-auto min-h-0 pr-1"></div>
             </section>
           </div>
--- a/ui/diskmap.js
+++ b/ui/diskmap.js
@@ -16,7 +16,12 @@
   const MIN_LABEL_H = 20;
   const SIZE_LINE_MIN_H = 36;

-  const { layoutCells, keyOf } = window.MacCareDiskMapLogic;
+  const {
+    layoutCells, keyOf, isSelectable, normalizeSelection, selectAll, rangeSelect, selectionTotals,
+  } = window.MacCareDiskMapLogic;
+  const BULK_WARN_COUNT = 100;
+  const READONLY_MESSAGE = 'Bu disk yalnız analiz için açık: taşıma kapalı.';
+  const FOLDED_MESSAGE = 'Bu satır birçok küçük öğenin özeti: tek tek seçilemez.';

   const KIND_COLORS = {
     dir: '#FFE9C7',
@@ -67,6 +72,8 @@
     tab: 'folders',
     hover: -1,
     focus: 0,
+    anchorKey: '',
+    tapUndo: null,
     busy: false,
     showAll: false,
   };
@@ -87,7 +94,7 @@
   }

   function selectable(node) {
-    return state.writable && !node.protected && node.kind !== 'folded';
+    return isSelectable(node, state.writable);
   }

   /* ----------------------------------------------------------------------
@@ -212,7 +219,9 @@
     document.querySelectorAll('#dmList .dm-row').forEach((row) => {
       const entry = entries[Number(row.dataset.row)];
       const box = row.querySelector('input[data-select]');
-      if (entry && box) box.checked = state.selection.has(keyOf(entry.segments));
+      const on = !!entry && state.selection.has(keyOf(entry.segments));
+      row.classList.toggle('is-selected', on);
+      if (box) box.checked = on;
     });
     renderSelection();
   }
@@ -273,7 +282,7 @@
     const drill = isDir ? `<button type="button" data-drill="${index}" aria-label="${esc(node.name)} klasörüne gir" class="w-7 h-7 rounded-lg border border-[#2C3442]/30 hover:bg-[#FFF8EC] flex items-center justify-center cursor-pointer shrink-0"><span class="material-symbols-outlined text-[16px]" aria-hidden="true">chevron_right</span></button>` : '';
     const reveal = node.kind === 'folded' ? '' : `<button type="button" data-reveal="${index}" aria-label="${esc(node.name)} öğesini Finder'da göster" class="w-7 h-7 rounded-lg border border-[#2C3442]/30 hover:bg-[#FFF8EC] flex items-center justify-center cursor-pointer shrink-0"><span class="material-symbols-outlined text-[16px]" aria-hidden="true">folder_open</span></button>`;
     return [
-      `<div role="listitem" data-row="${index}" class="dm-row flex items-center gap-2 p-2 rounded-xl border border-[#2C3442]/15 bg-surface-container-lowest">`,
+      `<div role="listitem" data-row="${index}" class="dm-row${checked ? ' is-selected' : ''} flex items-center gap-2 p-2 rounded-xl border border-[#2C3442]/15 bg-surface-container-lowest">`,
       checkbox,
       `<span class="w-7 h-7 rounded-lg border border-[#2C3442] flex items-center justify-center shrink-0" style="background:${KIND_COLORS[kind] || KIND_COLORS.other};color:#2C3442"><svg class="dm-ico" width="16" height="16" aria-hidden="true" focusable="false"><use href="#dm-i-${kind}"></use></svg></span>`,
       '<div class="flex-1 min-w-0">',
@@ -327,16 +336,43 @@
   function renderSelection() {
     const summary = $('dmSelectionSummary');
     const button = $('dmTrashBtn');
-    let total = 0;
-    state.selection.forEach((entry) => { total += entry.bytes; });
+    const totals = selectionTotals(state.selection);
     if (summary) {
-      summary.textContent = state.selection.size
-        ? `Seçili: ${state.selection.size} öğe · ${bytes(total)}`
+      summary.textContent = totals.count
+        ? `Seçili: ${totals.count} öğe · ${bytes(totals.bytes)}`
         : (state.writable ? 'Seçili öğe yok' : 'Bu disk yalnız analiz: taşıma kapalı');
     }
-    if (button) button.disabled = state.busy || !state.writable || state.selection.size === 0;
+    if (button) button.disabled = state.busy || !state.writable || totals.count === 0;
+    updateSelectAllUi();
   }

+  /** Liste başlığı: üç durumlu "Tümünü seç", temizle düğmesi ve ipucu (Türler sekmesinde gizli). */
+  function updateSelectAllUi() {
+    const header = $('dmListHeader');
+    const box = $('dmSelectAll');
+    if (!header || !box) return;
+    const entries = state.node ? currentChildren() : [];
+    header.hidden = state.tab === 'kinds' || entries.length === 0;
+    if (header.hidden) return;
+    const selectableEntries = entries.filter((entry) => selectable(entry.node));
+    const selected = selectableEntries.filter((entry) => state.selection.has(keyOf(entry.segments))).length;
+    box.disabled = state.busy || selectableEntries.length === 0;
+    box.checked = selectableEntries.length > 0 && selected === selectableEntries.length;
+    box.indeterminate = selected > 0 && selected < selectableEntries.length;
+    const label = $('dmSelectAllLabel');
+    if (label) label.textContent = `Tümünü seç (${selectableEntries.length})`;
+    const clear = $('dmClearSelection');
+    if (clear) clear.disabled = state.busy || state.selection.size === 0;
+    const hint = $('dmListHint');
+    if (hint) {
+      const loaded = ((state.node && state.node.children) || []).filter((child) => child.kind !== 'folded').length;
+      const truncated = state.tab === 'folders' && (state.node.childCount || 0) > loaded && !state.showAll;
+      hint.textContent = truncated
+        ? `Tek tık seçer · çift tık klasöre girer · yalnız yüklü ${selectableEntries.length} öğe seçilir ("Tüm öğeleri göster" ile gerisini yükle).`
+        : 'Tek tık seçer · çift tık klasöre girer';
+    }
+  }
+
   function renderTabs() {
     const tabs = Array.from(document.querySelectorAll('#dmTabs [data-tab]'));
     tabs.forEach((tab) => {
@@ -363,24 +399,129 @@
         note.setAttribute('hidden', '');
       }
     }
+  }
+
+  /** Haritadaki karoların karşılığı: geçerli klasörün çocukları (sekmeden bağımsız). */
+  function childEntries() {
+    return ((state.node && state.node.children) || []).map((child) => ({ node: child, segments: state.path.concat(child.name) }));
   }

+  /** Görünen listenin öğeleri: Klasörler / Büyük Dosyalar sekmesi (Türler seçilemez). */
   function currentChildren() {
+    if (state.tab === 'kinds') return [];
     if (state.tab === 'top') {
       return state.topFiles.map((file) => ({ node: { name: file.path.join('/'), kind: file.kind === 'package' ? 'package' : 'file', allocated: file.allocated, logical: file.logical, protected: file.protected }, segments: file.path }));
     }
-    return (state.node.children || []).map((child) => ({ node: child, segments: state.path.concat(child.name) }));
+    return childEntries();
   }

-  function toggleSelect(index, checked) {
-    const entry = currentChildren()[index];
-    if (!entry || !selectable(entry.node)) return;
+  /* ----------------------------------------------------------------------
+   * Seçim (spec Faz 5): tek dokunuş seçer, çift tık girer; tümünü seç; Shift+tık aralık.
+   * Mantık saf modülde (diskmap-logic.js); burada yalnız arayüze bağlanır.
+   * ---------------------------------------------------------------------- */
+  function notify(message) {
+    ui().motion.showInlineAlert($('dmList'), message, 'warning', 3500);
+  }
+
+  function shakeEntry(index, source) {
+    if (ui().motion.isReduceMotionActive()) return;
+    const selector = source === 'tile' ? `#dmTreemap .dm-tile[data-index="${index}"]` : `#dmList .dm-row[data-row="${index}"]`;
+    const el = document.querySelector(selector);
+    if (!el) return;
+    el.classList.add('animate-shake');
+    setTimeout(() => el.classList.remove('animate-shake'), 540);
+  }
+
+  function describeSelection(result) {
+    const parts = [];
+    if (result.added) parts.push(`${result.added} öğe seçildi`);
+    if (result.absorbed) parts.push(`${result.absorbed} alt öğe üst klasöre katıldı`);
+    if (result.blocked && result.blocked.length) parts.push(`${result.blocked.length} öğe, seçili üst klasörün içinde olduğu için eklenmedi`);
+    if (result.skippedProtected) parts.push(`${result.skippedProtected} korunan veya özet satırı atlandı`);
+    return parts.join(' · ');
+  }
+
+  /** Seçim sonucunu uygular; yalnız dikkat çeken durumlar (emilme, engel, atlanan) satır içi bantla bildirilir. */
+  function applySelection(result) {
+    state.selection = result.selection;
+    syncSelectionView();
+    if (!state.writable) {
+      notify(READONLY_MESSAGE); // salt-okunur kökte hiçbir öğe seçilemez; "korunan" demek yanıltır
+    } else if (result.absorbed || (result.blocked && result.blocked.length) || result.skippedProtected) {
+      notify(`${describeSelection(result)}.`);
+    }
+  }
+
+  /** entries: dokunulan listenin öğeleri (harita: childEntries, liste: currentChildren); on: true seç, false bırak, yoksa değiştir. */
+  function toggleEntry(entries, index, source, on) {
+    const entry = entries[index];
+    if (!entry) return;
+    if (!selectable(entry.node)) {
+      if (!state.writable) notify(READONLY_MESSAGE);
+      else notify(entry.node.kind === 'folded' ? FOLDED_MESSAGE : 'Korunan konum: seçilemez, taşınamaz.');
+      shakeEntry(index, source);
+      return;
+    }
     const key = keyOf(entry.segments);
-    if (checked) state.selection.set(key, { segments: entry.segments, name: entry.node.name, bytes: entry.node.allocated || entry.node.logical || 0, isDir: entry.node.kind === 'dir' || entry.node.kind === 'package' });
-    else state.selection.delete(key);
+    const wantOn = on === undefined ? !state.selection.has(key) : on;
+    if (wantOn) {
+      applySelection(normalizeSelection(state.selection, [entry]));
+    } else {
+      const next = new Map(state.selection);
+      next.delete(key);
+      state.selection = next;
+      syncSelectionView();
+    }
+  }
+
+  /**
+   * Tek dokunuş seçer / bırakır; Shift+tık aralık seçer; klasörde çift tık içine girer.
+   * Çift tığın ilk tıkı klasörü seçmişti: girmeden önce geri alınır (aksi hâlde içeride
+   * seçtiğin dosya "seçili üst klasörün içinde" diye reddedilirdi).
+   */
+  function activateEntry(entries, index, source, event) {
+    if (state.busy) return;
+    const entry = entries[index];
+    if (!entry) return;
+    const key = keyOf(entry.segments);
+    const anchor = state.anchorKey ? entries.findIndex((item) => keyOf(item.segments) === state.anchorKey) : -1;
+    if (event.shiftKey && anchor >= 0 && anchor !== index) {
+      applySelection(rangeSelect(entries, anchor, index, state.writable, state.selection));
+      return;
+    }
+    if (event.detail >= 2 && entry.node.kind === 'dir') {
+      if (state.tapUndo && state.tapUndo.key === key) {
+        state.selection = state.tapUndo.selection;
+        syncSelectionView();
+      }
+      drill(entry.segments);
+      return;
+    }
+    state.anchorKey = key;
+    state.tapUndo = { key, selection: state.selection }; // Map hep yenisiyle değişir: referans = anlık görüntü
+    toggleEntry(entries, index, source);
+  }
+
+  function selectAllVisible() {
+    const entries = currentChildren();
+    if (!entries.length || state.busy) return;
+    applySelection(selectAll(entries, state.writable, state.selection));
+  }
+
+  function deselectVisible() {
+    const next = new Map(state.selection);
+    currentChildren().forEach((entry) => next.delete(keyOf(entry.segments)));
+    state.selection = next;
     syncSelectionView();
   }

+  function clearSelection() {
+    if (!state.selection.size) return;
+    state.selection = new Map();
+    state.anchorKey = '';
+    syncSelectionView();
+  }
+
   /* ----------------------------------------------------------------------
    * IPC: tarama, çocuklar, taşıma, Finder
    * ---------------------------------------------------------------------- */
@@ -409,6 +550,7 @@
       const el = $(id);
       if (el) el.disabled = busy || (id === 'dmTrashBtn' && (!state.writable || state.selection.size === 0));
     });
+    updateSelectAllUi();
   }

   async function startScan(trigger) {
@@ -452,6 +594,8 @@
       state.kinds = data.kinds || [];
       state.issues = data.issues || [];
       state.selection = new Map();
+      state.anchorKey = '';
+      state.tapUndo = null;
       state.tab = 'folders';
       state.hover = -1;
       state.showAll = false;
@@ -473,11 +617,16 @@
     let total = 0;
     entries.forEach((entry) => { total += entry.bytes; });
     const hasDir = entries.some((entry) => entry.isDir);
+    const warnings = [];
+    if (hasDir) warnings.push('Klasörler tüm içerikleriyle birlikte taşınır.');
+    if (entries.length >= BULK_WARN_COUNT) warnings.push(`Çok sayıda öğe seçili (${entries.length}). Listeyi gözden geçirdiğinizden emin olun.`);
+    const details = entries.slice(0, 20).map((entry) => `${state.displayRoot}/${entry.segments.join('/')}`);
+    if (entries.length > 20) details.push(`… ve ${entries.length - 20} öğe daha`);
     const confirmed = await ui().showConfirmModal({
       title: 'Çöp Sepeti\'ne taşı',
       description: `${entries.length} öğe (${bytes(total)}) macOS Çöp Sepeti'ne taşınacak. Kalıcı silme yapılmaz; Finder'dan geri alabilirsin.`,
-      warningText: hasDir ? 'Klasörler tüm içerikleriyle birlikte taşınır.' : null,
-      details: entries.slice(0, 20).map((entry) => `${state.displayRoot}/${entry.segments.join('/')}`),
+      warningText: warnings.length ? warnings.join(' ') : null,
+      details,
       confirmText: 'Onayla ve Çöpe Taşı',
     });
     if (!confirmed) return;
@@ -574,6 +723,8 @@
     $('dmRescanBtn')?.addEventListener('click', () => {
       if (state.busy) return;
       state.selection = new Map();
+      state.anchorKey = '';
+      state.tapUndo = null;
       state.node = null;
       state.root = null;
       state.scanId = null;
@@ -602,7 +753,9 @@
     const list = $('dmList');
     list?.addEventListener('change', (event) => {
       const input = event.target;
-      if (input && input.dataset && input.dataset.select !== undefined) toggleSelect(Number(input.dataset.select), input.checked);
+      if (!input || !input.dataset || input.dataset.select === undefined) return;
+      if (state.busy) { input.checked = !input.checked; return; }
+      toggleEntry(currentChildren(), Number(input.dataset.select), 'row', input.checked);
     });
     list?.addEventListener('click', async (event) => {
       const drillBtn = event.target.closest('[data-drill]');
@@ -616,7 +769,11 @@
       if (event.target.closest('[data-show-all]')) {
         state.showAll = true;
         await loadNode(state.path, 0);
+        return;
       }
+      if (event.target.closest('input[data-select]')) return; // onay kutusu 'change' ile işlenir
+      const row = event.target.closest('.dm-row');
+      if (row) activateEntry(currentChildren(), Number(row.dataset.row), 'row', event);
     });
     list?.addEventListener('mouseover', (event) => {
       const row = event.target.closest('[data-row]');
@@ -640,11 +797,8 @@
       const tile = event.target.closest('.dm-tile');
       if (!tile) return;
       const index = Number(tile.dataset.index);
-      const child = state.node.children[index];
       setRoving(index);
-      // Faz 4: davranış canvas'takiyle aynı (klasör → gir, dosya/paket → seç); Faz 5 bunu değiştirir.
-      if (child.kind === 'dir') drill(state.path.concat(child.name));
-      else if (selectable(child) && state.tab === 'folders') toggleSelect(index, !state.selection.has(keyOf(state.path.concat(child.name))));
+      activateEntry(childEntries(), index, 'tile', event);
     });
     svg?.addEventListener('contextmenu', (event) => {
       event.preventDefault();
@@ -663,6 +817,9 @@
         event.preventDefault();
         const next = neighbourTile(index, moves.get(event.key));
         if (next >= 0) focusTile(next);
+      } else if (event.key === ' ') {
+        event.preventDefault(); // sayfa kaymasın; Space = seç / bırak (Shift+Space aralık)
+        activateEntry(childEntries(), index, 'tile', { shiftKey: event.shiftKey, detail: 1 });
       } else if (event.key === 'Enter') {
         event.preventDefault();
         const child = state.node.children[index];
@@ -670,19 +827,35 @@
       }
     });

+    // Yazı alanları klavyeyi kendine alır; onay kutusu/radyo/düğme almaz.
+    const isEditable = (target) => !!target && (
+      target.isContentEditable
+      || target.tagName === 'TEXTAREA'
+      || target.tagName === 'SELECT'
+      || (target.tagName === 'INPUT' && !['checkbox', 'radio', 'button'].includes(target.type))
+    );
     document.addEventListener('keydown', (event) => {
-      if (!paneVisible() || !state.node || state.busy) return;
-      const target = event.target;
-      if (target && (target.tagName === 'INPUT' || target.tagName === 'TEXTAREA' || target.tagName === 'SELECT')) return;
-      if (event.key === 'Backspace' && state.path.length) {
+      if (!paneVisible() || !state.node || state.busy || isEditable(event.target)) return;
+      const modal = $('confirmModal');
+      if (modal && !modal.classList.contains('hidden')) return; // onay penceresi klavyeyi kendine alır
+      if ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === 'a') {
         event.preventDefault();
+        selectAllVisible();
+      } else if (event.key === 'Backspace' && state.path.length) {
+        event.preventDefault();
         drill(state.path.slice(0, -1));
-      } else if (event.key === 'Escape' && state.selection.size) {
-        state.selection = new Map();
-        syncSelectionView();
+      } else if (event.key === 'Escape') {
+        clearSelection();
       }
     });

+    $('dmSelectAll')?.addEventListener('change', (event) => {
+      if (state.busy) { event.target.checked = !event.target.checked; return; }
+      if (event.target.checked) selectAllVisible();
+      else deselectVisible();
+    });
+    $('dmClearSelection')?.addEventListener('click', () => { if (!state.busy) clearSelection(); });
+
     if (typeof ResizeObserver === 'function' && svg) {
       new ResizeObserver(() => { if (paneVisible()) renderTreemap(false); }).observe(svg.parentElement);
     }
```

Bütünlük — uygulamadan sonra `shasum -a 256 ui/index.html ui/diskmap.js tests/ui_contract.rs` şunu vermeli:

```text
f4ea2d1b93deb90f5545686f8c147bd8ea5df81956a008ff8561c56b8113ff6f  ui/index.html
4c75dbf128b9237981edf6284689af11f6a5360d0dbd2b7ae78ec987e2662a59  ui/diskmap.js
10d7375998acf2e4595b4870b5141573c15b051ae8268fbeeceb595326a12654  tests/ui_contract.rs
```

- [ ] **Adım 2: Yeşili gör**

```bash
rtk cargo test --test ui_contract
node --check ui/diskmap.js
```

Beklenen: ui_contract 42 test geçer.

- [ ] **Adım 3: Tarayıcı doğrulaması** — `.playwright-mcp/v5.js` (27 kontrol; 3 görüntü üretir):

`.playwright-mcp/v5.js`:

```js
async (page) => {
  const BASE = 'http://127.0.0.1:8766'; // önizleme sunucusu, ör. http://127.0.0.1:8766
  const SHOTS = '/Users/batuhan/Desktop/Projeler/ccleaner-pro-rebuild/.claude/worktrees/hareket-buton-disk-haritasi/.playwright-mcp/shots/f5'; // ekran görüntüsü klasörü (mutlak yol; yoksa oluşturulur)
  const out = { errors: [] };
  page.on('pageerror', (e) => out.errors.push(String(e)));
  const stubUrl = `${BASE}/tools/ui-preview-stub.js`;
  const open = async (scenario) => {
    await page.goto(`${BASE}/ui/index.html?v=${Date.now()}#disk-haritasi`, { waitUntil: 'load' });
    await page.evaluate((src) => new Promise((res, rej) => {
      const s = document.createElement('script');
      s.src = src;
      s.onload = res;
      s.onerror = rej;
      document.head.appendChild(s);
    }), stubUrl);
    await page.evaluate((name) => window.__MC_STUB__.setScenario(name), scenario);
    await page.click('#dmScanBtn');
    await page.waitForSelector('#dmBreadcrumb button', { timeout: 8000 });
    await page.waitForTimeout(700);
  };
  const tile = (name) => page.locator(`#dmTreemap .dm-tile[aria-label^="${name},"]`);
  const summary = () => page.textContent('#dmSelectionSummary');
  const path = () => page.evaluate(() => Array.from(document.querySelectorAll('#dmBreadcrumb button')).map((b) => b.textContent));
  const bands = () => page.evaluate(() => Array.from(document.querySelectorAll('.maccare-inline-alert'))
    .map((b) => b.textContent.trim().replace(/\s+/g, ' ')).filter((t) => !t.includes('Ayarlar yüklenemedi')));
  const clearBands = () => page.evaluate(() => document.querySelectorAll('.maccare-inline-alert').forEach((b) => b.remove()));
  const selectedRows = () => page.evaluate(() => Array.from(document.querySelectorAll('#dmList .dm-row.is-selected'))
    .map((r) => r.querySelector('span.font-bold').textContent));
  const header = () => page.evaluate(() => {
    const box = document.getElementById('dmSelectAll');
    return {
      hidden: document.getElementById('dmListHeader').hidden,
      checked: box.checked,
      indeterminate: box.indeterminate,
      disabled: box.disabled,
      label: document.getElementById('dmSelectAllLabel').textContent,
      clearDisabled: document.getElementById('dmClearSelection').disabled,
    };
  });
  await page.setViewportSize({ width: 1280, height: 800 });

  /* ---- A) Dolu klasör: dokunma, çift tık, ⌘A, Shift aralığı, korunan, emilme, engel ---- */
  await open('full');
  out.hint = await page.textContent('#dmListHint');
  out.headerAtStart = await header();
  await tile('podcast-arsiv.m4a').click();
  out.tap = { summary: await summary(), tileOn: await tile('podcast-arsiv.m4a').getAttribute('aria-selected'), rows: await selectedRows() };
  await tile('podcast-arsiv.m4a').click();
  out.untap = await summary();
  await tile('Movies').dblclick();
  await page.waitForTimeout(400);
  out.dbl = { path: await path(), summary: await summary(), trashDisabled: await page.evaluate(() => document.getElementById('dmTrashBtn').disabled) };
  await tile('tatil-2025.mov').click();
  out.inside = await summary();
  await page.keyboard.press('Backspace');
  await page.waitForTimeout(400);
  out.up = { path: await path(), summary: await summary() };
  await clearBands();
  await tile('Movies').click();
  out.absorb = { summary: await summary(), bands: await bands() };
  await page.keyboard.press('Escape');
  out.esc = await summary();
  await clearBands();
  await page.keyboard.press('Meta+a');
  out.all = { summary: await summary(), bands: await bands(), header: await header(), libraryOn: await tile('Library').getAttribute('aria-selected') };
  await page.click('#dmSelectAll');
  out.headerUncheck = await summary();
  await page.click('#dmSelectAll');
  out.headerCheck = await summary();
  await page.click('#dmClearSelection');
  out.clearButton = { summary: await summary(), header: await header() };
  await tile('Downloads').click();
  await page.keyboard.down('Shift');
  await tile('Projeler').click();
  await page.keyboard.up('Shift');
  out.range = { summary: await summary(), rows: await selectedRows() };
  await page.keyboard.press('Escape');
  await clearBands();
  await tile('Library').click();
  out.protectedTap = {
    summary: await summary(),
    bands: await bands(),
    shake: await page.evaluate(() => document.querySelector('#dmTreemap .dm-tile.is-protected').classList.contains('animate-shake')),
  };
  const row = page.locator('#dmList .dm-row').nth(1);
  await row.locator('div.flex-1').click();
  out.rowTap = await summary();
  await row.locator('input[data-select]').click();
  out.checkboxOff = await summary();
  await row.locator('input[data-select]').click();
  out.checkboxOn = await summary();
  await page.keyboard.press('Escape');

  /* ---- B) Engel (seçili üst klasör), klavye, sekmeler ---- */
  await clearBands();
  await tile('Projeler').click();
  await page.locator('#dmList .dm-row', { hasText: 'Projeler' }).locator('button[data-drill]').click();
  await page.waitForTimeout(400);
  out.blockedPath = await path();
  await clearBands();
  await tile('maccare').click();
  out.blocked = { summary: await summary(), bands: await bands() };
  await page.keyboard.press('Escape');
  await page.keyboard.press('Backspace');
  await page.waitForTimeout(400);
  await page.evaluate(() => document.querySelector('#dmTreemap .dm-tile[tabindex="0"]').focus());
  await page.keyboard.press('ArrowRight');
  out.focusAfterArrow = await page.evaluate(() => document.activeElement.getAttribute('aria-label').split(',')[0]);
  await page.keyboard.press('Space');
  out.space = await summary();
  await page.keyboard.press('Space');
  out.spaceAgain = await summary();
  await page.keyboard.press('Space');
  await page.keyboard.press('ArrowRight');
  await page.keyboard.press('ArrowRight');
  await page.keyboard.down('Shift');
  await page.keyboard.press('Space');
  await page.keyboard.up('Shift');
  out.shiftSpace = await summary();
  await page.keyboard.press('Escape');
  await tile('Movies').focus();
  await page.keyboard.press('Enter');
  await page.waitForTimeout(400);
  out.enterPath = await path();
  await page.keyboard.press('Backspace');
  await page.waitForTimeout(400);
  await page.click('#dmTabs [data-tab="top"]');
  out.topTab = await header();
  await page.keyboard.press('Meta+a');
  out.topAll = await summary();
  await page.keyboard.press('Escape');
  await page.click('#dmTabs [data-tab="kinds"]');
  out.kindsTab = await header();
  await page.keyboard.press('Meta+a');
  out.kindsAll = await summary();
  await page.click('#dmTabs [data-tab="folders"]');
  out.foldersTab = await header();

  /* ---- C) 150 öğe: kırpılmış liste notu, tümünü göster, ⌘A, onay penceresi, taşıma ---- */
  await open('bulk');
  out.bulkRows = await page.locator('#dmList .dm-row').count(); // 60 satır + "… diğer 90 öğe" özet satırı
  out.bulkHint = await page.textContent('#dmListHint');
  out.bulkLabel = await page.textContent('#dmSelectAllLabel');
  await clearBands();
  await page.keyboard.press('Meta+a');
  out.foldedSelectAll = { summary: await summary(), bands: await bands() };
  await page.keyboard.press('Escape');
  await clearBands();
  await page.locator('#dmTreemap .dm-tile[aria-label*="özet satırı"]').click();
  out.foldedTap = { summary: await summary(), bands: await bands() };
  await clearBands();
  await page.locator('#dmList .dm-row').last().locator('div.flex-1').click();
  out.foldedRowTap = { summary: await summary(), bands: await bands() };
  await page.click('[data-show-all]');
  await page.waitForTimeout(500);
  out.bulkRowsAll = await page.locator('#dmList .dm-row').count();
  await page.keyboard.press('Meta+a');
  out.bulkSelected = await summary();
  await page.click('#dmTrashBtn');
  await page.waitForSelector('#confirmModal:not(.hidden)', { timeout: 3000 });
  out.modal = await page.evaluate(() => ({
    warn: document.getElementById('modalWarningBox').classList.contains('hidden') ? null : document.getElementById('modalWarningBox').textContent,
    details: document.getElementById('modalDetails').children.length,
    last: document.getElementById('modalDetails').lastElementChild.textContent,
  }));
  await page.keyboard.press('Meta+a');
  await page.keyboard.press('Escape');
  await page.waitForTimeout(300);
  out.afterEscape = { modalHidden: await page.evaluate(() => document.getElementById('confirmModal').classList.contains('hidden')), summary: await summary() };
  await page.click('#dmTrashBtn');
  await page.waitForSelector('#confirmModal:not(.hidden)');
  await page.click('#modalConfirmBtn');
  await page.waitForTimeout(300);
  out.busy = await page.evaluate(() => ({
    selectAllDisabled: document.getElementById('dmSelectAll').disabled,
    clearDisabled: document.getElementById('dmClearSelection').disabled,
    label: document.getElementById('dmTrashBtn').textContent.trim().replace(/\s+/g, ' '),
  }));
  await page.waitForTimeout(1500);
  out.afterTrash = await page.evaluate(() => ({
    summary: document.getElementById('dmSelectionSummary').textContent,
    rows: document.querySelectorAll('#dmList .dm-row').length,
    state: document.getElementById('dmTrashBtn').dataset.state || null,
    label: document.getElementById('dmTrashBtn').textContent.trim().replace(/\s+/g, ' '),
  }));

  /* ---- D) Salt-okunur kök ---- */
  await open('readonly');
  out.readonlyHeader = await header();
  await clearBands();
  await tile('Movies').click();
  out.readonlyTap = { summary: await summary(), bands: await bands() };
  await clearBands();
  await page.keyboard.press('Meta+a');
  out.readonlyAll = { summary: await summary(), bands: await bands(), trashDisabled: await page.evaluate(() => document.getElementById('dmTrashBtn').disabled) };

  /* ---- E) Görseller: açık, koyu, dar pencere ---- */
  await open('full');
  await tile('Movies').click();
  await tile('Xcode.app').click();
  await page.mouse.move(2, 2);
  await page.screenshot({ path: `${SHOTS}/f5-selected-wide.png` });
  await page.evaluate(() => document.documentElement.classList.add('dark'));
  await page.waitForTimeout(300);
  await page.screenshot({ path: `${SHOTS}/f5-selected-dark.png` });
  await page.evaluate(() => document.documentElement.classList.remove('dark'));
  await page.setViewportSize({ width: 800, height: 600 });
  await page.waitForTimeout(500);
  await page.screenshot({ path: `${SHOTS}/f5-selected-compact.png` });
  out.compactOverflowX = await page.evaluate(() => document.documentElement.scrollWidth > document.documentElement.clientWidth);

  const bandHas = (list, text) => list.some((t) => t.includes(text));
  const checks = {
    noScriptErrors: out.errors.length === 0,
    tapSelects: out.tap.summary === 'Seçili: 1 öğe · 3,0 GB' && out.tap.tileOn === 'true' && out.tap.rows.join() === 'podcast-arsiv.m4a',
    secondTapDeselects: out.untap === 'Seçili öğe yok',
    doubleClickEntersAndUndoesFirstTap: out.dbl.path.join() === '~,Movies' && out.dbl.summary === 'Seçili öğe yok' && out.dbl.trashDisabled === true,
    insideSelectable: out.inside === 'Seçili: 1 öğe · 6,0 GB',
    selectionSurvivesNavigation: out.up.path.join() === '~' && out.up.summary === 'Seçili: 1 öğe · 6,0 GB',
    parentAbsorbsChild: out.absorb.summary === 'Seçili: 1 öğe · 14,0 GB' && bandHas(out.absorb.bands, 'alt öğe üst klasöre katıldı'),
    escapeClears: out.esc === 'Seçili öğe yok',
    selectAllSkipsProtected: out.all.summary === 'Seçili: 9 öğe · 56,3 GB' && out.all.libraryOn === 'false' && bandHas(out.all.bands, 'korunan veya özet satırı atlandı'),
    headerTriState: out.all.header.checked === true && out.all.header.indeterminate === false && out.headerAtStart.label === 'Tümünü seç (9)',
    headerToggles: out.headerUncheck === 'Seçili öğe yok' && out.headerCheck === 'Seçili: 9 öğe · 56,3 GB',
    clearButton: out.clearButton.summary === 'Seçili öğe yok' && out.clearButton.header.clearDisabled === true,
    shiftRange: out.range.summary === 'Seçili: 4 öğe · 49,0 GB' && out.range.rows.join() === 'Downloads,Movies,Xcode.app,Projeler',
    protectedRefusesAndShakes: out.protectedTap.summary === 'Seçili öğe yok' && out.protectedTap.shake === true && bandHas(out.protectedTap.bands, 'Korunan konum'),
    rowAndCheckbox: out.rowTap === 'Seçili: 1 öğe · 14,0 GB' && out.checkboxOff === 'Seçili öğe yok' && out.checkboxOn === 'Seçili: 1 öğe · 14,0 GB',
    childBlockedByParent: out.blocked.summary === 'Seçili: 1 öğe · 10,0 GB' && bandHas(out.blocked.bands, 'seçili üst klasörün içinde'),
    keyboardSpaceAndRange: out.focusAfterArrow === 'Downloads' && out.space === 'Seçili: 1 öğe · 14,0 GB' && out.spaceAgain === 'Seçili öğe yok' && out.shiftSpace === 'Seçili: 3 öğe · 39,0 GB',
    enterEntersFolder: out.enterPath.join() === '~,Movies',
    tabsBehave: out.topTab.hidden === false && out.topAll.startsWith('Seçili: ') && out.kindsTab.hidden === true && out.kindsAll === 'Seçili öğe yok' && out.foldersTab.hidden === false,
    truncatedListNote: out.bulkRows === 61 && out.bulkLabel === 'Tümünü seç (60)' && out.bulkHint.includes('yalnız yüklü 60 öğe') && out.bulkRowsAll === 150,
    foldedRowIsNeverSelectable: out.foldedSelectAll.summary.startsWith('Seçili: 60 öğe') && bandHas(out.foldedSelectAll.bands, 'korunan veya özet satırı atlandı')
      && out.foldedTap.summary === 'Seçili öğe yok' && bandHas(out.foldedTap.bands, 'tek tek seçilemez') && !bandHas(out.foldedTap.bands, 'Korunan konum')
      && out.foldedRowTap.summary === 'Seçili öğe yok' && bandHas(out.foldedRowTap.bands, 'tek tek seçilemez'),
    bulkWarningAndOverflow: out.bulkSelected === 'Seçili: 150 öğe · 33,2 GB' && out.modal.warn.includes('Çok sayıda öğe seçili (150)') && out.modal.last.includes('… ve 130 öğe daha'),
    modalOwnsKeyboard: out.afterEscape.modalHidden === true && out.afterEscape.summary === 'Seçili: 150 öğe · 33,2 GB',
    busyLocksSelectionControls: out.busy.selectAllDisabled && out.busy.clearDisabled && out.busy.label.includes('Taşınıyor…'),
    trashFinishes: out.afterTrash.summary === 'Seçili öğe yok' && out.afterTrash.rows === 0 && out.afterTrash.state === 'success' && out.afterTrash.label.includes('150 öğe · 33,2 GB ✓'),
    readonlyRefuses: out.readonlyHeader.disabled === true && out.readonlyTap.summary.includes('yalnız analiz') && bandHas(out.readonlyTap.bands, 'yalnız analiz için açık') && bandHas(out.readonlyAll.bands, 'yalnız analiz için açık') && out.readonlyAll.trashDisabled === true,
    compactFits: out.compactOverflowX === false,
  };
  return { allPassed: Object.values(checks).every(Boolean), failed: Object.entries(checks).filter(([, ok]) => !ok).map(([name]) => name), checks, details: out };
}
```

Beklenen: `allPassed: true`, `failed: []`. Görüntüler: `.playwright-mcp/shots/f5/f5-selected-wide.png`, `f5-selected-dark.png`, `f5-selected-compact.png` (klasörü önceden `mkdir -p .playwright-mcp/shots/f5` ile oluştur). `Read` ile aç: seçili satırlar nane tonunda (koyu temada çerçeveli), seçili karolarda mercan halka + onay rozeti, başlıkta "Tümünü seç (9)" ve "Seçimi temizle", dar boyutta taşma yok.

- [ ] **Adım 4: Kapılar** — Bölüm 0.3 (+ `node --check ui/diskmap-logic.js`). Beklenen toplam: `605 passed (30 suites)`.

- [ ] **Adım 5: Commit**

```bash
/usr/bin/git add tests/ui_contract.rs ui/index.html ui/diskmap.js
/usr/bin/git commit -m "feat(ui): tap to select, select all and keyboard selection in disk map" -m "Co-Authored-By: Claude Sonnet 5.5 <noreply@anthropic.com>"
```

### Task 5.5: Hareket sistemi belgesi

**Dosyalar:** Değiştir: `notes/motion/motion-system.md` (§2 #13 genişler, §7.5), `notes/motion/button-feedback-inventory.md` (Disk Haritası seçim düğmeleri ve ≥ 100 öğe uyarısı artık var)

- [ ] **Adım 1: Yamayı uygula**

<!-- patch:F5-docs -->
**Yama `F5-docs`** — dosyalar: `notes/motion/motion-system.md`, `notes/motion/button-feedback-inventory.md`. Kaydet: `.playwright-mcp/patches/F5-docs.patch`

```diff
--- a/notes/motion/motion-system.md
+++ b/notes/motion/motion-system.md
@@ -36,7 +36,7 @@
 | **10** | **Boş Durum** | `#dupEmptyState`, `#appsEmptyState`, boştaki maskotlar | Maskot görselleri (`.mascot-character`, hero logoları) | Boş durum maskotu ve robot konuşma balonu sakin nefes alma ve hafif salınım (`gentle bobbing & breathing`) yapar. | `animate-mascot-bob`, `mascotGentleBob` | `applyOperationMotion('empty_idle', mascotElement, { active: true })` | Maskot tamamen statik durur (`transform: none`). | Maskot koyu zemin üzerinde konturlarıyla net seçilir. |
 | **11** | **Düğme Durumları** (basma, klavye odağı, devre dışı, çalışıyor) | Tüm `<button>` öğeleri (global kural; işaretleme değişmez) | `button`, `button[aria-busy="true"]`, `button:disabled` | Gölgeli düğme basılınca 2 px çöker ve gölgesi kalkar; gölgesiz küçük düğme (ikon, çip, sekme) 0.96 ölçeklenir (geniş olanlar yalnız koyulaşır); klavye odağında 3 px mercan halka; devre dışı düğme %50 soluk ve `not-allowed`; çalışan düğme `progress` imleci, dönen ikon ve kısa etiket ("Taşınıyor…") gösterir, genişliği küçülmez (`min-width` kilidi). | `--focus-ring`, `--dur-press`, `.maccare-btn-label` | `MacCareMotion.setButtonBusy(btn, true, 'Taşınıyor…')` / `setButtonBusy(btn, false)` / `buttonReset(btn)` | Basma ve hover yer değiştirmez (`transform: none`); gölge anında kalkar, gölgesiz düğme `brightness(0.92)` (geniş olanlar `0.94`) olur. | Odak halkası `#FF8A8A`; basma ve devre dışı gölgesi, koyu gölge kuralları (`!important`) geçilerek kalkar. |
 | **12** | **Sonuç Yanıtı** (buton sonrası geri dönüş) | `showResultMotion(btn, ok, message, opts)` çağıran temizleme/taşıma akışları | Tetikleyici düğme + hemen altındaki satır içi bant | Başarıda düğme `data-state="success"` olur: mint dolgu soldan süpürür (450 ms), etiket "N öğe · X ✓"e sayaçla (520 ms) döner ve 2,4 sn sonra özgün içeriğine birebir geri yazılır; hatada düğme başarı göstermez, sarsılır ve altına uyarı bandı açılır. | `button[data-state="success"]`, `btnFillSweep`, `btnLabelIn`, `.maccare-btn-label` | `MacCareMotion.buttonResult(btn, ok, { label, metrics: { items, bytes } })`; `showResultMotion(btn, ok, message, { metrics })` | Sayaç yok: etiket anında son değerde; dolgu süpürmesi anında biter. | Başarı dolgusu `#7CF6EC`, yazı `#141C29` (`!important`: `html.dark .text-on-surface` gibi koyu tema yardımcıları mint dolguda yazıyı okunmaz kılıyordu), kontur `#F2EDE3`. |
-| **13** | **Disk Haritası Görselliği** (karo girişi, tarama birleşimi) | Disk Haritası → "Haritayı Çıkar" | `#dmTreemap` (SVG), `[data-scan-progress] .dm-scan` | Tarama sürerken 6 renkli karo yukarıdan düşüp birleşir (2,8 sn döngü); sonuçta karolar 30 ms aralıkla yaylanarak belirir; hover'da karo 1–2 px yükselir; boş klasörde maskot çizimi görünür. | `dmTileIn`, `dmAssemble`, `.dm-tile`, `#dmTreemap.enter` | `renderTreemap(true)` (`ui/diskmap.js`) | Giriş kademesi ve tarama döngüsü yok (`body.reduce-motion .dm-scan rect`). | Karo renkleri aynı; seçim halkası mercan. |
+| **13** | **Disk Haritası: Görsellik ve Seçim** (karo girişi, tarama birleşimi, dokununca seçme) | Disk Haritası → "Haritayı Çıkar"; karo/satır dokunuşu | `#dmTreemap` (SVG), `[data-scan-progress] .dm-scan`, `#dmList .dm-row` | Tarama sürerken 6 renkli karo yukarıdan düşüp birleşir (2,8 sn döngü); sonuçta karolar 30 ms aralıkla yaylanarak belirir; hover'da karo 1–2 px yükselir; boş klasörde maskot çizimi görünür. Dokununca karoda mercan halka + onay rozeti `pulPop` ile belirir, satır arka planı 150 ms'de nane tonuna geçer; korunan öğeye dokunmak karoyu/satırı sallar ve satır içi uyarı bandı açar. | `dmTileIn`, `dmAssemble`, `.dm-tile.is-selected`, `.dm-row.is-selected`, `animate-shake` | `renderTreemap(true)`, `activateEntry(...)` (`ui/diskmap.js`) | Giriş kademesi, tarama döngüsü ve sallanma yok; seçim durumu anında görünür. | Karo renkleri aynı; seçili satır `#17403D` zemin, `#F2EDE3` kontur. |

 ---

@@ -1218,3 +1218,11 @@
 - Yerleşim saf modülde (`ui/diskmap-logic.js`: `squarify`, `layoutCells`; Node testleri `tests/js/diskmap_logic.test.mjs`). İç hücreler yalnız `w > 90 ∧ h > 60` dizinlerde ve en çok 24 çocuk için üretilir; iç etiketler iç içe `<svg>` ile kırpılır. Çizim bütçesi < 16 ms (`performance.measure('dm-render')`; ölçülen 0,2–2,5 ms).
 - Animasyonlar: karo girişi `dmTileIn` (400 ms, `--i` × 30 ms kademe, `#dmTreemap.enter`), tarama birleşimi `dmAssemble` (2,8 sn döngü, yalnız Disk Haritası ilerleme panelinde), karo hover'ı 160 ms yay eğrisi. Hareketi azalt: `body.reduce-motion .dm-scan rect { animation: none }`; giriş kademesi küresel 0,001 ms kuralıyla anında biter.
 - Varlıklar: `ui/assets/icons/disk_map.svg` (hero), `ui/assets/illustrations/disk_map_empty.svg` (boş klasör); tür ikonları tek SVG sprite'tan (`#dm-i-*`, 12 sembol, `currentColor`).
+
+### 7.5 Seçim (§2 #13)
+
+- **Tek dokunuş seçer** (karo ya da satırın her yeri; onay kutusu, chevron ve "Finder'da göster" kendi işlevini görür); **çift tık** klasöre girer ve ilk tıkın seçimini geri alır; Enter girer; Space seçer/bırakır; Shift+tık ya da Shift+Space aralık seçer; ⌘A görünen listeyi seçer (yazı alanında ve onay penceresi açıkken devre dışı); Esc temizler.
+- Mantık `ui/diskmap-logic.js` içindedir: `isSelectable` (yazılabilir kök ∧ korumasız ∧ `folded` değil), `normalizeSelection` (seçili atanın altındaki aday **engellenir**, aday seçili torunları kapsıyorsa torunlar **emilir**), `selectAll`, `rangeSelect`, `selectionTotals`. "Tümünü seç" korunan, `folded` ve salt-okunur kök öğeleri hiçbir koşulda seçmez ve onay adımını atlamaz.
+- Liste başlığı: üç durumlu `#dmSelectAll` + "Tümünü seç (N)" + "Seçimi temizle". N yüklü seçilebilir öğe sayısıdır; liste kırpılmışsa ipucu "Tüm öğeleri göster"i anar. "Türler" sekmesinde başlık gizlidir.
+- Geri bildirim (Sıfır Toast): engellenen, emilen ve atlanan seçimler ile korunan, özet (`folded`) ve salt-okunur dokunuşlar satır içi **uyarı** bandı gösterir; seçilemeyen öğe ayrıca sallanır (hareketi azalt kapalıysa). Arka uç 60'tan fazla çocuğu olan her klasörde bir "… diğer N öğe" özet satırı üretir: bu satıra dokununca korunan konum değil "tek tek seçilemez" mesajı çıkar; "Tümünü seç" onu atlar ve "korunan veya özet satırı atlandı" diye bildirir. Seçili karo/satırda mercan halka + `pulPop` onay rozeti; satır arka planı 150 ms geçer (koyu temada ayrı renk).
+- Taşıma `trashSelected`'in ayrı onay penceresinden geçer; seçili öğe ≥ 100 ise ek uyarı (`BULK_WARN_COUNT`), ilk 20 yol ve "… ve N öğe daha" satırı gösterilir.
--- a/notes/motion/button-feedback-inventory.md
+++ b/notes/motion/button-feedback-inventory.md
@@ -16,7 +16,7 @@
 | `dupCleanBtn` | Çift Dosyalar | uzun | var | `dupScanBtn` (ekran boş duruma döner) |
 | `photosCleanBtn` | Fotoğraflar | uzun | var | `photosScanBtn` (ekran boş duruma döner) |
 | `.app-uninstall-btn` | Uygulamalar | uzun | var (kalıntı penceresi + "Kaldırılıyor…" + "Taşındı ✓" ve satır uçuşu) | `appsRescanBtn` (satır kaybolur) |
-| `dmTrashBtn` | Disk Haritası | uzun | var (Faz 2 + 3) | `dmTrashBtn` |
+| `dmTrashBtn` | Disk Haritası | uzun | var (Faz 2 + 3; ≥ 100 öğede ek uyarı) | `dmTrashBtn` |

 ## Tarama başlatma (uzun) ve yeniden tarama (anlık)

@@ -59,6 +59,6 @@
 | Filtre/kategori çipleri (Tarayıcı, Çift Dosyalar türü, Fotoğraflar, İstatistik kategorileri), `appsFilterAll` / `appsFilterUser` / `appsFilterSystem`, `statsRangeAll` / `statsRange30` | seçili durum anında görünür (`syncChipGroupActive`, aktif sınıf) |
 | `dupSelectRecommendedBtn`, `dupSelectNoneBtn`, liste içi `[data-more]` / `[data-toggle]`, fotoğraf onay kutusu ve küçük resim | liste anında yeniden çizilir |
 | Işık kutusu (`photoLightboxClose`, arka plan), kalıntı penceresi (`appLeftoverConfirm`, `appLeftoverCancel`, arka plan), onay penceresi (`modalConfirmBtn`, `modalCancelBtn`, arka plan), satır içi uyarı kapatma | pencere/bant kapanması geri bildirimdir |
-| Disk Haritası: kırıntı yolu, sekmeler, karo ve satır dokunuşu | seçim/gezinme durumu karo, satır ve özet çubuğunda anında görünür |
+| Disk Haritası: kırıntı yolu, sekmeler, karo ve satır dokunuşu, "Tümünü seç", "Seçimi temizle" | seçim/gezinme durumu karo, satır ve özet çubuğunda anında görünür |

 ## Sonuç
```

- [ ] **Adım 2: Commit**

```bash
/usr/bin/git add notes/motion/motion-system.md notes/motion/button-feedback-inventory.md
/usr/bin/git commit -m "docs(motion): document disk map selection" -m "Co-Authored-By: Claude Sonnet 5.5 <noreply@anthropic.com>"
```

### G3 — Faz 5 sonu: kullanıcıya rapor ve Faz 6 kararı

Raporda: Faz 4–5 özeti, `v4` / `v5` çıktıları, Faz 4 + 5 görüntüleri (geniş, dar, koyu), çizim süreleri (< 16 ms bütçesine karşı 0,1–2,5 ms), spec sapmaları (çift tığın ilk seçimi geri alınır; salt-okunur kök için ayrı mesaj; iç hücre etiketleri iç içe `<svg>` ile kırpılır; Tailwind yeniden derlendi). Ardından **Faz 6'yı sor:** "Aynı 'satıra dokununca seç / tümünü seç' davranışı diğer ekranlara yayılsın mı?" Spec §5 Faz 6 tablosu seçenekleri özetler (Hızlı Temizlik 3 kategori, Genel Bakış kategorileri, Fotoğraflar, Tarayıcı temizleme kutuları, Çift Dosyalar grupları; Uygulamalar'da yalnız satır dokunuşu, Başlangıç'ta seçim yok). Onaylanırsa Faz 6 bu plana ayrı bölüm olarak yazılır. **Kullanıcı "devam" demeden Faz 7'ye geçme.**

---

## Faz 7 — Kapanış (G4)

**Kabul:** dört kapı + `node --check` yeşil; 11 ekran × geniş/dar "sonra" görüntüleri `docs/validation/2026-10-17-hareket-buton-disk-haritasi/` altında; Tailwind güncelliği kanıtlı; belgeler ve devir notları güncel; `v1`, `v1b`, `v1c`, `v2`, `v2b`, `v3`, `v3b`, `v3c`, `v4`, `v5` son durumda yeşil.

### Task 7.1: Son durumda tüm betikler

- [ ] **Adım 1:** Önizleme sunucusunun çalıştığından emin ol, ardından `v1`, `v1b`, `v1c`, `v2`, `v2b`, `v3`, `v3b`, `v3c`, `v4`, `v5` betiklerini (Faz 1–5'teki içerikleriyle) sırayla çalıştır. Beklenen: hepsi `allPassed: true`. (Monoton: hiçbir faz önceki fazın davranışını bozmamalı.)

### Task 7.2: Tailwind güncelliği

- [ ] **Adım 1:** Yeniden derle ve değişmediğini kanıtla:

```bash
node ~/.npm/_npx/a040215083095e7d/node_modules/tailwindcss/lib/cli.js -c ui/tw.config.js -i ui/tw-input.css -o ui/assets/vendor/tailwind.css --minify
/usr/bin/git diff --quiet ui/assets/vendor/tailwind.css
```

Beklenen: `git diff --quiet` çıkış kodu 0 (fark yok). Fark varsa yeni bir yardımcı sınıf eklenmiştir: derlenmiş CSS'i commit'le (`chore(ui): rebuild tailwind`).

### Task 7.3: "Sonra" görüntüleri (commit edilir)

- [ ] **Adım 1:** `mkdir -p docs/validation/2026-10-17-hareket-buton-disk-haritasi`
- [ ] **Adım 2:** `.playwright-mcp/shots.js` betiğinde sabitleri şöyle değiştir: `OUT` = `/Users/batuhan/Desktop/Projeler/ccleaner-pro-rebuild/.claude/worktrees/hareket-buton-disk-haritasi/docs/validation/2026-10-17-hareket-buton-disk-haritasi`, `EXT` = `jpg`. Çalıştır. Beklenen: `{ "count": 30, … "ext": "jpg" }`.
- [ ] **Adım 3:** Faz 0 tabanıyla (`.playwright-mcp/shots/before/*.png`) 11 ekranı geniş + dar boyutta göz kontrolüyle kıyasla (`Read`). Beklenen farklar: Disk Haritası (SVG treemap, yeni hero, liste başlığı); kalan 10 ekranda düğme gölgeleri/odak dışında görsel regresyon yok. Beklenmeyen fark bulursan nedenini bul ve düzelt (yeni commit), sonra görüntüleri yeniden al.
- [ ] **Adım 4: Commit**

```bash
/usr/bin/git add docs/validation/2026-10-17-hareket-buton-disk-haritasi
/usr/bin/git commit -m "docs: add after screenshots for motion, button states and disk map" -m "Co-Authored-By: Claude Sonnet 5.5 <noreply@anthropic.com>"
```

### Task 7.4: Devir notları

**Dosyalar:** Değiştir: `AGENTS.md` ("Current handoff"), `notes/session-logs/2026-10-08-maccare-handoff.md`

- [ ] **Adım 1: Yamayı uygula** (sayılar: `605 passed (30 suites)`; farklı ölçtüysen metni ölçüme göre düzelt)

<!-- patch:F7-docs -->
**Yama `F7-docs`** — dosyalar: `AGENTS.md`, `notes/session-logs/2026-10-08-maccare-handoff.md`. Kaydet: `.playwright-mcp/patches/F7-docs.patch`

```diff
--- a/AGENTS.md
+++ b/AGENTS.md
@@ -78,3 +78,10 @@
   - Disk Haritası: `scanner::disk_map` (yetenek-göreli ağaç, hard link tek sayım, paket yaprak, 200 dosya/dizin katlama, 256 girdide ilerleme, iptal), `SystemTrash::move_directory` (dev/ino doğrulamalı klasör taşıma), `tauri_commands::disk_map` (`start_disk_map_scan` + `ipc::Channel` ilerleme, `cancel_disk_map_scan`, `get_disk_map_children`, `trash_disk_map_items`; `Scope` ile ev-göreli korunan yollar), `ui/diskmap.js` (squarified treemap + liste + breadcrumb + seçim + onaylı taşıma; `window.MacCareUI` köprüsü). Tailwind `content` artık `ui/diskmap.js`'i de tarar.
   - Doğrulama: `rtk cargo test` 594 (30 suite), fmt, clippy `-D warnings`, `git diff --check`, `node --check`; web önizlemede (IPC stub) 1080×800 ve 800×600 boş/ilerleme/sonuç/içe inme/taşıma akışları görüldü. Yerel pencere ekran kaydı izni olmadığı için gerçek Tauri penceresi görüntülenemedi; `/Applications/MacCare.app` bu dalın release paketidir.
   - Paketleme: `node ~/.npm/_npx/81a0b12969b730e4/node_modules/@tauri-apps/cli/tauri.js build` (cargo-tauri kurulu değil; npx önbelleği). `tauri.conf.json` `bundle.icon` eklendi.
+- **2026-10-17 — Hareket, düğme durumları, sonuç yanıtı, SVG Disk Haritası, dokununca seçme** (spec: `docs/superpowers/specs/2026-10-17-hareket-buton-disk-haritasi-design.md`, plan: `docs/superpowers/plans/2026-10-17-hareket-buton-disk-haritasi.md`). Branch `claude/hareket-buton-disk-haritasi` (worktree), taban `968aedf`.
+  - Hareket: `switchView` sıralı çıkış → takas → giriş (`updateNav`, `MacCareMotion.paneExit` 50 ms, `swapToView`, giriş 200 ms; hızlı tıklamada son hedef kazanır; gezinme tarama başlatmaz). Düğme durumları tek CSS bloğu "(14) DÜĞME DURUMLARI" (basma, `:focus-visible` halka, devre dışı, `aria-busy`; hareketi azalt çift kilidi). `MacCareMotion.setButtonBusy` / `buttonReset` / `buttonResult` tek durum makinesi; `showResultMotion(btn, ok, message, { metrics })`; `RESULT_HOLD_MS`, `BAND_*`, `COUNT_UP_MS` sabitleri; `btn-status-success` kaldırıldı. Elle yazılmış döndürücü kalmadı: Çöp ölç/aç, Sistem İzleme yenile ve Ayarlar kaydet de aynı durum makinesinden geçer (F3b); düğme başına sonuç kararı `notes/motion/button-feedback-inventory.md` içinde. Satır içi bant yatay tarama kartlarında `flex-wrap` + `flex-1 min-w-0` ile kendi satırında açılır (genel `flex-wrap` kuralı yok: düğmeyi sıçratıyordu).
+  - Disk Haritası: canvas yerine SVG treemap (`#dmTreemap`, `role="listbox"`, roving tabindex); saf mantık `ui/diskmap-logic.js` (`squarify`, `layoutCells`, seçim: `normalizeSelection`, `selectAll`, `rangeSelect`, `selectionTotals`) Node ile test edilir (`tests/js/diskmap_logic.test.mjs`, `tests/ui_logic.rs` ile `cargo test` içinden; Node yoksa test kırmızı); SVG sprite (`#dm-i-*`), `disk_map.svg`, `disk_map_empty.svg`. Seçim: tek dokunuş seçer, çift tık girer (ilk tıkın seçimini geri alır), ⌘A, Shift aralığı, "Tümünü seç (N)"; korunan/`folded`/salt-okunur öğe asla seçilmez; taşıma yine ayrı onaydan geçer (≥ 100 öğede ek uyarı).
+  - Araçlar: `tools/ui-preview-server.py` (önbelleksiz önizleme), `tools/ui-preview-stub.js` (`window.__TAURI__` taslağı; senaryolar `full|single|empty|protected|readonly|many|deep|bulk`), `.claude/launch.json` `ui-preview-worktree` (8766). Tarayıcı doğrulama betikleri plan dosyasındadır.
+  - Gates: `rtk cargo test` 605 geçti (30 suite; taban 594/29), `rtk cargo fmt --check`, `rtk cargo clippy --all-targets -- -D warnings`, `rtk git diff --check`, her `ui/*.js` için ayrı `node --check` temiz. Tailwind yeniden derlendi (`.h-6`, `.h-auto`, `.w-6`, `.ease-in` eklendi; kullanılmayanlar düştü).
+  - Doğrulama: web önizlemede (IPC taslağı) Faz 1–5 betikleri yeşil; 11 ekran × compact/wide "sonra" görüntüleri `docs/validation/2026-10-17-hareket-buton-disk-haritasi/` altında. Gerçek Tauri penceresi (ekran kaydı izni yok) kullanıcı kontrolünde: compact/wide, koyu mod, VoiceOver, ⌘A, çift tık, Tab halkası.
+  - Faz 6 (diğer ekranlara "satıra dokununca seç") bu plan kapsamında değildir; G3'te kullanıcı kararına bağlıdır, onaylanırsa ayrı plan bölümü olarak eklenir.
--- a/notes/session-logs/2026-10-08-maccare-handoff.md
+++ b/notes/session-logs/2026-10-08-maccare-handoff.md
@@ -92,3 +92,7 @@
 ## 2026-10-17 — Layout denetimi (L1–L10) ve Disk Haritası

 Ayrıntı: `AGENTS.md` → "Current handoff" (2026-10-17 maddesi), spec ve plan dosyaları (plan sonunda SDD kararları). Çalışma `claude/ui-audit-disk-size-ff5329` dalında; eski egui `/Applications/MacCare.app` Çöp Sepeti'ne taşındı, yerine Tauri release paketi kuruldu. Gerçek pencerede görsel doğrulama (ekran kaydı izni) ve gerçek bir klasörde harita taraması kullanıcıya bırakıldı; tarama yalnız kullanıcı tıklamasıyla başlar.
+
+## 2026-10-17 — Hareket, düğme durumları, sonuç yanıtı ve SVG Disk Haritası
+
+Ayrıntı: `AGENTS.md` → "Current handoff" (2026-10-17 "Hareket…" maddesi), spec `docs/superpowers/specs/2026-10-17-hareket-buton-disk-haritasi-design.md` ve plan `docs/superpowers/plans/2026-10-17-hareket-buton-disk-haritasi.md`. Çalışma `claude/hareket-buton-disk-haritasi` dalında. Disk Haritası artık SVG; seçim tek dokunuşla yapılır; "Tümünü seç" onay adımını atlamaz. Gerçek Tauri penceresinde görsel doğrulama (ekran kaydı izni) kullanıcıya bırakıldı; web önizlemede (IPC taslağı) tüm faz betikleri yeşildi. Paket (`tauri build`) bu işte yapılmadı.
```

- [ ] **Adım 2: Commit**

```bash
/usr/bin/git add AGENTS.md notes/session-logs/2026-10-08-maccare-handoff.md
/usr/bin/git commit -m "docs: update handoff for motion, button states and disk map" -m "Co-Authored-By: Claude Sonnet 5.5 <noreply@anthropic.com>"
```

### Task 7.5: Önizleme yapılandırması temiz mi

- [ ] **Adım 1:** `.claude/launch.json`'da silinmiş bir worktree yolu kalmadığını doğrula (RTK kancası için `-F -e`):

```bash
grep -F -c -e "worktrees/" .claude/launch.json
```

Beklenen: `0` (`ui-preview-worktree` göreli yol kullanır; `ui-preview` girdisi ana checkout'un `ui/` dizinini gösterir ve bu işin parçası değildir). Başka bir sonuç çıkarsa girdiyi göreli yola çevirip commit'le.

### Task 7.6: Son kapılar

- [ ] **Adım 1:** Bölüm 0.3'teki kapıları ve ek `node --check` komutlarını çalıştır; ayrıca `/usr/bin/git status --short` temiz olmalı. Beklenen: `605 passed (30 suites)`, fmt/clippy/diff temiz.

### G4 — Faz 7 sonu: kullanıcıya rapor

Raporda: tüm fazların commit listesi (`/usr/bin/git log --oneline b523080..HEAD`), son kapı sayıları, `v1`, `v1b`, `v1c`, `v2`, `v2b`, `v3`, `v3b`, `v3c`, `v4`, `v5` sonuçları, 30 "sonra" görüntüsünün konumu, **kullanıcıya kalan kontrol listesi** (gerçek Tauri penceresi; ekran kaydı izni olmadığı için ajan doğrulayamadı): compact/wide düzen, koyu mod, VoiceOver (karo `aria-label`'ları, bant duyuruları), ⌘A, çift tık, Tab halkası, hareketi azalt ayarı. Faz 6 kararı (G3) ve paketleme: **paket (`tauri build` → `/Applications/MacCare.app`) yalnız kullanıcı isterse** yapılır (makineye kurar; ayrıca sorulur).

---

## Taban kayıtları (2026-10-17)

| Ölçüm | Değer |
|---|---|
| Kod tabanı | `968aedf` (`feature/tauri-migration`); spec `b523080` |
| `rtk cargo test` | 594 geçti, 29 suite |
| Faz sonu beklentileri | F1 595 · F1b 597 · F2 598 · F3 600 · F3b 600 · F3c 600 · F4 603 (30 suite) · F5 605 |
| `rtk cargo fmt --check` | temiz |
| `rtk cargo clippy --all-targets -- -D warnings` | No issues found |
| Tailwind (3.4.17) taban özeti | `1c3b99c9ed4914e4a300983ded89313cabd0d22644e04707fefe64535f826c67` |
| Tailwind Faz 4 sonrası özeti | `f70675d436a61892944e2cc22151f3ef363d90a0024587ffe3d0dd482267f355` |
| Ölçülen geçiş (1280×800) | takas ≈ 70–90 ms, toplam ≈ 265–295 ms |
| Ölçülen çizim | 0,1–2,5 ms (< 16 ms bütçesi) |

---

## SDD kararları (alt-ajan incelemeleri)

Yürütmede her faz için uyum + kalite incelemesi yapılır; bulgular burada hükme bağlanır. **Kritik/Önemli** bulgular zorunlu iştir; **Kabul** = AGENTS.md uyarınca gerekçeli, engelleyici olmayan hüküm.

### Faz 0 kalite incelemesi (commit `7d4068a`)

| # | Şiddet | Bulgu | Hüküm |
|---|---|---|---|
| 1 | Önemli | Taslak `kind: 'folded'` üretmiyordu (arka uç 60'tan fazla çocuk için "… diğer N öğe" ekler). Arayüzün özet satırı davranışı ve Faz 5 ipucu sayısı hiç görünmüyordu: özet satırına dokunma "Korunan konum" diyecek, ipucu ve "atlandı" mesajı özet satırını sayacaktı | **Düzeltildi:** Task 0.4 (taslak), Faz 4 (`tileLabel` ve tooltip "özet satırı"), Faz 5 (ipucu `selectableEntries.length`; özet satırına ayrı mesaj; "korunan veya özet satırı atlandı"), `v4`/`v5` kontrolleri |
| 2 | Önemli (çevre) | 8766 portunda bayat bir `http.server` (silinmiş worktree'yi sunuyor, her isteğe 404) `ui-preview-worktree` başlatmayı engelliyor | **Not:** başka bir oturumun süreci; durdurulmadı. Kontrolör 8767 portunu kullandı, kullanıcıya bildirildi. Plan betikleri 8766'yı varsayar |
| 3 | Minör | Sunucu tüm depo kökünü (`.git` dahil) sunuyor | **Düzeltildi:** yalnız `/ui/` ve taslak |
| 4 | Minör | Taslakta korunma kuralları Rust'la örtüşmüyor (`Library` altı özyinelemeli kilitli; kök `protected:false`) | **Kabul:** taslak yalnız arayüz mantığını sınar; korunma kuralları Rust testlerindedir |
| 5 | Minör | `freedBytes` çakışan seçimde çift sayılıyor | **Kabul:** Faz 5 sonrası arayüz çakışan seçim üretmez |
| 6 | Minör | Taslak IPC'den hoşgörülü (varsayılan argümanlar; `depth` kelepçesiz; `Error` nesnesi atar) | **Kısmen düzeltildi:** `depth` 1..2'ye kelepçelendi; kalanı kabul |
| 7 | Minör | `folder` yok sayılıyor; kök üst verisi sabit | **Kabul** |
| 8 | Minör | Disk halkası taklidi etkisiz (taslak sayfa yüklendikten sonra enjekte ediliyor) | **Kabul:** halka bu işin kapsamı dışı |
| 9 | Minör | Sunucu sessiz (`log_message` hata satırlarını da yutuyor) | **Düzeltildi:** yalnız erişim günlüğü kapalı |
| 10 | Minör | `launch.json` mutlak worktree yolu | **Düzeltildi:** göreli yol; Faz 7'de doğrulanır |
| 11 | Minör | `many` senaryosu kullanılmıyor; yorumda henüz var olmayan `INNER_MAX` | **Kısmen düzeltildi:** yorum düzeltildi; `many` kalır (başlıkta belgeli) |

### Faz 0 kalite incelemesi, ikinci tur (düzeltme commit'i `b5bd8ac`)

Yeniden inceleme: önceki Önemli bulgu (#1) çözüldü, yeni Kritik/Önemli bulgu yok. Taslağın `toDto` işlevi Rust `to_dto` ile 7 senaryo, her klasör, `depth` {0, 1, 2, 3, 5} × `limit` {0, 1, 10, 60, 1000} ızgarası ve ilk yükleme kökleri dahil 2282 karşılaştırmada eşit çıktı verdi; sunucu `..`, `%2e%2e`, `..%2f`, `//` ve `ui/` içindeki sembolik bağ denemelerinde 404 döndü.

| # | Şiddet | Bulgu | Hüküm |
|---|---|---|---|
| a | Minör | Taslak başlık yorumu "depo kökünü sunar" diyor; güvenlik kısıtını anlatan belge tersini söylüyor | **Düzeltildi:** `F0c-tools` |
| b | Minör | `startswith(ALLOWED)` önek komşularını da sunuyor (`tools/ui-preview-stub.js.bak` 200 verdi) | **Düzeltildi:** `F0c-tools` (betik için tam eşleşme, `ui/` için `os.sep` sınırlı önek) |
| c | Minör | Betik yolu sembolik bağ içinden geçince her istek 404 (`abspath`); günlük kapalı olduğundan teşhis zor | **Düzeltildi:** `F0c-tools` (`realpath`). Sembolik yoldan başlatma incelemede elle sınandı; `server.js` yalnız olağan başlatmayı yoklar |
| N1 | Minör | `GET /ui/` ve `GET /ui` 404 oluyor (eskiden 200 ve 301): `realpath` sondaki `/`'i atıyor | **Düzeltildi:** `F0c-tools`; `server.js` ikisini de yoklar |
| N2 | Minör | `log_request` kapalıyken 404 satırı hangi yolun reddedildiğini göstermiyor | **Düzeltildi:** `F0c-tools` (yalnız ≥ 400 satırları yazılır) |
| N3 | Nit | `PORT` içe aktarma anında okunuyor; `NoStore` adı izin listesini de uyguladığını yansıtmıyor; taslak tarama düzeyindeki "… diğer N dosya" katlamasını (`finalize`, dizin başına 200'den fazla dosya) üretmiyor | **Kısmen düzeltildi:** port `__main__` içinde okunur, sınıf `PreviewHandler` olur. Dosya katlaması taslakta yok: **Kabul** (arayüz o düğümü de `kind: 'folded'` ile ayırır, etkileşim yolu `… diğer N öğe` ile aynıdır; katlamanın kendisi Rust testlerindedir) |
| — | Çevre | `launch.json`'daki `ui-preview` (8765) ana checkout'un mutlak `ui` yolunu sunuyor; worktree'de yanlışlıkla başlatılırsa başka dalın arayüzü görünür | **Kabul / kapsam dışı:** önceden var, bu işin parçası değil |

### Faz 0 kalite incelemesi, üçüncü tur (düzeltme commit'i `b8b118e`)

Aynı inceleyici, bağımsız sondalarla: 16 izinli ve 34 reddedilen istekten oluşan tablo HEAD'de 0 uyumsuzluk verdi (`b5bd8ac`'ta 8, `7d4068a`'da 28). a, b, c, N1 ve N2 kapandı; `HEAD`, `If-Modified-Since`, NUL ve bozuk istek yollarında gerileme yok; `F0c-tools` yaması `git apply -R --check` ile geri alınabiliyor ve planın iki özeti gerçek dosyalarla bayt bayt aynı. Kritik, Önemli ve kod düzeyinde Minör bulgu yok; üç belge nit'i (2282 formülü, "tarama düzeyi" ifadesi, Task 0.5 Adım 3'te her 404'e eşlik eden `code 404` satırı) düzeltildi. **Hüküm: birleştirilebilir.** Kabul (nit): argümansız `log_request()` ya da sayısal olmayan kod `ValueError` verir; stdlib hiçbir yolda böyle çağırmaz.

### Faz 1 spec uyum incelemesi (commit'ler `442cf59`, `0ab453a`)

Spec uyumlu; eksik gereksinim ve fazla iş yok. Yamalar plandaki özetlerle bayt bayt aynı, kırmızı → yeşil geçerli (eski arayüzde `v1` üç maddede düşer). İnceleyici 90 + 40 rastgele hızlı-tıklama denemesinde ve 11 ekranlık gezintide uyuşmazlık, animasyon kalıntısı ya da tarama IPC'si bulmadı. Bulgular, hükümleriyle:

| # | Şiddet | Bulgu | Hüküm |
|---|---|---|---|
| 1 | Önemli | Hareketi azalt çift kilidi işletim sistemi tercihi için yeni WAAPI çıkışında işlemiyor: `get_preferences` varsayılanı `reduceMotion: false` olduğundan `loadInitialPreferences` bayrağı, işletim sisteminden okunan başlangıç değerinin üzerine yazıyor; `paneExit` ve `switchView` yalnız bu bayrağa bakıyor. `prefers-reduced-motion: reduce` + kayıtlı `false` iken çıkış oynuyor ve giriş sınıfı ekleniyor (CSS yalnız girişi susturuyor). `v1` bunu yakalayamaz: IPC'siz çalışıp tercihi hiç yüklemiyor | **Düzeltildi:** `F1b-impl` (`osReducesMotion`; `setReduceMotion` etkin bayrağı `uygulama tercihi YA DA işletim sistemi` kurar). Tek noktada JS ile sürülen tüm animasyonları kapsar (Faz 3 sayacı ve sarsıntı dahil). `v1b` kayıtlı tercihi taklit eder (kırmızı → yeşil); spec §10 #16 |
| 2 | Minör | `hashchange` yarışı: `swapToView` adresi takas anında yazıyor, kendi `hashchange` yankısı çıkış sürerken `pendingViewId`'i eziyor (takasla olay arasına giren tıklama yanlış ekranda biter) | **Düzeltildi:** `F1b-impl` (`shownViewId`; yankı yok sayılır). Gerçek kullanımda dar bir pencere, maliyeti iki satır; `v1b` `hashRaceLastWins` (kırmızı → yeşil); spec §10 #17 |
| 3 | Minör | `paneExit` içinde `animate()` fırlatırsa `exitingPane` true kalır, gezinme kalıcı kilitlenir ("asla kilitlenmez" iddiası senkron fırlatmayı kapsamıyordu) | **Düzeltildi:** `F1b-impl` (`try/catch` → çöz); `v1b` `exitFailureDoesNotLock` (kırmızı → yeşil); spec §10 #17 |
| 4 | Minör | Sözleşme testleri belirteç denetimi: 16 mutasyonun 9'u hayatta (`pendingViewId` ataması, aynı-ekran koruması, `getAnimations().cancel()`, çıkış bitmeden senkron takas, `updateNav` çağrısı vb.). Bunlardan 7'sini `v1` yakalıyor; çıkış bitmeden senkron takası yalnız `v1b` yakalıyor (`v1`'de çıkış için alt sınır yoktu); geçersiz-adres geri dönüşü ikisinde de düşmüyor ama işlevsel olarak eşdeğer (`switchView` erken dönüşü varsayılan panoyu zaten görünür bırakır) | **Kısmen düzeltildi / Kabul:** `v1b` `exitPlays` (takas ≥ 40 ms) senkron takası yakalar. Kalan davranışsal mutasyonlar (son hedef kazanır, aynı ekran, iz temizliği) `include_str!` sözleşme testlerinin kapsamı dışıdır; spec §6 bunları bu plandaki (git dışı çalıştırılan) tarayıcı betiklerine bırakır, `v1` ve `v1b` Faz 7'de son durumda yeniden koşulur |
| 5 | Minör | Spec §5 sözde kodunda "aynı ekran" denetimi çıkış denetiminden önce, kodda sonra; "cancel, sonra giriş" sırası da farklı (giriş `swapToView` içinde başlar, `cancel` takastan sonra gelir) | **Kabul:** kod daha doğru (spec sırasıyla A→B çıkışı sürerken A'ya tıklamak B'ye giderdi, kenar çubuğu A gösterirken); spec §10 #15'e yazıldı. A→B→A'da A'nın girişi `cancel` ile atlanıyordu; kalite incelemesi bunun kaçınılmaz olmadığını gösterdi: **F1c'de düzeltildi** (iz takastan önce temizlenir; spec §10 #18) |
| 6 | Minör | `motion-system.md` nitleri: giriş adımı ayrı adım gösteriliyor (kodda `swapToView` içinde), `direction` notu hücrede artık olmayan ibareyi anıyor, "16px" (keyframe 18px), ölçüm "270–290 ms" (ölçülen 267–300), §7 başlığı henüz yazılmamış bölümleri sayıyor | **Düzeltildi:** `F1b-docs` (ilk dördü; hareketi azalt tanımı da eklendi). §7 başlığı **Kabul:** spec §10 #14 ile uyumlu, Faz 2–5 bölümleri geldikçe tamamlanır |
| 7 | Minör | `96b1861` commit trailer'ı `Claude Haiku 5.5` (plan: `Sonnet 5.5`) | **Düzeltildi:** yerel, itilmemiş commit'te trailer düzeltildi; commit atan uygulayıcılar `sonnet` kullanır |

### Faz 1 spec uyum yeniden incelemesi (F1b düzeltmeleri)

Aynı inceleyici, bağımsız sondalarla: yukarıdaki 1–3. bulgular kapandı. `v1b` düzeltmeden önceki arayüzde tam üç maddede düşüyor ve her düzeltmeyi tek tek geri alan mutant yalnız kendi kontrolünde düşüyor. Uç durumlar temiz: OS azalt + kayıtlı `false`/`true`, OS yok + kayıtlı `true`, Ayarlar anahtarı; kalıcılık kaymıyor (OR yalnız etkin bayrağı ve `body.reduce-motion`'ı etkiler, kaydetme yolu onay kutusundan okur); 5 varyant × 6 yarış denemesi, 90 + 70 karışık deneme (522 tıklama, 136 geri, 29 ileri, 185 adres yazımı) ve azaltılmış harekette 50 deneme tutarsız bitiş vermedi; `F1b-*` yamaları `git apply -R --check` ile geri alınabiliyor, F2–F5/F7 blokları HEAD üzerine temiz uygulanıyor, `cargo test` 597. **Hüküm: spec uyumlu, birleştirilebilir.** Kalan beş Minör:

| # | Şiddet | Bulgu | Hüküm |
|---|---|---|---|
| a | Minör | Yankı ayrımı değerle yapılıyor: çıkış sürerken art arda iki adres yazımıyla (`#hizli-temizlik`, sonra gösterilen `#ayarlar`) "gösterilene dön" isteği yok sayılıyor | **Kabul:** arayüzde bu yolu üreten kaynak yok (adresi yalnız `swapToView` yazar) |
| b | Minör | İşletim sistemi ayarı oturum ortasında değişirse JS bayrağı bir sonraki `setReduceMotion` çağrısına (Ayarlar anahtarı, açılış) kadar bayat kalır; CSS `@media` canlı çalışır | **Kabul:** spec canlı izleme istemiyor, macOS'ta oturum ortasında ayar değişimi nadir. Gerekirse `isReduceMotionActive()` içinde `\|\| osReducesMotion()` (tek tüketici `switchView`) |
| c | Minör | Belge/spec ifadeleri: `direction` notu, "Faz 2–5'in WAAPI çağrıları" (planın Faz 2–5'inde `.animate(` yok; sayaç rAF'ta, sarsıntı `isReduceMotionActive()` ile), `_cachedReduceMotion`/`cachedReduceMotion` alıntısı, `v1`/`v1b` git dışı, ölçüm aralığı | **Düzeltildi:** `F1b-docs` metni, spec §10 #16 ve yukarıdaki 1. satır düzeltildi |
| d | Minör | 4. satırdaki "bunları yalnız `v1` yakalıyor" ölçümü yanlıştı | **Düzeltildi:** 4. satır yeniden yazıldı (9 mutasyondan 7'si `v1`, senkron takas yalnız `v1b`) |
| e | Minör | Yeni iki test de belirteç denetliyor; 7 mutasyonun 4'ü hayatta (OR'u bırakma, catch'te yeniden fırlatma, etkisiz koruma, başlangıç bayrağı). İlk üçünü `v1b` yakalıyor; sonuncusu davranışsal olarak eşdeğer (tercih yüklenince `setReduceMotion` OS ile OR'lıyor) | **Kabul:** spec §6 ile uyumlu (sözleşme testi + tarayıcı betiği) |

### Faz 1 kalite incelemesi (Faz 1 + F1b; `442cf59`, `aa60847` ve belge commit'leri)

**Merge edilebilir; Kritik ve Önemli bulgu yok.** İnceleyici davranışı kod okumasının yanında bağımsız deneylerle de sınadı (headless Chrome; `js_function_body` 132 adlı işlevde sınandı, UTF-8 sınırında panik atabilen eski 2500 baytlık pencerenin yerini aldığı doğrulandı). Güçlü yanlar: görev ayrımı (`updateNav` / `swapToView` / `switchView`), kilidin her yolda çözülmesi, hareketi azalt yolunun senkron olması, bilinmeyen adreste (`#foo`) tüm pane'lerin gizlenmesi hatasının yan kazanç olarak kapanması. Altı Minör:

| # | Şiddet | Bulgu | Hüküm |
|---|---|---|---|
| 1 | Minör | Giriş sürerken ayrılınca bir karelik parlama: WAAPI çıkışının ilk anahtar karesi `opacity: 1`, CSS girişinin üstüne biner (takastan ~10 ms sonra ayrılınca opaklık 0.00 → 1.00 → 0.49 → gizli). `v1`'in hızlı dizisi bunu her adımda üretir ama yalnız son durumu denetler; `motion-system.md` "titreme olmadan" der | **Düzeltildi:** `F1c-impl` (giriş sürerken çıkış oynatılmaz); `v1c` `noFlashOnMidEntryExit` (kırmızı → yeşil); spec §10 #18 |
| 2 | Minör | Aynı adlı iki bayrak: dış `cachedReduceMotion` artık yalnız kayıtlı tercih, etkin bayrak `MacCareMotion` içinde; `setCachedReduceMotion` yorumu bayat; "Çift kilit" ifadesi spec §4.4'teki anlamla (CSS `@media` + body sınıfı) çakışıyor; `showResultMotion` ve robot balonu hâlâ yalnız-tercih bayrağını okuyor (CSS bastırdığı için bugün görünür hata yok) | **Kısmen düzeltildi / Kabul:** `F1c-impl` yorumları açıklar ("etkin bayrak" terimi, iki bayrağın görevi). `showResultMotion`'ın okumaları Faz 3'te yeniden yazılır, robot balonu CSS animasyonudur: davranış değişmediği için okumalar bırakıldı |
| 3 | Minör | `motion-system.md`: §2 #6 çağrı zinciri `applyOperationMotion('screen_transition', …)` diyor, kod doğrudan `motionScreenTransition` çağırır; §4 `setReduceMotion` kopyası F1b'nin düzelttiği eski davranışı gösteriyor | **Düzeltildi:** `F1c-docs` (çağrı zinciri; kopyaya "GÜNCEL … bkz. §7.1" notu) |
| 4 | Minör | `swapToView` içindeki `targetPaneFound` koruması ölü ve yanıltıcı: hedef doğrulaması `switchView`'de `getElementById` ile yapılıyor, takas `viewPanes` üzerinden; koruma çalışsaydı bütün pane'ler zaten gizlenmiş olurdu | **Kabul:** özgün `switchView` gövdesinden taşındı, `switchView` hedefi doğruladığı için tetiklenmez; yeniden yazmak Faz 1 kapsamı dışı |
| 5 | Minör | Test nitleri: sabit 400 karakterlik pencere (aranan ifade ~260. karakterde) kırılgan; `switch_view_resets_scroll_and_focuses_heading` adı `.focus(` denetlemiyor; `js_function_body` belgesi yalnız dizedeki `{`'yi uyarıyor | **Kısmen düzeltildi / Kabul:** pencere yerine dinleyicinin kapanışına (`\n  });`) kadar dilimlenir, yardımcı belgesi genişledi (`F1c-tests`). Test adı Faz 1 öncesinden var, davranışı değişmedi: Kabul |
| 6 | Minör | Sadeleştirme: `{ immediate }` seçeneğinin tek çağıranı açılış; yerine `updateNav(id); swapToView(id);` yazılabilir | **Kabul:** sözleşme testi ve plan bu imzayı sabitliyor, kazanç küçük |
| a | — | Spec incelemesi hükümleri hakkında: "A→B→A'da giriş atlanıyor" Kabul'ü kaçınılmaz değildi; "(b) OS ayarı oturum ortasında" için önerilen `isReduceMotionActive() \|\| …` yalnız `switchView`'i kapsar, eksiksiz çare tema dinleyicisinin kalıbıyla `matchMedia(…).addEventListener('change', …)` olurdu | **A→B→A düzeltildi (F1c); (b) Kabul** (oturum ortasında ayar değişimi nadir; gerekirse `matchMedia` değişim dinleyicisi eklenir) |

### Faz 1 kalite yeniden incelemesi (F1c düzeltmeleri)

Aynı inceleyici, bağımsız deneylerle (headless Chrome; 600 rastgele tıklama, geri/ileri, fırlatan `animate()` ve fırlatan takas taklitleri): parlama ve A→B→A girişi düzeldi (takastan 5/10/30/100 ms sonra ayrılınca B aynı görevde gizlenir, 300/450 ms'de normal çıkış oynar, hızlı yolda C `0.00 → 0.50 → 0.83 → 1.00` ile girer); takas fırlatınca eski kodda A'ya dönünce opaklık 0 (A görünmez) kalıyordu, artık iz yok. `v1`, `v1b`, `v1c` yeşil; `v1c` eski kodda tam iki kontrolde düşüyor; `cargo test` 597/29 suite; F1c yamaları `git apply -R --check` ile geri alınabiliyor, F2–F5/F7 blokları sıfır toleransla uygulanıyor. **Hüküm: merge edilebilir.** Davranış değişikliği (giriş sürerken hızlı gezinmede çıkış solması kalkar) 0 ms'lik çıkışa eşdeğerdir: B 50 ms solmak yerine kesilir, parlaklık artışı ya da kayma yok; **Kabul**. İki Minör ve iki nit düzeltildi:

| # | Şiddet | Bulgu | Hüküm |
|---|---|---|---|
| 1 | Minör | "İlk 400 ms" ifadesi yanlıştı: giriş sınıfı `animationend` ile kalkar (≈ 200 ms; ölçülen 197–214 ms), 400 ms yalnız yedek zamanlayıcının üst sınırı | **Düzeltildi:** `app.js` yorumu, `motion-system.md` §7.1, spec §10 #18 ve `v1c` yorumu |
| 2 | Minör | Yeni testin `contains("animate-view-settle")` denetimini koddaki yorum tek başına sağlıyordu (koşulu silip yorumu bırakan mutant 35/35 geçti; yalnız `v1c` yakalıyordu) | **Düzeltildi:** denetim `from.classList.contains('animate-view-settle')` dizesini arar |
| 3 | Nit | Spec §10 #15'in "Uygulanan" hücresi hâlâ "`cancel` takastan sonra" diyordu, #18 sırayı tersine çevirdi | **Düzeltildi:** hücreye "#18 ile değişti" notu |
| 4 | Nit | `cachedReduceMotion` yorumu "kayıtlı uygulama tercihi" derken başlangıç değeri işletim sistemi sorgusu | **Düzeltildi:** yorum başlangıç değerini belirtir (davranış önceden var, değişmedi) |

### Faz 2 spec uyum incelemesi (commit'ler `39c92ab`, `d611400`)

Kapsam sağlam: dört dosyanın özetleri planla birebir, işaretleme değişmemiş, 7 akışın hepsi `setButtonBusy` kullanıyor, sahte IPC ile çalışırken gerçek ikinci tıklama 0 yeni IPC üretti (başarı, hata ve "0 taşındı" yollarında özgün HTML, `aria-busy` ve `min-width` birebir geri geldi), `@media` ve `body.reduce-motion` kilitleri ayrı ayrı aynı sonucu verdi, kırmızı → yeşil geçerli (`v2` eski arayüzde çöker), `v1`/`v1b`/`v1c` yeşil. Dört Önemli ve on Minör bulgu, hükümleriyle:

| # | Şiddet | Bulgu | Hüküm |
|---|---|---|---|
| 1 | Önemli | Koyu temada basma ve devre dışı gölgesi kalkmıyor: `html.dark .shadow-[…] { box-shadow … !important }` kuralları (14)'ün `box-shadow: none` kurallarını eziyor (ölçüm: açık temada basılı gölge `none`, koyuda `3px 3px 0 rgba(242,237,227,.18)`; koyu + hareketi azalt birlikte basma geri bildirimi hiç yok). Belge "diğer kurallar aynı" diyordu; `v2` koyu temada basmıyordu | **Düzeltildi:** `F2b-impl` (`html.dark button… { box-shadow: none !important; }`); `v2b` `darkPressRemovesShadow`, `darkDisabledRemovesShadow`, `darkReducedPressDoesNotMove`; spec §10 #19 |
| 2 | Önemli | "Çalışıyor" imleci akışların çoğunda `progress` değil: akışlar `aria-busy` ile birlikte `disabled` da verir, `.maccare-disableable:disabled` (özgüllük 0,2,0) `button[aria-busy="true"]`'i (0,1,1) eziyor (Genel Bakış, Hızlı Temizlik, Tarayıcı, Çift Dosyalar, Fotoğraflar, Disk Haritası: `not-allowed`; yalnız Uygulamalar `progress`). `v2` etkin bir düğmeyi ölçtüğü için kaçırdı | **Düzeltildi:** `F2b-impl` (`button[aria-busy="true"]:disabled:not(.maccare-switch)` kuralına `cursor: progress`); `v2b` `busyDisabledCursor` |
| 3 | Önemli | İki `<select>`'te (`#dupSortSelect`, `#appsSortSelect`) klavye halkası yok: `focus:outline-none` sıfır özgüllüklü `:where` kuralını eziyor (Tab turu: 138 odaklanabilir öğeden yalnız bunlar). `focus:outline-none` tüm kod tabanında yalnız bu iki öğede geçer | **Düzeltildi:** `F2b-impl` (`html [class*="focus:outline-none"]:focus-visible`); `v2b` `selectRing` |
| 4 | Önemli | `.btn-pulse` animasyonu basma dönüşümünü eziyor (`#dupCleanBtn` etkinken basılıyken `transform` `matrix(1.0286…)`, gölge duruyor) | **Düzeltildi:** `F2b-impl` (`button.btn-pulse:active:not(:disabled) { animation: none; }`); `v2b` `pulsePressStillPresses` |
| 5 | Minör | `#cleanBtn` (düz düğme, `display: block`) "çalışıyor" içeriğinde ikon–etiket aralığı 0 ve 5 px dikey kayık (esnek düğmelerde 8 px) | **Düzeltildi:** `F2b-impl` (`button[aria-busy="true"]:has(> .maccare-btn-label)` → `inline-flex`, 8 px aralık); `v2b` `busyLabelLayout` |
| 6 | Minör | "Genişlik kilitlenir" yalnız `min-width`: büyümeyi engellemiyor (Fotoğraflar 136 → 149 px, Uygulamalar 97 → 145 px) | **Kısmen düzeltildi / Kabul:** belge gerçeği anlatır ("küçülmez"; `F2b-docs`). Tam kilit (`width` + kırpma) kısa etiketleri keser ("Taşınıy…"); `min-width` düğmenin küçülüp komşuları kaydırmasını önler |
| 7 | Minör | Uygulamalar başarı yolunda `setButtonBusy(false)` yalnız hata dalında; "Taşındı ✓" gösterilirken ≈ 400 ms `aria-busy="true"` kalır, eski `motionClean` elle `innerHTML` yedekler (ikinci durum makinesi) | **Kabul → Faz 3:** `buttonResult` bu yolu da tek durum makinesine alır (Faz 3 kapsamı) |
| 8 | Minör | Fotoğraflar tıklama işleyicisinde içeride meşgul koruması yok, yalnız `disabled` (devtools ile kaldırılırsa ikinci onay açılır; gerçek tıklama engelli) | **Kabul:** `disabled` bu akışın korumasıdır; gerçek tıklama IPC üretmedi (ölçüldü) |
| 9 | Minör | Elle spinner/`innerHTML` kalan dört düğme: Ölçülüyor (`app.js:1600`), Açılıyor (`:1623`), Güncelleniyor (`:3367`), Kaydediliyor (`:3898`) | **Kabul:** temizleme/taşıma akışı değil, spec §10 #5 kapsamı dışı; envanterde Faz 6 adayı |
| 10 | Minör | `diskmap.js:547` `setButtonBusy(false)` `finally` dışında (diğer 6 akışta `finally` içinde) | **Kabul:** `invokeTauriDetailed` hiç reddetmediği için erişilemez |
| 11 | Minör | `.maccare-switch:focus-visible` koyu temada `--focus-ring` yerine sabit `#FF6B6B` | **Düzeltildi:** `F2b-impl`; `v2b` `switchRingDark` |
| 12 | Minör | `scale(0.96)` her gölgesiz düğmeye uygulanıyor: Çift Dosyalar grup başlığı `button[data-toggle]` (812×44 px) basılınca 32 px küçülür | **Düzeltildi:** `F2b-impl` (`.flex-1`/`.w-full` düğmeler ölçeklenmez, `brightness(0.94)`); `v2b` `wideButtonDoesNotScale` |
| 13 | Minör | Ölü kod: `entry.timer`, `delete dataset.state`; odak seçicisinde `a[href]` (spec `a`) | **Kabul:** `entry.timer` ve `data-state` Faz 3'te kullanılır (`RESULT_HOLD_MS` zamanlayıcısı, `data-state="success"`); bağlantısız `a` odaklanamaz, `a[href]` daha doğru |
| 14 | Minör | Test zayıflığı: `":focus-visible {"` needle'ı ve `trash.contains("state.busy")` eski kodda da doğru | **Kısmen düzeltildi / Kabul:** `F2b-tests` needle'ı tam seçiciye sıkılaştırır ve yeni needle'lar ekler; `state.busy` önceden var olan korumanın regresyon bekçisidir |

### Faz 2 spec uyum yeniden incelemesi (F2b)

Aynı inceleyici, bağımsız ölçümlerle: dört Önemli bulgu kapandı (koyu temada basma, devre dışı ve hareketi azalt gölgesi; yedi akışta `progress` imleci ve gerçek ikinci tıklamada 0 yeni IPC; tüm ekranlarda 138 odaklanabilir öğeden halkasız öğe kalmadı; nabızlı `#dupCleanBtn` basılınca `matrix(1,0,0,1,2,2)`); yan etki yok (`:is(.flex-1, .w-full)` yalnız Çift Dosyalar grup başlığına eşleşir; `:has(> .maccare-btn-label)` yalnız meşgul akış düğmelerine); Tailwind derlemesi üç ağaçta aynı; `v1`, `v1b`, `v1c`, `v2`, `v2b` yeşil; `v2b` F2 hâlinde 9/9 düşüyor. **Hüküm: spec uyumlu, birleştirilebilir.** Kalan iki Minör: (a) nabızlı CTA'ya basış tek karede oluyor (≈ 1.024 ölçekli kare doğrudan `translate(2px,2px)` ve gölgesiz kareye geçer, 110 ms geçiş çalışmaz) — **Kabul** (bırakınca nabız yeniden başlar, görsel olarak kabul edilebilir); (b) Uygulamalar'da meşgul düğmesi 32 → 34 px uzar (`buttonContentHtml` ikonu sabit `text-[18px]`, normali 16) — **Kabul** (F2'den kalma, satır yüksekliğini etkilemez).

### Faz 2 kalite incelemesi (Faz 2 + F2b; `39c92ab`, F2b kod ve belge commit'leri)

**Düzeltmelerle merge edilebilir; Kritik bulgu yok.** Güçlü yanlar: durum makinesi küçük ve doğru (ikinci `busy=true` özgün içeriği korur, `buttonReset` `WeakMap` girdisini siler, etiket `escapeHtml` ile kaçırılır, ikon `aria-hidden`); Çöp Sepeti'ne taşıyan bütün IPC çağrıları (`perform_quick_clean` ×2, `clean_browser`, `clean_duplicates`, `clean_photos`, `uninstall_apps`, `trash_disk_map_items`) tek durum makinesinden geçer; geri yazma bu yedi düğmede dinleyici ya da saklı alt düğüm kaybettirmez; `innerHTML` takası odağı düşürmez; `:has` kuralı yerleşimi kaydırmaz; seçici maliyeti önemsiz. Bir Önemli, yedi Minör:

| # | Şiddet | Bulgu | Hüküm |
|---|---|---|---|
| 1 | Önemli | Devre dışı düğme hover'da hâlâ basılıyor ve gölgesi geri geliyor. Açık: `button:disabled` (0,1,1) Tailwind `hover:translate-*`/`hover:shadow-*` (0,2,0) yardımcılarını geçemiyor (`.maccare-disableable` taşımayan düğmelerde; `setOverviewBusy(true)` her Genel Bakış taramasında `#quickScanBtn`/`#deepScanBtn`'i devre dışı bırakır; ölçüm: `matrix(1,0,0,1,2,2)`, gölge `1px 1px 0`, `opacity 0.5`, `not-allowed`). Koyu: `html.dark button:disabled` (0,2,2) koyu hover gölgesini (0,3,1) geçemiyor (`#cleanBtn` hover'da `1px 1px 0 rgba(…)`). Aynı kaskad ailesi, belgenin "gölge ve dönüşüm yok (koyu temada da)" iddiası tutmuyordu | **Düzeltildi:** F2b (`button:disabled:hover { box-shadow: none; transform: none; }` (0,2,1), `html.dark button:disabled:hover { box-shadow: none !important; }` (0,3,2)); `v2b` `disabledHoverLight`, `disabledHoverDark` |
| 2 | Minör | Odak kuralının özgüllüğü belgelenenden farklı: `:where(…):focus-visible` sıfır değil (0,1,0) (`:focus-visible` `:where`'in dışında). `outline-none` taşıyan dört giriş (`#appSearchInput`, `#startupSearchInput`, `#prefQuickCleanAgeDays`, `#prefClutterMinimumMb`) halkayı yalnız kaynak sırasıyla (eşitlikte sonraki kazanır) alıyor; belge "yardımcı sınıflar ezebilir" diyordu | **Düzeltildi:** belge doğru anlatır (`F2b-docs`: tek sınıflı yardımcıları kaynak sırasıyla geçer, `focus:outline-none` (0,2,0) ezer); davranış iyi, kod değişmedi; spec §10 #19 gerekçesi güncellendi |
| 3 | Minör | Klavye odağı `disabled` ile düşüyor (eskiden de böyleydi): `setXBusy` `disabled = true` atayınca `activeElement` yaklaşık 150 ms içinde `BODY`'ye geçer, akış bitince geri gelmez. `finally` sırası (önce `setButtonBusy(false)`, sonra `setXBusy(false)`) odağı `buttonReset` içinde geri vermeyi zorlaştırır | **Kabul:** önceden var, bu fazın regresyonu değil; ayrı bir erişilebilirlik işi (Faz 6 adayı / backlog) |
| 4 | Minör | Ekran okuyucu "çalışıyor" durumunu duymuyor (eskiden de böyleydi): yedi düğmenin altısında `aria-label` var ("Taşınıyor…" erişilebilir ad olmaz), düğme `aria-busy`'si güvenilir duyurulmaz, canlı bölge yok | **Kabul → Faz 3:** sonuç/hata satır içi bandı duyuru bölgesidir (Faz 3 incelemesinde `role`/`aria-live` sınanır); "çalışıyor" duyurusu backlog |
| 5 | Minör | (14) bloğunun okunması zor: kurallar düzeltme sırasıyla dağınık, halka bildirimi üç kez yazılmış, `.maccare-switch:focus-visible` genel kuralla aynı (silinebilir), `html ` önekinin gerekçesi açıklanmamış | **Kısmen düzeltildi / Kabul:** `html ` önekinin gerekçesi yorumlandı. Bloğu yeniden düzenlemek kanıtlanmış kaskad davranışını riske atar; yedekli anahtar kuralı zararsız ve `v2b` `switchRingDark` onu da sınar |
| 6 | Minör | Aynı 9 satırlık try/finally beş yerde (`app.js:1427, 1680, 1926, 2194, 2817`); küçük bir `withBusyButton` yardımcısı `finally`'yi yapısal kılar (hüküm 10'daki farkı da kaldırır) | **Kabul:** eskiden gelen kalıp; refaktör Faz 2 kapsamı dışı |
| 7 | Minör | Küçük notlar: ikon `text-[18px]` sabit (Kaldır düğmesi 32 → 34 px); `:has` kuralının `inline-flex`i `.hidden`'ı ezerdi (çalışan düğmeyi gizleyen akış yok, ileride tuzak); hareketi azalt'ta geniş düğmeler 0.94 (belge 0.92 diyordu); etiketsiz `setButtonBusy(btn, true)` içeriği yedekleyip geri yazar (çağıran yok) | `.hidden` tuzağı **düzeltildi** (`:not(.hidden)`; `v2b` etiket yerleşimi); hareketi azalt belgesi **düzeltildi** (geniş olanlar 0.94); ikon boyu ve etiketsiz çağrı **Kabul** (yan etki yok / çağıran yok) |
| 8 | Minör | Test gücü: needle'lar metin varlığını sınar, kaskad sonuçlarını (özgüllük, sıra) yakalayamaz; bunu `v2`/`v2b` sınar ama git dışıdır; `>= 12` sayımı gevşek; çok satırlı needle'lar biçime bağlı | **Kabul:** spec §6'nın sözleşme testi + tarayıcı betiği ayrımı; `v2b` Faz 7'de son durumda yeniden koşulur |

### Faz 3 spec uyum incelemesi (commit'ler `1ac8b9f`, `a8304bf`; envanter `a7f19e6`)

Kapsam sağlam: `app.js`, `index.html`, `diskmap.js` ve `ui_contract.rs` özetleri planın bütünlük bloklarıyla birebir; envanter ve belge ekleri yama baytlarıyla aynı; yeni iki test eski arayüzde kırmızı (36 geçti, 2 kaldı), HEAD'de yeşil (38/38); tam `cargo test` 600 geçti (29 suite), fmt, `git diff --check` ve `node --check` temiz; `v3` HEAD'de yeşil, eski arayüzde on kontrolün yedisi düşüyor (bant 108 × 140'a sıkışıyor); yedi akış sahte IPC ile uçtan uca denendi: düğme "Taşınıyor…" → mint dolgu + "N öğe · X ✓" → 2,4 sn sonra `innerHTML`, `min-width`, `aria-busy`, `data-state` birebir geri geliyor; hata ve "0 taşındı" yollarında başarı hiç görünmüyor; sayaç 520 ms, easeOutExpo, `tr-TR` biçimli, monoton; hareketi azalt (işletim sistemi ve uygulama tercihi) etiketi anında son değere koyuyor; ardışık iki sonuç ve sayaç sürerken hata/reset/busy yarışları temiz; yedi temizleme çağrısının hepsi metrik geçiyor ve değerler `readCleanReport` ile Disk Haritası raporundan geliyor; Faz 2 #7 (Uygulamalar başarı yolunda ≈ 400 ms takılı `aria-busy`) kapandı; bant `role`/`aria-live` doğru. Üç Önemli ve altı Minör bulgu, hükümleriyle:

| # | Şiddet | Bulgu | Hüküm |
|---|---|---|---|
| 1 | Önemli | Koyu temada başarı metni okunmuyor: `button[data-state="success"] { color: #141C29 }` `!important` değil, mevcut `html.dark .text-on-surface { color … !important }` kuralı onu eziyor (silinen eski `.btn-status-success` iki temada da `!important` veriyordu). Ölçüm: 16 sonuç düğmesinin 15'inde krem metin / mint dolgu, kontrast 1,11:1 (açık temada 13,23); `motion-system.md` §2 #12 koyu sütunu koda uymuyor; `v3` yalnız açık temayı denetliyor | **Düzeltildi:** `F3b-impl` (`html.dark button[data-state="success"] { … color: #141C29 !important; }`); `v3b` `darkSuccessLabelReadable` (92 düğmede iki temada kontrast ≥ 4,5); sözleşme needle'ı; belge düzeltildi |
| 2 | Önemli | `motionClean` kart uçuşu "aynen kalır" değil: `animationend` dinleyicisi `{ once: true }` ve `event.target` süzmüyor; uçan Uygulamalar satırındaki düğmenin yeni animasyonları (`btnLabelIn` 150 ms, `btnFillSweep`) kabarıp kartı erken kaldırıyor (uçuş 620 ms yerine ≈ 145 ms, yolun %17–25'i; eski `buttonSuccessPop` ile 381 ms, %73–76). Yeni iki animasyonu kapatınca uçuş 617 ms | **Düzeltildi:** `F3b-impl` (`onEnd` yalnız `event.target === card` iken çalışır; `once` yerine dinleyici elle kaldırılır); `v3b` `cardFlightKeepsDuration` (560–900 ms); sözleşme needle'ı; belge düzeltildi |
| 3 | Önemli | Genel `flex-wrap` kuralı (errata #20) Disk Haritası "Öğe listesi" bölümünü bozuyor: bölüm sütun esnek ve `max-height: 440px`; `:has(> .maccare-inline-alert)` ile `wrap` alınca liste ikinci sütuna itiliyor (278 px), bant kartın dışına düşüyor. Tetikleyici: satırdaki "Finder'da göster" hatası | **Düzeltildi:** `F3b-impl` (genel kural ve bandın `flex-basis: 100%` bildirimi kalktı; yatay tarama kartları işaretlemede sarmalı); `v3b` `bandKeepsMountLayout` (20 bağlama noktası × 4 pencere genişliği); spec §10 #20 → #21 |
| 4 | Minör | Sayaç ilk karede eksi etiket verebilir (`progress` alt sınırdan kırpılmıyor; `-5 öğe · 0 B ✓`); F3b'nin ilk taslağında yerleşim okuması sayaçtan önce olduğundan daha da sıklaştı (`-237 öğe`) | **Düzeltildi:** `Math.max(0, …)`; `v3b` `countUpNeverNegative` (rAF zaman damgası 120 ms geride) |
| 5 | Minör | `display: block` düğmelerde (`#cleanBtn`, `#appsRescanBtn`) başarı içeriği bozuk: ikon–etiket aralığı 0, 5 px dikey kayma, yükseklik +5 px (46 → 51, 38 → 43); Faz 2'nin `aria-busy` düzeltmesi başarı durumuna uygulanmamıştı | **Düzeltildi:** `F3b-impl` (`button:is([aria-busy="true"], [data-state="success"]):not(.hidden):has(> .maccare-btn-label)`); `v3b` `successContentAligned` |
| 6 | Minör | Elle yazılmış dört düğmede kalıcı "Tamamlandı ✓" takılması (`trashMeasureBtn`, `trashOpenBtn`, `sysMonitorRefreshBtn`, `settingsSaveBtn`): bekletme sürerken yeniden tıklanıp IPC kalan süreden uzun sürerse akış `origHtml`'i başarı içeriği diye yakalıyor, birinci zamanlayıcı işlem sürerken döndürücüyü siliyor; plan bu düğmelere "dokunulmaz" demişti | **Düzeltildi** (Faz 2 #9 "Kabul" hükmü Faz 3 ile geçersiz kaldı: bu düğmeler artık `buttonResult`'a ulaşır): `F3b-impl` (dördü de `setButtonBusy`/`buttonResult` kullanır); `v3b` dört `…Recovers` kontrolü; envanterden "Faz 6 adayı" kalktı; spec §10 #13 notu |
| 7 | Minör | Test gücü: on üç mutasyonun sekizi sözleşme testlerinden kaçtı (sayaç çağrısı silme, yanlış bayt alanı, bekletme süresi, başarıda `aria-busy`, metin rengi, bant `aria-live`, hata dalında `buttonResult(false)`, dolgu animasyonu); `v3`'te "art arda iki eylemde zamanlayıcı sızıntısı yok" ve koyu tema denetimleri yok | **Düzeltildi:** `F3b-tests` bu mutasyonları kapatan needle'lar ekler (süre sabiti değerleri, `removeAttribute('aria-busy')`, `animateButtonMetrics(`, bant `aria-live`, `showResultMotion` dalları, koyu `!important` kuralı, dolgu animasyonu satırı, `bytes: freed } }` sayımı, kart uçuşu süzgeci); `v3b` `consecutiveResultsNoTimerLeak` ve koyu tema denetimi. Metin needle'ları kaskad sonucunu yine ölçemez: tarayıcı betikleri (git dışı) bunu sınar |
| 8 | Minör | Envanter: henüz olmayan Faz 5 öğelerini anıyor ("Tümünü seç", "Seçimi temizle", "≥ 100 öğede ek uyarı"); `.onclick` ile bağlı `appLeftoverConfirm` / `appLeftoverCancel` listede yok; "eklenecek (Faz 6)" kabul ölçütündeki "var ya da gerekçeli gerekmez" ikilisine oturmuyor; Çift Dosyalar, Fotoğraflar (ve her şey temizlenince Genel Bakış/Hızlı Temizlik) başarıyı tıklanan düğmede değil tarama düğmesinde gösteriyor, tablo bunu söylemiyor | **Düzeltildi:** `F3b-docs` (Faz 5 öğeleri F5 belge yamasında geri gelir; iki düğme eklendi; "Faz 6 adayı" kalktı; yeni "Sonuç (sayaç + bant)" sütunu) |
| 9 | Minör | Küçük tutarsızlıklar: `app.js:314` "başka yerde sabit süre yok" (sabit `4500` var); uygulama kaldırmada `items: 1 + extra.moved` (sabit 1); `motion-system.md` §5.1 eski ikon değişimi / 2200 ms kodunu hâlâ gösteriyor | **Düzeltildi:** yorum yalnız sonuç yanıtı sürelerini kapsar; `items: report.moved + extra.moved`; §5.1'e "GÜNCEL" işareti |

### Faz 3 kalite incelemesi (Faz 3; `a7f19e6`, `1ac8b9f`, `a8304bf`)

Kritik bulgu yok. Güçlü yanlar: durum makinesi yedi akışta doğru ve sızıntısız (düğme başına tek kayıt ve tek yedek; çalışıyor → başarı geçişinde yedek yeniden alınmıyor; tutma zamanlayıcısı her geçişte iptal ediliyor; sayaç döngüsü sıfırlamada, içerik değişiminde ve düğme DOM'dan çıkınca kendiliğinden duruyor); hata yolu asla başarı göstermiyor; metrikler doğru (başarı yalnız `failed === 0 && moved > 0` iken; Disk Haritası seçileni değil taşınanı veriyor); imza geriye uyumlu; hareketi azalt çift kilidi iki yeni animasyonu da kapsıyor; yeni CSS'in Tailwind adayları zaten derlemede. Üç Önemli, sekiz Minör ve not:

| # | Şiddet | Bulgu | Hüküm |
|---|---|---|---|
| 1 | Önemli | Koyu temada başarı etiketi okunmuyor (kontrast ≈ 1,1:1; spec §4.6 ihlali; silinen koyu `.btn-status-success` kuralı tam bu nedenle `!important` taşıyordu, yani gerileme; `motion-system.md:38` yanlış) | **Düzeltildi:** spec uyum #1 ile aynı (`F3b-impl`, `v3b`, belge) |
| 2 | Önemli | Elle yazılmış döndürücüler ile `buttonResult` arasında yarış (`trashMeasureBtn`, `trashOpenBtn`, `settingsSaveBtn`; Sistem İzleme'de yalnız görsel): iki yedek birbirinin geçici hâlini yakalıyor, etiket kalıcı bozuluyor; envanter "dokunulmaz" diyordu ama davranışları değişmişti | **Düzeltildi:** spec uyum #6 ile aynı; kök çözüm: dört düğme `setButtonBusy`/`buttonResult` üzerinden |
| 3 | Önemli | `:has()` kuralı tetikleyici düğmeyi yerinden sıçratıyor: Hızlı Temizlik boş kartında bant açılınca `qcScanBtn` 1080 px'te −524/+36 px, 960'ta −420/+56, 800'de −260/+40 kayıyor, bant kapanınca geri sıçrıyor (ana yolda: tam temizlikte sonuç `qcScanBtn`'e düşüyor); `v3` `bandOwnRowCompact` yalnız bandı ölçüyor | **Düzeltildi:** spec uyum #3 ile aynı. Ölçüm genişletildi: aynı kusur Tarayıcı, Uygulama ve Başlangıç tarama kartlarında 1280 px'te de vardı (inceleyici yalnız Hızlı Temizlik'i ölçmüştü); `v3b` `qcTriggerStaysPut` ve `bandKeepsMountLayout` |
| 4 | Minör | `display: block` düğmelerde başarı içeriği hizasız | **Düzeltildi:** spec uyum #5 |
| 5 | Minör | Sayaç sırasında genişlik her karede değişiyor (`qcScanBtn` 200 → 221 → 200 → … 9 farklı değer; `photosCleanBtn` 136 → 190–212) | **Düzeltildi:** `buttonResult` son etiketi yazıp genişliği ölçer, `min-width`'i ona kilitler, sonra 0'dan sayar; `v3b` `countUpKeepsWidth` (kusurlu hâlde aralık 13–50 px; 1 px alt piksel toleransı) |
| 6 | Minör | "Finder'da Aç" halka animasyonu bastırılıyor (`button[data-state="success"]`'in `animation` değeri `.animate-finder-launch`'ı eziyor) | **Düzeltildi:** `button[data-state="success"].animate-finder-launch` iki animasyonu birlikte çalıştırır; `v3b` `finderRingSurvivesSuccess` |
| 7 | Minör | Ölü kod: `@keyframes popIn` ve `.animate-pop-in` (tek kullanıcısı silinen başarı dalıydı) | **Düzeltildi:** silindi; sözleşme testi geri gelmesini engeller (Tailwind çıktısı değişmez) |
| 8 | Minör | `app.js:314` yorumu yanlış (sabit süreler `:947` 3800, `:1976` 6000, `:2292` / `:2453` 2500, `:3920` 4500) | **Düzeltildi:** yorum yalnız sonuç yanıtı (düğme + bant) sürelerini kapsar; diğer süreler spec kapsamı dışındaki bildirim yollarındadır (**Kabul**: taşınmaz) |
| 9 | Minör | Belgeler: `motion-system.md:38` (koyu yazı rengi iddiası), `:1207` ("İstatistik yenileme" Faz 6 adayı sayılıyor; envanterde "var"), `button-feedback-inventory.md:9` (sonuç sanki aynı düğmede), §5.1 eski `showResultMotion` kodunu "Birebir Yeni" diye gösteriyor | **Düzeltildi:** `F3b-docs` |
| 10 | Not | Erişilebilirlik: bant metniyle birlikte tek adımda ekleniyor; WebKit + VoiceOver önceden dolu eklenen `role="status"` bölgelerini güvenilir duyurmayabilir (ucuz çözüm: bandı boş ekleyip metni sonraki karede yazmak) | **Kabul → Faz 7:** doğrulanmamış risk; yerel pencerede VoiceOver ile denenir (G4 kullanıcı listesinde); doğrulanmadan kod eklenmez |
| 11 | Not | Gizli tuzak: `showToast(msg, 'success')` aktif ekrandaki ilk düğmeyi "Tamamlandı ✓" yapar | **Kabul:** bugün çağıran yok (Disk Haritası yalnız `'error'` geçiyor); çağıran eklenirse yalnız-bant dalına çevrilir |
| – | Kapsam dışı | `fetchStatisticsDetailed` `animate-spin` sınıfını düğmenin kendisine ekliyor (yenilerken düğmenin tamamı dönüyor) | **Kabul:** önceden var; envanterde not (`statsRefreshBtn`) |

### Faz 3 spec uyum yeniden incelemesi (F3b düzeltmeleri; `bf5ff83`, `ffd3930`, `d980333`)

Aynı inceleyici, bağımsız ölçümlerle (HEAD'in dışa aktarılmış kopyası): dokuz bulgunun hepsi kapandı: koyu temada düşük kontrast 0/32 (önce 15/16 düğmede 1,11:1); gerçek Uygulamalar akışında kart uçuşu 145 ms'den 631 ms'ye çıktı (yolun %100'ü); Disk Haritası liste bölümü `nowrap`, bant kart içinde (41–50 px), `qcScanBtn` her genişlikte yerinde (önce −260/−420/−524 ve +40/+56/+36 px); eksi etiket 0/16 (önce 4/16); `#cleanBtn` 46 → 46 px (önce 51), `#appsRescanBtn` 38 → 38 (önce 43); dört işleyicide başarı, arka uç hatası, `no-ipc`, "Finder açılamadı", "Ayarlar kaydedilemedi" ve kısmi telemetri senaryoları doğru, 4 sn'lik ikinci IPC ile yeniden basma etiketi bozmuyor; envanter kodla birebir; `items: report.moved + extra.moved` ile Uygulamalar akışı "2 öğe" gösteriyor. Kapılar: dışa aktarılmış HEAD'de tam `cargo test` 600 geçti (29 suite); yeni testler a8304bf arayüzünde kırmızı (35 geçti, 3 kaldı), HEAD'de yeşil 38/38; fmt, `node --check`, `git diff --check` temiz; plan bütünlük özetleri HEAD ile birebir; Tailwind yeniden derlemesi a8304bf ile bayt bayt aynı; `v1`, `v1b`, `v1c`, `v2`, `v2b`, `v3` yeşil; `v3b` a8304bf'de 14 kontrolün 12'sinde kırmızı. Yan etki taraması: 30 bağlamda (her görünür düğme ve boş bağlam, 4 genişlik; Disk Haritası ve Uygulamalar satırları dahil) HEAD hiçbir satırda base'den ya da a8304bf'den kötü değil; kalan "kayma" satırları (`dupStickyBar`, `photosStickyBar`, `dmStickyBar`) yapışkan çubuğun yukarı büyümesi, üç ağaçta aynı; `onEnd` süzgeci 3 kartlık uçuşta 655/705/765 ms'de kaldırıyor, `animationend` bastırılınca yedek zamanlayıcı 684/724/765 ms'de çalışıyor (çift sayım yok, `await applyOperationMotion('clean', …)` zinciri çözülüyor), hareketi azalt/boş liste/eksik hedef anında çözülüyor. **Hüküm: birleştirilebilir; açık Kritik/Önemli yok.** Üç Minör ve nitler:

| # | Şiddet | Bulgu | Hüküm |
|---|---|---|---|
| 1 | Minör | Genişlik kilidi eksik (bulgu 5'in yarım kalan kısmı; kalite R5 ile aynı): birim geçişlerinde (KB → MB → GB) ara etiketler son etiketten geniş: `qcScanBtn` 47 öğe · 1,3 GB'de ilk 6 karede +13–14 px, 1234 öğe · 5 GB'de 1 karede 1–8 px, kısa sentetik düğmede 25 px'e kadar; komşu metin 144 birleşimin 4'ünde satır sayısı değiştiriyor (a8304bf'de 9); `motion-system.md` "genişlik oynamaz" iddiası doğru değil. İnceleyicinin önerisi (kilidi en geniş aday etikete göre almak) birim geçişlerini tam kapsamıyor | **Düzeltildi:** `F3c-impl` (birim son değerinki ve rakamlar eşit genişlikte: kökten çözüm, aday ölçmeye gerek yok); `v3c` 30 birleşim × 3 bağlam: genişlik aralığı 0 px, birim geçişi 0, komşu metin satır değişimi 0 (F3b hâlinde 37 px / 15–17 / 7) |
| 2 | Minör | `v3b` kararsız: HEAD'de 6 koşunun 3'ü `allPassed`; düşen tek kontrol `countUpKeepsWidth`, 1 px toleransını ilk karedeki aşım yüzünden aşıyor (sorun kodda; kontrolün örnekleme zamanı yalnız ortaya çıkarıyor) | **Düzeltildi:** neden aynı kusurdu (ara etiket aşımı); F3c ile aşım yok, `v3b` art arda koşularda yeşil |
| 3 | Minör | Test gücü: yeni testlerle 13 eski mutasyonun 12'si yakalanıyor (`RESULT_HOLD_MS / 4` kaçıyor; `v3` ve `v3b` yakalıyor). 20 yeni mutasyondan sözleşme testlerinden kaçanlar: N14 (`motionClean` yedek zamanlayıcısını silmek; yalnız inceleyicinin `fly2` probu yakalıyor), N15 (`onEnd` dinleyicisini elle kaldırmamak; davranışça eşdeğer), N16 (bant süresi sabit 3000), N17 (Hızlı Temizlik `items: failed`) | **Düzeltildi:** `F3c-tests` (yedek zamanlayıcı needle'ı `}, flyMs + 60);`, gömülü süre listesine 3000/3500/5000/6000, beş akışın `{ metrics: { items: moved, bytes: freed } }` sayımı); N15 **Kabul** (eşdeğer mutant, zararsız) |
| Nit | — | `motion-system.md` "`flex-basis: 100%` bandı 350 px'e uzatıyordu" iddiası yeniden üretilemedi (animasyonlu bantta 140 px, kaldırınca 42–50 px) | **Düzeltildi:** belge ölçülen değerleri söyler (140 px; hareketi azaltta animasyonsuz 350 px) |
| Nit | — | `onEnd` yalnız `event.target`'a bakıyor: kartın kendi başka animasyonu uçuş sırasında biterse kart 436 ms'de kalkar | **Kabul:** bugün erişilebilir çağıran yok (uçan kartlara başka animasyon sınıfı eklenmiyor); `animationName` denetimi gerekirse eklenir |
| Nit | — | 18 px simge `sysMonitorRefreshBtn` ve `settingsSaveBtn`'yi 48 → 46 px yapıyor (1 px; satır oynamıyor); etiketsiz `setButtonBusy(btn, true)` sayaç sürerken eski etiketi yazmaya devam ediyor (çağıran yok) | **Kabul:** Faz 2 #7 ile aynı gerekçe |
| Nit | — | Disk Haritası liste bandı bölümün altına eklendiği için 800 px yükseklikte yapışkan çubuğun altında kalıyor | **Kabul:** önceden var; bant küçüldüğü için daha az görünür |

### Faz 3 kalite yeniden incelemesi (F3b düzeltmeleri; `bf5ff83`, `ffd3930`)

Aynı inceleyici, bağımsız ölçümlerle (kendi sunucusunda a8304bf ile karşılaştırmalı): 1–4 ve 6–9 numaralı bulgular kapandı (92 düğmenin hepsinde kontrast 13,23:1; dört düğmede ikinci tıklama 4 sn'lik IPC ile ve hata yollarında — arka uç hatası, `{ok:false}`, `no-ipc` — içerik, `aria-busy` ve `disabled` doğru, Sistem İzleme'nin düğmesiz açılış çağrısı durum makinesine girmiyor; dört tarama kartı dört genişlikte uzun hata metniyle 0 px oynuyor ve bant kartın iç genişliğini dolduruyor, Disk Haritası'nda yapışkan çubuktaki başarı bandı 52 px, liste satırındaki Finder hatası bandı 45 px ve bölümün içinde; `cleanBtn` / `appsRescanBtn` hizası 8 px, kayma 0; Finder halkası ve dolgu birlikte; kart 639 ms'de kalkıyor, süzgeç ile yedek zamanlayıcı sayacı iki kez düşürmüyor); genel bant kuralının kaldırılması başka bir bağlama noktasını bozmuyor (20 sabit nokta, Genel Bakış hero'su ve yapışkan çubuklar dahil); `flex-1 min-w-0` 800 px'te dört kartta taşma üretmiyor; `v3b` 14/14; `html.dark .hover\:text-on-surface:hover` (0,3,1) kuralı yalnız `<a>` gezinme öğelerinde, hiçbir düğmede yok. **Hüküm: birleştirilebilir; Kritik/Önemli yok.** İki Minör ve iki not:

| # | Şiddet | Bulgu | Hüküm |
|---|---|---|---|
| R5 | Minör | Sayaç genişliği yalnız büyük değerlerde sabit (#5 kısmen açık): `min-width` yalnız küçülmeyi engelliyor; ara etiketler küçük birimde ("69,3 MB", "1.012,7 MB") son etiketten ("1,0 GB") geniş. Uygulamalar'ın sonuç düğmesinde 2 öğe / 1,05 GiB: kilit 168 px, en geniş 201 px (38 karenin 14'ü kilidin üstünde); 1 öğe / 1,3 GiB: +25 px; `photosScanBtn` +4 px. `v3b` 1234 öğe / 5 GiB'de ara etiketler dar kaldığı için yakalayamıyordu | **Düzeltildi:** `F3c-impl` (`formatBytes(bytes, unitBytes = bytes)`; `metricsLabel` birimi son değerden alır; `.maccare-btn-label` `font-feature-settings: "tnum"`); `v3c` `countUpWidthSteadyRealistic`, `countUpUnitPinned`, `labelDigitsAreTabular`; sözleşme needle'ları. Önerilen `font-variant-numeric: tabular-nums` yerine `font-feature-settings: "tnum"` yazıldı: Tailwind taraması CSS metnindeki `tabular-nums`'u yardımcı sınıfa çevirip derleme dosyasını değiştirirdi |
| R9 | Minör | Belgelerde iki yanlış: `motion-system.md:1209` "İstatistik yenileme … içerik değişmez" (kod düğmeyi döndürür ve başarıda etiket "Tamamlandı ✓" olur; envanter doğru); envanter `cleanBtn` satırı "seçilenlerin hepsi temizlendiyse `quickScanBtn`" (kod `remaining === 0`, yani hiç satır kalmadıysa) | **Düzeltildi:** `F3c-docs` (aynı yanlış `qcCleanBtn` satırında da vardı: "hiç kart kalmadıysa") |
| Not | — | `app.js` sabit-süre yorumundaki "yalnız" Tarayıcı kısmi sonuç bandını (`app.js:1983`, 6000 ms) dışarıda bırakıyor | **Düzeltildi:** yorum `showResultMotion` yoluna daraltıldı (`F3c-impl`) |
| Not | — | `buttonResult` etiket öğesini iki kez sorguluyor; `.animate-finder-launch` kuralı iki animasyon tanımını kopyalıyor | **Kabul:** yorumla açıklandı, kazanç küçük |
| 10, 11 | Not | VoiceOver bant duyurusu ve `showToast` tuzağı: Kabul hükümleri | **Katılıyor:** VoiceOver G4 kullanıcı kontrol listesinde (plan Task 7.x) |
