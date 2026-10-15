# Canlı Tur Sonuçları (orkestratör, statik sunucu)

Tarih: 2026-10-14 · Yöntem: `python3 -m http.server` üzerinde `ui/index.html`,
her ekranın tüm `button/input/switch` öğeleri programatik tıklandı; tıklama
öncesi/sonrası öğe durumu + hash değişimi karşılaştırıldı (Tauri dışında
`invokeTauri` null döner → gerçek silme imkânsız, mock davranış izlendi).

## Sınıflama

- `RESP` = görünür yanıt (metin/ikon/durum değişti)
- `NAV` = görünüm değişimi çalışıyor
- `NONE` = tıklamada hiçbir gözlemlenebilir yanıt yok (ÖLÜ aday)

## Sonuç matrisi

| Ekran | Öğe | Canlı yanıt | Not |
|---|---|---|---|
| genel-bakis | quickScanBtn | RESP | mock animasyon (IPC fallback) |
| genel-bakis | deepScanBtn | **NONE** | ÖLÜ — handler yok |
| genel-bakis | selectAllBtn | RESP* | checkbox'ları çevirir; kendi metni ilk tıklamada aynı kalır |
| genel-bakis | 3 kategori checkbox | RESP | yerleşik toggle |
| genel-bakis | cleanBtn | RESP | ⚠️ sahte "Temizlendi ✓" (IPC null iken) |
| sol menü | 10 nav linki | NAV | hepsi çalışıyor |
| hizli-temizlik | qcScanBtn | RESP | mock animasyon |
| hizli-temizlik | qcCleanBtn | **NONE** | ÖLÜ |
| hizli-temizlik | 3 checkbox | RESP | yerleşik |
| tarayici-temizligi | browserScanBtn | RESP | mock animasyon |
| tarayici-temizligi | browserCleanBtn | **NONE** | ÖLÜ |
| cift-dosyalar | dupSelectFolderBtn | **NONE** | ÖLÜ |
| cift-dosyalar | ~/Downloads, ~/Documents, ~/Desktop çipleri | **NONE** | ÖLÜ (id yok) |
| cift-dosyalar | dupCleanBtn | **NONE** | ÖLÜ |
| fotograflar | photosScanBtn | **NONE** | ÖLÜ |
| uygulamalar | appsScanBtn | **NONE** | ÖLÜ |
| uygulamalar | Tümü/Kullanıcı/Sistem çipleri | **NONE** | ÖLÜ (id yok) |
| uygulamalar | 2 × Kaldır | **NONE** | ÖLÜ (id yok) |
| baslangic | (interaktif öğe yok) | — | ekran tamamen statik |
| sistem-izleme | sysMonitorRefreshBtn | RESP | mock spin |
| istatistikler | (interaktif öğe yok) | — | dönem çipleri HTML'de hiç yok |
| ayarlar | settingsSaveBtn | **NONE** | ÖLÜ |
| ayarlar | tema radio'ları + checkbox'lar | RESP | yerleşik; 1 disabled (bilinçli) |

## Özet

- **Canlı yanıt veren:** 12 öğe (6 gerçek/mock handler + 6 yerleşik form öğesi) + 10 nav.
- **ÖLÜ (tıklama hiçbir şey yapmıyor):** 15 öğe — deepScanBtn, qcCleanBtn,
  browserCleanBtn, dupSelectFolderBtn, 3 konum çipi, dupCleanBtn, photosScanBtn,
  appsScanBtn, 3 filtre çipi, 2 Kaldır, settingsSaveBtn.
- **Tamamen pasif ekranlar:** başlangıç, istatistikler.
- **Kritik risk:** cleanBtn IPC-null durumunda sahte başarı gösteriyor (gerçek
  kullanıcada yanlış güven yaratır); kategori checkbox'ları cleanBtn'e yansımıyor.
