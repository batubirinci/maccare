// Başlangıç ekranı adlandırma mantığı (ui/startup-logic.js) — Node yerleşik test koşucusu.
// P14-E19: etiketten ürettiğimiz ad uydurma görünmez; satırın ikinci satırında gerçek etiket zaten durur.
import test from 'node:test';
import assert from 'node:assert/strict';
import { createRequire } from 'node:module';

const require = createRequire(import.meta.url);
const { friendlyStartupName } = require('../../ui/startup-logic.js');

test('satıcı kesimi atılır, uygulama adı kalır', () => {
  assert.equal(friendlyStartupName('com.googlecode.iterm2.helper'), 'Iterm2');
  assert.equal(friendlyStartupName('com.google.keystone.agent'), 'Keystone');
  assert.equal(friendlyStartupName('org.mozilla.firefox.updater'), 'Firefox Updater');
});

test('bitişik büyük harfli ad sözcüklere ayrılır', () => {
  assert.equal(friendlyStartupName('com.adobe.AdobeCreativeCloud'), 'Adobe Creative Cloud');
});

test('tek anlamlı kesim varsa o kullanılır, hiçbiri yoksa etiketin kendisi', () => {
  assert.equal(friendlyStartupName('com.docker.vmnetd'), 'Vmnetd');
  assert.equal(friendlyStartupName('com.agent'), 'com.agent');
  assert.equal(friendlyStartupName(''), '');
  assert.equal(friendlyStartupName(undefined), '');
});
