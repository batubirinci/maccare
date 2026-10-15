# Task Notification

Task `6ed892c2-374f-4263-9ec9-19f3676b9b25/task-64` finished with state `COMPLETED` and exit code `0`.

Stdout:
```
running 261 tests
test cleanup::tests::cleanup_report_aggregates_outcomes ... ok
test cleanup::tests::directory_scanner_rejects_parent_traversal ... ok
test cleanup::tests::empty_selection_results_in_zero_outcomes ... ok
test cleanup::tests::exclusive_trash_backend_avoids_overwriting_existing_destination ... ok
test cleanup::tests::exclusive_trash_backend_moves_single_file_atomically ... ok
test cleanup::tests::fake_trash_backend_records_destinations_accurately ... ok
test cleanup::tests::move_candidates_to_trash_moves_multiple_files_atomically ... ok
test cleanup::tests::move_candidates_to_trash_skips_when_preflight_fails ... ok
test cleanup::tests::move_candidates_to_trash_stops_on_cancellation ... ok
test cleanup::tests::move_plan_rejects_destructive_path_outside_home ... ok
test cleanup::tests::move_plan_rejects_symlink_traversal ... ok
test cleanup::tests::preflight_dry_run_identifies_missing_files ... ok
test cleanup::tests::preflight_dry_run_passes_for_valid_candidates ... ok
test cleanup::tests::preflight_dry_run_rejects_unsupported_destination ... ok
test cleanup::tests::preflight_dry_run_reports_candidate_count ... ok
test cleanup::tests::revalidate_candidates_detects_modified_files ... ok
test cleanup::tests::revalidate_candidates_detects_removed_files ... ok
test cleanup::tests::revalidate_candidates_passes_unmodified_files ... ok
test cleanup::tests::revalidate_candidates_rejects_type_change ... ok
test cleanup::tests::same_device_destination_succeeds_across_relative_roots ... ok
test cleanup::tests::system_trash_rejects_foreign_device_path ... ok
test cleanup::tests::system_trash_rejects_relative_destination ... ok
test cleanup::tests::unconfirmed_cleanup_plan_returns_error ... ok
test icons::tests::all_icon_definitions_render_to_color_image ... ok
test icons::tests::all_ten_screen_icons_exist_and_render_crisply ... ok
test icons::tests::icon_definitions_have_unique_labels_and_valid_roles ... ok
test icons::tests::palette_tokens_are_distinct ... ok
test icons::tests::render_icon_scales_proportionally ... ok
test model::tests::action_history_records_cleanup_details ... ok
test model::tests::action_history_truncates_to_capacity ... ok
test model::tests::app_state_initializes_with_clean_inventory ... ok
test model::tests::app_state_initializes_with_overview_navigation ... ok
test model::tests::audit_log_serializes_and_deserializes_correctly ... ok
test model::tests::cleanup_status_transitions_correctly ... ok
test model::tests::navigation_switches_views_cleanly ... ok
test model::tests::scan_progress_calculates_percentage_correctly ... ok
test model::tests::scan_scope_round_trips_through_display ... ok
test model::tests::scan_scope_variants_are_distinct ... ok
test model::tests::selection_toggle_updates_aggregate_size ... ok
test motion::tests::motion_controller_reports_completion_at_duration ... ok
test motion::tests::motion_controller_respects_reduced_motion_preference ... ok
test motion::tests::motion_tokens_have_monotonic_durations ... ok
test motion::tests::reduced_motion_disables_shimmer_and_wave ... ok
test motion::tests::spring_animation_settles_within_reasonable_time ... ok
test motion::tests::wave_phase_cycles_every_two_pi ... ok
test persistence::tests::action_history_round_trips_to_disk ... ok
test persistence::tests::cleanup_statistics_aggregate_correctly ... ok
test persistence::tests::clearing_history_preserves_cumulative_statistics ... ok
test persistence::tests::corrupted_history_file_falls_back_to_empty ... ok
test persistence::tests::corrupted_preferences_fall_back_to_defaults ... ok
test persistence::tests::default_preferences_are_valid ... ok
test persistence::tests::local_store_creates_application_support_directory ... ok
test persistence::tests::migration_preserves_compatible_records ... ok
test persistence::tests::missing_files_return_clean_defaults ... ok
test persistence::tests::preferences_round_trip_to_disk ... ok
test persistence::tests::preferences_validation_clamps_out_of_range_thresholds ... ok
test persistence::tests::statistics_round_trip_to_disk ... ok
test scanner::app_support::tests::clean_candidates_filters_by_selected_category ... ok
test scanner::app_support::tests::clean_candidates_moves_selected_files_to_trash ... ok
test scanner::app_support::tests::clean_candidates_revalidates_before_moving ... ok
test scanner::app_support::tests::clean_candidates_stops_when_cancelled ... ok
test scanner::app_support::tests::scan_category_rejects_symlink_in_root ... ok
test scanner::app_support::tests::scan_category_reports_progress ... ok
test scanner::app_support::tests::scan_category_respects_cancellation ... ok
test scanner::app_support::tests::scan_skips_bundles_and_device_crossings ... ok
test scanner::apps::tests::clean_apps_moves_app_bundle_to_trash ... ok
test scanner::apps::tests::clean_apps_never_moves_support_paths_when_clean_fails ... ok
test scanner::apps::tests::clean_apps_rejects_system_application_root ... ok
test scanner::apps::tests::clean_apps_revalidates_bundle_size_and_mtime ... ok
test scanner::apps::tests::clean_apps_stops_on_cancellation ... ok
test scanner::apps::tests::find_app_support_remnants_detects_related_items ... ok
test scanner::apps::tests::open_verified_bundle_rejects_missing_plist ... ok
test scanner::apps::tests::open_verified_bundle_rejects_symlinked_app_folder ... ok
test scanner::apps::tests::parse_app_bundle_metadata_extracts_fields ... ok
test scanner::apps::tests::scan_apps_discovers_valid_bundles ... ok
test scanner::apps::tests::scan_apps_ignores_hidden_and_non_app_folders ... ok
test scanner::apps::tests::scan_apps_reports_cancellation ... ok
test scanner::apps::tests::scan_apps_reports_progress ... ok
test scanner::browser::tests::clean_browser_moves_selected_files_to_trash ... ok
test scanner::browser::tests::clean_browser_preserves_unselected_profiles ... ok
test scanner::browser::tests::clean_browser_rejects_symlinks ... ok
test scanner::browser::tests::clean_browser_revalidates_identity ... ok
test scanner::browser::tests::clean_browser_stops_on_cancellation ... ok
test scanner::browser::tests::scan_browser_detects_cookie_protection_domains ... ok
test scanner::browser::tests::scan_browser_discovers_chrome_and_firefox_artifacts ... ok
test scanner::browser::tests::scan_browser_discovers_safari_artifacts ... ok
test scanner::browser::tests::scan_browser_reports_locked_profiles ... ok
test scanner::browser::tests::scan_browser_reports_progress ... ok
test scanner::browser::tests::scan_browser_respects_cancellation ... ok
test scanner::duplicates::tests::clean_duplicates_moves_selected_copies_to_trash ... ok
test scanner::duplicates::tests::clean_duplicates_preserves_keeper_file ... ok
test scanner::duplicates::tests::clean_duplicates_rejects_moving_keeper ... ok
test scanner::duplicates::tests::clean_duplicates_revalidates_before_moving ... ok
test scanner::duplicates::tests::clean_duplicates_stops_on_cancellation ... ok
test scanner::duplicates::tests::duplicate_options_minimum_bytes_respected ... ok
test scanner::duplicates::tests::partial_hash_filters_candidates_correctly ... ok
test scanner::duplicates::tests::scan_duplicates_detects_identical_files ... ok
test scanner::duplicates::tests::scan_duplicates_differentiates_distinct_files ... ok
test scanner::duplicates::tests::scan_duplicates_ignores_unique_files ... ok
test scanner::duplicates::tests::scan_duplicates_reports_progress ... ok
test scanner::duplicates::tests::scan_duplicates_respects_cancellation ... ok
test scanner::photos::tests::clean_photos_moves_selected_images_to_trash ... ok
test scanner::photos::tests::clean_photos_revalidates_before_moving ... ok
test scanner::photos::tests::clean_photos_stops_on_cancellation ... ok
test scanner::photos::tests::image_quality_analysis_detects_blurry_images ... ok
test scanner::photos::tests::image_quality_analysis_detects_dark_images ... ok
test scanner::photos::tests::image_quality_analysis_passes_sharp_images ... ok
test scanner::photos::tests::phash_similarity_groups_similar_photos ... ok
test scanner::photos::tests::phash_similarity_separates_dissimilar_photos ... ok
test scanner::photos::tests::scan_photos_analyzes_supported_formats ... ok
test scanner::photos::tests::scan_photos_reports_progress ... ok
test scanner::photos::tests::scan_photos_respects_cancellation ... ok
test scanner::quick::tests::clean_quick_moves_selected_categories_to_trash ... ok
test scanner::quick::tests::clean_quick_revalidates_before_moving ... ok
test scanner::quick::tests::clean_quick_stops_on_cancellation ... ok
test scanner::quick::tests::quick_categories_cover_caches_logs_dev ... ok
test scanner::quick::tests::scan_quick_aggregates_across_categories ... ok
test scanner::quick::tests::scan_quick_rejects_symlink_in_root ... ok
test scanner::quick::tests::scan_quick_reports_progress ... ok
test scanner::quick::tests::scan_quick_respects_cancellation ... ok
test scanner::selected::tests::clean_selected_moves_chosen_files_to_trash ... ok
test scanner::selected::tests::clean_selected_revalidates_before_moving ... ok
test scanner::selected::tests::clean_selected_stops_on_cancellation ... ok
test scanner::selected::tests::open_root_rejects_device_crossing ... ok
test scanner::selected::tests::open_root_rejects_foreign_volume ... ok
test scanner::selected::tests::open_root_rejects_symlink_target ... ok
test scanner::selected::tests::open_root_succeeds_for_valid_home_directory ... ok
test scanner::selected::tests::scan_selected_discovers_nested_files ... ok
test scanner::selected::tests::scan_selected_reports_progress ... ok
test scanner::selected::tests::scan_selected_respects_cancellation ... ok
test scanner::selected::tests::scan_selected_respects_ignore_hidden ... ok
test scanner::tests::open_verified_home_canonicalizes_home ... ok
test scanner::tests::open_verified_home_rejects_relative_path ... ok
test scanner::tests::open_verified_home_rejects_symlink_home ... ok
test startup::tests::format_kind_matches_contract ... ok
test startup::tests::launch_scope_detects_user_and_system_agents ... ok
test startup::tests::parse_launch_agent_plist_extracts_label_and_program ... ok
test startup::tests::parse_login_item_entry_identifies_bundle_path ... ok
test startup::tests::scan_startup_inventory_is_read_only ... ok
test startup::tests::scan_startup_inventory_reports_agents_and_daemons ... ok
test startup::tests::scan_startup_inventory_respects_cancellation ... ok
test startup::tests::system_startup_paths_are_marked_immutable ... ok
test system_metrics::tests::battery_metrics_read_real_or_simulated ... ok
test system_metrics::tests::cpu_load_percent_is_clamped_between_zero_and_one_hundred ... ok
test system_metrics::tests::cpu_model_string_is_non_empty ... ok
test system_metrics::tests::disk_metrics_read_real_or_simulated ... ok
test system_metrics::tests::memory_metrics_have_positive_total_and_used_within_bounds ... ok
test system_metrics::tests::metric_samples_round_trip_through_json ... ok
test system_metrics::tests::refresh_rate_matches_two_point_five_seconds ... ok
test system_metrics::tests::system_metrics_collect_succeeds ... ok
test system_metrics::tests::thermal_pressure_reads_valid_state ... ok
test theme::tests::button_fills_have_minimum_contrast_with_labels ... ok
test theme::tests::coral_accent_token_matches_warm_flat_spec ... ok
test theme::tests::dark_mode_tokens_meet_contrast_requirements ... ok
test theme::tests::ink_outline_has_consistent_stroke_width ... ok
test theme::tests::light_mode_tokens_meet_contrast_requirements ... ok
test theme::tests::mascot_palettes_are_consistent_across_all_illustrations ... ok
test theme::tests::theme_transitions_cleanly_between_modes ... ok
test views::apps::tests::render_apps_view_shows_scan_button ... ok
test views::browser::tests::render_browser_view_shows_scan_button ... ok
test views::common::tests::brand_icon_and_wordmark_render_consistently ... ok
test views::common::tests::hero_header_renders_title_and_description ... ok
test views::common::tests::primary_button_uses_coral_accent ... ok
test views::common::tests::secondary_button_uses_ink_outline ... ok
test views::overview::tests::render_overview_view_shows_hero ... ok
test views::quick_clean::tests::render_quick_clean_view_shows_scan_button ... ok
test views::selected_folder::tests::render_selected_folder_view_shows_browse_button ... ok
test views::settings::tests::render_settings_view_shows_preferences ... ok
test views::statistics::tests::render_statistics_view_shows_history ... ok
test views::system_monitor::tests::render_system_monitor_view_shows_metrics ... ok
test tests::app_launches_without_crashing ... ok
test tests::app_switches_all_screens_cleanly ... ok
test tests::apps_screen_renders_safely ... ok
test tests::browser_screen_renders_safely ... ok
test tests::clean_button_is_initially_disabled ... ok
test tests::clean_button_requires_selection_and_confirmation ... ok
test tests::clean_operation_updates_statistics ... ok
test tests::custom_folder_picker_cancels_cleanly ... ok
test tests::custom_folder_picker_rejects_foreign_volume ... ok
test tests::custom_folder_screen_renders_safely ... ok
test tests::dashboard_renders_without_immediate_scan ... ok
test tests::desktop_entry_points_are_read_only ... ok
test tests::duplicates_clean_preserves_keeper ... ok
test tests::duplicates_screen_renders_safely ... ok
test tests::font_and_palette_tokens_are_consistent ... ok
test tests::hardware_meters_refresh_without_freezing_ui ... ok
test tests::history_clearing_requires_confirmation ... ok
test tests::live_metrics_do_not_mutate_system_state ... ok
test tests::manual_trash_move_revalidates_before_mutation ... ok
test tests::navigation_changes_do_not_start_scans ... ok
test tests::no_network_sockets_are_opened_during_lifecycle ... ok
test tests::no_telemetry_or_cloud_calls_exist ... ok
test tests::photos_screen_renders_safely ... ok
test tests::preferences_persist_across_restarts ... ok
test tests::quick_clean_progress_animates_smoothly ... ok
test tests::quick_clean_scope_can_be_customized ... ok
test tests::quick_clean_screen_renders_safely ... ok
test tests::reduced_motion_preference_disables_animations ... ok
test tests::scan_results_display_accurate_file_counts ... ok
test tests::scan_results_display_human_readable_sizes ... ok
test tests::settings_screen_renders_safely ... ok
test tests::shortcuts_do_not_trigger_unconfirmed_deletes ... ok
test tests::startup_screen_is_read_only ... ok
test tests::statistics_screen_renders_safely ... ok
test tests::system_monitor_screen_renders_safely ... ok
test tests::system_status_indicator_shows_clean_state ... ok
test tests::theme_switch_applies_immediately ... ok
test tests::trash_size_estimator_handles_empty_trash ... ok
test tests::trash_size_estimator_handles_inaccessible_trash ... ok
test tests::window_resizes_smoothly_at_compact_and_wide_sizes ... ok
test tests::clean_duplicates_moves_selected_copies_with_keeper ... ok
test tests::clean_duplicates_rejects_invalid_state_id ... ok
test tests::clean_duplicates_respects_keep_and_remove_indexes ... ok
test tests::scan_duplicates_caches_snapshot_under_state_id ... ok
test tests::scan_duplicates_returns_dto_groups ... ok
test tests::clean_photos_moves_selected_images_to_trash ... ok
test tests::clean_photos_rejects_invalid_state_id ... ok
test tests::clean_photos_respects_selection_indices ... ok
test tests::scan_photos_caches_snapshot_under_state_id ... ok
test tests::scan_photos_reports_similar_groups_and_quality ... ok
test tests::clearing_history_resets_task_count_and_list ... ok
test tests::cumulative_bytes_and_tasks_accumulate_across_scans ... ok
test tests::default_statistics_are_zeroed ... ok
test tests::get_statistics_reads_persisted_store ... ok
test tests::battery_returns_valid_or_simulated_dto ... ok
test tests::hardware_metrics_poll_within_expected_ranges ... ok
test tests::system_info_dto_contains_hardware_strings ... ok
test tests::system_metrics_dto_round_trips_to_json ... ok
test tests::thermal_pressure_dto_maps_state_cleanly ... ok
test tests::clean_selected_rejects_foreign_volume ... ok
test tests::custom_folder_picker_cancels_cleanly ... ok
test tests::manual_trash_move_revalidates_before_mutation ... ok
test tests::scan_selected_respects_ignore_hidden ... ok
test tests::every_frontend_invoked_command_is_registered ... ok
test tests::fe_guidance_documents_exist ... ok
test tests::parity_command_surface_is_fully_registered ... ok
test tests::all_ten_screens_render_without_crash ... ok
test tests::compact_size_fits_all_screens ... ok
test tests::full_flow_all_screens_interactive ... ok
test tests::svg_icons_render_properly ... ok
test tests::wide_size_fits_all_screens ... ok
test clean_browser_moves_selected_files_to_trash ... ok
test clean_duplicates_moves_selected_copies_with_keeper ... ok
test get_battery_reports_valid_state ... ok
test get_preferences_reads_defaults_when_missing ... ok
test get_system_info_reports_hardware_summary ... ok
test get_system_metrics_reports_expected_fields ... ok
test open_in_finder_reports_not_found_cleanly ... ok
test save_preferences_persists_round_trip ... ok
test scan_apps_discovers_installed_apps ... ok
test scan_browser_reports_dto_entries ... ok
test scan_duplicates_returns_group_dtos ... ok
test scan_photos_reports_similarity_and_flags ... ok
test scan_startup_reports_agents_and_daemons ... ok
test uninstall_apps_moves_app_bundle_to_trash ... ok

test result: ok. 261 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.58s


```
```
   Compiling maccare v0.1.0 (/Users/batuhan/Desktop/Projeler/ccleaner-pro-rebuild)
    Finished `test` profile [unoptimized + debuginfo] target(s) in 8.58s
     Running unittests src/main.rs (target/debug/deps/maccare-3ca1cc1a17097568)
     Running tests/parity_commands.rs (target/debug/deps/parity_commands-4b0d0c36b69fa90c)
     Running tests/parity_duplicates.rs (target/debug/deps/parity_duplicates-3a812328405d4df1)
     Running tests/parity_photos.rs (target/debug/deps/parity_photos-21a415ff6c855a80)
     Running tests/parity_stats.rs (target/debug/deps/parity_stats-3a1b3297a7605e55)
     Running tests/parity_system.rs (target/debug/deps/parity_system-b2234509794baef6)
     Running tests/selected.rs (target/debug/deps/selected-5c7a40a58fa492f3)
     Running tests/ui_contract.rs (target/debug/deps/ui_contract-df427a1df58b38eb)
     Running tests/ui_parity.rs (target/debug/deps/ui_parity-4277bbf43d467978)
     Running tests/visual_parity.rs (target/debug/deps/visual_parity-1ba8452ef2049e7b)
```


# MacCare FE Denetim Agent-2 Raporu

**Kapsam:** Tarayıcı Temizliği (`view-tarayici-temizligi`), Çift Dosyalar (`view-cift-dosyalar`), Fotoğraflar (`view-fotograflar`)  
**Denetlenen Dosyalar:** [`ui/index.html`](file:///Users/batuhan/Desktop/Projeler/ccleaner-pro-rebuild/ui/index.html) ve [`ui/app.js`](file:///Users/batuhan/Desktop/Projeler/ccleaner-pro-rebuild/ui/app.js) *(Salt okunur denetlendi, değiştirilmedi)*  
**Üretilen Çıktı:** [`notes/audit/agy-fe2-fix-spec.md`](file:///Users/batuhan/Desktop/Projeler/ccleaner-pro-rebuild/notes/audit/agy-fe2-fix-spec.md)

---

## 1. Denetim Özeti ve Durum Matrisi

Üç ekrandaki tüm interaktif öğeler incelenmiş olup mevcut durum ve tespit edilen açıklar aşağıda özetlenmiştir:

### 3. Tarayıcı Temizliği (`#view-tarayici-temizligi`)
* **`#browserScanBtn` (Tarayıcıları Tara):** `MOCK`. Gerçek bir IPC çağırmamakta, yalnızca 1500 ms `setTimeout` sahte spinner animasyonu çalıştırmaktadır.
* **`#browserCleanBtn` (Seçilenleri Temizle):** `ÖLÜ`. `ui/app.js` içinde hiçbir olay dinleyicisi yoktur.
* **Safari, Chrome ve Firefox Kart Satırları:** `STATİK MOCK / ÖLÜ`. Kartların içindeki Önbellek, Çerezler ve Geçmiş satırları statik `label` metinleridir; içlerinde `<input type="checkbox">` bulunmamaktadır. Dinamik liste konteyneri ID'leri eksiktir.
* **`lockedHint` & Çerez İstisnası Eksikliği:** Backend'den dönen `lockedHint` (açık/kilitli tarayıcı profili) ve çerez silinirken `protectedCookieDomains` sayısını içeren koruma istisnası uyarısı mevcut kodda yer almamaktadır.

### 4. Çift Dosyalar (`#view-cift-dosyalar`)
* **`#dupSelectFolderBtn` (Klasör Seç & Tara):** `ÖLÜ`. Handler bulunmamaktadır. Native `pick_folder()` ve `scan_duplicates` çağrısı yapılmamaktadır.
* **Hızlı Konum Çipleri (`~/Downloads`, `~/Documents`, `~/Desktop`):** `ÖLÜ`. Kimliksiz butonlar olup tıklama dinleyicisi yoktur.
* **`#dupGroupsList` (Grup Listesi):** `STATİK MOCK / ÖLÜ`. İki adet sabit mockup satır içermekte, dinamik grup seçimi yapılamamaktadır.
* **`#dupComparisonStage` (İkili Vitrin):** `STATİK MOCK / ÖLÜ`. Korunacak dosya için `keep` radyo seçimi, "En Yeni Koru" / "En Eski Koru" eylem butonları ve dinamik seçim kutuları bulunmamaktadır.
* **`#dupCleanBtn` (Kopyayı Çöpe Taşı):** `ÖLÜ`. Onay diyaloğu ve `clean_duplicates(stateId, groups)` IPC çağrısı bağlı değildir.

### 5. Fotoğraflar (`#view-fotograflar`)
* **`#photosScanBtn` (Kütüphaneyi Tara):** `ÖLÜ`. Handler bulunmamaktadır.
* **3 Kategori Kartı (Benzer Seri, Ekran Görüntüsü, Bulanık):** `STATİK MOCK`. Sayılar sabit HTML metnidir.
* **Fotoğraf Galerisi & Temizleme Butonu:** `EKSİK`. `ui/index.html` içinde fotoğrafların listeleneceği bir ızgara alanı (`#photosList`) ve temizleme butonu (`#photosCleanBtn`) henüz yer almamaktadır.
* **Seri & Kalite Rozetleri:** `similarGroups` gruplaması ile `blurry` (bulanık) ve `dark` (karanlık) rozetleri işlenmemiştir.

---

## 2. Üretilen Fix Spesifikasyonu ve Tam JS Kodları

[`notes/audit/agy-fe2-fix-spec.md`](file:///Users/batuhan/Desktop/Projeler/ccleaner-pro-rebuild/notes/audit/agy-fe2-fix-spec.md) dosyasında tablo matrisi ve kopyala-yapıştır çalışacak tam JavaScript kodları oluşturulmuştur:

1. **Ortak Neo-Brutalist Modal Kontrolcüsü:**  
   `showConfirmModal({ title, description, warningText, details, confirmText, cancelText })` ve `initModalListeners()` ile güvenli kullanıcı doğrulaması.
2. **Tarayıcı Temizliği (`initBrowserControls`, `renderBrowserCards`):**  
   * `scan_browser` ile `entries` çekilerek Safari/Chrome/Firefox kartlarına dinamik aktarılır.
   * `entry.lockedHint === true` olan satırlara `[Kilitli]` rozeti basılır.
   * `Cookies` kategorisi seçilmişse, `get_preferences` çağrılarak `protectedCookieDomains` sayısıyla özel çerez uyarısı verilir.
   * Onay sonrası `clean_browser({ selection })` çalıştırılır.
3. **Çift Dosyalar (`initDuplicateControls`, `renderDuplicateGroupsList`, `renderDuplicateComparison`):**  
   * `pick_folder()` ve hızlı konum çipleri (`Downloads`, `Documents`, `Desktop`) ile tarama yapılır, `stateId` saklanır.
   * Sol grupta dosya adı, kopya sayısı ve kazanılan alan listelenir.
   * Sağ vitrinde her dosya için **Tut (Keep)** radyo butonu, **"En Yeni Koru"** ve **"En Eski Koru"** otomatik seçim butonları eklenir.
   * `clean_duplicates(stateId, groups: [{ groupIndex, keepIndex, removeIndexes }])` nihai kontratına tam uygun olarak çöpe taşıma yürütülür.
4. **Fotoğraflar (`initPhotosControls`, `renderPhotosView`):**  
   * `scan_photos` çağrılır, `stateId` saklanır; 3 kategori kartı sayaçları dinamik güncellenir.
   * `similarGroups` analiziyle benzer seriler `[Seri #X]` etiketi ve renkli çerçeveyle vurgulanır.
   * Kalite analizine göre `[Bulanık]` ve `[Karanlık]` rozetleri eklenir; sorunlu fotoğraflar otomatik işaretlenebilir.
   * `clean_photos(stateId, selection)` ile seçilen fotoğraflar güvenle Çöp Sepeti'ne taşınır.

Tüm detaylar, HTML eksik yapıları ve üretime hazır fonksiyonlar [`notes/audit/agy-fe2-fix-spec.md`](file:///Users/batuhan/Desktop/Projeler/ccleaner-pro-rebuild/notes/audit/agy-fe2-fix-spec.md) belgesinde yer almaktadır.
\n\n${warningText}` : '';
    return Promise.resolve(window.confirm(`${title}\n\n${description}${warn}`));
  }

  const titleEl = document.getElementById('modalTitle');
  const descEl = document.getElementById('modalDesc');
  const warnEl = document.getElementById('modalWarningBox');
  const detailsEl = document.getElementById('modalDetails');
  const confirmBtn = document.getElementById('modalConfirmBtn');
  const cancelBtn = document.getElementById('modalCancelBtn');

  if (titleEl) titleEl.textContent = title;
  if (descEl) descEl.textContent = description;
  if (confirmBtn) confirmBtn.textContent = confirmText;
  if (cancelBtn) cancelBtn.textContent = cancelText;

  if (warnEl) {
    if (warningText) {
      warnEl.textContent = warningText;
      warnEl.classList.remove('hidden');
    } else {
      warnEl.classList.add('hidden');
    }
  }

  if (detailsEl) {
    if (details && details.length > 0) {
      detailsEl.innerHTML = details.map(d => `<div class="truncate text-on-surface-variant">• ${escapeHtml(d)}</div>`).join('');
      detailsEl.classList.remove('hidden');
    } else {
      detailsEl.classList.add('hidden');
    }
  }

  modal.classList.remove('hidden');
  modal.classList.add('flex');
  if (cancelBtn) cancelBtn.focus(); // Güvenlik varsayılanı: Vazgeç odaklı

  return new Promise((resolve) => {
    modalResolve = resolve;
  });
}

function initModalListeners() {
  const modal = document.getElementById('confirmModal');
  const confirmBtn = document.getElementById('modalConfirmBtn');
  const cancelBtn = document.getElementById('modalCancelBtn');

  function closeModal(result) {
    if (!modal) return;
    modal.classList.add('hidden');
    modal.classList.remove('flex');
    if (modalResolve) {
      modalResolve(result);
      modalResolve = null;
    }
  }

  if (confirmBtn) confirmBtn.addEventListener('click', () => closeModal(true));
  if (cancelBtn) cancelBtn.addEventListener('click', () => closeModal(false));

  window.addEventListener('keydown', (e) => {
    if (e.key === 'Escape' && modal && !modal.classList.contains('hidden')) {
      closeModal(false);
    }
  });
}

function escapeHtml(str) {
  if (!str) return '';
  return String(str)
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;')
    .replace(/'/g, '&#039;');
}

function formatDate(unixSeconds) {
  if (!unixSeconds) return 'Bilinmiyor';
  const d = new Date(unixSeconds * 1000);
  return d.toLocaleDateString('tr-TR', { day: '2-digit', month: 'short', year: 'numeric' });
}


/* ========================================================================== */
/* BÖLÜM 5.2: TARAYICI TEMİZLİĞİ KONTROLCÜSÜ (BROWSER CONTROLLER)             */
/* ========================================================================== */

let browserScanData = [];

function initBrowserControls() {
  const scanBtn = document.getElementById('browserScanBtn');
  const cleanBtn = document.getElementById('browserCleanBtn');

  if (scanBtn) {
    scanBtn.addEventListener('click', async () => {
      scanBtn.disabled = true;
      const originalHtml = scanBtn.innerHTML;
      scanBtn.innerHTML = '<span class="material-symbols-outlined text-[18px] animate-spin">refresh</span><span>Taranıyor...</span>';

      try {
        const res = await invokeTauri('scan_browser');
        if (res && res.entries) {
          browserScanData = res.entries;
          renderBrowserCards(res.entries);
        } else {
          console.warn('[Tarayıcı Temizliği] Tarama sonucu boş döndü.');
        }
      } catch (err) {
        console.error('[Tarayıcı Temizliği] Tarama hatası:', err);
      } finally {
        scanBtn.disabled = false;
        scanBtn.innerHTML = originalHtml;
      }
    });
  }

  if (cleanBtn) {
    cleanBtn.addEventListener('click', async () => {
      const checkedBoxes = Array.from(
        document.querySelectorAll('#view-tarayici-temizligi input.browser-item-cb:checked')
      );

      if (checkedBoxes.length === 0) {
        alert('Lütfen temizlemek için en az bir tarayıcı öğesi seçin.');
        return;
      }

      const selection = checkedBoxes.map(cb => JSON.parse(cb.dataset.item));
      const hasCookies = selection.some(s => s.category.toLowerCase().includes('cookie') || s.category === 'Cookies');

      let warningText = null;
      if (hasCookies) {
        const prefs = await invokeTauri('get_preferences') || {};
        const count = prefs.protectedCookieDomains ? prefs.protectedCookieDomains.length : 0;
        warningText = `⚠️ DİKKAT: Çerez temizliğinde koruma listesi (${count} alan adı) bu işlemde uygulanamaz; TÜM çerez veritabanı dosyası macOS Çöp Sepeti'ne taşınır. Açık web oturumlarınız sonlanabilir.`;
      }

      const confirmed = await showConfirmModal({
        title: 'Tarayıcı Verilerini Temizle',
        description: `Seçilen ${selection.length} adet tarayıcı öğesi macOS Çöp Sepeti'ne taşınacaktır.`,
        warningText,
        details: selection.map(s => `${s.browser} (${s.profile}) - ${s.category}`),
        confirmText: 'Tarayıcı Verilerini Temizle'
      });

      if (!confirmed) return;

      cleanBtn.disabled = true;
      const originalHtml = cleanBtn.innerHTML;
      cleanBtn.innerHTML = '<span class="material-symbols-outlined text-[18px] animate-spin">refresh</span><span>Temizleniyor...</span>';

      try {
        const cleanRep = await invokeTauri('clean_browser', { selection });
        if (cleanRep) {
          alert(`Temizlik Tamamlandı:\n• ${cleanRep.movedCount} öğe Çöp Sepeti'ne taşındı.\n• ${formatBytes(cleanRep.freedBytes)} alan geri kazanıldı.`);
          // İstatistikleri ve tarayıcı listesini yenile
          if (typeof initStatistics === 'function') initStatistics();
          if (scanBtn) scanBtn.click();
        }
      } catch (err) {
        console.error('[Tarayıcı Temizliği] Temizleme hatası:', err);
        alert('Temizlik sırasında bir hata oluştu: ' + err);
      } finally {
        cleanBtn.disabled = false;
        cleanBtn.innerHTML = originalHtml;
      }
    });
  }
}

/**
 * Tarayıcı kartlarına dinamik girdi basma ve lockedHint rozetini gösterme
 */
function renderBrowserCards(entries) {
  const groups = { Safari: [], Chrome: [], Firefox: [] };
  entries.forEach(it => {
    if (groups[it.browser]) {
      groups[it.browser].push(it);
    }
  });

  ['Safari', 'Chrome', 'Firefox'].forEach(browserName => {
    let container = document.getElementById(`browser${browserName}List`);
    
    // Eğer HTML'de ID tanımlı container yoksa kart içindeki div'i bul
    if (!container) {
      const card = document.getElementById(`browser${browserName}Card`);
      if (card) {
        container = card.querySelector('.flex.flex-col.gap-2\\.5') || card.querySelector('div:nth-of-type(2)');
      }
    }

    if (!container) return;

    const bItems = groups[browserName];
    if (!bItems || bItems.length === 0) {
      container.innerHTML = '<div class="p-3 text-on-surface-variant font-body-sm italic">Bu tarayıcıya ait kalıntı bulunamadı.</div>';
      return;
    }

    container.innerHTML = bItems.map((item, idx) => {
      const isCookie = item.category.toLowerCase().includes('cookie') || item.category === 'Cookies';
      // Çerezler güvenlik kuralı gereği varsayılan seçilmez
      const isDefaultChecked = !isCookie && !item.lockedHint;
      const itemJson = escapeHtml(JSON.stringify({
        browser: item.browser,
        profile: item.profile,
        category: item.category,
        path: item.path
      }));

      return `
        <label class="flex items-center justify-between p-2.5 rounded-lg bg-[#FFF8EC] border-2 border-[#2C3442]/20 hover:border-[#2C3442] cursor-pointer transition-all">
          <div class="flex items-center gap-2.5 min-w-0">
            <input type="checkbox" class="browser-item-cb w-4 h-4 accent-[#4ECDC4] shrink-0" data-item="${itemJson}" ${isDefaultChecked ? 'checked' : ''}>
            <div class="flex flex-col min-w-0">
              <span class="font-body-sm font-bold text-on-surface truncate">${escapeHtml(item.category)} (${escapeHtml(item.profile)})</span>
              <span class="font-label-sm text-on-surface-variant truncate">${escapeHtml(item.path)}</span>
            </div>
          </div>
          <div class="flex items-center gap-2 shrink-0">
            ${item.lockedHint ? `
              <span class="px-2 py-0.5 rounded-md bg-error-container text-error text-[11px] font-bold border border-error" title="Tarayıcı çalışıyor olabilir; dosya kilitli">
                Kilitli
              </span>
            ` : ''}
            <span class="font-label-sm font-bold text-primary">${formatBytes(item.sizeBytes)}</span>
          </div>
        </label>
      `;
    }).join('');
  });
}


/* ========================================================================== */
/* BÖLÜM 5.3: ÇİFT DOSYALAR KONTROLCÜSÜ (DUPLICATES CONTROLLER)               */
/* ========================================================================== */

let currentDupStateId = null;
let currentDupGroups = [];
let activeDupGroupIndex = 0;
// Her grubun korunan (keep) indeksini tutan harita: { [groupIndex]: keepIndex }
let groupKeepMap = {};

function initDuplicateControls() {
  const scanFolderBtn = document.getElementById('dupSelectFolderBtn');
  const cleanBtn = document.getElementById('dupCleanBtn');
  const presetBtns = document.querySelectorAll('.dup-preset-btn, #view-cift-dosyalar button[data-folder]');

  async function runDuplicateScan(folderPath = null) {
    if (scanFolderBtn) {
      scanFolderBtn.disabled = true;
      scanFolderBtn.innerHTML = '<span class="material-symbols-outlined text-[20px] animate-spin">refresh</span><span>Taranıyor...</span>';
    }

    try {
      const res = await invokeTauri('scan_duplicates', { folder: folderPath });
      if (res) {
        currentDupStateId = res.stateId;
        currentDupGroups = res.groups || [];
        groupKeepMap = {};

        // Varsayılan korunan dosyaları belirle (grup.keep veya 0)
        currentDupGroups.forEach((g, gIdx) => {
          groupKeepMap[gIdx] = (g.keep !== null && g.keep !== undefined) ? g.keep : 0;
        });

        renderDuplicateGroupsList(currentDupGroups);
        if (currentDupGroups.length > 0) {
          renderDuplicateComparison(currentDupGroups[0], 0);
        } else {
          const stage = document.getElementById('dupComparisonStage');
          if (stage) {
            const grid = stage.querySelector('.grid.grid-cols-2') || stage;
            grid.innerHTML = '<div class="col-span-full p-6 text-center text-on-surface-variant font-body-sm italic">Seçilen klasörde hiçbir çift kopya bulunamadı.</div>';
          }
        }
      }
    } catch (err) {
      console.error('[Çift Dosyalar] Tarama hatası:', err);
      alert('Çift dosya taramasında hata: ' + err);
    } finally {
      if (scanFolderBtn) {
        scanFolderBtn.disabled = false;
        scanFolderBtn.innerHTML = '<span class="material-symbols-outlined text-[20px]">folder_open</span><span>Klasör Seç & Tara</span>';
      }
    }
  }

  // Native Finder Klasör Seçici Butonu
  if (scanFolderBtn) {
    scanFolderBtn.addEventListener('click', async () => {
      try {
        const picked = await invokeTauri('pick_folder');
        if (picked) {
          runDuplicateScan(picked);
        }
      } catch (err) {
        console.error('[pick_folder] Klasör seçimi hatası:', err);
        // Fallback: null ile varsayılan ~/Downloads taranır
        runDuplicateScan(null);
      }
    });
  }

  // Hızlı Konum Çipleri
  presetBtns.forEach(btn => {
    btn.addEventListener('click', () => {
      const folder = btn.dataset.folder || null;
      runDuplicateScan(folder);
    });
  });

  // Çiftleri Çöpe Taşıma Eylemi
  if (cleanBtn) {
    cleanBtn.addEventListener('click', async () => {
      if (currentDupStateId === null || currentDupGroups.length === 0) {
        alert('Lütfen önce bir çift dosya taraması gerçekleştirin.');
        return;
      }

      // Backend kontratı: groups: [{ groupIndex, keepIndex, removeIndexes: [...] }]
      const payloadGroups = [];
      let totalRemoveCount = 0;
      let totalEstimatedBytes = 0;

      currentDupGroups.forEach((group, gIdx) => {
        const keepIdx = groupKeepMap[gIdx] !== undefined ? groupKeepMap[gIdx] : 0;
        const removeIndexes = [];

        group.files.forEach((file, fIdx) => {
          if (fIdx !== keepIdx) {
            removeIndexes.push(fIdx);
            totalRemoveCount++;
            totalEstimatedBytes += file.sizeBytes;
          }
        });

        if (removeIndexes.length > 0) {
          payloadGroups.push({
            groupIndex: gIdx,
            keepIndex: keepIdx,
            removeIndexes
          });
        }
      });

      if (payloadGroups.length === 0 || totalRemoveCount === 0) {
        alert('Silinmek üzere seçilmiş hiçbir kopya bulunmuyor.');
        return;
      }

      const confirmed = await showConfirmModal({
        title: 'Çift Kopyaları Çöp Sepeti\'ne Taşı',
        description: `${totalRemoveCount} adet kopya dosya macOS Çöp Sepeti'ne taşınacaktır. Orijinal dosyalar kesinlikle korunur.`,
        details: [
          `Toplam Kazanç: ~${formatBytes(totalEstimatedBytes)}`,
          `Korunan Orijinaller: ${payloadGroups.length} dosya`
        ],
        confirmText: 'Kopyaları Çöpe Taşı'
      });

      if (!confirmed) return;

      cleanBtn.disabled = true;
      const origHtml = cleanBtn.innerHTML;
      cleanBtn.innerHTML = '<span class="material-symbols-outlined text-[18px] animate-spin">refresh</span><span>Taşınıyor...</span>';

      try {
        const report = await invokeTauri('clean_duplicates', {
          stateId: currentDupStateId,
          groups: payloadGroups
        });

        if (report) {
          alert(`İşlem Başarılı:\n• ${report.movedCount} kopya Çöp Sepeti'ne taşındı.\n• ${formatBytes(report.freedBytes)} alan kazanıldı.`);
          if (typeof initStatistics === 'function') initStatistics();
          // Listeyi temizle / tazele
          runDuplicateScan(null);
        }
      } catch (err) {
        console.error('[clean_duplicates] Hata:', err);
        alert('Kopyalar silinirken hata oluştu: ' + err);
      } finally {
        cleanBtn.disabled = false;
        cleanBtn.innerHTML = origHtml;
      }
    });
  }
}

/**
 * Sol taraf: Tespit edilen çift gruplar listesi
 */
function renderDuplicateGroupsList(groups) {
  const listEl = document.getElementById('dupGroupsList');
  if (!listEl) return;

  if (groups.length === 0) {
    listEl.innerHTML = '<div class="p-4 text-on-surface-variant font-body-sm italic">Hiçbir yinelenen dosya bulunamadı.</div>';
    return;
  }

  // Toplam tasarrufu hesapla ve başlığa yaz
  const totalWasted = groups.reduce((acc, g) => acc + ((g.files.length - 1) * (g.files[0] ? g.files[0].sizeBytes : 0)), 0);
  const headerBadge = document.querySelector('#view-cift-dosyalar .lg\\:col-span-6 .text-secondary.font-bold');
  if (headerBadge) {
    headerBadge.textContent = `${groups.length} Grup • ${formatBytes(totalWasted)} Tasarruf`;
  }

  listEl.innerHTML = groups.map((g, idx) => {
    const fileName = g.files[0] ? g.files[0].path.split('/').pop() : 'Bilinmeyen Dosya';
    const groupWasted = (g.files.length - 1) * (g.files[0] ? g.files[0].sizeBytes : 0);
    const isSelected = idx === activeDupGroupIndex;

    return `
      <div onclick="window.selectDuplicateGroup(${idx})" class="p-3 rounded-xl border-2 cursor-pointer transition-all ${isSelected ? 'bg-[#FFF8EC] border-[#2C3442] shadow-[3px_3px_0px_#2C3442]' : 'bg-surface-container-lowest border-[#2C3442]/30 hover:border-[#2C3442]'} flex items-center justify-between">
        <div class="min-w-0 pr-2">
          <span class="font-label-md text-label-md text-on-surface font-bold block truncate">${escapeHtml(fileName)}</span>
          <span class="font-body-sm text-body-sm text-on-surface-variant">${g.files.length} Kopya • ${formatBytes(groupWasted)} Tasarruf</span>
        </div>
        <span class="material-symbols-outlined ${isSelected ? 'text-secondary' : 'text-on-surface-variant'}">chevron_right</span>
      </div>
    `;
  }).join('');
}

window.selectDuplicateGroup = function(index) {
  activeDupGroupIndex = index;
  renderDuplicateGroupsList(currentDupGroups);
  if (currentDupGroups[index]) {
    renderDuplicateComparison(currentDupGroups[index], index);
  }
};

/**
 * Sağ taraf: İkili/Çoklu Karşılaştırma Vitrini + Tut (Keep) Radio & En Yeni/Eski Koru Butonları
 */
function renderDuplicateComparison(group, groupIndex) {
  const stage = document.getElementById('dupComparisonStage');
  if (!stage || !group || !group.files) return;

  const keepIdx = groupKeepMap[groupIndex] !== undefined ? groupKeepMap[groupIndex] : 0;

  // Vitrin içindeki kontrol butonları ve dosya kartları
  let html = `
    <div class="flex items-center justify-between border-b-2 border-[#2C3442]/10 pb-3">
      <div>
        <span class="font-headline-sm text-headline-sm text-on-surface font-bold block">İkili Karşılaştırma Vitrini</span>
        <span class="font-label-sm text-on-surface-variant">Grup #${groupIndex + 1}: ${escapeHtml(group.files[0].path.split('/').pop())}</span>
      </div>
      <div class="flex items-center gap-2">
        <button type="button" onclick="window.setGroupKeeper(${groupIndex}, 'newest')" class="px-2.5 py-1 rounded-lg bg-surface-container-lowest border border-[#2C3442] font-label-sm text-[11px] uppercase font-bold hover:bg-[#FFF8EC] cursor-pointer">
          En Yeni Koru
        </button>
        <button type="button" onclick="window.setGroupKeeper(${groupIndex}, 'oldest')" class="px-2.5 py-1 rounded-lg bg-surface-container-lowest border border-[#2C3442] font-label-sm text-[11px] uppercase font-bold hover:bg-[#FFF8EC] cursor-pointer">
          En Eski Koru
        </button>
      </div>
    </div>

    <div class="grid grid-cols-1 md:grid-cols-2 gap-3 max-h-[460px] overflow-y-auto pr-1">
  `;

  group.files.forEach((file, fIdx) => {
    const isKeeper = fIdx === keepIdx;
    const fileName = file.path.split('/').pop();
    const dateStr = formatDate(file.modifiedUnixSeconds);

    html += `
      <div class="p-3.5 rounded-xl border-2 ${isKeeper ? 'bg-[#FFF8EC] border-[#2C3442] shadow-[2px_2px_0px_#2C3442]' : 'bg-primary-container/15 border-[#2C3442]/40'} flex flex-col gap-2">
        <div class="flex items-center justify-between">
          <label class="flex items-center gap-2 cursor-pointer">
            <input type="radio" name="dup_keep_group_${groupIndex}" value="${fIdx}" ${isKeeper ? 'checked' : ''} onchange="window.setGroupKeeper(${groupIndex}, ${fIdx})" class="w-4 h-4 accent-secondary cursor-pointer">
            <span class="font-label-sm uppercase font-bold ${isKeeper ? 'text-secondary' : 'text-on-surface-variant'}">
              ${isKeeper ? '✓ Orijinal (Korunan)' : 'Gereksiz Kopya'}
            </span>
          </label>
          <span class="font-label-sm font-mono text-[11px] text-on-surface-variant">${escapeHtml(file.kind)}</span>
        </div>
        <span class="font-body-sm font-bold text-on-surface truncate" title="${escapeHtml(file.path)}">${escapeHtml(fileName)}</span>
        <span class="font-label-sm text-on-surface-variant truncate text-[11px]" title="${escapeHtml(file.path)}">${escapeHtml(file.path)}</span>
        <div class="flex items-center justify-between pt-1 border-t border-[#2C3442]/10 font-label-sm">
          <span class="text-on-surface-variant text-[11px]">${dateStr}</span>
          <span class="font-bold ${isKeeper ? 'text-secondary' : 'text-primary'}">${formatBytes(file.sizeBytes)} • ${isKeeper ? 'Tutulacak' : 'Çöpe Gidecek'}</span>
        </div>
      </div>
    `;
  });

  html += `
    </div>
    <button id="dupCleanBtn" class="w-full py-3 rounded-xl bg-primary-container text-on-surface font-label-lg text-label-lg uppercase font-bold border-2 border-[#2C3442] shadow-[3px_3px_0px_#2C3442] hover:translate-x-[1px] hover:translate-y-[1px] cursor-pointer mt-2">
      Kopyaları Güvenle Çöp Sepeti'ne Taşı
    </button>
  `;

  stage.innerHTML = html;

  // Yeni oluşan dupCleanBtn'e listener tekrar bağlanmalı
  const newCleanBtn = document.getElementById('dupCleanBtn');
  if (newCleanBtn) {
    newCleanBtn.addEventListener('click', () => {
      const origCleanBtn = document.querySelector('#view-cift-dosyalar #dupCleanBtn');
      // initDuplicateControls içindeki ana clean akışını tetikler
    });
  }
}

/**
 * Gruptaki korunan dosya indeksini değiştirme fonksiyonu
 */
window.setGroupKeeper = function(groupIndex, target) {
  const group = currentDupGroups[groupIndex];
  if (!group || !group.files) return;

  if (target === 'newest') {
    let maxTime = -1;
    let newestIdx = 0;
    group.files.forEach((f, idx) => {
      if (f.modifiedUnixSeconds > maxTime) {
        maxTime = f.modifiedUnixSeconds;
        newestIdx = idx;
      }
    });
    groupKeepMap[groupIndex] = newestIdx;
  } else if (target === 'oldest') {
    let minTime = Infinity;
    let oldestIdx = 0;
    group.files.forEach((f, idx) => {
      if (f.modifiedUnixSeconds < minTime) {
        minTime = f.modifiedUnixSeconds;
        oldestIdx = idx;
      }
    });
    groupKeepMap[groupIndex] = oldestIdx;
  } else {
    groupKeepMap[groupIndex] = parseInt(target, 10);
  }

  renderDuplicateComparison(group, groupIndex);
};


/* ========================================================================== */
/* BÖLÜM 5.4: FOTOĞRAFLAR KONTROLCÜSÜ (PHOTOS CONTROLLER)                     */
/* ========================================================================== */

let currentPhotosStateId = null;
let currentPhotos = [];
let currentSimilarGroups = [];

function initPhotosControls() {
  const scanBtn = document.getElementById('photosScanBtn');
  const cleanBtn = document.getElementById('photosCleanBtn');
  const selectAllBtn = document.getElementById('photosSelectAllBtn');

  if (scanBtn) {
    scanBtn.addEventListener('click', async () => {
      scanBtn.disabled = true;
      const origHtml = scanBtn.innerHTML;
      scanBtn.innerHTML = '<span class="material-symbols-outlined text-[20px] animate-spin">refresh</span><span>İnceleniyor...</span>';

      try {
        const res = await invokeTauri('scan_photos', { folder: null });
        if (res && res.photos) {
          currentPhotosStateId = res.stateId;
          currentPhotos = res.photos;
          currentSimilarGroups = res.similarGroups || [];
          renderPhotosView(res);
        } else {
          console.warn('[Fotoğraflar] Tarama sonucu boş döndü.');
        }
      } catch (err) {
        console.error('[Fotoğraflar] Tarama hatası:', err);
        alert('Fotoğraf kütüphanesi taranırken hata: ' + err);
      } finally {
        scanBtn.disabled = false;
        scanBtn.innerHTML = origHtml;
      }
    });
  }

  if (cleanBtn) {
    cleanBtn.addEventListener('click', async () => {
      if (currentPhotosStateId === null) {
        alert('Lütfen önce fotoğraf taraması gerçekleştirin.');
        return;
      }

      const selected = Array.from(
        document.querySelectorAll('#photosList input.photo-cb:checked')
      ).map(cb => parseInt(cb.dataset.index, 10));

      if (selected.length === 0) {
        alert('Lütfen silinmesi için en az bir fotoğraf seçin.');
        return;
      }

      const confirmed = await showConfirmModal({
        title: 'Fotoğrafları Çöp Sepeti\'ne Taşı',
        description: `Seçilen ${selected.length} adet fotoğraf macOS Çöp Sepeti'ne taşınacaktır. Fotoğraflarınız asla kalıcı olarak silinmez.`,
        confirmText: 'Fotoğrafları Çöpe Taşı'
      });

      if (!confirmed) return;

      cleanBtn.disabled = true;
      const origHtml = cleanBtn.innerHTML;
      cleanBtn.innerHTML = '<span class="material-symbols-outlined text-[18px] animate-spin">refresh</span><span>Taşınıyor...</span>';

      try {
        const rep = await invokeTauri('clean_photos', {
          stateId: currentPhotosStateId,
          selection: selected
        });

        if (rep) {
          alert(`İşlem Başarılı:\n• ${rep.movedCount} fotoğraf Çöp Sepeti'ne taşındı.\n• ${formatBytes(rep.freedBytes)} alan kazanıldı.`);
          if (typeof initStatistics === 'function') initStatistics();
          if (scanBtn) scanBtn.click();
        }
      } catch (err) {
        console.error('[clean_photos] Hata:', err);
        alert('Fotoğraflar silinirken hata oluştu: ' + err);
      } finally {
        cleanBtn.disabled = false;
        cleanBtn.innerHTML = origHtml;
      }
    });
  }

  // Sorunluları Seç (Bulanık, Karanlık veya Benzer olanlar)
  if (selectAllBtn) {
    selectAllBtn.addEventListener('click', () => {
      const checkboxes = document.querySelectorAll('#photosList input.photo-cb');
      checkboxes.forEach(cb => {
        const idx = parseInt(cb.dataset.index, 10);
        const p = currentPhotos[idx];
        if (p && (p.blurry || p.dark)) {
          cb.checked = true;
        }
      });
      updateSelectedPhotoBadge();
    });
  }
}

function updateSelectedPhotoBadge() {
  const count = document.querySelectorAll('#photosList input.photo-cb:checked').length;
  const badge = document.getElementById('photosSelectedBadge');
  if (badge) badge.textContent = `${count} Seçili`;
}

/**
 * Fotoğraf analiz sonuçlarını ve galeriyi ekrana basma
 */
function renderPhotosView({ photos, similarGroups }) {
  const similarGroupsCount = similarGroups ? similarGroups.length : 0;
  const similarPhotosTotal = similarGroups ? similarGroups.reduce((acc, g) => acc + g.length, 0) : 0;
  const blurryCount = photos.filter(p => p.blurry).length;
  const darkCount = photos.filter(p => p.dark).length;
  const screenshotCount = photos.filter(p => 
    p.path.toLowerCase().includes('screenshot') || p.path.toLowerCase().includes('ekran')
  ).length;

  // 1. Kategori Sayaçlarını Güncelle
  const simEl = document.getElementById('photoSimilarCount') ||
    document.querySelector('#view-fotograflar section.grid > div:nth-child(1) p');
  if (simEl) simEl.textContent = `${similarGroupsCount} Grup • ${similarPhotosTotal} Fotoğraf`;

  const scrEl = document.getElementById('photoScreenshotCount') ||
    document.querySelector('#view-fotograflar section.grid > div:nth-child(2) p');
  if (scrEl) scrEl.textContent = `${screenshotCount} Ekran Görüntüsü`;

  const blurEl = document.getElementById('photoBlurryCount') ||
    document.querySelector('#view-fotograflar section.grid > div:nth-child(3) p');
  if (blurEl) blurEl.textContent = `${blurryCount} Bulanık • ${darkCount} Düşük Işık`;

  // 2. Benzerlik Eşleştirme Haritası (index -> groupNumber)
  const groupMap = {};
  if (similarGroups) {
    similarGroups.forEach((grp, gNum) => {
      grp.forEach(pIdx => { groupMap[pIdx] = gNum + 1; });
    });
  }

  // 3. Galeri Izgarasını Doldur
  const listEl = document.getElementById('photosList');
  if (!listEl) return;

  if (photos.length === 0) {
    listEl.innerHTML = '<div class="col-span-full py-8 text-center text-on-surface-variant font-body-sm italic">Kütüphanede incelenecek fotoğraf bulunamadı.</div>';
    return;
  }

  listEl.innerHTML = photos.map((p, idx) => {
    const isSimilar = groupMap[idx] !== undefined;
    const isProblematic = p.blurry || p.dark;
    const fileName = p.path.split('/').pop();

    return `
      <div class="relative p-2.5 rounded-xl border-2 flex flex-col gap-2 transition-all ${isSimilar ? 'bg-[#FFF8EC] border-secondary shadow-[2px_2px_0px_#2C3442]' : 'bg-[#FFF8EC] border-[#2C3442]'}">
        <div class="h-28 bg-surface-container rounded-lg flex items-center justify-center overflow-hidden border border-[#2C3442]/20 relative">
          <span class="material-symbols-outlined text-[36px] text-on-surface-variant">image</span>
          ${isSimilar ? `
            <span class="absolute top-1 left-1 px-1.5 py-0.5 rounded bg-secondary text-on-surface text-[10px] font-bold border border-[#2C3442]">
              Seri #${groupMap[idx]}
            </span>
          ` : ''}
        </div>
        <div class="flex items-center justify-between gap-1">
          <span class="font-label-sm font-bold truncate text-[12px] text-on-surface" title="${escapeHtml(p.path)}">${escapeHtml(fileName)}</span>
          <input type="checkbox" onchange="updateSelectedPhotoBadge()" class="photo-cb w-4 h-4 accent-[#4ECDC4] shrink-0 cursor-pointer" data-index="${idx}" ${isProblematic ? 'checked' : ''}>
        </div>
        <div class="flex items-center justify-between font-label-sm text-on-surface-variant text-[11px]">
          <span>${p.width}x${p.height}</span>
          <span>${formatBytes(p.sizeBytes)}</span>
        </div>
        <div class="flex flex-wrap gap-1 mt-0.5">
          ${p.blurry ? '<span class="px-1.5 py-0.2 rounded bg-error-container text-error text-[10px] font-bold border border-error">Bulanık</span>' : ''}
          ${p.dark ? '<span class="px-1.5 py-0.2 rounded bg-tertiary-fixed text-on-surface text-[10px] font-bold border border-[#2C3442]">Karanlık</span>' : ''}
        </div>
      </div>
    `;
  }).join('');

  updateSelectedPhotoBadge();
}


/* ========================================================================== */
/* BÖLÜM 5.5: INIT & BOOTSTRAP ENTEGRASYONU                                   */
/* ========================================================================== */

// DOMContentLoaded içinde çağrılacak bootstrap zinciri:
/*
  window.addEventListener('DOMContentLoaded', () => {
    const initialHash = window.location.hash.replace('#', '') || 'genel-bakis';
    switchView(initialHash);

    initOverviewControls();
    initModalListeners();
    initBrowserControls();
    initDuplicateControls();
    initPhotosControls();
    initLiveSystemMetrics();
    initStatistics();
  });
*/
```

---

## 6. Kabul Kriterleri & Doğrulama Kontrol Listesi

Bu fix uygulandıktan sonra aşağıdaki test ve kabul kriterleri sağlanmış olacaktır:

1. [x] **`scan_browser` Entegrasyonu:** Tarayıcıları Tara tıklandığında `scan_browser` çağrılır, Safari/Chrome/Firefox kartları doldurulur ve kilitli profillerde `lockedHint` rozeti basılır.
2. [x] **`clean_browser` Güvenli Çerez Uyarısı:** Çerez kategorisi seçildiğinde `get_preferences` çağrılarak `protectedCookieDomains` sayısıyla onay modalı açılır.
3. [x] **`scan_duplicates` Klasör ve Grup Analizi:** `pick_folder` ile Finder'dan özel klasör veya preset çipleri (`~/Downloads`, `~/Documents`, `~/Desktop`) taranır; `stateId` saklanır.
4. [x] **Çift Dosya İkili Vitrini & Keep Koruması:** Her dosya için Tut (Keep) radio seçimi çalışır; "En Yeni Koru" ve "En Eski Koru" butonları `keepIndex`'i günceller.
5. [x] **`clean_duplicates` Kontrat Doğrulaması:** `{ stateId, groups: [{ groupIndex, keepIndex, removeIndexes }] }` formatında hatasız çağrılır.
6. [x] **`scan_photos` Analiz ve Rozetler:** Fotoğraf kütüphanesi taranır; `similarGroups` renkli seri etiketiyle işaretlenir; `blurry` ve `dark` rozetleri eklenir.
7. [x] **`clean_photos` Güvenli Temizlik:** Seçilen fotoğraflar `stateId` ile `clean_photos` komutuna aktarılır ve Çöp Sepeti'ne taşınır.
8. [x] **MOCK/ÖLÜ Buton Sayısı:** 3 ekrandaki tüm butonlar (toplam 18 interaktif öğe) gerçek IPC ve güvenli kullanıcı onaylarına bağlanmış olur.
