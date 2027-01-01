// "Atıl Proje Derleme Klasörleri" kartı, gerçek arayüzde.
import test from 'node:test';
import assert from 'node:assert/strict';
import { openPage } from './support/page.mjs';

const project = (name, unknownEntries) => ({
  segments: [name, 'target'], displayPath: `${name}/target`, projectName: name, artifactKind: 'Rust target',
  safetyTier: 'review', safetyLabel: 'İncele', sizeBytes: 1000, fileCount: 3, inactiveDays: 47, unknownEntries,
});

async function scanned(items) {
  const page = openPage({
    commands: {
      pick_folder: () => ({ path: '/fake' }),
      scan_dev_projects: () => ({ stateId: 1, rootPath: '/fake', minimumAgeDays: 30, totalBytes: 1, issues: [], items }),
    },
  });
  await page.click('.nav-item[data-view="hizli-temizlik"]');
  await page.click('#devProjectsScanBtn');
  await page.until(() => page.visible('#devProjectsResults'));
  return { page, rows: page.$('#devProjectsList').children };
}

test('Cargo\'nun oluşturmadığı içerik satırda ve onay penceresinde adıyla yazılır', async () => {
  const { page, rows } = await scanned([
    project('temiz', []),
    project('arsivli', ['arşiv', 'notlar.txt']),
    project('kalabalik', ['a', 'b', 'c', 'd', 'e']),
  ]);
  assert.ok(rows.every((row) => !row.querySelector('input').checked), 'hiçbir klasör kendiliğinden seçilmez');
  assert.doesNotMatch(rows[0].textContent, /oluşturmadığı/);
  assert.match(rows[1].textContent, /Cargo'nun oluşturmadığı.*arşiv, notlar\.txt/s);
  assert.match(rows[2].textContent, /a, b, c ve 2 öğe daha/);

  await page.click('#devProjectsSelectAllBtn');
  await page.click('#devProjectsCleanBtn');
  await page.until(() => page.visible('#modalWarningBox'));
  const warning = page.$('#modalWarningBox').textContent;
  assert.match(warning, /arsivli\/target \(arşiv, notlar\.txt\)/);
  assert.match(warning, /kalabalik\/target \(a, b, c ve 2 öğe daha\)/);
  assert.doesNotMatch(warning, /temiz\/target/);
  assert.match(page.$('#confirmModal').getAttribute('aria-describedby'), /modalWarningBox/);
});

test('yalnız derleme çıktısı seçiliyken onay penceresinde uyarı yok', async () => {
  const { page } = await scanned([project('temiz', [])]);
  await page.click('#devProjectsSelectAllBtn');
  await page.click('#devProjectsCleanBtn');
  await page.until(() => page.visible('#confirmModal'));
  assert.ok(!page.visible('#modalWarningBox'));
});
