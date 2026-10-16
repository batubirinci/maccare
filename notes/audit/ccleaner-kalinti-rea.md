# CCleaner kalıntı (leftover) mantığı — REA analizi (2026-10-16)

Hedef: `/Applications/CCleaner.app/Contents/Frameworks/CleaningEngine.framework/Versions/A/CleaningEngine`
(CCleaner 2.11 build 194), arm64 dilimi `lipo -thin arm64` ile ayrıldı, SHA-256
`13bf0de1f67669f24488fdab80c53d2dda1efce0b40dabdad01dd5aade9e753f`.
Araç: REA 6.5.0 + Ghidra 12.1.4 (statik analiz; uygulama çalıştırılmadı).

## Kanıt kimlikleri

| Kanıt | İçerik |
|---|---|
| `ev_f7fb00419b125fbf…` | binary_overview: 7669 fonksiyon, 35.370 dize |
| `ev_65208115520b5947…` | inspect_macho: 1757 export (Uninstaller, AppManagerConfiguration) |
| `ev_ab202a3db5e11907…` | fonksiyon araması: CommonAppScout, PkgutilDataProvider, FolderProvider |
| `ev_b8a9d92952a71752…` | decompile: FolderProvider.folderPath, CommonAppScout.getFullInfo, getPrivateLoginItems |
| `ev_edec1fb1f52915ba…` | dize araması: konumlar, `.savedState`, `.binarycookies`, pkgutil komutları |
| `ev_059e143e449fcbf2…` | decompile: LaunchServicesManager (launchd plist ve oturum açma öğeleri) |
| `ev_dc48d1924fdee7f1…` | decompile: AuxiliaryFilesProvider (eşleştirici çekirdeği) |
| `ev_b188034a1d166a97…` | decompile: AuxiliaryFilesType.suffixes / searchInVendorDirs, Application.name |

## Gözlemler (doğrudan koddan)

1. **Akış** (`CommonAppScout.getFullInfo` @0x54b9c): sırayla
   `AuxiliaryFilesProvider.discoverFiles` → `LaunchServicesManager.discoverServices` →
   `PkgutilDataProvider.discoverPackages` → `KextManager.discoverKexts`; ardından
   `getPrivateLoginItems` ve `findAuxiliaryFiles(app)`. Tarayıcı türü ne olursa olsun
   `Uninstaller.createScout` her zaman `CommonAppScout` üretir (@0x7a78c).
2. **Konum tablosu** (`FolderProvider.folderPath(of: AuxiliaryFilesType)` @0x9f9d8):
   0 `Library/Application Support`, 1 `Library/Caches`, 2 `Library/Logs`,
   3 `Library/Preferences`, 4 `Library/Containers`, 5 `Library/Saved Application State`,
   6 `Library/Application Scripts`, 7 `Library/Cookies`, 8 `Library/PrivilegedHelperTools`,
   9 `Users/Shared`, 10 `Library/Extensions`, 11 `Library/Services`.
   `Group Containers`, `HTTPStorages`, `WebKit` bu tabloda **yok**.
3. **Kökler** (`findAuxiliaryFiles(for:for:)` @0xb8274, `UserFolderProvider`): her tür,
   sistem köküne (`/` + yol → `/Library/...`), geçerli kullanıcıya ve
   `UserProvider.users` içindeki **tüm kullanıcıların** ev dizinlerine uygulanır.
4. **Tanımlayıcı kümesi** (kapanış @0xb9420): `{mainBundleId} ∪ auxiliaryBundleIds`.
   `auxiliaryBundleIds`, `getPrivateLoginItems` (@0x59740) tarafından uygulama paketindeki
   `Contents/Library/LoginItems/*` yardımcılarının `bundleIdentifier` değerlerinden doldurulur.
5. **Eşleşme**: her son ek için `kimlik + sonek` → `lowercased()` → klasör içeriğinin
   küçük harfli kopyasıyla (`StringLowercaseCache`) **küme kesişimi** (`Set._intersection`,
   `==`). Önek ya da içerme yok; tam ve büyük-küçük harfe duyarsız.
6. **Son ekler** (`AuxiliaryFilesType.suffixes` @0x4fbf0): Preferences → `["", ".plist"]`;
   Saved State ve Cookies → statik liste (`.savedState`, `.binarycookies`); diğerleri `nil`
   (yalnız çıplak kimlik).
7. **Üretici alt klasörü** (`searchInVendorDirs` @0x4fbcc, maske `0x203`): yalnız
   Application Support, Caches ve `Users/Shared`. `findAppInVendorSubfolder` (@0xb9cd0),
   klasördeki her girdi için `<girdi>/<Application.name>` yolunun var olup olmadığına bakar.
   Bu, adla yapılan **tek** eşleşmedir; üst düzeyde ad eşleşmesi yoktur.
8. **Diğer kaynaklar**:
   - `PrivilegedHelperTools`: `privilegedHelpersToolsIds` ile.
   - `/private/var/folders/...`: `mapPrivateVarFolders` ve `findAuxiliaryFilesInPrivateVarFolders`.
   - pkgutil makbuzları: `pkgutil --pkgs-plist`, `--pkg-info-plist`, `--files`.
   - Kext'ler.
   - launchd hizmetleri: plist `PropertyListDecoder` ile `LaunchdPlist`'e çözülür; uygulamayla ilişki
     `binaryLocation` ve plist `bundleIdentifier` ile kurulur, `servicesByURL` yol öneki
     (`hasPrefix`) kullanır.
   - Oturum açma öğeleri: `LSSharedFileList`.
9. **Apple koruması**: Uygulama listesi düzeyinde
   `AppManagerConfiguration.excludeProtectedAppleApps` ve `excludedBundleIds` alanları var.
   Ayrıca `com.apple.rootless` dizesi SIP korumalı öğe denetimine işaret ediyor.
   `getFullInfoFromConfig` → `UninstallerApplicationDefinition.contains` uygulamaya özel kural
   tanımlarını okur; paketteki `uninstaller.json` boş (`{}`).

## Çıkarımlar (doğrudan gözlenmedi)

- Saved State/Cookies statik son ek listelerinin boş dize (`""`) içerip içermediği okunmadı.
- `getFullInfo` içindeki eşitlik → `hasPrefix` → `contains` zinciri büyük olasılıkla pkgutil
  makbuz yollarını uygulama yoluna bağlar; karşılaştırılan alanların adları kesinleşmedi.
- Sistem kökleri ve diğer kullanıcılar için silme `PrivilegedItemEraser` (yetkili yardımcı)
  üzerinden yapılıyor gibi görünüyor (`CommonAppScout.uninstall` çağrıları).

## MacCare `src/scanner/leftovers.rs` ile karşılaştırma

| Konu | CCleaner | MacCare | Öneri |
|---|---|---|---|
| Eşleşme biçimi | Tam, harfe duyarsız | Aynı | Değişiklik yok |
| Yardımcı uygulama kimlikleri | `Contents/Library/LoginItems/*` kimlikleri eklenir | Yok | **Ekle** (salt-okunur, seçili `.app` içinden) |
| Ad eşleşmesi | Yalnız `<üretici>/<ad>` (AppSupport, Caches, Users/Shared) | Üst düzey `<ad>` (AppSupport, Logs), ≥4 karakter + engelleme listesi | MacCare daha geniş (Electron uygulamalarını yakalar). Logs'ta ad eşleşmesini kaldırmayı ya da üretici alt klasörü kuralını eklemeyi değerlendir |
| Preferences | `<bid>` ve `<bid>.plist` | Yalnız `<bid>.plist` | Yeterli |
| Group Containers / HTTPStorages / WebKit | Yok | Var | MacCare daha kapsamlı; koru |
| LaunchAgents | plist içeriği: Program yolu uygulamanın içinde mi + bundleIdentifier | Dosya adı öneki `<bid>.*.plist` | **Program/ProgramArguments[0] uygulama yolunun içindeyse** eşleştirmeyi ekle (`startup.rs` plist ayrıştırıcısı hazır) |
| Kökler | `/Library`, tüm kullanıcılar, `/private/var/folders`, pkg makbuzları, kext | Yalnız geçerli kullanıcının `~/Library` | Root/çoklu kullanıcı kapsam dışı (AGENTS.md). `DARWIN_USER_CACHE_DIR`/`TEMP` altında `<bid>` eklemek ev dışı olduğundan kural değişikliği ister |
| Apple | Liste düzeyinde koruma + SIP | `com.apple*` kimlik ve girdi reddi | MacCare daha katı; koru |
