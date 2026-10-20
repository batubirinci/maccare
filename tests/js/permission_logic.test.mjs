// İzin penceresi durum makinesi (ui/permission-logic.js, spec K9) — Node yerleşik test koşucusu.
import test from 'node:test';
import assert from 'node:assert/strict';
import { createRequire } from 'node:module';

const require = createRequire(import.meta.url);
const {
  PERMISSION_GATE, TRASH_ACCESS_GUIDANCE, NEEDS_ADMIN_PREFIX,
  permissionKindOf, invokeWithPermission, waitForPermission,
} = require('../../ui/permission-logic.js');

const messageOf = (error) => String(error);
const fail = (message) => ({ ok: false, reason: 'backend', error: message, data: null });
const ok = (data) => ({ ok: true, reason: 'ok', error: null, data });

/** Sırayla yanıt veren sahte invoke; her çağrıyı `{ command, args }` olarak kaydeder. */
function fakeInvoke(replies) {
  const calls = [];
  const invoke = async (command, args) => {
    calls.push({ command, args });
    const reply = replies.shift();
    return typeof reply === 'function' ? reply() : reply;
  };
  return { invoke, calls };
}

test('izin kapısı komuttan gelir; önek tam sabit', () => {
  assert.deepEqual(PERMISSION_GATE, { get_trash_size: 'fda', empty_trash: 'fda', clean_system_root: 'helper' });
  assert.equal(permissionKindOf('empty_trash', fail(TRASH_ACCESS_GUIDANCE), messageOf), 'fda');
  assert.equal(permissionKindOf('clean_system_root', fail(`${NEEDS_ADMIN_PREFIX} yardımcı yok`), messageOf), 'helper');
  // Kapı dışı komut ya da önek ortasında geçen metin pencere açmaz.
  assert.equal(permissionKindOf('perform_quick_clean', fail(TRASH_ACCESS_GUIDANCE), messageOf), null);
  assert.equal(permissionKindOf('empty_trash', fail(`a.txt: ${TRASH_ACCESS_GUIDANCE}`), messageOf), null);
  assert.equal(permissionKindOf('clean_system_root', fail(`Tam Disk Erişimi ${NEEDS_ADMIN_PREFIX}`), messageOf), null);
  assert.equal(permissionKindOf('empty_trash', ok({}), messageOf), null);
  assert.equal(permissionKindOf('empty_trash', { ok: false, reason: 'no-ipc', error: null }, messageOf), null);
});

test('(1) izin dışı hatada tek çağrı, pencere açılmaz', async () => {
  const { invoke, calls } = fakeInvoke([fail('disk dolu')]);
  let asked = 0;
  const res = await invokeWithPermission('empty_trash', { secure: true }, { invoke, request: async () => { asked += 1; return true; }, messageOf });
  assert.equal(res.ok, false);
  assert.equal(calls.length, 1);
  assert.equal(asked, 0);
});

test('(2) izin gelince tam iki çağrı, aynı parametreler', async () => {
  const { invoke, calls } = fakeInvoke([fail(TRASH_ACCESS_GUIDANCE), ok({ removedCount: 2 })]);
  const args = { secure: true };
  const requests = [];
  const res = await invokeWithPermission('empty_trash', args, {
    invoke, request: async (kind, command) => { requests.push([kind, command]); return true; }, messageOf,
  });
  assert.equal(res.ok, true);
  assert.deepEqual(calls.map((call) => call.command), ['empty_trash', 'empty_trash']);
  assert.equal(calls[0].args, args);
  assert.equal(calls[1].args, args);
  assert.deepEqual(requests, [['fda', 'empty_trash']]);
});

test('(3) Vazgeç → null ve tek çağrı', async () => {
  const { invoke, calls } = fakeInvoke([fail(`${NEEDS_ADMIN_PREFIX} yok`)]);
  const res = await invokeWithPermission('clean_system_root', { items: [] }, { invoke, request: async () => false, messageOf });
  assert.equal(res, null);
  assert.equal(calls.length, 1);
});

test('(4) iptalden sonra durum "verildi" dönse bile ek çağrı yok', async () => {
  const token = { cancelled: false };
  const { invoke, calls } = fakeInvoke([() => { token.cancelled = true; return ok({ granted: true }); }]);
  const granted = await waitForPermission('check_full_disk_access', (data) => !!data?.granted, token, {
    invoke, sleep: async () => {}, now: () => 0,
  });
  assert.equal(granted, false);
  assert.equal(calls.length, 1);
  // Pencere false dönerse sürdürülecek işlem de çağrılmaz.
  const op = fakeInvoke([fail(TRASH_ACCESS_GUIDANCE), ok({})]);
  assert.equal(await invokeWithPermission('get_trash_size', undefined, { invoke: op.invoke, request: async () => granted, messageOf }), null);
  assert.equal(op.calls.length, 1);
});

test('(5) sahte saatte süre dolunca false', async () => {
  let clock = 0;
  const sleeps = [];
  const { invoke, calls } = fakeInvoke(Array.from({ length: 10 }, () => ok({ granted: false })));
  const granted = await waitForPermission('check_full_disk_access', (data) => !!data?.granted, { cancelled: false }, {
    invoke, sleep: async (ms) => { sleeps.push(ms); clock += ms; }, now: () => clock, pollMs: 2000, timeoutMs: 6000,
  });
  assert.equal(granted, false);
  assert.equal(calls.length, 3, '0, 2, 4 sn: üç yoklama');
  assert.deepEqual(sleeps, [2000, 2000, 2000]);
});

test('(6) yoklama yalnız durum komutunu çağırır; izin gelince durur', async () => {
  const { invoke, calls } = fakeInvoke([ok({ registration: 'notRegistered' }), ok({ registration: 'enabled', reachable: true })]);
  const granted = await waitForPermission('helper_status', (data) => data?.registration === 'enabled' && !!data?.reachable, { cancelled: false }, {
    invoke, sleep: async () => {}, now: () => 0,
  });
  assert.equal(granted, true);
  assert.deepEqual(calls, [{ command: 'helper_status', args: undefined }, { command: 'helper_status', args: undefined }]);
});
