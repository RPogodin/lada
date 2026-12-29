'use strict';
/*LANGUAGE*/
// The native hosts set LADA_LANG before loading the page. A plain WebKit
// document (e.g. ui-html) follows the browser. Do not localize the score.
const uiEnglish = !/^ru(?:-|$)/i.test(window.LADA_LANG || navigator.language || 'en');
const uiCatalog = window.LADA_EN || {};
const uiCache = new WeakMap();
document.documentElement.lang = uiEnglish ? 'en' : 'ru';

function uiFragment(source) {
  if (!uiEnglish || !/[а-яё]/i.test(source)) return source;
  // A static template can contain labels, tooltips and multiple HTML tags.
  // Leave their markup and the spaces around interpolations intact.
  return source.replace(/[^<>"\n]+/g, (part) => {
    const key = part.trim();
    if (!Object.hasOwn(uiCatalog, key)) return part;
    return part.replace(key, () => uiCatalog[key]);
  });
}

// Call as uiText('label') or as a template tag. Only the literal pieces
// are looked up. A project name equal to a menu label is still user data.
function uiText(source, ...values) {
  if (typeof source === 'string') return uiFragment(source);
  let pieces = uiCache.get(source);
  if (!pieces) {
    pieces = source.map(uiFragment);
    uiCache.set(source, pieces);
  }
  let out = pieces[0];
  for (let i = 0; i < values.length; i++) out += String(values[i]) + pieces[i + 1];
  return out;
}

function localizeShell() {
  // Runs once, before the editor binds any score or user data to the DOM.
  if (!uiEnglish) return;
  for (const element of document.body.querySelectorAll(':not(script):not(style)')) {
    if (element.closest('#language')) continue;
    for (const attr of ['title', 'aria-label', 'placeholder']) {
      if (element.hasAttribute(attr)) element.setAttribute(attr, uiFragment(element.getAttribute(attr)));
    }
    for (const node of element.childNodes) {
      if (node.nodeType === Node.TEXT_NODE) node.data = uiFragment(node.data);
    }
  }
}

async function changeLanguage(event) {
  const field = event.currentTarget;
  const language = field.value;
  field.value = uiEnglish ? 'en' : 'ru';
  if (language === field.value) return;
  if (armed || drag || wireState || pairing || !$('#rendering').hidden || (window.LADA_VST && vstBusy)) {
    toast(
      uiEnglish
        ? 'Finish recording, exporting or sharing audio first.'
        : 'Сначала завершите запись, экспорт или обмен звуком.',
      true,
    );
    return;
  }
  field.disabled = true;
  try {
    const before = writeErrors;
    releaseKeys(true);
    await flushPiano();
    await queue;
    if (before !== writeErrors) return;
    // The host reloads only the view. Rust retains the live project and
    // history. A preference is independent of every .lada and .flp file.
    await rpc('setLanguage', { language });
  } catch (e) {
    fail(e);
  } finally {
    field.disabled = false;
  }
}
