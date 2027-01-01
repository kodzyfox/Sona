import { copy } from './copy.js?v=3';
import { wave } from './wave.js?v=2';
const $ = (q) => document.querySelector(q);
const reduced = matchMedia('(prefers-reduced-motion: reduce)');
let lang,
  strings,
  page = 0,
  timer;
const dropdown = $('#language'),
  menu = $('#menu'),
  viewer = $('#viewer'),
  video = $('video');
const files = ['dictation', 'dictionary', 'statistics', 'palettes'];
$('#more').append($('.downloads').cloneNode(true));
function language() {
  let saved;
  try {
    saved = localStorage.getItem('sona-language');
  } catch {}
  return [
    new URL(location.href).searchParams.get('lang'),
    saved,
    ...navigator.languages.map((n) => n.slice(0, 2)),
    'en',
  ].find((key) => Object.hasOwn(copy, key));
}
function show(index) {
  page = index;
  const image = $('#screen');
  image.src = (lang === 'ru' ? 'media/' : 'assets/en-') + files[index] + '.png';
  image.alt = strings.tour[index][0];
  $('#preview').ariaLabel = strings.zoom + ' · ' + image.alt;
  if (!reduced.matches)
    image.animate(
      [
        { opacity: 0.55, transform: 'scale(1.015)' },
        { opacity: 1, transform: 'none' },
      ],
      { duration: 380, easing: 'ease-out' },
    );
  [...$('#screens').children].forEach((el, i) =>
    el.setAttribute('aria-pressed', String(i === index)),
  );
}
function node(tag, text) {
  const n = document.createElement(tag);
  n.textContent = text;
  return n;
}
function keyboard(mac) {
  $('#mac').setAttribute('aria-pressed', String(mac));
  $('#win').setAttribute('aria-pressed', String(!mac));
  const keys = mac
    ? ['Fn']
    : [
        lang === 'de' ? 'Strg' : 'Ctrl',
        { de: 'Umschalt', es: 'Mayús', fr: 'Maj' }[lang] || 'Shift',
        strings.space,
      ];
  $('#keys').replaceChildren(...keys.map((k) => node('kbd', k)));
}
function replay() {
  clearInterval(timer);
  if (reduced.matches) {
    $('#phrase').textContent = strings.phrase;
    return;
  }
  const words = strings.phrase.split(' ');
  let i = 1;
  const step = () => {
    $('#phrase').textContent = words.slice(0, i++).join(' ');
    if (i > words.length) clearInterval(timer);
  };
  step();
  timer = setInterval(step, 245);
}
let refresh;
function render() {
  lang = language();
  strings = copy[lang];
  clearInterval(timer);
  document.documentElement.lang = lang;
  document.title = strings.title;
  $('meta[name=description]').content = strings.lead;
  dropdown.value = lang;
  dropdown.ariaLabel = strings.language;
  $('#lang').textContent = lang.toUpperCase();
  menu.ariaLabel = strings.menu;
  $('#close').ariaLabel = strings.close;
  document.querySelectorAll('[data-t]').forEach((n) => (n.textContent = strings[n.dataset.t]));
  $('#screens').replaceChildren(
    ...strings.tour.map(([title, text], i) => {
      const b = node('button', '');
      b.append(node('strong', title), node('span', text));
      b.onclick = () => show(i);
      return b;
    }),
  );
  show(page);
  $('#questions').replaceChildren(
    ...strings.questions.map(([title, text], i) => {
      const d = node('details', '');
      d.append(node('summary', title), node('p', text));
      if (i === strings.questions.length - 1) {
        const l = node('a', 'Linux · GitHub Actions ↗');
        l.href = 'https://github.com/kodzyfox/Sona/actions/workflows/build-linux.yml';
        l.style.textDecoration = 'underline';
        d.lastChild.append(document.createElement('br'), l);
      }
      return d;
    }),
  );
  $('#phrase').textContent = strings.phrase;
  keyboard($('#mac').getAttribute('aria-pressed') === 'true');
  refresh?.();
}
dropdown.onchange = () => {
  const url = new URL(location.href);
  url.searchParams.set('lang', dropdown.value);
  history.replaceState(null, '', url);
  try {
    localStorage.setItem('sona-language', dropdown.value);
  } catch {}
  render();
};
function toggle(open) {
  menu.setAttribute('aria-expanded', String(open));
  $('#nav').classList.toggle('open', open);
}
menu.onclick = () => toggle(!$('#nav').classList.contains('open'));
document.addEventListener('click', (e) => {
  if (e.target.closest('#menu') !== menu) toggle(false);
});
document.addEventListener('keydown', (e) => {
  if (e.key === 'Escape') toggle(false);
});
function openViewer(movie) {
  video.hidden = !movie;
  const image = $('#viewer img');
  image.hidden = movie;
  if (!movie) {
    image.src = $('#screen').src;
    image.alt = $('#screen').alt;
  }
  viewer.ariaLabel = movie ? strings.demo : image.alt;
  viewer.showModal();
  if (movie) video.play().catch(() => {});
}
$('#watch').onclick = () => openViewer(true);
$('#preview').onclick = () => openViewer(false);
$('#close').onclick = () => viewer.close();
viewer.onclick = (e) => {
  if (e.target === viewer) viewer.close();
};
viewer.onclose = () => {
  video.pause();
  video.currentTime = 0;
};
$('#mac').onclick = () => {
  keyboard(true);
  replay();
};
$('#win').onclick = () => {
  keyboard(false);
  replay();
};
$('#repeat').onclick = replay;
if (navigator.userAgent.includes('Windows')) $('#mac').setAttribute('aria-pressed', 'false');
render();
refresh = wave(reduced, () => strings);
if (!reduced.matches) {
  const observer = new IntersectionObserver(
    (entries) =>
      entries.forEach((entry) => {
        if (!entry.isIntersecting) return;
        observer.unobserve(entry.target);
        if (entry.target.id === 'keys') replay();
        else
          entry.target.animate(
            [
              { opacity: 0, transform: 'translateY(16px)' },
              { opacity: 1, transform: 'none' },
            ],
            { duration: 600, easing: 'cubic-bezier(.2,.7,.25,1)' },
          );
      }),
    { threshold: 0.15 },
  );
  document.querySelectorAll('.section h2,.tour,#keys').forEach((el) => observer.observe(el));
}
