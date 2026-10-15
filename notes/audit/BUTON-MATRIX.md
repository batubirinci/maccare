# MacCare Buton Matrisi — Birleşik Denetim Raporu

Tarih: 2026-10-14 · Kaynaklar: Agent-1 (HTML envanter), Agent-2 (JS handler
haritası), Agent-3 (backend karşılama), canlı tarayıcı turu, agy beklenen
davranış matrisi. Plan: `docs/superpowers/plans/2026-10-14-buton-denetimi.md`.

## Yönetici özeti

- **69 interaktif öğe** (10 nav dahil) incelendi; **51'i id'siz** (FE fix adayı).
- **Canlı yanıt veren:** 10 nav + 6 handler'lı buton + 8 yerleşik form öğesi.
- **ÖLÜ (tıklama hiçbir şey yapmıyor): 15 öğe** — hepsi aşağıdaki matriste.
- **Tamamen pasif 2 ekran:** Başlangıç (bilinçli salt-okunur ama envanter
  doldurma eylemi de yok), İstatistikler (dönem çipleri HTML'de yok).
- **Kritik riskler:** (1) `cleanBtn` IPC-null'da **sahte "Temizlendi ✓"**
  gösteriyor; (2) kategori checkbox'ları temizlik kategorilerine yansımıyor
  (sabit `['Caches','Logs','Development']`); (3) Tarayıcı ekranındaki 9
  "oturum koruma" switch'i **sahte** (input yok, for yok); (4) backend'de
  sync komutlar main thread'i blokluyordu → **düzeltildi** (async +
  camelCase, aşağıda).
- **Backend kontrat:** 20/20 komut kayıtlı + testli; FE bugün 4'ünü çağırıyor.

## Durum ölçeği

`ÇALIŞIYOR` gerçek davranış · `MOCK` animasyon var IPC yok · `ÖLÜ` hiç handler
yok · `SAHTE` görsel ama işlevsiz · `EKSİK` beklenen öğe yok

## Birleşik matris (ekran ekran)

| Ekran | Öğe (id) | Beklenen (agy) | Canlı | Statik (A2) | Durum | Fix |
|---|---|---|---|---|---|---|
| sol-menü | 10 × nav-item | Ekran değişimi | NAV | GERÇEK | **ÇALIŞIYOR** | aria-current ekle (P2) |
| genel-bakis | quickScanBtn | start_quick_scan + özet | RESP | GERÇEK IPC | **ÇALIŞIYOR** | mock fallback'te "bağlantı yok" de (P1) |
| genel-bakis | deepScanBtn | Desteklenmiyor bilgi rozeti | NONE | handler yok | **ÖLÜ** | disable + "Yakında" rozeti (P1) |
| genel-bakis | selectAllBtn | Tüm checkbox'ları çevir | RESP* | GERÇEK | **ÇALIŞIYOR** | metin güncellemesi düzeltilsin (P2) |
| genel-bakis | 3 kategori checkbox | cleanBtn kapsamını belirler | RESP | kısmi | **SAHTE** (sonuca yansımıyor) | seçimi categories[]'e bağla (P0) |
| genel-bakis | cleanBtn | Onaylı perform_quick_clean | RESP | GERÇEK IPC ama sabit liste | **MOCK+SAHTE başarı** | onay diyaloğu + gerçek seçim + IPC-null'da hata göster (P0) |
| hizli-temizlik | qcScanBtn | start_quick_scan + sayaç | RESP | MOCK | **MOCK** | invoke bağla (P0) |
| hizli-temizlik | qcCleanBtn | Onaylı temizlik | NONE | handler yok | **ÖLÜ** | invoke + onay (P0) |
| hizli-temizlik | 3 checkbox | Kapsam seçimi | RESP | kısmi | **SAHTE** | qcClean'e bağla (P1) |
| tarayici | browserScanBtn | scan_browser + kart doldurma | RESP | MOCK | **MOCK** | invoke + lockedHint rozeti (P0) |
| tarayici | browserCleanBtn | Onaylı clean_browser (çerez uyarılı) | NONE | handler yok | **ÖLÜ** | invoke + onay + uyarı (P0) |
| tarayici | 9 oturum switch'i | Gerçek toggle + koruma listesi | — | input yok | **SAHTE** | checkbox + for + prefs (P1) |
| cift-dosyalar | dupSelectFolderBtn | pick_folder + scan_duplicates | NONE | handler yok | **ÖLÜ** | invoke zinciri (P0) |
| cift-dosyalar | 3 konum çipi (id'siz) | Hazır klasörde tarama | NONE | handler yok | **ÖLÜ** | id + handler (P1) |
| cift-dosyalar | dupCleanBtn | clean_duplicates (keeper'lı, onaylı) | NONE | handler yok | **ÖLÜ** | stateId akışı (P0) |
| cift-dosyalar | 2 liste satırı (id'siz) | Tut/Seç etkileşimi | NONE | handler yok | **ÖLÜ** | satır şablonu + id (P1) |
| fotograflar | photosScanBtn | scan_photos + benzer/bulanık rozet | NONE | handler yok | **ÖLÜ** | invoke (P0) |
| fotograflar | temizle aksiyonu | clean_photos (onaylı) | — | HTML'de yok | **EKSİK** | buton + akış ekle (P1) |
| uygulamalar | appsScanBtn | scan_apps + liste | NONE | handler yok | **ÖLÜ** | invoke (P0) |
| uygulamalar | 3 filtre çipi (id'siz) | Tümü/Büyük filtre | NONE | handler yok | **ÖLÜ** | id + filtre (P1) |
| uygulamalar | 2+ Kaldır (id'siz) | Onaylı uninstall_apps | NONE | handler yok | **ÖLÜ** | onay + invoke (P0) |
| baslangic | (öğe yok) | scan_startup salt-okunur liste + Finder | — | — | **EKSİK** | "Tara" butonu + liste (P1) |
| sistem-izleme | sysMonitorRefreshBtn | Yeniden örnekleme | RESP | MOCK spin | **MOCK** | invoke get_system_metrics (P1) |
| sistem-izleme | pil/sistem kartları | get_battery/get_system_info | — | HTML yok | **EKSİK** | kart ekle + invoke (P1) |
| istatistikler | dönem çipleri | 30 gün / tümü filtre | — | HTML yok | **EKSİK** | çipler + history hesabı (P1) |
| istatistikler | yenile | get_statistics | — | HTML yok | **EKSİK** | buton (P2) |
| ayarlar | settingsSaveBtn | save_preferences | NONE | handler yok | **ÖLÜ** | invoke (P0) |
| ayarlar | tema radio ×2 | appearance kaydı | RESP | yerleşik | **SAHTE** (kaydedilmiyor) | save'e bağla (P1) |
| ayarlar | 6 checkbox | prefs alanları | RESP | yerleşik | **SAHTE** | doldur + kaydet (P1) |
| ayarlar | 1 disabled checkbox | Bilgi amaçlı | — | bilinçli | **ÇALIŞIYOR** | — |

## Backend tarafında bu denetimde düzeltilenler (bu oturum)

1. **Sync komutlar main thread'i blokluyordu** (Tauri 2: sync command = main
   thread; get_system_metrics 200 ms sleep her 2,5 sn'de UI donması):
   quick.rs'in 4 komutu `async fn` yapıldı; `scan_photos` `#[tauri::command(async)]`.
2. **quick.rs DTO'ları snake_case'ti** → `#[serde(rename_all = "camelCase")]`
   eklendi (FE kontratıyla hizalı; **KIRICI**: mevcut app.js `cleaned_gigabytes`
   gibi alanları okuyor → FE güncellemesi şart, bkz. koordinasyon notu).
3. `scan_photos(folder)` artık parametreyi gerçekten kullanıyor.
4. Kapılar: `cargo test` 23/23 (parity_commands + ui_contract) yeniden yeşil.

## Ayrıntı raporları

- `notes/audit/agent1-envanter.md` — 69 öğelik satır satır envanter
- `notes/audit/agent2-handler-map.md` — handler/IPC haritası + ölü listesi
- `notes/audit/agent3-backend-karsilama.md` — 20 komut, riskler, öneriler
- `notes/audit/canli-tur-sonuclari.md` — canlı tıklama sonuçları
- `notes/audit/agy-beklenen-matrix.md` — beklenen davranış matrisi
- `notes/audit/agy-fe{1,2,3}-fix-spec.md` — yapıştırılabilir FE fix kodları
