import { call, on, isApp, openUrl, mascot, icon, esc, when, clock, applyTheme } from './shared.js';

const $stack = document.getElementById('stack');
const MAX = 2;
const queue = [];
let seq = 0;

const COPY = {
  live: (e) => ({ head: `${e.channel} 라이브 시작!`, badge: 'LIVE', go: '방송 보러 가기', face: 'found' }),
  premiere_start: (e) => ({ head: `${e.channel} 최초 공개 시작!`, badge: '최초 공개', go: '최초 공개 보러 가기', face: 'found' }),
  premiere_scheduled: (e) => ({ head: `${e.channel} 최초 공개 예정`, badge: '최초 공개 예정', go: '대기실 열기', face: 'soon', green: true }),
  test: (e) => ({ head: '테스트 알림이에요', badge: 'TEST', go: '채널 열기', face: 'watch', gray: true }),
};

function layout() {
  requestAnimationFrame(() => {
    const h = $stack.children.length ? $stack.offsetHeight + 16 : 0;
    if (isApp) call('popup_layout', { height: h });
  });
}

function dismiss(el) {
  if (!el || el.classList.contains('out')) return;
  el.querySelector('.card, .toastcard')?.classList.add('out');
  el.classList.contains('toastcard') && el.classList.add('out');
  setTimeout(() => {
    el.remove();
    if (queue.length) show(queue.shift());
    updatePeek();
    layout();
  }, 220);
}

function updatePeek() {
  const cards = [...$stack.querySelectorAll('.wrap')];
  cards.forEach((w, i) => w.classList.toggle('peek', i === 0));
}

function thumb(e) {
  if (!e.videoId || !isApp) return '';
  return `<img alt="" src="https://i.ytimg.com/vi/${e.videoId}/maxresdefault.jpg" onerror="if(!this.dataset.f){this.dataset.f=1;this.src='https://i.ytimg.com/vi/${e.videoId}/hqdefault.jpg'}else{this.remove()}">`;
}

function show({ event: e, popupSeconds }) {
  if ($stack.querySelectorAll('.wrap').length >= MAX) { queue.push({ event: e, popupSeconds }); return; }
  const c = (COPY[e.kind] || COPY.test)(e);
  const el = document.createElement('div');
  el.className = 'wrap';
  el.id = `n${++seq}`;
  el.innerHTML = `<div class="peeker">${mascot(c.face, 64, { bg: 'var(--panel)', ground: false })}</div>
  <div class="card" role="alert" tabindex="0">
    <div class="pic">${thumb(e)}<span class="badge ${c.green ? 'green' : ''}">${c.badge}</span>
      <button class="x" aria-label="닫기">${icon('x', 14, 2.4)}</button></div>
    <div class="body"><div class="from">ON SCENE</div><div class="head">${esc(c.head)}</div>
      ${e.title ? `<div class="ttl">${esc(e.title)}</div>` : ''}
      ${e.kind === 'premiere_scheduled' && e.start ? `<div class="at">${when(e.start)} 공개</div>` : ''}
      <div class="go ${c.gray ? 'gray' : ''}">${c.go}</div></div>
    <div class="bar" style="width:100%;animation:shrink ${popupSeconds}s linear forwards"></div>
  </div>`;
  const card = el.querySelector('.card');
  card.addEventListener('click', (ev) => {
    if (ev.target.closest('.x')) { dismiss(el); return; }
    openUrl(e.url);
    dismiss(el);
  });
  card.querySelector('.bar').addEventListener('animationend', () => dismiss(el));
  $stack.appendChild(el);
  updatePeek();
  layout();
}

function toast({ kind, data }) {
  const el = document.createElement('div');
  el.className = 'toastcard';
  if (kind === 'mark') {
    el.innerHTML = `${mascot('mark', 40, { bg: 'var(--panel)' })}<div class="grow"><div class="t">마킹했어요</div><div class="s ellipsis">${esc(data.title)} · <span class="tc mono">${data.offsetSec != null ? clock(data.offsetSec) : ''}</span></div></div>`;
  } else if (kind === 'notice') {
    el.innerHTML = `${mascot('off', 40, { bg: 'var(--panel)' })}<div class="grow"><div class="s">${esc(data)}</div></div>`;
  } else {
    el.innerHTML = `${mascot('sleep', 40, { bg: 'var(--panel)' })}<div class="grow"><div class="t">마킹하지 못했어요</div><div class="s">${esc(data)}</div></div>`;
  }
  $stack.appendChild(el);
  layout();
  setTimeout(() => dismiss(el), 2600);
}

const style = document.createElement('style');
style.textContent = '@keyframes shrink { to { transform: scaleX(0); } }';
document.head.appendChild(style);

(async function init() {
  const snap = await call('get_snapshot');
  applyTheme(snap.settings.theme);
  on('snapshot', (s) => applyTheme(s.settings.theme));
  on('alert', show);
  on('toast', toast);
  on('notice', (m) => toast({ kind: 'notice', data: m }));
  // 브라우저 미리보기: ?demo 로 카드 모양 확인
  if (!isApp && location.search.includes('demo')) {
    const now = new Date();
    show({ popupSeconds: 600, event: { kind: 'premiere_scheduled', channel: '원이', title: '[영상 제목]', url: '#', videoId: '', start: new Date(+now + 5 * 3600e3).toISOString() } });
    show({ popupSeconds: 600, event: { kind: 'live', channel: '리센느', title: '[라이브 방송 제목]', url: '#', videoId: '' } });
    toast({ kind: 'mark', data: { title: '[라이브 방송 제목]', offsetSec: 1460 } });
  }
})();
