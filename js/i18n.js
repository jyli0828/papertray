'use strict';
/* ================= interface language =================
   紙匣 is written in Traditional Chinese, and the Chinese text itself is the key: tx('合併') is '合併' in Chinese and
   the dictionary's 'Merge' in English. So the Chinese interface needs no dictionary, and the text in index.html and
   js/ stays readable as it is.
   The English dictionary (js/i18n-en.js) is loaded only when English is chosen: this script writes its <script> tag
   while the page is still being read, so it runs right after this one and before core.js, and it then translates the
   page (i18nDict()). In the single-file bundles tools/build.py puts the dictionary in the file and turns that off.
   The language: ?lang=en or ?lang=zh in the address (kept for next time), else the one chosen last time, else
   Chinese for a browser set to Chinese and English for any other. Switching reloads the page. */
const LANGS = ['zh', 'en'];
const LANG = (() => {
  let l = null;
  try {
    const q = new URLSearchParams(location.search).get('lang');
    if (LANGS.includes(q)) { l = q; localStorage.setItem('papertray.lang', q); }
  } catch (e) {}
  if (!l) try { l = localStorage.getItem('papertray.lang'); } catch (e) {}
  if (!LANGS.includes(l)) {
    const nav = (navigator.languages && navigator.languages[0]) || navigator.language || '';
    l = /^zh\b/i.test(nav) ? 'zh' : 'en';
  }
  return l;
})();
const I18N_LAZY = true;
let I18N = null;            // the dictionary in use: null in Chinese
const i18nMissed = new Set(); // text asked of tx() that the dictionary lacks (shown by i18nMissing())

/* Text in the interface language. `s` is the Chinese; {name} in it is filled from `p`. A dictionary entry may be a
   function of `p`, for English that changes with the number ('1 page', '2 pages').
   Where the same Chinese needs different English, the key carries a note after @ ('簽名@名詞'); the Chinese shown is
   the part before it. */
// Only a note in Chinese, with no spaces, counts: an e-mail address in the text stays whole.
const i18nPlain = s => s.replace(/@[^@\s]*[㐀-鿿][^@\s]*$/, '');
function tx(s, p) {
  let v = I18N ? I18N[s] : i18nPlain(s);
  if (v === undefined) { if (HAS_CJK.test(s)) i18nMissed.add(s); v = i18nPlain(s); }
  if (typeof v === 'function') return v(p || {});
  return p ? v.replace(/\{(\w+)\}/g, (m, k) => (k in p ? p[k] : m)) : v;
}

// Han characters, and the full-width punctuation around them (a text node may be just「、」or「%）」).
/* For the English dictionary: '1 page', '2 pages'. */
const plural = (n, one, many = one + 's') => `${n} ${n == 1 ? one : many}`;

const HAS_CJK =/[　-〿㐀-鿿豈-﫿＀-￯]/;
const i18nKey = s => s.replace(/\s+/g, ' ').trim();
/* Translate the page's own text: every text node and attribute (title, placeholder, aria-label, value, data-…) whose
   Chinese is in the dictionary, keeping the spaces around it. An element marked data-i18n is translated whole, by its
   inner HTML, for a sentence with markup inside it (a <kbd>, a <span>); data-i18n="key" names the dictionary key
   instead ('簽名@名詞', see tx()). translate="no" keeps a part as it is. */
function i18nDom(root) {
  if (!I18N) return;
  const walk = el => {
    if (el.nodeType === 3) {
      const k = i18nKey(el.data);
      if (k && HAS_CJK.test(k) && typeof I18N[k] === 'string') {
        // Chinese puts no space between text and a button or <b> beside it; English does, between words.
        const v = I18N[k], prev = el.previousSibling, next = el.nextSibling;
        const before = /^\s/.test(el.data) || (prev && prev.nodeType === 1 && /^[\w("]/.test(v) && !/\s$/.test(v));
        const after = /\s$/.test(el.data) || (next && next.nodeType === 1 && /[\w.,;:!?)"]$/.test(v));
        el.data = (before && !/^\s/.test(v) ? ' ' : '') + v + (after && !/\s$/.test(v) ? ' ' : '');
      }
      return;
    }
    if (el.nodeType !== 1 || el.translate === false || el.tagName === 'SCRIPT' || el.tagName === 'STYLE') return;
    for (const a of el.attributes) {
      if (a.name === 'data-i18n' || !HAS_CJK.test(a.value)) continue; // data-i18n is a key, read below
      const v = I18N[i18nKey(a.value)];
      if (typeof v === 'string') a.value = v;
    }
    if (el.hasAttribute('data-i18n')) {
      const v = I18N[el.dataset.i18n || i18nKey(el.innerHTML)];
      if (typeof v === 'string') { el.innerHTML = v; return; }
    }
    for (const c of [...el.childNodes]) walk(c);
  };
  walk(root);
}

/* Called by js/i18n-en.js with its dictionary. */
function i18nDict(d) {
  if (LANG !== 'en') return;
  I18N = d;
  document.documentElement.lang = 'en';
  i18nDom(document.documentElement);
}

/* Chinese left untranslated: on the page (outside translate="no") and asked of tx(). For the tests, and for
   finding what a change forgot to add to the dictionary. */
function i18nMissing() {
  const left = new Set(i18nMissed);
  const walk = el => {
    if (el.nodeType === 3) { const k = i18nKey(el.data); if (HAS_CJK.test(k)) left.add(k); return; }
    if (el.nodeType !== 1 || el.translate === false || el.tagName === 'SCRIPT' || el.tagName === 'STYLE') return;
    for (const a of el.attributes) if (a.name !== 'data-i18n' && HAS_CJK.test(a.value)) left.add(`[${a.name}] ${i18nKey(a.value)}`);
    for (const c of el.childNodes) walk(c);
  };
  walk(document.documentElement);
  return [...left];
}

/* Switching: remembered, and the page opens again in the other language (without a ?lang= that would undo it).
   With no ?lang= to drop it is a reload: going to the same address with a #tool only moves within the page. */
function setLang(l) {
  try { localStorage.setItem('papertray.lang', l); } catch (e) {}
  const u = new URL(location.href);
  if (!u.searchParams.has('lang')) { location.reload(); return; }
  u.searchParams.delete('lang');
  location.replace(u.href);
}

if (LANG === 'en' && I18N_LAZY) document.write('<script src="js/i18n-en.js"><\/script>');
