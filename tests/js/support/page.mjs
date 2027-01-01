/**
 * Gerçek `ui/index.html` ve gerçek `ui/*.js` dosyalarını Node içinde açar; arka uç, önizleme taslağıdır
 * (`tools/ui-preview-stub.js`). Saat sahtedir: testler beklemez. Yerleşim ve çizim yoktur, yalnız
 * ekran akışlarının kullandığı DOM vardır; tanınmayan bir seçici sessiz kalmaz, hata fırlatır.
 */
import { readFileSync } from 'node:fs';
import vm from 'node:vm';

const ROOT = new URL('../../../', import.meta.url);
const read = (path) => readFileSync(new URL(path, ROOT), 'utf8');

/* ---- seçiciler ---- */

const SIMPLE = /^(?:(\*|[\w-]+)|#((?:\\.|[\w-])+)|\.((?:\\.|[\w-])+)|\[([\w-]+)(?:(=)(?:"((?:\\.|[^"])*)"|'((?:\\.|[^'])*)'|([^\]"']*)))?\]|:([\w-]+)(?:\(((?:[^()]|\([^()]*\))*)\))?)/;
const plain = (text) => text.replace(/\\(.)/g, '$1');
const PSEUDO = {
  not: (el, inner, scope) => !matches(el, inner, scope),
  has: (el, inner) => descendants(el).some((child) => matches(child, inner, el)),
  scope: (el, _, scope) => el === scope,
  checked: (el) => el.checked || (el.localName === 'option' && el.parentNode.value === el.value),
  'first-of-type': (el) => el.parentNode.children.find((other) => other.localName === el.localName) === el,
  'last-child': (el) => el.parentNode.children.at(-1) === el,
};

function parseSelector(text) {
  const list = [[]];
  let rest = text.trim();
  let combinator = ' ';
  while (rest) {
    const tests = [];
    for (let part = SIMPLE.exec(rest); part; part = SIMPLE.exec(rest)) {
      const [all, tag, id, name, attribute, equals, v1, v2, v3, pseudo, inner] = part;
      if (pseudo && !PSEUDO[pseudo]) throw new Error(`desteklenmeyen seçici: ${text}`);
      if (tag && tag !== '*') tests.push((el) => el.localName === tag.toLowerCase());
      if (id) tests.push((el) => el.id === plain(id));
      if (name) tests.push((el) => el.classList.contains(plain(name)));
      if (attribute) tests.push((el) => (equals ? el.getAttribute(attribute) === plain(v1 ?? v2 ?? v3) : el.hasAttribute(attribute)));
      if (pseudo) tests.push((el, scope) => PSEUDO[pseudo](el, inner, scope));
      rest = rest.slice(all.length);
      if (!rest || /^[\s>,]/.test(rest)) break;
    }
    const gap = /^\s*([>,]?)\s*/.exec(rest);
    if (!tests.length || (rest && !gap[0])) throw new Error(`desteklenmeyen seçici: ${text}`);
    list.at(-1).push({ combinator, test: (el, scope) => tests.every((check) => check(el, scope)) });
    combinator = gap[1] === '>' ? '>' : ' ';
    if (gap[1] === ',') list.push([]);
    rest = rest.slice(gap[0].length);
  }
  return list;
}

const selectors = new Map();
function matches(el, text, scope = el) {
  if (!selectors.has(text)) selectors.set(text, parseSelector(text));
  const step = (node, parts, at) => {
    if (!(node instanceof Element) || !parts[at].test(node, scope)) return false;
    if (at === 0) return true;
    if (parts[at].combinator === '>') return step(node.parentNode, parts, at - 1);
    for (let up = node.parentNode; up; up = up.parentNode) if (step(up, parts, at - 1)) return true;
    return false;
  };
  return selectors.get(text).some((parts) => step(el, parts, parts.length - 1));
}

function descendants(node, found = []) {
  for (const child of node.childNodes) {
    if (child instanceof Element) { found.push(child); descendants(child, found); }
  }
  return found;
}

/* ---- HTML ---- */

const VOID = new Set(['area', 'base', 'br', 'col', 'hr', 'img', 'input', 'link', 'meta', 'source', 'wbr']);
const ENTITIES = { amp: '&', lt: '<', gt: '>', quot: '"', apos: "'", nbsp: '\u00a0' };
const decode = (text) => text.replace(/&(?:#(\d+)|#x([\da-f]+)|(\w+));/gi, (all, dec, hex, name) => (
  dec ? String.fromCodePoint(Number(dec)) : hex ? String.fromCodePoint(parseInt(hex, 16)) : ENTITIES[name] ?? all));
const encode = (text) => text.replace(/[&<>"]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' })[c]);

function parseHtml(html, owner) {
  const top = new Parent(owner);
  const TOKEN = /<!--[\s\S]*?-->|<!doctype[^>]*>|<\/([\w-]+)\s*>|<([\w-]+)((?:[^>"']|"[^"]*"|'[^']*')*)>|[^<]+|</gi;
  let open = top;
  html = html.replace(/\r\n?/g, '\n'); // HTML belirtimi: satır sonları okunurken birleştirilir.
  for (let token = TOKEN.exec(html); token; token = TOKEN.exec(html)) {
    const [all, closing, tag, attributes] = token;
    if (closing) {
      if (open.localName !== closing.toLowerCase()) throw new Error(`kapanmayan etiket: <${open.localName}> … </${closing}>`);
      open = open.parentNode;
    } else if (tag) {
      const el = new Element(tag.toLowerCase(), owner);
      for (const [, name, , quoted, single, bare] of attributes.matchAll(/([^\s=/"']+)(\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s"']+)))?/g)) {
        el.attributes.set(name.toLowerCase(), decode(quoted ?? single ?? bare ?? ''));
      }
      open.append(el);
      if (el.localName === 'script' || el.localName === 'style') {
        const end = html.indexOf(`</${tag}>`, TOKEN.lastIndex);
        el.append(html.slice(TOKEN.lastIndex, end));
        TOKEN.lastIndex = end + tag.length + 3;
      } else if (!VOID.has(el.localName) && !attributes.endsWith('/')) open = el;
    } else if (!all.startsWith('<!')) open.append(decode(all));
  }
  return top.childNodes;
}

const serialize = (node) => (node instanceof Element
  ? `<${node.localName}${[...node.attributes].map(([name, value]) => ` ${name}="${encode(value)}"`).join('')}>${
    VOID.has(node.localName) ? '' : `${node.innerHTML}</${node.localName}>`}`
  : encode(node.data));

/* ---- olaylar ve ağaç ---- */

class PageEvent {
  constructor(type, init = {}) {
    Object.assign(this, { bubbles: false, detail: null, key: '', defaultPrevented: false }, init, { type });
  }
  preventDefault() { this.defaultPrevented = true; }
  stopPropagation() { this.stopped = true; }
}

class Target {
  listeners = [];
  addEventListener(type, run, options = {}) {
    const { capture = options === true, once = false, signal } = options;
    this.listeners.push({ type, run, capture, once });
    signal?.addEventListener('abort', () => this.removeEventListener(type, run));
  }
  removeEventListener(type, run) {
    this.listeners = this.listeners.filter((item) => item.type !== type || item.run !== run);
  }
  dispatchEvent(event) {
    const path = [];
    for (let node = this; node; node = node.parentNode ?? node.defaultView) path.push(node);
    event.target = this;
    const visit = (node, capture) => {
      event.currentTarget = node;
      if (!capture) node[`on${event.type}`]?.(event);
      for (const item of [...node.listeners]) {
        if (item.type !== event.type || item.capture !== capture) continue;
        if (item.once) node.removeEventListener(item.type, item.run);
        item.run.call(node, event);
      }
    };
    for (const node of [...path].reverse()) if (!event.stopped) visit(node, true);
    for (const node of event.bubbles ? path : [this]) if (!event.stopped) visit(node, false);
    return !event.defaultPrevented;
  }
}

class Parent extends Target {
  parentNode = null;
  childNodes = [];
  constructor(owner) { super(); this.ownerDocument = owner; }
  get children() { return this.childNodes.filter((node) => node instanceof Element); }
  get parentElement() { return this.parentNode instanceof Element ? this.parentNode : null; }
  get nextSibling() { return this.parentNode?.childNodes[this.parentNode.childNodes.indexOf(this) + 1] ?? null; }
  get isConnected() { return this.ownerDocument.contains(this); }
  get textContent() { return this.childNodes.map((node) => node.data ?? node.textContent).join(''); }
  set textContent(text) { this.replaceChildren(...(String(text ?? '') ? [String(text)] : [])); }
  get innerHTML() { return this.childNodes.map(serialize).join(''); }
  set innerHTML(html) { this.replaceChildren(...parseHtml(String(html), this.ownerDocument)); }
  contains(node) {
    for (let up = node; up; up = up.parentNode) if (up === this) return true;
    return false;
  }
  insertBefore(node, before) {
    const fresh = node instanceof Parent && !(node instanceof Element) ? [...node.childNodes] : [node];
    for (const child of fresh) child.parentNode?.removeChild(child);
    const at = before ? this.childNodes.indexOf(before) : this.childNodes.length;
    this.childNodes.splice(at, 0, ...fresh);
    for (const child of fresh) child.parentNode = this;
    return node;
  }
  appendChild(node) { return this.insertBefore(node, null); }
  append(...nodes) {
    for (const node of nodes) this.appendChild(typeof node === 'object' ? node : { data: String(node), parentNode: null });
  }
  removeChild(node) { this.childNodes.splice(this.childNodes.indexOf(node), 1); node.parentNode = null; return node; }
  replaceChildren(...nodes) { for (const child of [...this.childNodes]) this.removeChild(child); this.append(...nodes); }
  querySelectorAll(text) { return descendants(this).filter((el) => matches(el, text, this)); }
  querySelector(text) { return this.querySelectorAll(text)[0] ?? null; }
}

const kebab = (name) => name.replace(/[A-Z]/g, (letter) => `-${letter.toLowerCase()}`);

class Element extends Parent {
  attributes = new Map();
  style = {
    setProperty(name, value) { this[name] = value; },
    removeProperty(name) { delete this[name]; },
  };
  constructor(name, owner) { super(owner); this.localName = name; }
  get tagName() { return this.localName.toUpperCase(); }
  getAttribute(name) { return this.attributes.get(name.toLowerCase()) ?? null; }
  setAttribute(name, value) { this.attributes.set(name.toLowerCase(), String(value)); }
  hasAttribute(name) { return this.attributes.has(name.toLowerCase()); }
  removeAttribute(name) { this.attributes.delete(name.toLowerCase()); }
  get classList() {
    const names = () => this.className.split(/\s+/).filter(Boolean);
    const write = (list) => { this.className = [...new Set(list)].join(' '); };
    return {
      contains: (name) => names().includes(name),
      add: (...added) => write([...names(), ...added]),
      remove: (...removed) => write(names().filter((name) => !removed.includes(name))),
      toggle: (name, on = !names().includes(name)) => {
        write(on ? [...names(), name] : names().filter((other) => other !== name));
        return on;
      },
    };
  }
  get dataset() {
    return new Proxy({}, {
      get: (_, name) => (typeof name === 'string' ? this.getAttribute(`data-${kebab(name)}`) ?? undefined : undefined),
      set: (_, name, value) => { this.setAttribute(`data-${kebab(name)}`, value); return true; },
      deleteProperty: (_, name) => { this.removeAttribute(`data-${kebab(name)}`); return true; },
    });
  }
  get options() { return this.querySelectorAll('option'); }
  get value() {
    if (this.localName === 'select') {
      const { options } = this;
      return (options.find((o) => o.value === this.typed) ?? options.find((o) => o.hasAttribute('selected')) ?? options[0])?.value ?? '';
    }
    return this.typed ?? this.getAttribute('value') ?? (this.localName === 'option' ? this.textContent : '');
  }
  set value(text) { this.typed = String(text); }
  get checked() { return this.ticked ?? this.hasAttribute('checked'); }
  set checked(on) { this.ticked = !!on; }
  closest(text) { for (let up = this; up instanceof Element; up = up.parentNode) if (matches(up, text)) return up; return null; }
  matches(text) { return matches(this, text); }
  remove() { this.parentNode?.removeChild(this); }
  insertAdjacentElement(where, node) {
    if (where === 'beforeend') this.append(node);
    else if (where === 'afterend') this.parentNode.insertBefore(node, this.nextSibling);
    else throw new Error(`desteklenmeyen yer: ${where}`);
  }
  insertAdjacentHTML(where, html) {
    const holder = new Parent(this.ownerDocument);
    holder.innerHTML = html;
    this.insertAdjacentElement(where, holder);
  }
  focus() { this.ownerDocument.activeElement = this; }
  /** Kullanıcı tıklaması: kapalı düğme yanıt vermez, kutu önce değişir, etiket kutusuna iletir. */
  click() {
    if (this.disabled || this.closest('[inert]')) return;
    const box = this.localName === 'input' && this.type === 'checkbox';
    if (box) {
      this.checked = !this.checked;
      this.indeterminate = false;
    }
    const allowed = this.dispatchEvent(new PageEvent('click', { bubbles: true, detail: 1 }));
    if (box && !allowed) this.checked = !this.checked;
    else if (box) this.change();
    const label = !box && allowed && !this.closest('button, a, input') && this.closest('label');
    if (label) (label.querySelector('input') ?? this.ownerDocument.getElementById(label.getAttribute('for')))?.click();
  }
  change() { for (const type of ['input', 'change']) this.dispatchEvent(new PageEvent(type, { bubbles: true })); }
  getBoundingClientRect() { return { x: 0, y: 0, left: 0, top: 0, right: 800, bottom: 600, width: 800, height: 600 }; }
  getClientRects() { return this.closest('[hidden], .hidden') ? [] : [this.getBoundingClientRect()]; }
  getAnimations() { return []; }
  animate() { return { finished: Promise.resolve(), cancel() {} }; }
  scrollIntoView() {}
  scrollTo() {}
}
for (const name of ['clientWidth', 'offsetWidth']) Object.defineProperty(Element.prototype, name, { value: 800 });
for (const name of ['clientHeight', 'offsetHeight']) Object.defineProperty(Element.prototype, name, { value: 600 });
const reflect = (property, attribute, get, set) => Object.defineProperty(Element.prototype, property, {
  get() { return get(this, attribute); }, set(value) { set(this, attribute, value); },
});
for (const [property, attribute] of Object.entries({ id: 'id', className: 'class', title: 'title', type: 'type', src: 'src', href: 'href', alt: 'alt', min: 'min', max: 'max', tabIndex: 'tabindex' })) {
  reflect(property, attribute, (el, name) => el.getAttribute(name) ?? '', (el, name, value) => el.setAttribute(name, value));
}
for (const name of ['hidden', 'disabled', 'open']) {
  reflect(name, name, (el) => el.hasAttribute(name), (el, _, on) => (on ? el.setAttribute(name, '') : el.removeAttribute(name)));
}

/* ---- sayfa ---- */

const scripts = new Map();
function run(context, file, source) {
  const key = `${file}\n${source}`;
  if (!scripts.has(key)) scripts.set(key, new vm.Script(source, { filename: file }));
  scripts.get(key).runInContext(context);
}

/**
 * Uygulamayı açar. `commands`: taslakta olmayan sahte komutlar. `rewrite(source, file)`: bir arayüz
 * dosyasını çalıştırmadan önce değiştirir (testin kendi kendini sınaması için).
 */
export function openPage({ commands = {}, rewrite = (source) => source } = {}) {
  let now = 0;
  let lastTimer = 0;
  const timers = new Map();
  const later = (every) => (fn, ms = 0, ...args) => {
    timers.set(++lastTimer, { at: now + Math.max(1, Number(ms) || 0), fn: () => fn(...args), every: every && Math.max(1, ms) });
    return lastTimer;
  };
  const cancel = (id) => { timers.delete(id); };

  const window = new Target();
  const document = new Parent(null);
  Object.assign(document, {
    ownerDocument: document, defaultView: window, readyState: 'loading', visibilityState: 'visible',
    createElement: (name) => new Element(name.toLowerCase(), document),
    createDocumentFragment: () => new Parent(document),
    getElementById: (id) => descendants(document).find((el) => el.id === id) ?? null,
  });
  document.append(...parseHtml(read('ui/index.html'), document).filter((node) => node instanceof Element));
  [document.documentElement] = document.children;
  [document.head, document.body] = document.documentElement.children;
  document.activeElement = document.body;

  Object.assign(window, {
    window, document, console, AbortController, Event: PageEvent, CustomEvent: PageEvent, HTMLElement: Element, Element,
    location: { hash: '', href: 'tauri://localhost/index.html' },
    innerWidth: 1080, innerHeight: 800,
    CSS: { escape: (text) => String(text).replace(/[^\w-]/g, '\\$&') },
    // Hareketi azalt açık: animasyon beklenmez.
    matchMedia: (query) => Object.assign(new Target(), { matches: query.includes('reduced-motion') }),
    performance: { now: () => now, mark() {}, measure() {}, clearMarks() {}, clearMeasures() {}, getEntriesByName: () => [] },
    setTimeout: later(false), setInterval: later(true), clearTimeout: cancel, clearInterval: cancel,
    requestAnimationFrame: (fn) => later(false)(() => fn(now), 16), cancelAnimationFrame: cancel,
    getComputedStyle: () => ({ width: '100px' }),
    scrollTo() {},
  });
  for (const name of ['addEventListener', 'removeEventListener', 'dispatchEvent']) window[name] = window[name].bind(window);
  const context = vm.createContext(window);

  run(context, 'tools/ui-preview-stub.js', read('tools/ui-preview-stub.js'));
  const { core } = window.__TAURI__;
  const { calls } = window.__MC_STUB__;
  const known = core.invoke;
  core.invoke = async (command, args) => {
    if (!commands[command]) return known(command, args);
    calls.push({ command, args });
    return commands[command](args);
  };
  for (const script of document.querySelectorAll('script[src]')) {
    const file = `ui/${script.getAttribute('src')}`;
    run(context, file, rewrite(read(file), file));
  }
  document.readyState = 'complete';
  document.dispatchEvent(new PageEvent('DOMContentLoaded', { bubbles: true }));

  const $ = (selector) => {
    const el = document.querySelector(selector);
    if (!el) throw new Error(`öğe yok: ${selector}`);
    return el;
  };
  /** Sahte saati `ready()` doğru olana kadar işletir; olmazsa neyin beklendiğini söyler. */
  const until = async (ready, what = String(ready)) => {
    for (const limit = now + 60_000; ;) {
      await new Promise((resolve) => { setImmediate(resolve); });
      if (ready()) return;
      const [id, timer] = [...timers].reduce((a, b) => (b[1].at < a[1].at ? b : a), [0, { at: Infinity }]);
      if (timer.at > limit) throw new Error(`gerçekleşmedi: ${what}`);
      now = timer.at;
      if (timer.every) timer.at += timer.every;
      else timers.delete(id);
      timer.fn();
    }
  };
  return {
    window, document, $, until,
    stub: window.__MC_STUB__,
    /** Arka uca giden `{ command, args }` çağrıları; IPC gibi JSON'dan geçer. */
    get calls() { return JSON.parse(JSON.stringify(calls)); },
    visible: (selector) => !$(selector).closest('[hidden], .hidden'),
    /** Öğe görünür ve açık olunca tıklar: kullanıcının yapamayacağı bir tıklama yapılmaz. */
    async click(selector) {
      await until(() => {
        const el = document.querySelector(selector);
        return el && !el.disabled && !el.closest('[hidden], .hidden, [inert]');
      }, `${selector} tıklanabilir`);
      $(selector).click();
    },
    /** Menüden seçer; menüde olmayan bir değer seçilemez. */
    choose(selector, value) {
      const menu = $(selector);
      if (!menu.options.some((option) => option.value === value)) throw new Error(`${selector} menüsünde ${value} yok`);
      menu.value = value;
      menu.change();
    },
  };
}
