// Her temizlik akışını gerçek arayüzde baştan sona yürütür ve arka uca GERÇEKTEN giden biçimi denetler.
// Kaynak metni aranmaz: biçimi yok sayan bir arayüz bu testi geçemez (son test bunu da sınar).
import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync, readdirSync } from 'node:fs';
import { openPage } from './support/page.mjs';

const PERMANENT = ['Delete', 'SecureDelete'];
const ALL = ['Trash', ...PERMANENT];

const MODAL = { dialog: '#confirmModal', menu: '#modalDisposal', confirm: '#modalConfirmBtn' };
const APP = { name: 'Notlar Lite', path: '/Users/ornek/Applications/Notlar Lite.app' };
const LEFTOVER = { index: 0, category: 'Tercihler', path: '~/Library/Preferences/com.ornek.notlar.plist', sizeBytes: 10 };
const done = () => ({ movedCount: 1, failedCount: 0, freedBytes: 1, issues: [], notes: [] });

/** `steps`: kullanıcının sırayla tıkladıkları; sonuncusu onay penceresini açar. */
const FLOWS = {
  'Genel Bakış': { view: 'genel-bakis', steps: ['#quickScanBtn', '#cleanBtn'], sends: ['perform_quick_clean'] },
  'Hızlı Temizlik': { view: 'hizli-temizlik', steps: ['#qcScanBtn', '#qcCleanBtn'], sends: ['perform_quick_clean'] },
  'Atıl projeler': {
    view: 'hizli-temizlik',
    prepare: (page) => { page.stub.options.pickedFolder = { path: '/Users/demo/Projeler' }; },
    steps: ['#devProjectsScanBtn', '#devProjectsSelectAllBtn', '#devProjectsCleanBtn'],
    sends: ['clean_dev_projects'],
  },
  'Sistem konumu': {
    view: 'hizli-temizlik',
    prepare: (page) => page.stub.setHelper({ registration: 'enabled', reachable: true }),
    steps: ['#qcScanBtn', '#systemRootsScanBtn', '[data-system-root-index="0"]'],
    sends: ['clean_system_root'],
    modes: PERMANENT,
  },
  'Çöp Sepeti': {
    view: 'hizli-temizlik',
    prepare: (page) => page.stub.setFullDiskAccess(true),
    steps: ['#trashEmptyBtn'],
    sends: ['empty_trash'],
    modes: PERMANENT,
    sentMode: ({ secure }) => (secure ? 'SecureDelete' : 'Delete'),
  },
  Tarayıcı: { view: 'tarayici-temizligi', steps: ['#browserScanBtn', '#browserCleanBtn'], sends: ['clean_browser'] },
  'Çift dosyalar': { view: 'cift-dosyalar', steps: ['#dupScanBtn', '#dupCleanBtn'], sends: ['clean_duplicates'] },
  Fotoğraflar: {
    view: 'fotograflar',
    steps: ['#photosScanBtn', '#photosSelectAllBtn', '#photosCleanBtn'],
    sends: ['clean_photos'],
  },
  'Disk Haritası': {
    view: 'disk-haritasi',
    steps: ['#dmScanBtn', '#dmList input[data-select]:not([disabled])', '#dmTrashBtn'],
    sends: ['trash_disk_map_items'],
  },
  'Uygulama ve kalıntıları': {
    view: 'uygulamalar',
    steps: ['#appsScanBtn', `.app-uninstall-btn[data-path="${APP.path}"]`],
    sends: ['uninstall_apps', 'clean_app_leftovers'],
    dialog: { dialog: '#appLeftoverModal', menu: '#appLeftoverDisposal', confirm: '#appLeftoverConfirm' },
  },
};

/** Taslak, uygulama kaldırma komutlarını bilerek taklit etmez; burada yalnız bu akış için verilir. */
const commands = {
  scan_app_leftovers: () => ({ stateId: 1, items: [LEFTOVER], totalBytes: 10, issues: [] }),
  uninstall_apps: done,
  clean_app_leftovers: done,
};

/** Akışı `mode` seçerek yürütür; temizlik komutlarıyla gerçekten giden biçimleri sırayla döndürür. */
async function sentModes({ view, prepare, steps, sends, dialog = MODAL, sentMode = ({ mode }) => mode }, mode, rewrite) {
  const page = openPage({ commands, rewrite });
  const sent = () => page.calls.filter(({ command }) => sends.includes(command));
  prepare?.(page);
  await page.click(`.nav-item[data-view="${view}"]`);
  for (const step of steps) await page.click(step);
  await page.until(() => page.visible(dialog.dialog), `${dialog.dialog} açılır`);
  page.choose(dialog.menu, mode);
  assert.deepEqual(sent(), [], 'onaydan önce temizlik komutu gitmez');
  await page.click(dialog.confirm);
  await page.until(() => sent().length >= sends.length, `${sends} gönderilir`);
  assert.deepEqual(sent().map(({ command }) => command), sends);
  return sent().map(({ args }) => sentMode(args));
}

for (const [name, flow] of Object.entries(FLOWS)) {
  test(`${name}: onay penceresinde seçilen biçim gönderilir`, async () => {
    for (const mode of flow.modes ?? ALL) {
      assert.deepEqual(await sentModes(flow, mode), flow.sends.map(() => mode));
    }
  });
}

test('biçim alan her arka uç komutunun bir akışı var', () => {
  const folder = new URL('../../src/tauri_commands/', import.meta.url);
  const withMode = readdirSync(folder, { recursive: true })
    .filter((file) => file.endsWith('.rs'))
    .flatMap((file) => [...readFileSync(new URL(file, folder), 'utf8')
      .matchAll(/#\[tauri::command[^\]]*\]\s*pub (?:async )?fn (\w+)\(([^)]*)\)/g)])
    .filter(([, , parameters]) => parameters.includes('DisposalMode'))
    .map(([, command]) => command);
  const covered = new Set(Object.values(FLOWS).flatMap(({ sends }) => sends));
  assert.deepEqual([...covered].sort(), [...withMode, 'empty_trash'].sort());
});

// Eski test yalnız kaynakta metin arıyordu ve bu değişiklikle bile geçiyordu.
test('hep "Delete" gönderen bir arayüz yakalanır', async () => {
  const broken = (source) => source
    .replaceAll('const mode = confirmed;', "const mode = 'Delete';")
    .replaceAll('const { mode } = confirmed;', "const mode = 'Delete';");
  for (const [name, flow] of Object.entries(FLOWS)) {
    assert.deepEqual(await sentModes(flow, 'SecureDelete', broken), flow.sends.map(() => 'Delete'), name);
  }
});
