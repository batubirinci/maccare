# Buton Denetimi (Button Audit) Yürütme Planı

Tarih: 2026-10-14
Talep sahibi: Kullanıcı — "tüm butonları kontrol et ve tüm butonlar için bir
yanıt olduğunu doğrula; tüm ekranlara tektek bak; agy ile birlikte birkaç
agent ile yapın."
Kapsam: Tauri ön yüzü `ui/index.html` + `ui/app.js` (10 ekran) **ve** kurulu
`/Applications/MacCare.app` ile aynı kökenden gelen davranış.

## 1. Amaç ve kabul kriterleri

Her interaktif öğe (buton, checkbox, radio, switch, çip, sekme) için:

1. **Envanterde** kayıtlı olmak: ekran, kimlik (id), görünür metin, tür.
2. **Beklenen davranışı** olmak: agy rehberi + Stitch tasarım kurallarından
   türetilen tek cümlelik tanım.
3. **Gerçek bir yanıtı** olmak: tıklamada en az biri —
   a. görünür durum değişikliği (metin/ikon/etkinlik),
   b. backend komutu çağrısı (`invokeTauri`),
   c. onay diyaloğu / görünüm değişimi / sayaç güncellemesi.
4. **Durum etiketi**: `ÇALIŞIYOR` / `MOCK` (animasyon var, komut yok) /
   `ÖLÜ` (hiç handler yok) / `EKSİK` (beklenen öğe HTML'de yok).

**Kabul:** Her ekranda `%100` öğe kapsamı; kalan MOCK/ÖLÜ öğelerin tamamı
FE fix listesinde satır satır kayıtlı; ÖLÜ sayısı sıfırlanacak (en kötü
MOCK'a düşürülecek: tıklanır + "yakında" yanıtı).

## 2. Yürütme mimarisi (agy + 3 agent + orkestratör)

| Rol | Kim | Görev | Çıktı |
|---|---|---|---|
| Beklenen davranış matrisi | **agy** (`--project maccleaner -p`, gemini-3.8-flash, high) | 10 ekranın her interaktif öğesi için tek satırlık beklenen davranış + hangi backend komutu | `notes/audit/agy-beklenen-matrix.md` |
| Statik envanter | **Agent-1** (ZCode, general-purpose) | `ui/index.html`'den tüm interaktif öğeleri çıkar: ekran, tag, id, metin, `disabled` durumu | `notes/audit/agent1-envanter.md` |
| Handler haritası | **Agent-2** (ZCode) | `ui/app.js`'te her öğe id'si için: handler var mı, ne yapıyor, hangi `invokeTauri` çağrılıyor, mock mu gerçek mi | `notes/audit/agent2-handler-map.md` |
| Backend karşılama | **Agent-3** (ZCode) | Enveterdeki her komutun Rust tarafında kayıtlı + testli olup olmadığı; komut ↔ DTO alan eşleşmesi | `notes/audit/agent3-backend-karsilama.md` |
| Canlı tıklama turu | **Orkestratör** (bu oturum, browser-use) | Statik sunucuda `ui/index.html`'i aç, 10 ekranı sırayla gez, her öğeyi tıkla, yanıt sınıfla | `notes/audit/canli-tur-sonuclari.md` |
| Birleştirme | Orkestratör | 5 kaynağı tek matriste birleştir, FE fix listesi üret, rapor yaz | `notes/audit/BUTON-MATRIX.md` + özet |

Koordinasyon: agent'lar `notes/audit/` altına yazar; hiçbiri `ui/` veya
`src/` dosyasını DEĞİŞTİRMEZ (denetim yalnızca okuma; düzeltmeler FE
oturumuna fix listesi olarak gider).

## 3. Ekran listesi (tektek incelenecek)

1. `genel-bakis` — quickScanBtn, selectAllBtn, cleanBtn, kategori checkbox'ları, KPI'lar, meter'lar, nav
2. `hizli-temizlik` — qcScanBtn + kapsam seçimleri + başlat
3. `tarayici-temizligi` — browserScanBtn, browserCleanBtn, tarayıcı kartları/switch'ler
4. `cift-dosyalar` — dupSelectFolderBtn, konum çipleri, dupCleanBtn, liste öğeleri
5. `fotograflar` — photosScanBtn, ızgara seçimleri, temizle aksiyonu
6. `uygulamalar` — appsScanBtn, Tümü/Kullanıcı/Sistem çipleri, satır Kaldır butonları
7. `baslangic` — yenile/tara, satır eylemleri, yönlendirme kartları
8. `sistem-izleme` — sysMonitorRefreshBtn, meter kartları, pil/sistem kartları
9. `istatistikler` — dönem çipleri, yenile, geçmiş öğeleri
10. `ayarlar` — tema radio'ları, checkbox'lar, kaydet, çerez listesi

Ortak: sol menü nav linkleri (10), hash yönlendirme, hero butonları.

## 4. Canlı tur yöntemi

- `python3 -m http.server` ile `ui/` statik sunulur (Tauri dışında
  `invokeTauri` null döner → mock davranış izole gözlemlenir).
- Her ekran: JS `MacCare.switchView('ekran')` ile açılır; öğeler tek tek
  tıklanır; tıklama öncesi/sonrası DOM farkı (metin, class, disabled, sayaç)
  kaydedilir; konsol hataları not edilir.
- Sınıflama: görünür yanıt YOK + handler YOK → ÖLÜ; animasyon var + komut
  yok → MOCK; komut çağrısı + yanıt → ÇALIŞIYOR (Tauri'de doğrulanacak).

## 5. Çıktı formatı (BUTON-MATRIX.md)

| Ekran | Öğe (id) | Metin | Beklenen (agy) | Statik handler | Canlı yanıt | Durum | Fix notu |
|---|---|---|---|---|---|---|---|

Fix notu şablonları: `FE: invokeTauri('scan_browser') bağla`, `FE: onay
diyaloğu ekle`, `BE: komut yok — reddedildi (purge_ram)`, `HTML: öğe eksik`.

## 6. Sıra ve bağımlılıklar

1. Plan (bu belge) → 2. agy + Agent-1/2/3 **paralel** → 3. canlı tur
(Orkestratör, envanter hazır olunca) → 4. birleştirme + rapor →
5. FE oturumuna fix listesi teslimi (koordinasyon notuna eklenir) →
6. FE düzeltmelerinden sonra canlı tur tekrarı (kapı: ÖLÜ=0).

## 7. Güvenlik ve sınırlar

- Denetim yalnızca `ui/` statik kopya üzerinde; kurulu uygulamada silici
  eylem (clean/uninstall) **tetiklenmez** — backend çağrıları mock'ta null.
- `src/` ve `ui/` değişikliği yapılmaz; tek istisna bu plan ve audit
  çıktılarının `notes/audit/` altına yazılması.
