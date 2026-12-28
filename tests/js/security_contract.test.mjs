import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
const read=(s)=>readFileSync(new URL('../../'+s,import.meta.url),'utf8');
test('security view only attaches listeners and renders text nodes',()=>{
  const s=read('ui/views-security.js');
  assert.doesNotMatch(s,/innerHTML|outerHTML|insertAdjacentHTML|setInterval|fetch\(|XMLHttpRequest/);
  assert.match(s,/addEventListener\('click', inspect\)/);
  assert.match(s,/textContent/);
});
test('security view only exposes passive commands and a user-directed Finder reveal',()=>{
  const commands=[...read('ui/views-security.js').matchAll(/invokeTauriDetailed\('([^']+)'/g)].map(x=>x[1]);
  assert.deepEqual([...new Set(commands)].sort(),['cancel_security','inspect_security','open_in_finder']);
  assert.match(read('ui/index.html'),/views-security\.js/);
});
