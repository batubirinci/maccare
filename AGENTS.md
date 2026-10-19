# MacCare agent instructions

## Start here

1. Read `notes/session-logs/2026-10-08-maccare-handoff.md` before making changes.
2. Run `git status --short` and inspect existing diffs. Preserve uncommitted work.
3. Verify test baseline with `rtk cargo test` (all 261 tests across 10 suites pass).

## Product scope

MacCare is an open-source Rust/egui macOS maintenance app inspired by the user's CCleaner reference. It is the application itself, not a pricing page or plan selector. Use Turkish UI copy, descriptive accessibility labels, and a local-only design. Do not add network APIs, cloud account login, telemetry, Windows-only updaters, Recuva, or Speccy screens.

## Safety rules

- Never start a scan when the app opens or when navigation changes. The user starts each scan.
- Keep filesystem access capability-relative. Reject symlinks, package traversal except the read-only `.app` size estimator, and mount/device crossings.
- Tests must use temporary directories and fake Trash backends. Do not inspect or mutate real user files, caches, apps, or startup items during development.
- Move only items the user selected after a separate confirmation. Use the same-device macOS Trash path with exclusive/no-clobber rename. Exception to capability-relative access: the destination is `.Trash/<unique>` resolved from the verified home descriptor without opening `~/.Trash` (macOS TCC blocks reading it without Full Disk Access but allows renaming into it); `.Trash` must be checked with `fstatat`/`faccessat` (not a symlink, same device) before and after the move, and the moved item's dev/ino must match the source or it is renamed back. Only the Trash size probe may open `~/.Trash`. Never permanently delete, copy-delete, overwrite an existing Trash item.
- App leftovers: after the user confirms an uninstall, MacCare may move leftovers to the same-device Trash only from the fixed `~/Library` location list in `src/scanner/leftovers.rs`. Match the exact bundle id case-insensitively (Preferences: exactly `<bundle id>.plist`; LaunchAgents also accept `<bundle id>.*.plist`; Group Containers accept the exact id or any `<prefix>.<bundle id>`). The same id rules also apply to the bundle ids of helper apps inside the selected bundle's `Contents/Library/LoginItems`. A `~/Library/LaunchAgents` plist also matches when its `Program` or `ProgramArguments[0]` lies inside the selected `.app` (paths containing `..` are rejected). Reject malformed bundle ids (fewer than two dot segments, under 5 characters, non-ASCII). Match by app name only in Application Support and Logs, only for names of 4+ characters, and never for shared or vendor-umbrella folder names on the denylist in `src/scanner/leftovers.rs`. Never clean leftovers while the app bundle is still in place. Never touch `com.apple.*`, anything outside the home folder, symlinks, or mount crossings. Show every leftover before the confirmation.
- Selected roots on another device are analysis-only until a safe per-volume Trash adapter exists.
- Startup inventory stays read-only for files: never edit, move or remove launchd plists. The only allowed mutation is `launchctl enable|disable gui/<uid>/<label>` for non-Apple LaunchAgents found in `~/Library/LaunchAgents` or `/Library/LaunchAgents`, after a fresh inventory lookup and a user action. LaunchDaemons and `/System` items are read-only. Call the LaunchAgent/Daemon subset what it is; do not claim a complete Login Items inventory.
- Persist preferences and statistics only under `~/Library/Application Support/MacCare`. Respect the current local-statistics privacy choice. Do not write user data to the repository.

## Engineering workflow

- Before a feature or fix: map code paths, research unstable platform/library behavior from primary sources, update the plan/brief, then implement.
- Use tests-first: add a focused failing test, observe RED, implement the smallest fix, observe GREEN, then run the full gates.
- Follow the user-supplied team workflow: explorer → researcher → plan → coder → tester → reviewer. Give agents explicit file ownership and remind them to preserve other agents' work. Keep shared-file edits sequential.
- Treat review findings as required work unless explicitly documented as a nonblocking ruling in the SDD ledger.
- Use Conventional Commit messages. Do not commit unrelated or pre-existing user changes.
- In this environment, prefix shell commands with `rtk` when available.

## Required checks

Before marking a task complete, run:

```sh
rtk cargo test
rtk cargo fmt --check
rtk cargo clippy --all-targets -- -D warnings
rtk git diff --check
```

For native UI changes, also run `rtk cargo run`, inspect the macOS app with CUA, and verify the relevant screen at compact and wide sizes. Do not claim visual parity from egui tests alone.

## Current handoff

- **Architecture & Status:**
  - Tasks 1–5 (Foundation & Visual Polish) are reviewed and committed.
  - Tasks 1–8 of `docs/superpowers/plans/2026-10-08-maccare-illustrated-ui.md` (Lyon SVG compilation, vector rigging, warm flat palettes, dynamic charts, hero illustrations) are complete and committed (`07b6567`).
  - 10-Screen Redesign (Tasks 1–6 of `docs/superpowers/plans/2026-10-09-maccare-screen-redesign.md` & Variation 1 Rollout) is complete and committed (`fedc063`, `9a6fc21`):
    - All 10 views fully embody Variation 1 ("Warm Flat & Karakterli / Maskotlu") approved by user:
      - Custom warm flat hero headers (`views::common::hero_header`) with mascot character icons on every screen.
      - Styled Coral (`#FF6B6B`) primary buttons (`views::common::primary_button`) with dark ink outlines and rounded corners.
      - Rich multi-column card grids replacing lonely buttons and empty spaces.
      - `src/views/browser.rs`: 3-column browser cards (Safari, Chrome, Firefox) + cookie protection status pills.
      - `src/views/selected_folder.rs`: 2-column location cards (`~/Downloads`, `~/Documents`, `~/Desktop`, `~/Pictures`) + Finder picker card + guidance boxes.
      - `src/views/apps.rs`: 2-column system & user applications quick preset cards + Finder picker + safe uninstall guide.
      - `src/views/startup.rs`: 2-column Launchd background services & Login items guidance cards + status pills (`[Açılışta Çalışır]`, `[Sürekli Aktif]`).
      - `src/views/system_monitor.rs`: Control bar with Coral refresh button, 3-column preview cards in idle (CPU, RAM, SSD), and dynamic vector gauges in active mode.
      - `src/views/statistics.rs`: Header bar with Coral refresh button, 3 KPI cards (`KAZANILAN ALAN`, `BAŞARILI İŞLEM`, `GİZLİLİK DURUMU`), and formatted history.
      - `src/views/settings.rs`: 2x2 grid of 4 thematic cards (Görünüm & Tema, Hareket & Görseller, Temizlik Eşikleri, Gizlilik & Depolama) + Coral save button.
      - `src/views/quick_clean.rs`: 3 scope cards with status pills, sleeping disk mascot idle scene, and Coral scan button.
      - `src/app.rs`: De-duplicated headers, centered responsive layout, clean routing.
  - Release bundle `target/MacCare.app` (v0.1.0) is built and verified via `tools/build-app.sh --release`.
  - All gates are GREEN: `rtk cargo test` (261 passed, 10 suites), `rtk cargo fmt --check`, `rtk cargo clippy --all-targets -- -D warnings`, `rtk git diff --check`.
- **2026-10-16 — UX audit, Derin Analiz, app leftovers, startup toggles** (plan: `docs/superpowers/plans/2026-10-15-ux-audit-derin-analiz-kalintilar.md`, Tauri UI in `ui/`). Uncommitted in the working tree.
  - Moving to Trash requires Full Disk Access: macOS TCC blocks opening `~/.Trash` otherwise. `scanner::trash_probe::open_trash` is the single gate; commands preflight it before consuming scan state, and the UI shows `#fdaBanner` with `open_system_settings`.
  - Quick-scan state (`LAST_SCAN`) is consumed per selected category; unselected categories stay cleanable. Quick scan skips `Caches/{com.apple.Safari,Google/Chrome,Firefox}`.
  - Derin Analiz (`start_deep_scan`): quick roots plus opt-in old Downloads (≥30 days) and large files (≥500 MiB in Desktop/Documents/Movies). Personal roots skip dotted entries and package directories; every personal candidate is listed before cleaning.
  - App leftovers: `scan_app_leftovers` / `clean_app_leftovers` (`src/scanner/leftovers.rs`), refused while the app bundle is still in place.
  - Startup: `set_startup_item_enabled` → `launchctl enable|disable gui/<uid>/<label>` via the `Launchctl` trait (fake in tests), with the shared `startup::can_toggle` predicate.
  - UI: every scan pane uses `data-scan-idle` / `data-scan-progress` / `data-scan-results` with `runScanFlow`/`resetScanFlow`. CSP `script-src` is `'self'` (no inline scripts). `ui/assets/vendor/tailwind.css` is a static build: rebuild offline with the command in `ui/tw.config.js` when adding classes.
  - Gates: `rtk cargo test` 558 passed (28 suites); fmt, clippy `-D warnings`, `git diff --check`, `node --check ui/app.js` clean. Use `CARGO_INCREMENTAL=0` when disk space is tight.
  - Not yet verified in the native window (no screen-recording permission in the agent session): CSP without `'unsafe-inline'`, `convertFileSrc` thumbnails, dark mode, compact width, VoiceOver.
- **2026-10-17 — Layout düzeltmeleri (L1–L10) + Disk Haritası** (spec: `docs/superpowers/specs/2026-10-17-layout-audit-ve-disk-haritasi-design.md`, plan + SDD kararları: `docs/superpowers/plans/2026-10-17-layout-audit-ve-disk-haritasi.md`). Branch `claude/ui-audit-disk-size-ff5329` (worktree), `dc170dc` ana checkout'un commit edilmemiş işinin aynası, sonrası feature commit'leri.
  - UI: header sürükleme bölgesi + aktif ekran adı; pane başı `h-10` şeritleri ve sahte kabuk ("Canlı Koruma", avatar, "v3.4", "Sistem Harika") kaldırıldı; `switchView` kaydırmayı sıfırlar ve `h1`'e odaklanır; Genel Bakış hero/KPI ve İstatistik KPI tek yatay bileşen; 6 boş durumda "Ne taranır" 3'lü kart; Sistem İzleme ilk değerler "—"; Ayarlar eşiği MB; Finder çipi alt satırda.
  - Disk Haritası: `scanner::disk_map` (yetenek-göreli ağaç, hard link tek sayım, paket yaprak, 200 dosya/dizin katlama, 256 girdide ilerleme, iptal), `SystemTrash::move_directory` (dev/ino doğrulamalı klasör taşıma), `tauri_commands::disk_map` (`start_disk_map_scan` + `ipc::Channel` ilerleme, `cancel_disk_map_scan`, `get_disk_map_children`, `trash_disk_map_items`; `Scope` ile ev-göreli korunan yollar), `ui/diskmap.js` (squarified treemap + liste + breadcrumb + seçim + onaylı taşıma; `window.MacCareUI` köprüsü). Tailwind `content` artık `ui/diskmap.js`'i de tarar.
  - Doğrulama: `rtk cargo test` 594 (30 suite), fmt, clippy `-D warnings`, `git diff --check`, `node --check`; web önizlemede (IPC stub) 1080×800 ve 800×600 boş/ilerleme/sonuç/içe inme/taşıma akışları görüldü. Yerel pencere ekran kaydı izni olmadığı için gerçek Tauri penceresi görüntülenemedi; `/Applications/MacCare.app` bu dalın release paketidir.
  - Paketleme: `node ~/.npm/_npx/81a0b12969b730e4/node_modules/@tauri-apps/cli/tauri.js build` (cargo-tauri kurulu değil; npx önbelleği). `tauri.conf.json` `bundle.icon` eklendi.
- **2026-10-17 — Hareket, düğme durumları, sonuç yanıtı, SVG Disk Haritası, dokununca seçme** (spec: `docs/superpowers/specs/2026-10-17-hareket-buton-disk-haritasi-design.md`, plan: `docs/superpowers/plans/2026-10-17-hareket-buton-disk-haritasi.md`). Branch `claude/hareket-buton-disk-haritasi` (worktree), taban `968aedf`.
  - Hareket: `switchView` sıralı çıkış → takas → giriş (`updateNav`, `MacCareMotion.paneExit` 50 ms, `swapToView`, giriş 200 ms; hızlı tıklamada son hedef kazanır; gezinme tarama başlatmaz). Düğme durumları tek CSS bloğu "(14) DÜĞME DURUMLARI" (basma, `:focus-visible` halka, devre dışı, `aria-busy`; hareketi azalt çift kilidi). `MacCareMotion.setButtonBusy` / `buttonReset` / `buttonResult` tek durum makinesi; `showResultMotion(btn, ok, message, { metrics })`; `RESULT_HOLD_MS`, `BAND_*`, `COUNT_UP_MS` sabitleri; `btn-status-success` kaldırıldı. Elle yazılmış döndürücü kalmadı: Çöp ölç/aç, Sistem İzleme yenile ve Ayarlar kaydet de aynı durum makinesinden geçer (F3b); düğme başına sonuç kararı `notes/motion/button-feedback-inventory.md` içinde. Satır içi bant yatay tarama kartlarında `flex-wrap` + `flex-1 min-w-0` ile kendi satırında açılır (genel `flex-wrap` kuralı yok: düğmeyi sıçratıyordu).
  - Disk Haritası: canvas yerine SVG treemap (`#dmTreemap`, `role="listbox"`, roving tabindex); saf mantık `ui/diskmap-logic.js` (`squarify`, `layoutCells`, seçim: `normalizeSelection`, `selectAll`, `rangeSelect`, `selectionTotals`) Node ile test edilir (`tests/js/diskmap_logic.test.mjs`, `tests/ui_logic.rs` ile `cargo test` içinden; Node yoksa test kırmızı); SVG sprite (`#dm-i-*`), `disk_map.svg`, `disk_map_empty.svg`. Seçim: tek dokunuş seçer, çift tık girer (ilk tıkın seçimini geri alır), ⌘A, Shift aralığı, "Tümünü seç (N)"; korunan/`folded`/salt-okunur öğe asla seçilmez; taşıma yine ayrı onaydan geçer (≥ 100 öğede ek uyarı).
  - Araçlar: `tools/ui-preview-server.py` (önbelleksiz önizleme), `tools/ui-preview-stub.js` (`window.__TAURI__` taslağı; senaryolar `full|single|empty|protected|readonly|many|deep|bulk`), `.claude/launch.json` `ui-preview-worktree` (8766). Tarayıcı doğrulama betikleri plan dosyasındadır.
  - Gates: `rtk cargo test` 605 geçti (30 suite; taban 594/29), `rtk cargo fmt --check`, `rtk cargo clippy --all-targets -- -D warnings`, `rtk git diff --check`, her `ui/*.js` için ayrı `node --check` temiz. Tailwind yeniden derlendi (`.h-6`, `.h-auto`, `.w-6`, `.ease-in` eklendi; kullanılmayanlar düştü).
  - Doğrulama: web önizlemede (IPC taslağı) Faz 1–5 betikleri yeşil (son düzeltme turundan sonra toplu regresyon ve "sonra" ekran görüntüleri alınmadı). Gerçek Tauri penceresi (ekran kaydı izni yok) kullanıcı kontrolünde: compact/wide, koyu mod, VoiceOver, ⌘A, çift tık, Tab halkası.
  - Faz 6: Hızlı Temizlik, Genel Bakış, Tarayıcı, Çift Dosyalar ve Fotoğraflar'da "Tümünü seç (N)" + satıra dokununca seç (`bindRowSelect`/`bindSelectAll` in `ui/app.js`); yalnız güvenli kutular (boş kategori, kişisel kategoriler, çerez kutusu, kilitli tarayıcı, "saklanacak" kopya hariç); onay adımı değişmedi; Başlangıç salt okunur. Disk Haritası: seçilemez karolar `aria-disabled`, koyu tema halkaları, etiket "…", liste 300 satırda "N öğe daha göster". Gates: `rtk cargo test` 615 (31 suite). Web önizlemede `.playwright-mcp/f6.js` (taslak artık bu ekranların taramalarını da taklit eder) ve v1–v5 yeşil.
