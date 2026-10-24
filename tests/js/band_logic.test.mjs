// Satır içi bant yerleşimi (ui/band-logic.js) — Node yerleşik test koşucusu.
import test from 'node:test';
import assert from 'node:assert/strict';
import { createRequire } from 'node:module';

const require = createRequire(import.meta.url);
const { firstVisible } = require('../../ui/band-logic.js');

/** `display:none` bir üst öğenin altındaki öğe `getClientRects()` boş döndürür. */
const element = (name, visible) => ({ name, getClientRects: () => (visible ? [{ width: 10 }] : []) });

test('hidden elements are skipped: the band must not mount inside a hidden section', () => {
  const hiddenIdleButton = element('idle-scan-button', false);
  const visibleCleanButton = element('clean-button', true);
  assert.equal(firstVisible([hiddenIdleButton, visibleCleanButton]), visibleCleanButton);
});

test('returns null when nothing is visible or the list is empty', () => {
  assert.equal(firstVisible([element('a', false), element('b', false)]), null);
  assert.equal(firstVisible([]), null);
});

test('ignores missing entries and accepts array-likes such as a NodeList', () => {
  const visible = element('visible', true);
  assert.equal(firstVisible([null, undefined, element('hidden', false), visible]), visible);
  const nodeList = { length: 2, 0: element('hidden', false), 1: visible };
  assert.equal(firstVisible(nodeList), visible);
});
