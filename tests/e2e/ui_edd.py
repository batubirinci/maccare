#!/usr/bin/env python3
"""MacCare kalıcı Playwright UI-EDD (Eval-Driven Development) test paketi.

Canlı Chromium üzerinde `tools/ui-preview-server.py`, `tools/ui-preview-stub.js`
ve `tools/ui-layout-audit.js` ile tüm 11 ekranın yerleşim geometrisini, yapışkan
çubuk davranışını, WCAG 2.5.8 (24x24 px) ve 32 px çip/sekme hedef boyutlarını,
UI Ölçeği (%125 / %150) stres durumlarını ve temel etkileşim akışlarını doğrular.

Çalıştırma:
    python3 tests/e2e/ui_edd.py
"""
from __future__ import annotations

import os
import shutil
import socket
import subprocess
import sys
import time
import urllib.request
from pathlib import Path
from typing import Any

from playwright.sync_api import Page, sync_playwright

ROOT = Path(__file__).resolve().parents[2]
STUB_JS = (ROOT / "tools" / "ui-preview-stub.js").read_text(encoding="utf-8")
AUDIT_JS = (ROOT / "tools" / "ui-layout-audit.js").read_text(encoding="utf-8")

ALL_SCREENS: list[tuple[str, str, str | None]] = [
    ("view-genel-bakis", "Genel Bakış", "quickScanBtn"),
    ("view-hizli-temizlik", "Hızlı Temizlik", "qcScanBtn"),
    ("view-disk-haritasi", "Disk Haritası", "dmScanBtn"),
    ("view-tarayici-temizligi", "Tarayıcı Temizliği", "browserScanBtn"),
    ("view-cift-dosyalar", "Çift Dosyalar", "dupScanBtn"),
    ("view-fotograflar", "Fotoğraflar", "photosScanBtn"),
    ("view-uygulamalar", "Uygulamalar", "appsScanBtn"),
    ("view-baslangic", "Başlangıç", "startupScanBtn"),
    ("view-sistem-izleme", "Sistem İzleme", None),
    ("view-istatistikler", "İstatistikler", None),
    ("view-ayarlar", "Ayarlar", None),
]

VIEWPORTS: list[tuple[int, int]] = [
    (800, 600),
    (1080, 800),
    (1440, 900),
]

CHIP_AND_TAB_SELECTOR = (
    "#statsCategoryFilter button, "
    '#dmTabs [role="tab"], '
    "#dupTypeFilterChips button, "
    "#photosFilterChips button, "
    "#browserFilterChips button"
)


def find_free_port() -> int:
    with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as s:
        s.bind(("127.0.0.1", 0))
        return int(s.getsockname()[1])


def start_preview_server(port: int) -> subprocess.Popen[str]:
    proc = subprocess.Popen(
        [sys.executable, str(ROOT / "tools" / "ui-preview-server.py"), str(port)],
        cwd=str(ROOT),
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        text=True,
    )
    url = f"http://127.0.0.1:{port}/ui/index.html"
    deadline = time.monotonic() + 10.0
    while time.monotonic() < deadline:
        if proc.poll() is not None:
            out, err = proc.communicate(timeout=2)
            raise RuntimeError(f"Önizleme sunucusu erken kapandı ({proc.returncode}): {out}\n{err}")
        try:
            with urllib.request.urlopen(url, timeout=1.0) as resp:
                if resp.status == 200:
                    return proc
        except Exception:
            time.sleep(0.1)
    proc.terminate()
    raise RuntimeError(f"Önizleme sunucusu {url} adresinde ayağa kalkmadı")


def detect_chrome_executable() -> str | None:
    env_path = os.environ.get("PLAYWRIGHT_CHROME_PATH") or os.environ.get("CHROME_PATH")
    if env_path and Path(env_path).exists():
        return env_path
    for candidate in ("/usr/bin/google-chrome", "/usr/bin/chromium", "/usr/bin/chromium-browser"):
        if Path(candidate).exists():
            return candidate
    for name in ("google-chrome", "chromium", "chromium-browser"):
        found = shutil.which(name)
        if found:
            return found
    return None


def open_app(page: Page, base_url: str, width: int, height: int, dark: bool) -> list[str]:
    errors: list[str] = []
    page.on("pageerror", lambda exc: errors.append(f"pageerror: {exc}"))
    page.on(
        "console",
        lambda msg: errors.append(f"console.error: {msg.text}") if msg.type == "error" else None,
    )
    page.set_viewport_size({"width": width, "height": height})
    page.goto(f"{base_url}/ui/index.html", wait_until="domcontentloaded")
    # İlk yüklemede hızlandırılmış sahte tarama + animasyon azaltma (deterministik ölçüm).
    page.evaluate(
        """(dark) => {
            if (window.__MC_STUB__) window.__MC_STUB__.setScanMs(40);
            document.body.classList.add('reduce-motion');
            document.documentElement.classList.toggle('dark', dark);
        }""",
        dark,
    )
    page.wait_for_timeout(120)
    return errors


def navigate_to(page: Page, pane_id: str, label: str) -> None:
    page.evaluate(
        """(label) => {
            const btn = [...document.querySelectorAll('nav a, nav button, aside a, aside button')]
                .find((el) => (el.textContent || '').trim().includes(label));
            if (!btn) throw new Error('Nav öğesi bulunamadı: ' + label);
            btn.click();
        }""",
        label,
    )
    page.wait_for_function(
        """(paneId) => {
            const pane = document.getElementById(paneId);
            return !!pane && !pane.classList.contains('hidden');
        }""",
        arg=pane_id,
        timeout=5000,
    )
    page.wait_for_timeout(80)


def ensure_scanned(page: Page, pane_id: str, scan_btn_id: str | None) -> None:
    if not scan_btn_id:
        if pane_id == "view-sistem-izleme":
            page.evaluate("() => document.getElementById('sysMonitorRefreshBtn')?.click()")
            page.wait_for_timeout(120)
        return
    already_results = page.evaluate(
        """(paneId) => {
            const pane = document.getElementById(paneId);
            const res = pane?.querySelector('[data-scan-results]');
            return !!res && !res.hidden;
        }""",
        pane_id,
    )
    if already_results:
        return
    page.evaluate("(id) => document.getElementById(id)?.click()", scan_btn_id)
    page.wait_for_function(
        """(paneId) => {
            const pane = document.getElementById(paneId);
            const res = pane?.querySelector('[data-scan-results]');
            return !!res && !res.hidden;
        }""",
        arg=pane_id,
        timeout=8000,
    )
    page.wait_for_timeout(120)


def measure_pane(page: Page, pane_id: str) -> dict[str, Any]:
    return page.evaluate(
        """({ paneId, chipSel }) => {
            const zoom = parseFloat(getComputedStyle(document.documentElement).zoom || '1') || 1;
            const audit = window.__MC_AUDIT.audit('#' + paneId);
            const smallTargets = window.__MC_AUDIT.targets('#' + paneId, 24);
            const fonts = window.__MC_AUDIT.fonts('#' + paneId);
            const bars = window.__MC_AUDIT.stickyBars();
            const docEl = document.documentElement;
            const docOverflow = Math.round(docEl.scrollWidth - docEl.clientWidth);

            // Çip ve sekme yükseklikleri (E5.2: en az 32 px).
            const pane = document.getElementById(paneId);
            const smallChips = [];
            pane.querySelectorAll(chipSel).forEach((el) => {
                if (el.getClientRects().length === 0 || el.closest('[hidden], .hidden')) return;
                const box = el.getBoundingClientRect();
                if (box.width === 0 || box.height === 0) return;
                if (box.height < 31.5 || box.width < 24) {
                    smallChips.push({
                        text: (el.textContent || '').trim().slice(0, 30),
                        width: Math.round(box.width * 10) / 10,
                        height: Math.round(box.height * 10) / 10,
                    });
                }
            });

            // Yapışkan çubuk içi etkileşimli öğeler örtüşmemeli ve görünür alanın dışına taşmamalı.
            const barOverlaps = [];
            const viewportW = docEl.clientWidth;
            const viewportH = window.innerHeight;
            pane.querySelectorAll('.maccare-sticky-bar').forEach((bar) => {
                if (bar.getClientRects().length === 0 || bar.closest('[hidden], .hidden')) return;
                const barBox = bar.getBoundingClientRect();
                const items = [...bar.querySelectorAll('button, a, select, input')]
                    .filter((el) => el.getClientRects().length > 0 && !el.closest('[hidden], .hidden, .maccare-sr-only'));
                const rects = items.map((el) => ({
                    text: (el.textContent || el.id || el.tagName).trim().slice(0, 24),
                    r: el.getBoundingClientRect(),
                }));
                for (let i = 0; i < rects.length; i += 1) {
                    const a = rects[i].r;
                    if (a.right > viewportW + 1.5) {
                        barOverlaps.push(`bar-right-overflow:${bar.id}:${rects[i].text}`);
                    }
                    for (let j = i + 1; j < rects.length; j += 1) {
                        const b = rects[j].r;
                        const ix = Math.min(a.right, b.right) - Math.max(a.left, b.left);
                        const iy = Math.min(a.bottom, b.bottom) - Math.max(a.top, b.top);
                        if (ix > 1 && iy > 1) {
                            barOverlaps.push(`overlap:${bar.id}:${rects[i].text}<->${rects[j].text}`);
                        }
                    }
                }
                // Çubuk içi metin/düğme grubu bar sınırını aşmamalı.
                if (barBox.right > viewportW + 1.5) {
                    barOverlaps.push(`bar-box-overflow:${bar.id}:${Math.round(barBox.right)}>${Math.round(viewportW)}`);
                }
                // Çubuğun yüksekliği gerçek görünür yüksekliğe göre (zoom dahil) aşırı olmamalı.
                const effectiveShare = Math.round((100 * barBox.height) / (viewportH / zoom));
                if (effectiveShare > 34) {
                    barOverlaps.push(`bar-too-tall:${bar.id}:${Math.round(barBox.height)}px(${effectiveShare}%)`);
                }
            });

            // `beyond` ölçümünü zoom altında gerçek clientWidth (CSS px) ile kontrol et.
            const beyondCss = audit.beyond.filter((b) => b.right > viewportW + 1.5);

            return {
                zoom,
                viewportW: Math.round(viewportW),
                docOverflow,
                beyond: beyondCss,
                clipped: audit.clipped,
                smallTargets,
                smallChips,
                minFontPx: fonts.smallest ? fonts.smallest.px : 99,
                smallestExamples: fonts.smallest ? fonts.smallest.examples : [],
                bars,
                barOverlaps,
            };
        }""",
        {"paneId": pane_id, "chipSel": CHIP_AND_TAB_SELECTOR},
    )


def assert_pane_rubric(
    failures: list[str],
    ctx: str,
    m: dict[str, Any],
    *,
    max_bar_share: int = 24,
) -> None:
    if m["docOverflow"] > 1:
        failures.append(f"[{ctx}] Yatay belge taşması: scrollWidth-clientWidth = {m['docOverflow']}px")
    if m["beyond"]:
        failures.append(f"[{ctx}] Görünüm dışına taşan öğeler ({len(m['beyond'])}): {m['beyond'][:3]}")
    if m["clipped"]:
        failures.append(f"[{ctx}] Kırpılan metinler ({len(m['clipped'])}): {m['clipped'][:3]}")
    if m["smallTargets"]:
        failures.append(f"[{ctx}] WCAG 2.5.8 (<24px) küçük hedefler ({len(m['smallTargets'])}): {m['smallTargets'][:4]}")
    if m["smallChips"]:
        failures.append(f"[{ctx}] 32px altı çip/sekme hedefleri ({len(m['smallChips'])}): {m['smallChips'][:4]}")
    if m["minFontPx"] < 11:
        failures.append(f"[{ctx}] 11px altı yazı boyutu: {m['minFontPx']}px ({m['smallestExamples'][:2]})")
    if m["barOverlaps"]:
        failures.append(f"[{ctx}] Yapışkan çubuk sorunu: {m['barOverlaps']}")
    for bar in m["bars"]:
        # Zoom altında stickyBars() innerHeight (fiziksel) / rect (CSS) karışımı vermesin diye zoom düzeltmesi.
        eff_share = round(bar["share"] * m["zoom"])
        if eff_share > max_bar_share:
            failures.append(
                f"[{ctx}] Yapışkan çubuk #{bar['id']} çok yüksek: {bar['height']}px (pay %{eff_share} > %{max_bar_share})"
            )


def run_viewport_theme_matrix(browser: Any, base_url: str) -> list[str]:
    failures: list[str] = []
    context = browser.new_context(viewport={"width": 1080, "height": 800})
    context.add_init_script(STUB_JS)
    context.add_init_script(AUDIT_JS)
    page = context.new_page()
    errors = open_app(page, base_url, 1080, 800, dark=False)

    # 1) Tüm ekranların boş durumunu (idle) 3 boyut × 2 temada ölç.
    for pane_id, label, _ in ALL_SCREENS:
        navigate_to(page, pane_id, label)
        for width, height in VIEWPORTS:
            page.set_viewport_size({"width": width, "height": height})
            for dark in (False, True):
                page.evaluate("(d) => document.documentElement.classList.toggle('dark', d)", dark)
                page.wait_for_timeout(30)
                m = measure_pane(page, pane_id)
                assert_pane_rubric(
                    failures,
                    f"{width}x{height} {'dark' if dark else 'light'} {pane_id} idle",
                    m,
                )

    # 2) Tüm taranabilir ekranları sonuç durumuna getirip 3 boyut × 2 temada ölç.
    for pane_id, label, scan_btn_id in ALL_SCREENS:
        if not scan_btn_id and pane_id != "view-sistem-izleme":
            continue
        navigate_to(page, pane_id, label)
        ensure_scanned(page, pane_id, scan_btn_id)
        for width, height in VIEWPORTS:
            page.set_viewport_size({"width": width, "height": height})
            for dark in (False, True):
                page.evaluate("(d) => document.documentElement.classList.toggle('dark', d)", dark)
                page.wait_for_timeout(30)
                m = measure_pane(page, pane_id)
                assert_pane_rubric(
                    failures,
                    f"{width}x{height} {'dark' if dark else 'light'} {pane_id} results",
                    m,
                )

    if errors:
        failures.append(f"[matrix] Sayfa/konsol hataları: {errors[:4]}")
    context.close()
    return failures


def run_ui_scale_stress_eval(browser: Any, base_url: str) -> list[str]:
    """UI Ölçeği (%125 ve %150) stres eval'i: tüm 11 ekran × 3 boyut."""
    failures: list[str] = []
    context = browser.new_context(viewport={"width": 1440, "height": 900})
    context.add_init_script(STUB_JS)
    context.add_init_script(AUDIT_JS)
    page = context.new_page()
    errors = open_app(page, base_url, 1440, 900, dark=False)

    # Önce tüm taranabilir ekranları sonuç durumuna getir ki stres ölçümü dolu içerikle yapılsın.
    for pane_id, label, scan_btn_id in ALL_SCREENS:
        navigate_to(page, pane_id, label)
        ensure_scanned(page, pane_id, scan_btn_id)

    for scale_pct in (125, 150):
        navigate_to(page, "view-ayarlar", "Ayarlar")
        page.set_viewport_size({"width": 1440, "height": 900})
        page.wait_for_timeout(40)
        has_option = page.evaluate(
            "(pct) => Boolean(document.querySelector(`#prefUiScale option[value=\"${pct}\"]`))",
            scale_pct,
        )
        if has_option:
            page.select_option("#prefUiScale", str(scale_pct))
        else:
            failures.append(f"[scale={scale_pct}%] #prefUiScale içinde %{scale_pct} seçeneği yok")
            page.evaluate(
                """(pct) => {
                    const sel = document.getElementById('prefUiScale');
                    const opt = document.createElement('option');
                    opt.value = String(pct);
                    opt.textContent = `%${pct}`;
                    sel.appendChild(opt);
                    sel.value = String(pct);
                    sel.dispatchEvent(new Event('change', { bubbles: true }));
                }""",
                scale_pct,
            )
        page.wait_for_timeout(60)

        unsaved_visible = page.evaluate(
            "() => { const n = document.getElementById('settingsUnsavedNote'); return Boolean(n && !n.hidden); }"
        )
        if not unsaved_visible:
            failures.append(f"[scale={scale_pct}%] #settingsUnsavedNote görünür olmadı")

        for width, height in VIEWPORTS:
            page.set_viewport_size({"width": width, "height": height})
            page.wait_for_timeout(50)
            expected_zoom = round(max(1.0, min(scale_pct / 100.0, width / 800.0)), 3)
            actual_zoom = page.evaluate(
                "() => parseFloat(document.documentElement.style.zoom || '1') || 1"
            )
            if abs(actual_zoom - expected_zoom) > 0.01:
                failures.append(
                    f"[scale={scale_pct}% {width}x{height}] zoom beklenen {expected_zoom}, gelen {actual_zoom}"
                )

            for pane_id, label, _ in ALL_SCREENS:
                navigate_to(page, pane_id, label)
                m = measure_pane(page, pane_id)
                assert_pane_rubric(
                    failures,
                    f"scale={scale_pct}% {width}x{height} {pane_id}",
                    m,
                    max_bar_share=32,
                )

    if errors:
        failures.append(f"[scale] Sayfa/konsol hataları: {errors[:4]}")
    context.close()
    return failures


def run_interaction_evals(browser: Any, base_url: str) -> list[str]:
    """Canlı etkileşim eval'leri: Disk Haritası, Çift Dosyalar, Fotoğraflar, Başlangıç, İstatistikler, Onay Modalı, Ayarlar, Koyu Tema."""
    failures: list[str] = []
    context = browser.new_context(viewport={"width": 1080, "height": 800})
    context.add_init_script(STUB_JS)
    context.add_init_script(AUDIT_JS)
    page = context.new_page()
    errors = open_app(page, base_url, 1080, 800, dark=False)

    # I1: Disk Haritası tarama + seçim + sekme geçişi + kırmızı onay modalı & üzerine yazma notu
    navigate_to(page, "view-disk-haritasi", "Disk Haritası")
    ensure_scanned(page, "view-disk-haritasi", "dmScanBtn")
    svg_cells = page.locator("#dmTreemap [role='option']").count()
    if svg_cells < 3:
        failures.append(f"[I1 DiskMap] SVG treemap hücresi beklenenden az: {svg_cells}")

    # Seçilebilir bir liste satırına tıkla ve temizle düğmesini aç.
    page.locator("#dmList input[type='checkbox']:not(:disabled)").first.click()
    page.wait_for_timeout(80)
    page.locator("#dmTrashBtn").click()
    page.wait_for_selector("#confirmModal:not(.hidden)", timeout=3000)

    # Kalıcı silme modunda kırmızı çerçeve/düğme, üzerine yazarak silmede SSD notu
    page.select_option("#modalDisposal", "Delete")
    page.wait_for_timeout(60)
    del_state = page.evaluate(
        """() => ({
            btnRed: document.getElementById('modalConfirmBtn')?.classList.contains('bg-error'),
            cardRed: document.getElementById('modalCard')?.classList.contains('border-error'),
            irrevVisible: !document.getElementById('modalIrreversible')?.hidden,
            secureHidden: Boolean(document.getElementById('modalSecureNote')?.hidden),
        })"""
    )
    if not (del_state["btnRed"] and del_state["cardRed"] and del_state["irrevVisible"] and del_state["secureHidden"]):
        failures.append(f"[I1 Modal Delete] kırmızı/not durumu hatalı: {del_state}")

    page.select_option("#modalDisposal", "SecureDelete")
    page.wait_for_timeout(60)
    sec_visible = page.evaluate(
        "() => !document.getElementById('modalSecureNote')?.hidden"
    )
    if not sec_visible:
        failures.append("[I1 Modal SecureDelete] #modalSecureNote görünür olmadı")

    page.locator("#modalCancelBtn").click()
    page.wait_for_timeout(80)

    # Sekmeler arası geçişte hedef >= 32 px
    for tab_key in ("top", "kinds", "folders"):
        tab = page.locator(f"#dmTabs [role='tab'][data-tab='{tab_key}']")
        tab.click()
        page.wait_for_timeout(60)
        box = tab.bounding_box()
        if not box or box["height"] < 31.5:
            failures.append(f"[I1 DiskMap Tab] {tab_key} yüksekliği <32px: {box}")

    # I2: Çift Dosyalar — tek toplu seçim düğmesi (tarama sonrası önerilen kopyalar seçili gelir)
    navigate_to(page, "view-cift-dosyalar", "Çift Dosyalar")
    ensure_scanned(page, "view-cift-dosyalar", "dupScanBtn")
    if page.locator("#dupSelectNoneBtn").count() != 0:
        failures.append("[I2 Duplicates] mükerrer #dupSelectNoneBtn hâlâ DOM'da")
    initial_checked = page.locator("#view-cift-dosyalar input[type='checkbox']:checked").count()
    all_btn = page.locator("#dupSelectAllBtn")
    all_btn.click()
    page.wait_for_timeout(60)
    after_first = page.locator("#view-cift-dosyalar input[type='checkbox']:checked").count()
    all_btn.click()
    page.wait_for_timeout(60)
    after_second = page.locator("#view-cift-dosyalar input[type='checkbox']:checked").count()
    if initial_checked > 0:
        if after_first != 0:
            failures.append(f"[I2 Duplicates] ilk tık (Seçimi temizle) seçimi sıfırlamadı: {after_first}")
        if after_second == 0:
            failures.append("[I2 Duplicates] ikinci tık (Tümünü seç) hiçbir öğe seçmedi")
    else:
        if after_first == 0 or after_second != 0:
            failures.append(f"[I2 Duplicates] toplu seçim anahtarı beklenmedik: {after_first} -> {after_second}")

    # I3: Fotoğraflar — 4'lü özet kartı (Karanlık dahil)
    navigate_to(page, "view-fotograflar", "Fotoğraflar")
    ensure_scanned(page, "view-fotograflar", "photosScanBtn")
    dark_count = (page.locator("#photosDarkCount").text_content() or "").strip()
    if not dark_count or dark_count == "—":
        failures.append(f"[I3 Photos] #photosDarkCount doldurulmadı: '{dark_count}'")

    # I4: Başlangıç — Türkçe harf duyarsız arama + salt okunur details açılması + Escape temizleme
    navigate_to(page, "view-baslangic", "Başlangıç")
    ensure_scanned(page, "view-baslangic", "startupScanBtn")
    search = page.locator("#startupSearchInput")
    search.fill("DOCKER")
    page.wait_for_timeout(80)
    ro_open = page.evaluate(
        "() => Boolean(document.getElementById('startupReadonlyDetails')?.open)"
    )
    if not ro_open:
        failures.append("[I4 Startup] salt okunur eşleşmede #startupReadonlyDetails açılmadı")
    search.press("Escape")
    page.wait_for_timeout(80)
    if search.input_value() != "":
        failures.append(f"[I4 Startup] Escape aramayı temizlemedi: '{search.input_value()}'")

    # I5: İstatistikler — kategori filtresi + kapsam notu
    navigate_to(page, "view-istatistikler", "İstatistikler")
    scope_note = (page.locator("#statsCategoryScopeNote").text_content() or "").strip()
    if "Son Temizlik Günlüğü" not in scope_note:
        failures.append(f"[I5 Stats] #statsCategoryScopeNote metni eksik: '{scope_note}'")
    page.locator("#statsCategoryFilter button").nth(1).click()
    page.wait_for_timeout(60)
    summary_text = (page.locator("#statsFilterSummary").text_content() or "").strip()
    if "Günlük:" not in summary_text:
        failures.append(f"[I5 Stats] kategori filtresi #statsFilterSummary'ye yansımadı: '{summary_text}'")

    # I6: Ayarlar — aralık dışı değer reddi + aria-invalid temizlenmesi
    navigate_to(page, "view-ayarlar", "Ayarlar")
    clutter = page.locator("#prefClutterMinimumMb")
    clutter.fill("99999")
    page.locator("#settingsSaveBtn").click()
    page.wait_for_timeout(80)
    if clutter.get_attribute("aria-invalid") != "true":
        failures.append("[I6 Settings] geçersiz değerde aria-invalid='true' konmadı")
    clutter.fill("500")
    page.wait_for_timeout(60)
    if clutter.get_attribute("aria-invalid") is not None:
        failures.append("[I6 Settings] geçerli değer yazınca aria-invalid temizlenmedi")

    # I7: Koyu tema geçişi + canlı CSS token değerleri (canvas, surface, ink, error)
    page.evaluate("() => document.documentElement.classList.add('dark')")
    page.wait_for_timeout(80)
    dark_styles = page.evaluate(
        """() => {
            const bodyBg = getComputedStyle(document.body).backgroundColor;
            const card = document.querySelector('#view-ayarlar .bg-surface-container-lowest');
            const cardBg = card ? getComputedStyle(card).backgroundColor : '';
            const cardBorder = card ? getComputedStyle(card).borderColor : '';
            const h1 = document.querySelector('#view-ayarlar h1');
            const h1Color = h1 ? getComputedStyle(h1).color : '';
            const irrev = document.getElementById('modalIrreversible');
            const irrevBg = irrev ? getComputedStyle(irrev).backgroundColor : '';
            const irrevColor = irrev ? getComputedStyle(irrev).color : '';
            return { bodyBg, cardBg, cardBorder, h1Color, irrevBg, irrevColor };
        }"""
    )
    if dark_styles["bodyBg"] != "rgb(27, 33, 44)":
        failures.append(f"[I7 Dark] body arka planı beklenmeyen: {dark_styles['bodyBg']}")
    if dark_styles["cardBg"] != "rgb(36, 44, 58)":
        failures.append(f"[I7 Dark] kart arka planı beklenmeyen: {dark_styles['cardBg']}")
    if dark_styles["cardBorder"] != "rgb(242, 237, 227)":
        failures.append(f"[I7 Dark] kart kenarlığı (--c-ink) beklenmeyen: {dark_styles['cardBorder']}")
    if dark_styles["h1Color"] != "rgb(242, 237, 227)":
        failures.append(f"[I7 Dark] başlık metin rengi beklenmeyen: {dark_styles['h1Color']}")
    if dark_styles["irrevBg"] != "rgb(186, 26, 26)" or dark_styles["irrevColor"] != "rgb(255, 255, 255)":
        failures.append(f"[I7 Dark] kırmızı geri alınamaz bandı okunurluğu bozuk: {dark_styles['irrevBg']} / {dark_styles['irrevColor']}")

    # I8: Geliştirici Merkezi (Faz 4A) — güven rozetleri kontrastı (açık/koyu) + atıl proje tarayıcısı
    navigate_to(page, "view-hizli-temizlik", "Hızlı Temizlik")
    ensure_scanned(page, "view-hizli-temizlik", "qcScanBtn")
    for theme_dark in (False, True):
        page.evaluate("(d) => document.documentElement.classList.toggle('dark', d)", theme_dark)
        page.wait_for_timeout(40)
        badge_check = page.evaluate(
            """() => {
                const parseRgb = (s) => {
                    const m = (s || '').match(/rgba?\\((\\d+),\\s*(\\d+),\\s*(\\d+)/);
                    return m ? [+m[1], +m[2], +m[3]] : null;
                };
                const lum = ([r, g, b]) => {
                    const f = (c) => { const v = c / 255; return v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4; };
                    return 0.2126 * f(r) + 0.7152 * f(g) + 0.0722 * f(b);
                };
                const ratio = (a, b) => {
                    const l1 = lum(a), l2 = lum(b);
                    return (Math.max(l1, l2) + 0.05) / (Math.min(l1, l2) + 0.05);
                };
                const items = [...document.querySelectorAll('#qcDevRootsList li')];
                const badges = [...document.querySelectorAll('#qcDevRootsList span.rounded-full')];
                const low = [];
                for (const b of badges) {
                    const cs = getComputedStyle(b);
                    const fg = parseRgb(cs.color);
                    const bg = parseRgb(cs.backgroundColor);
                    if (fg && bg) {
                        const r = ratio(fg, bg);
                        if (r < 4.5) low.push({ text: b.textContent.trim(), ratio: Math.round(r * 100) / 100 });
                    }
                }
                return { count: items.length, badgeCount: badges.length, low };
            }"""
        )
        if badge_check["count"] < 2 or badge_check["badgeCount"] < 2:
            failures.append(f"[I8 DevHub {'dark' if theme_dark else 'light'}] geliştirici kaynak listesi eksik: {badge_check}")
        if badge_check["low"]:
            failures.append(f"[I8 DevHub {'dark' if theme_dark else 'light'}] rozet kontrastı <4.5:1: {badge_check['low']}")

    page.evaluate("""() => {
        document.documentElement.classList.remove('dark');
        if (window.__MC_STUB__) window.__MC_STUB__.options.pickedFolder = '/Users/demo/Projeler';
    }""")
    page.locator("#devProjectsScanBtn").click()
    page.wait_for_selector("#devProjectsResults:not([hidden])", timeout=5000)
    page.wait_for_timeout(80)
    dev_rows = page.locator("#devProjectsList li").count()
    if dev_rows < 2:
        failures.append(f"[I8 DevProjects] atıl proje listesi eksik: {dev_rows}")
    page.locator("#devProjectsList input[type='checkbox']").first.click()
    page.wait_for_timeout(60)
    page.locator("#devProjectsCleanBtn").click()
    page.wait_for_selector("#confirmModal:not(.hidden)", timeout=3000)
    page.locator("#modalCancelBtn").click()
    page.wait_for_timeout(60)

    # I9: Modern Tarayıcılar + Kalıcı Hariç Tutma Listesi (Faz 4B)
    navigate_to(page, "view-tarayici-temizligi", "Tarayıcı Temizliği")
    ensure_scanned(page, "view-tarayici-temizligi", "browserScanBtn")
    if page.locator("#browserArcCard").is_hidden() or page.locator("#browserBraveCard").is_hidden():
        failures.append("[I9 Browsers] veri içeren Arc/Brave kartları tarama sonrası görünür değil")
    if not page.locator("#browserEdgeCard").is_hidden():
        failures.append("[I9 Browsers] boş Edge kartı 'Tümü' görünümünde gizlenmedi")
    page.locator("#browserFilterEdge").click()
    page.wait_for_timeout(60)
    if page.locator("#browserEdgeCard").is_hidden():
        failures.append("[I9 Browsers] Edge çipine tıklayınca #browserEdgeCard görünür olmadı")
    page.locator("#browserFilterAll").click()
    page.wait_for_timeout(60)

    navigate_to(page, "view-ayarlar", "Ayarlar")
    exc_input = page.locator("#prefExcludedPathInput")
    exc_input.fill("relative/path")
    page.locator("#prefExcludedPathAddBtn").click()
    page.wait_for_timeout(60)
    if exc_input.get_attribute("aria-invalid") != "true":
        failures.append("[I9 Exclusions] geçersiz yolda aria-invalid='true' konmadı")
    exc_input.fill("~/Projeler/gizli")
    page.locator("#prefExcludedPathAddBtn").click()
    page.wait_for_timeout(60)
    if exc_input.get_attribute("aria-invalid") is not None:
        failures.append("[I9 Exclusions] geçerli yol eklenince aria-invalid temizlenmedi")
    if "~/Projeler/gizli" not in (page.locator("#prefExcludedPathsList").text_content() or ""):
        failures.append("[I9 Exclusions] eklenen yol #prefExcludedPathsList içinde görünmedi")
    page.locator("#settingsSaveBtn").click()
    page.wait_for_timeout(100)

    # Saving a changed exclusion invalidates the existing Disk Map scan (no implicit new scan).
    navigate_to(page, "view-disk-haritasi", "Disk Haritası")
    results = page.locator("#view-disk-haritasi [data-scan-results]")
    if not results.is_hidden():
        failures.append("[I9 Exclusions] ayar değişmesine rağmen eski Disk Haritası seçilebilir")
    ensure_scanned(page, "view-disk-haritasi", "dmScanBtn")
    page.locator("#dmList input[type='checkbox']:not(:disabled)").first.click()
    page.locator("#dmList [data-exclude]").first.click()
    page.wait_for_timeout(100)
    if not results.is_hidden():
        failures.append("[I9 Exclusions] satır hariç tutulunca önceki seçim bırakıldı")

    # The real Quick IPC sends category totals first; rows are loaded only after expansion.
    navigate_to(page, "view-hizli-temizlik", "Hızlı Temizlik")
    ensure_scanned(page, "view-hizli-temizlik", "qcScanBtn")
    cache_rows = page.locator("#qcCacheFolders details[data-cache-files]").first
    cache_rows.locator("summary").click()
    target = cache_rows.locator("[data-quick-exclude]").first
    chosen = target.get_attribute("data-quick-exclude")
    target.click()
    page.wait_for_timeout(100)
    if not page.locator("#view-hizli-temizlik [data-scan-results]").is_hidden():
        failures.append("[I9 Quick] satır hariç tutulunca önceki tarama seçilebilir kaldı")
    navigate_to(page, "view-ayarlar", "Ayarlar")
    if not chosen or chosen not in (page.locator("#prefExcludedPathsList").text_content() or ""):
        failures.append("[I9 Quick] sıradan önbellek satırı kalıcı ayarlar listesine eklenmedi")

    if errors:
        failures.append(f"[Interactions] Sayfa/konsol hataları: {errors[:4]}")
    context.close()
    return failures


def main() -> int:
    port = find_free_port()
    base_url = f"http://127.0.0.1:{port}"
    server = start_preview_server(port)
    chrome = detect_chrome_executable()
    launch_kwargs: dict[str, Any] = {"headless": True}
    if chrome:
        launch_kwargs["executable_path"] = chrome

    started = time.monotonic()
    failures: list[str] = []
    try:
        with sync_playwright() as p:
            browser = p.chromium.launch(**launch_kwargs)
            try:
                print(f"[UI-EDD] Chromium başlatıldı ({chrome or 'playwright-bundled'}), sunucu {base_url}", flush=True)
                print("[UI-EDD] 1/3 Viewport (800x600, 1080x800, 1440x900) × Tema (açık/koyu) × 11 ekran...", flush=True)
                f1 = run_viewport_theme_matrix(browser, base_url)
                print(f"  -> {len(f1)} bulgu", flush=True)
                failures.extend(f1)

                print("[UI-EDD] 2/3 UI Ölçeği (%125 / %150) stres eval'i × 3 boyut × 11 ekran...", flush=True)
                f2 = run_ui_scale_stress_eval(browser, base_url)
                print(f"  -> {len(f2)} bulgu", flush=True)
                failures.extend(f2)

                print("[UI-EDD] 3/3 Canlı etkileşim ve koyu tema eval'leri (I1–I7)...", flush=True)
                f3 = run_interaction_evals(browser, base_url)
                print(f"  -> {len(f3)} bulgu", flush=True)
                failures.extend(f3)
                from security_matrix import run_security_matrix
                failures.extend(run_security_matrix(browser, base_url, STUB_JS))
            finally:
                browser.close()
    finally:
        server.terminate()
        try:
            server.wait(timeout=3)
        except subprocess.TimeoutExpired:
            server.kill()

    elapsed = time.monotonic() - started
    if failures:
        print(f"\n[UI-EDD] BAŞARISIZ ({len(failures)} bulgu, {elapsed:.1f}s):", flush=True)
        for item in failures:
            print(f"  - {item}", flush=True)
        return 1

    print(f"\n[UI-EDD] TÜM EVALLER YEŞİL (0 bulgu, {elapsed:.1f}s)", flush=True)
    return 0


if __name__ == "__main__":
    sys.exit(main())
