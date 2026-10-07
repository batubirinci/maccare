"""Observable contracts for the application shell."""

from playwright.sync_api import Page, expect


def test_turkish_document_and_single_health_check_heading(page: Page) -> None:
    """The initial view has Turkish metadata and one clear page heading."""
    expect(page).to_have_title("CCleaner Pro Plus — Sağlık Kontrolü")
    assert page.locator("html").get_attribute("lang") == "tr"
    expect(page.get_by_role("heading", level=1)).to_have_count(1)
    expect(page.get_by_role("heading", name="Sağlık Kontrolü", level=1)).to_be_visible()


def test_shell_landmarks_and_sample_data_notice(page: Page) -> None:
    """The page exposes its regions and warns that content is sample data."""
    expect(page.get_by_role("banner")).to_be_visible()
    expect(page.get_by_role("navigation", name="Araçlar")).to_be_visible()
    expect(page.get_by_role("main")).to_be_visible()
    expect(page.get_by_text("Örnek veri", exact=True)).to_be_visible()
    expect(page.get_by_text("Örnek cihaz · Windows 11")).to_be_visible()


def test_navigation_lists_all_tools_and_separate_apps(page: Page) -> None:
    """Every specified tool is reachable and bundled apps are identified."""
    navigation = page.get_by_role("navigation", name="Araçlar")
    for name in (
        "Sağlık Kontrolü",
        "Özel Temizleme",
        "Performans Optimizasyonu",
        "Sürücü Güncelleyici",
        "Yazılım Güncelleyici",
        "Bulut Sürücüsü Temizleyicisi",
        "Akıllı Temizlik",
        "Recuva — dosya kurtarma",
        "Speccy — sistem bilgisi",
        "Ayarlar",
    ):
        expect(navigation.get_by_role("button", name=name)).to_be_visible()
    expect(navigation.get_by_text("Pro Plus uygulamaları")).to_be_visible()


def test_navigation_switches_view_and_tracks_current_item(page: Page) -> None:
    """Choosing a tool updates the main view and current item semantically."""
    navigation = page.get_by_role("navigation", name="Araçlar")
    health = navigation.get_by_role("button", name="Sağlık Kontrolü")
    custom = navigation.get_by_role("button", name="Özel Temizleme")
    assert health.get_attribute("aria-current") == "page"
    custom.click()
    expect(page.get_by_role("main").get_by_role("heading", level=1)).to_have_text(
        "Özel Temizleme"
    )
    assert custom.get_attribute("aria-current") == "page"
    assert health.get_attribute("aria-current") is None


def test_initial_health_check_shows_four_categories(page: Page) -> None:
    """The first screen presents the four Health Check areas."""
    main = page.get_by_role("main")
    for name in ("Gizlilik", "Alan", "Hız", "Güvenlik"):
        expect(main.get_by_role("heading", name=name, exact=True)).to_be_visible()
    expect(main.get_by_role("button", name="Tara")).to_be_visible()


def test_health_check_kicker_is_turkish(page: Page) -> None:
    """The Health Check hero uses Turkish copy throughout."""
    expect(page.get_by_text("CCLEANER SAĞLIK KONTROLÜ")).to_be_visible()


def test_mobile_navigation_opens_and_closes_without_horizontal_overflow(
    page: Page,
) -> None:
    """Phone users can reach tools without a horizontally scrolling layout."""
    page.set_viewport_size({"width": 320, "height": 700})
    toggle = page.get_by_role("button", name="Menüyü aç")
    expect(toggle).to_be_visible()
    toggle.click()
    expect(page.get_by_role("navigation", name="Araçlar")).to_be_visible()
    page.get_by_role("navigation", name="Araçlar").get_by_role(
        "button", name="Ayarlar"
    ).click()
    expect(page.get_by_role("heading", name="Ayarlar", level=1)).to_be_visible()
    assert page.evaluate("document.documentElement.scrollWidth <= innerWidth")


def test_keyboard_navigation_has_visible_focus(page: Page) -> None:
    """Keyboard focus stays apparent on primary controls."""
    page.keyboard.press("Tab")
    focused = page.locator(":focus")
    assert focused.count() == 1
    assert focused.evaluate(
        "element => getComputedStyle(element).outlineStyle !== 'none'"
    )


def test_closed_mobile_menu_is_outside_accessibility_and_tab_order(
    page: Page,
) -> None:
    """An offscreen sidebar must not expose controls to phone keyboard users."""
    page.set_viewport_size({"width": 320, "height": 700})
    page.reload()
    expect(page.get_by_role("navigation", name="Araçlar")).to_have_count(0)
    assert page.locator("#sidebar").get_attribute("inert") is not None
    page.get_by_role("button", name="Menüyü aç").focus()
    page.keyboard.press("Tab")
    assert not page.evaluate(
        "document.activeElement.closest('#sidebar') !== null"
    )


def test_open_mobile_menu_moves_focus_to_first_tool(page: Page) -> None:
    """Opening the phone menu places keyboard focus inside it."""
    page.set_viewport_size({"width": 320, "height": 700})
    page.get_by_role("button", name="Menüyü aç").click()
    expect(page.get_by_role("navigation", name="Araçlar")).to_be_visible()
    assert page.evaluate("document.activeElement.dataset.view") == "health"


def test_escape_closes_mobile_menu_and_restores_toggle_focus(page: Page) -> None:
    """Escape dismisses the phone menu and returns to its trigger."""
    page.set_viewport_size({"width": 320, "height": 700})
    page.get_by_role("button", name="Menüyü aç").click()
    page.keyboard.press("Escape")
    expect(page.get_by_role("navigation", name="Araçlar")).to_have_count(0)
    expect(page.get_by_role("button", name="Menüyü aç")).to_be_focused()


def test_mobile_menu_closes_after_navigation(page: Page) -> None:
    """Selecting a phone menu item returns focus to the selected view."""
    page.set_viewport_size({"width": 320, "height": 700})
    page.get_by_role("button", name="Menüyü aç").click()
    page.get_by_role("navigation", name="Araçlar").get_by_role(
        "button", name="Özel Temizleme"
    ).click()
    expect(page.get_by_role("navigation", name="Araçlar")).to_have_count(0)
    expect(page.get_by_role("main")).to_be_focused()
    expect(page.get_by_role("main").get_by_role("heading", level=1)).to_have_text(
        "Özel Temizleme"
    )


def test_mobile_menu_tab_wraps_from_last_to_first_tool(page: Page) -> None:
    """Forward Tab cannot move behind the open drawer."""
    page.set_viewport_size({"width": 320, "height": 700})
    page.get_by_role("button", name="Menüyü aç").click()
    navigation = page.get_by_role("navigation", name="Araçlar")
    navigation.get_by_role("button", name="Ayarlar").focus()
    page.keyboard.press("Tab")
    expect(navigation.get_by_role("button", name="Sağlık Kontrolü")).to_be_focused()


def test_mobile_menu_shift_tab_wraps_from_first_to_last_tool(page: Page) -> None:
    """Reverse Tab cannot move behind the open drawer."""
    page.set_viewport_size({"width": 320, "height": 700})
    page.get_by_role("button", name="Menüyü aç").click()
    navigation = page.get_by_role("navigation", name="Araçlar")
    expect(navigation.get_by_role("button", name="Sağlık Kontrolü")).to_be_focused()
    page.keyboard.press("Shift+Tab")
    expect(navigation.get_by_role("button", name="Ayarlar")).to_be_focused()


def test_health_scan_shows_progress_and_can_be_cancelled(page: Page) -> None:
    """Cancelling a scan returns to the ready state without showing results."""
    main = page.get_by_role("main")
    main.get_by_role("button", name="Tara").click()
    expect(main.get_by_role("progressbar", name="Sağlık taraması")).to_be_visible()
    expect(page.locator("#app-status")).to_contain_text("taranıyor")
    main.get_by_role("button", name="Taramayı iptal et").click()
    expect(main.get_by_role("button", name="Tara")).to_be_visible()
    expect(main.get_by_role("heading", name="Tarama sonuçları")).to_have_count(0)


def test_health_scan_reviews_four_sample_categories(page: Page) -> None:
    """A completed scan exposes counts, space, and details in all four areas."""
    main = page.get_by_role("main")
    main.get_by_role("button", name="Tara").click()
    expect(main.get_by_role("heading", name="Tarama sonuçları")).to_be_visible()
    for name in ("Gizlilik", "Alan", "Hız", "Güvenlik"):
        category = main.get_by_role("group", name=name)
        expect(category.get_by_role("checkbox", name=name)).to_be_checked()
        expect(category).to_contain_text("öğe")
        category.get_by_role("button", name=f"{name} ayrıntılarını göster").click()
        expect(category.get_by_role("listitem")).not_to_have_count(0)
    expect(main).to_contain_text("MB")


def test_health_optimize_respects_review_selection(page: Page) -> None:
    """Only selected findings are included in the sample optimization result."""
    main = page.get_by_role("main")
    main.get_by_role("button", name="Tara").click()
    expect(main.get_by_role("heading", name="Tarama sonuçları")).to_be_visible()
    main.get_by_role("group", name="Güvenlik").get_by_role(
        "checkbox", name="Güvenlik"
    ).uncheck()
    main.get_by_role("button", name="Seçilenleri optimize et").click()
    result = main.get_by_role("region", name="Optimizasyon sonucu")
    expect(result).to_contain_text("3 alan")
    expect(result).to_contain_text("Örnek işlem")
    expect(result).not_to_contain_text("Güvenlik")
    expect(page.locator("#app-status")).to_contain_text("tamamlandı")


def test_health_optimize_requires_a_selection(page: Page) -> None:
    """The optimize action stays unavailable when no category is selected."""
    main = page.get_by_role("main")
    main.get_by_role("button", name="Tara").click()
    expect(main.get_by_role("heading", name="Tarama sonuçları")).to_be_visible()
    for name in ("Gizlilik", "Alan", "Hız", "Güvenlik"):
        main.get_by_role("group", name=name).get_by_role(
            "checkbox", name=name
        ).uncheck()
    expect(main.get_by_role("button", name="Seçilenleri optimize et")).to_be_disabled()


def test_custom_clean_analyzes_selected_categories(page: Page) -> None:
    """Analysis reports only the chosen browser, system, and app categories."""
    page.get_by_role("navigation", name="Araçlar").get_by_role(
        "button", name="Özel Temizleme"
    ).click()
    main = page.get_by_role("main")
    for name in ("Tarayıcı", "Sistem", "Uygulamalar"):
        expect(main.get_by_role("group", name=name)).to_be_visible()
    main.get_by_role("checkbox", name="Geçici sistem dosyaları").uncheck()
    main.get_by_role("button", name="Analiz et").click()
    results = main.get_by_role("region", name="Analiz sonuçları")
    expect(results).to_contain_text("MB")
    expect(results).to_contain_text("öğe")
    expect(results).not_to_contain_text("Geçici sistem dosyaları")
    expect(main.get_by_role("button", name="Temizlemeyi çalıştır")).to_be_visible()


def test_custom_clean_review_and_completion_keep_retained_cookies(page: Page) -> None:
    """The review and completion both exclude retained example cookies."""
    page.get_by_role("navigation", name="Araçlar").get_by_role(
        "button", name="Özel Temizleme"
    ).click()
    main = page.get_by_role("main")
    main.get_by_role("button", name="Analiz et").click()
    results = main.get_by_role("region", name="Analiz sonuçları")
    expect(results).to_contain_text("Saklanan çerezler")
    expect(results).to_contain_text("example.com")
    main.get_by_role("button", name="Seçimi değiştir").click()
    main.get_by_role("checkbox", name="Uygulama önbelleği").uncheck()
    main.get_by_role("button", name="Analiz et").click()
    expect(results).not_to_contain_text("Uygulama önbelleği")
    main.get_by_role("button", name="Temizlemeyi çalıştır").click()
    completion = main.get_by_role("region", name="Temizlik sonucu")
    expect(completion).to_contain_text("Örnek işlem tamamlandı")
    expect(completion).to_contain_text("example.com")
    expect(completion).to_contain_text("korundu")


def test_custom_clean_needs_at_least_one_category(page: Page) -> None:
    """Analysis cannot run with every category deselected."""
    page.get_by_role("navigation", name="Araçlar").get_by_role(
        "button", name="Özel Temizleme"
    ).click()
    main = page.get_by_role("main")
    for checkbox in main.get_by_role("checkbox").all():
        checkbox.uncheck()
    expect(main.get_by_role("button", name="Analiz et")).to_be_disabled()
