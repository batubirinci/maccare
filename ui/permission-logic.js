/**
 * MacCare izin penceresi (spec K9) — saf durum makinesi (DOM'suz, saatsiz).
 * Tarayıcıda `window.MacCarePermissionLogic`, Node'da `module.exports` olarak açılır;
 * `tests/js/permission_logic.test.mjs` bunu `node --test` ile çalıştırır.
 * Komut çağrısı (`invoke`), pencere (`request`), bekleme (`sleep`) ve saat (`now`)
 * dışarıdan verilir. CSP `script-src 'self'`: ayrı dosya, satır içi betik yok.
 */
(function (root, factory) {
  const api = factory();
  if (typeof module === 'object' && module && module.exports) module.exports = api;
  if (root) root.MacCarePermissionLogic = api;
})(typeof window !== 'undefined' ? window : null, function () {
  'use strict';

  const POLL_MS = 2000;
  const TIMEOUT_MS = 5 * 60 * 1000;
  // Rust sabitleriyle birebir (src/scanner/trash_probe.rs, src/tauri_commands/helper.rs);
  // tests/ui_contract.rs ikisini karşılaştırır.
  const TRASH_ACCESS_GUIDANCE = 'MacCare Çöp Sepeti\'ne erişemiyor. Sistem Ayarları → Gizlilik ve Güvenlik → Tam Disk Erişimi\'nden MacCare\'i açın ve yeniden deneyin.';
  const NEEDS_ADMIN_PREFIX = 'Yönetici izni gerekli:';
  // İzin türü hata metninden değil komuttan gelir. Çöp'e taşıma FDA istemez; yalnız Çöp'ü
  // OKUYAN iki komut ve yardımcıya giden sistem temizliği kapıdadır.
  const PERMISSION_GATE = { get_trash_size: 'fda', empty_trash: 'fda', clean_system_root: 'helper' };
  const GATE_PREFIX = { fda: TRASH_ACCESS_GUIDANCE, helper: NEEDS_ADMIN_PREFIX };

  /** Kapıdaki komutun arka uç hatası o kapının sabit önekiyle BAŞLIYORSA tür, yoksa null. */
  function permissionKindOf(command, res, messageOf) {
    const kind = PERMISSION_GATE[command];
    if (!kind || !res || res.ok || res.reason !== 'backend') return null;
    return String(messageOf(res.error)).startsWith(GATE_PREFIX[kind]) ? kind : null;
  }

  /**
   * Kullanıcının ZATEN onayladığı işlemi çağırır. İzin eksikse `request(kind, command)`
   * pencereyi açar; izin gelirse aynı komut aynı parametrelerle bir kez daha çağrılır.
   * Vazgeç → null (işlem iptal, hata metni yok).
   */
  async function invokeWithPermission(command, args, { invoke, request, messageOf }) {
    const res = await invoke(command, args);
    const kind = permissionKindOf(command, res, messageOf);
    if (!kind) return res;
    const granted = await request(kind, command);
    if (!granted) return null;
    return invoke(command, args);
  }

  /**
   * Yalnız durum komutunu yoklar (tarama/silme yok). İzin gelirse true; süre dolar ya da
   * `token.cancelled` olursa false — iptalden sonra gelen "verildi" yanıtı yok sayılır.
   */
  async function waitForPermission(statusCommand, granted, token, { invoke, sleep, now, pollMs = POLL_MS, timeoutMs = TIMEOUT_MS }) {
    const deadline = now() + timeoutMs;
    while (!token.cancelled && now() < deadline) {
      const res = await invoke(statusCommand);
      if (token.cancelled) return false;
      if (res && res.ok && granted(res.data)) return true;
      await sleep(pollMs);
    }
    return false;
  }

  return {
    POLL_MS,
    TIMEOUT_MS,
    TRASH_ACCESS_GUIDANCE,
    NEEDS_ADMIN_PREFIX,
    PERMISSION_GATE,
    permissionKindOf,
    invokeWithPermission,
    waitForPermission,
  };
});
