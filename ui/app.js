import { call, on, isApp, currentWindow, openUrl, mascot, logoTile, icon, esc, hhmm, dayLabel, when, relative, clock, applyTheme } from './shared.js';

const S = {
  snap: null,
  tab: 'home',
  settingsOpen: false,
  setSec: 'channels',
  scale: 'week',
  filter: 'all',
  onb: 0,
  legacy: false,
  listening: false,
  addErr: '',
  update: null,
  player: null,
  browsers: [],
  addOpen: false,
  tlAll: false,
  updating: false,
  pending: false,
};
const $app = document.getElementById('app');
const chUrl = (h) => `https://www.youtube.com/${h}`;
const TABS = [['home', '홈'], ['schedule', '일정'], ['marks', '마킹'], ['archive', '아카이브']];

// ---------------- 그리기 ----------------
function render() {
  const a = document.activeElement;
  // 입력 중에는 다시 그리지 않고, 입력이 끝나면 그려요
  if (a && $app.contains(a) && a.matches('input, textarea') && a.type !== 'checkbox') {
    S.pending = true;
    return;
  }
  S.pending = false;
  const s = S.snap;
  if (!s) return;
  const dark = applyTheme(s.settings.theme);
  document.documentElement.dataset.dark = dark;
  const scroll = [...document.querySelectorAll('[data-keep-scroll]')].map((el) => [el.dataset.keepScroll, el.scrollTop]);
  let body;
  if (!s.settings.onboarded) body = onboarding();
  else if (S.settingsOpen) body = settingsView();
  else body = titlebar() + tally() + banners() + main() + (S.addOpen ? addModal() : '');
  $app.innerHTML = body;
  scroll.forEach(([k, t]) => { const el = document.querySelector(`[data-keep-scroll="${k}"]`); if (el) el.scrollTop = t; });
  tickClocks();
  syncPlayer();
}

function titlebar(title) {
  const dark = document.documentElement.dataset.theme === 'dark';
  const tabs = title
    ? `<div class="tabs-wrap" data-tauri-drag-region><div style="font-size:15px;font-weight:700">${esc(title)}</div></div>`
    : `<nav class="tabs-wrap" aria-label="화면" data-tauri-drag-region><div class="tabs" role="tablist">${[...TABS, ...(S.player ? [['player', '플레이어']] : [])].map(([k, l]) =>
        `<button class="tab" role="tab" aria-selected="${S.tab === k}" data-act="tab" data-v="${k}">${k === 'player' ? '<span class="dot" style="width:6px;height:6px;background:var(--red)"></span>' : ''}${l}${k === 'marks' && S.snap.marks.length ? `<span class="count">${S.snap.marks.length}</span>` : ''}</button>`).join('')}</div></nav>`;
  return `<header class="titlebar" data-tauri-drag-region>
  <div class="brand">${logoTile(30)}<span>ON SCENE</span></div>
  ${tabs}
  <div class="tools">
    ${title ? '' : `<button class="ibtn" data-act="theme" aria-label="${dark ? '밝은 테마로' : '어두운 테마로'}" title="${dark ? '밝은 테마' : '어두운 테마'}">${icon(dark ? 'sun' : 'moon')}</button>
    <button class="ibtn" data-act="settings" aria-label="설정" title="설정">${icon('gear')}</button>`}
    <div class="vsep"></div>
    <button class="winbtn" data-act="win-min" aria-label="최소화">${icon('min', 16)}</button>
    <button class="winbtn" data-act="win-max" aria-label="최대화">${icon('max', 14)}</button>
    <button class="winbtn close" data-act="win-close" aria-label="닫기 (트레이로 숨기기)" title="닫아도 트레이에서 계속 지켜봐요">${icon('x', 16)}</button>
  </div>
</header>`;
}

function chipState(c) {
  if (!c.enabled) return ['off', '꺼짐'];
  if (c.status === 'live') return ['live', '라이브 중'];
  if (c.status === 'premiere') return ['live', '최초 공개 중'];
  if (c.status === 'error') return ['error', '확인 실패'];
  const up = S.snap.upcoming.find((u) => u.handle === c.handle && !u.playing);
  if (up && up.start && new Date(up.start) - Date.now() < 86400e3) return ['soon', '최초 공개 예정'];
  if (c.status === 'waiting') return ['', '확인 중'];
  return ['', c.lastLive ? `${relative(c.lastLive)} 방송` : '대기 중'];
}

function tally() {
  const s = S.snap, set = s.settings;
  const order = { live: 0, soon: 1, error: 2, '': 3, off: 4 };
  const sorted = [...s.channels].sort((a, b) => order[chipState(a)[0]] - order[chipState(b)[0]]);
  const chips = sorted.map((c) => {
    const [cls, st] = chipState(c);
    return `<button class="chip ${cls}" data-act="open" data-url="${esc(c.onAir ? c.onAir.url : chUrl(c.handle))}" title="${esc(c.onAir ? '방송 열기' : '채널 열기')}"><span class="dot"></span><b>${esc(c.name)}</b><span class="st">${st}</span></button>`;
  }).join('');
  const sec = set.intervalSec;
  const watching = set.paused ? '알림 일시정지 중' : s.checking ? '확인하는 중' : `감시 중 · ${sec >= 60 ? `${sec / 60}분` : `${sec}초`}마다 확인`;
  return `<div class="tally">
  <div class="chips">${chips}</div>
  <button class="chip-add" data-act="add-channel" aria-label="채널 추가" title="채널 추가">${icon('plus', 16)}</button>
  <div class="grow"></div>
  <span class="watching ${set.paused ? 'paused' : ''} ${s.checking ? 'checking' : ''}"><span class="dot"></span>${watching}</span>
  <button class="ibtn sm" data-act="check-now" aria-label="지금 확인" title="지금 확인">${icon('refresh', 16)}</button>
  <button class="ibtn sm pausebtn" data-act="pause" aria-pressed="${set.paused}" aria-label="${set.paused ? '알림 다시 켜기' : '알림 일시정지'}" title="${set.paused ? '알림 다시 켜기' : '알림 일시정지'}">${icon(set.paused ? 'play' : 'pause', 16)}</button>
</div>`;
}

function banners() {
  let out = '';
  const bad = S.snap.channels.filter((c) => c.status === 'error');
  if (bad.length) {
    out += `<div class="banner" role="status">${icon('offline', 18)}<span><b>${esc(bad.map((c) => c.name).join(', '))}</b> 확인에 실패했어요 · ${esc(bad[0].error || '')}</span><button class="act" data-act="check-now">다시 확인</button></div>`;
  }
  if (S.update) {
    out += `<div class="banner" role="status" style="background:var(--green-tint);color:var(--green-text)">${icon('refresh', 18)}<span>새 버전 <b>${esc(S.update.version)}</b>이 나왔어요. 설치하면 앱이 잠깐 꺼졌다 켜져요.</span><button class="act" data-act="install-update" ${S.updating ? 'disabled' : ''}>${S.updating ? '설치하는 중' : '지금 업데이트'}</button></div>`;
  }
  if (S.legacy) {
    out += `<div class="banner" role="status">${icon('info', 18)}<span>예전 ON SCENE이 아직 컴퓨터를 켤 때 같이 실행돼요. 알림이 두 번 올 수 있어요.</span><button class="act" data-act="legacy-off">예전 버전 끄기</button></div>`;
  }
  return out;
}

function main() {
  switch (S.tab) {
    case 'schedule': return scheduleView();
    case 'marks': return marksView();
    case 'archive': return archiveView();
    case 'player': if (S.player) S.player.where = 'tab'; return S.player ? playerView() : homeView();
    default: return homeView();
  }
}

// ---------------- 홈 ----------------
function homeView() {
  const s = S.snap;
  if (!s.channels.length) {
    return `<div class="view"><div class="home-top"><section class="panel stage"><div class="idle-stage">${mascot('watch', 120, { bg: 'var(--panel)' })}
    <h2>지켜볼 채널을 추가해 주세요</h2><p>유튜브 채널 주소나 @핸들을 넣으면 라이브와 최초 공개를 알려드려요.</p>
    <button class="btn primary sm" data-act="add-channel">${icon('plus', 16)}채널 추가</button></div></section></div></div>`;
  }
  return `<div class="view"><div class="home-top"><section class="panel stage" aria-label="지금">${stage()}</section>${cuesheet()}</div>${timeline()}</div>`;
}

function stage() {
  const s = S.snap;
  const airing = s.channels.filter((c) => c.onAir);
  if (airing.length) {
    const c = airing[0], a = c.onAir, prem = c.status === 'premiere';
    const others = airing.slice(1).map((x) => x.name).join(', ');
    const inApp = isApp && s.settings.openInApp !== false;
    const playingHere = inApp && S.player && S.player.where === 'stage' && S.player.url.includes(a.videoId);
    const screen = playingHere
      ? `<div id="player-slot" class="screen stage-slot"><div class="empty-mini">불러오는 중</div></div>`
      : `<div class="screen">${thumbImg(a.videoId, true)}
      <span class="badge ${prem ? 'green' : ''}"><i></i>${prem ? '최초 공개' : 'LIVE'}</span>
      ${a.startedAt ? `<span class="elapsed mono" data-since="${a.startedAt}"></span>` : ''}
      ${inApp ? `<button class="play-here" data-act="play-here" data-url="${esc(a.url)}" aria-label="여기서 재생">${icon('play', 30, 0)}</button>` : ''}</div>`;
    const mainBtn = playingHere
      ? `<button class="btn red grow" data-act="play-big">크게 보기</button>
        <button class="btn" style="width:44px;padding:0" data-act="player-close" aria-label="재생 닫기" title="재생 닫기">${icon('x', 16)}</button>`
      : `<button class="btn red grow" data-act="${inApp ? 'play-here' : 'open'}" data-url="${esc(a.url)}">${prem ? '최초 공개 보기' : '방송 보기'}</button>`;
    return `${screen}
    <div class="now">
      <div class="kicker ${prem ? 'green' : ''}">NOW ON SCENE</div>
      <div class="ch">${esc(c.name)}</div>
      <h1 title="${esc(a.title)}">${esc(a.title)}</h1>
      ${others ? `<div class="others">${esc(others)}도 방송 중이에요</div>` : ''}
      <div class="actions">
        <div style="display:flex;gap:8px">${mainBtn}
        <button class="btn" style="width:44px;padding:0" data-act="open" data-ext="1" data-url="${esc(a.url)}" aria-label="브라우저에서 열기" title="브라우저에서 열기">${icon('ext', 16)}</button></div>
        <button class="btn" data-act="mark" data-handle="${esc(c.handle)}">${icon('flag', 16)}마킹${s.settings.markHotkey ? `<span class="kbd">${esc(s.settings.markHotkey)}</span>` : ''}</button>
      </div>
    </div>`;
  }
  const allBad = s.channels.every((c) => c.status === 'error' || !c.enabled);
  const face = allBad ? 'off' : s.settings.paused ? 'sleep' : 'watch';
  const last = s.channels.filter((c) => c.lastLive).sort((a, b) => new Date(b.lastLive) - new Date(a.lastLive))[0];
  const next = s.upcoming.find((u) => !u.playing && u.start);
  const title = allBad ? '지금은 확인할 수 없어요' : s.settings.paused ? '알림을 잠시 쉬는 중이에요' : '지금 켜진 방송이 없어요';
  const sub = allBad ? '인터넷 연결을 확인해 주세요. 다시 연결되면 바로 이어서 지켜봐요.'
    : s.settings.paused ? '확인은 계속하지만 팝업은 띄우지 않아요.'
      : last ? `${esc(last.name)}의 마지막 방송은 ${relative(last.lastLive)}이었어요` : '켜지는 순간 화면 오른쪽 아래로 알려드릴게요';
  return `<div class="idle-stage">${mascot(face, 120, { bg: 'var(--panel)' })}<h2>${title}</h2><p>${sub}</p>
    ${next ? `<button class="next" data-act="open" data-url="${esc(next.url)}">${icon('clock', 16)}<span>다음 순서 · <b>${esc(next.channel)}</b> 최초 공개 ${when(next.start)}</span><span class="mono" data-until="${next.start}"></span></button>` : ''}</div>`;
}

function cuesheet() {
  const up = S.snap.upcoming;
  const items = up.map((u, i) => `<button class="cue ${u.playing ? 'playing' : ''}" data-act="open" data-url="${esc(u.url)}">
    <span class="no mono">${String(i + 1).padStart(2, '0')}</span>
    <span class="grow" style="display:flex;flex-direction:column;gap:2px"><span class="k">${u.playing ? '최초 공개 중' : '최초 공개'}</span><span class="t">${esc(u.title)}</span>
    <span class="w">${esc(u.channel)} · ${u.start ? when(u.start) : '시간 미정'}</span></span></button>`).join('');
  return `<aside class="panel cuesheet" aria-label="큐시트"><div class="head"><span class="label">CUE SHEET</span><span style="font-size:12px;color:var(--muted)">다음 순서</span></div>
  ${up.length ? `<div class="list" data-keep-scroll="cue">${items}</div>` : `<div class="empty-mini">${mascot('soon', 56, { bg: 'var(--panel)' })}예정된 최초 공개가 없어요</div>`}</aside>`;
}

// 타임라인: 지난 방송·지금·예정을 채널별 줄로
function range() {
  const d = new Date(); d.setHours(0, 0, 0, 0);
  const day = 86400e3;
  if (S.scale === 'day') { const t = Date.now(); return { from: t - 12 * 3600e3, to: t + 12 * 3600e3, cols: 24, label: (i, f) => { const h = new Date(f + i * 3600e3).getHours(); return h % 3 === 0 ? `${h}시` : ''; } }; }
  if (S.scale === 'month') return { from: +d - 14 * day, to: +d + 16 * day, cols: 30, label: (i, f) => { const x = new Date(f + i * day); return x.getDate() === 1 || i % 5 === 0 ? `${x.getMonth() + 1}/${x.getDate()}` : ''; } };
  return { from: +d - 3 * day, to: +d + 4 * day, cols: 7, label: (i, f) => dayLabel(f + i * day) };
}

function timeline() {
  const s = S.snap, r = range(), span = r.to - r.from;
  const pct = (t) => ((new Date(t) - r.from) / span) * 100;
  const day0 = new Date(); day0.setHours(0, 0, 0, 0);
  const cellMs = span / r.cols;
  const days = Array.from({ length: r.cols }, (_, i) => {
    const t = r.from + i * cellMs;
    const cls = S.scale === 'week' ? (t === +day0 ? 'today' : t < +day0 ? 'past' : '') : '';
    return `<span class="${cls}">${esc(r.label(i, r.from))}</span>`;
  }).join('');
  const minW = S.scale === 'day' ? 0.6 : S.scale === 'week' ? 1.2 : 0.5;
  // 채널마다 이 기간의 활동(지난 방송·예정·마킹)을 모아서, 방송 중 → 최근 활동 순으로 정렬
  const inRange = (t) => { const x = new Date(t).getTime(); return x >= r.from && x <= r.to; };
  const activity = (c) => {
    const times = [
      ...s.history.filter((e) => e.handle === c.handle && (e.kind === 'live' || e.kind === 'premiere_start')).map((e) => e.at),
      ...s.upcoming.filter((u) => u.handle === c.handle && u.start).map((u) => u.start),
      ...s.marks.filter((m) => m.handle === c.handle).map((m) => m.at),
    ].filter(inRange).map((t) => new Date(t).getTime());
    return times.length ? Math.max(...times) : 0;
  };
  const ranked = s.channels.map((c) => ({ c, act: c.onAir ? Infinity : activity(c) })).sort((a, b) => b.act - a.act);
  const many = s.channels.length > 4;
  const quiet = ranked.filter((x) => !x.act).length;
  const shown = (many && !S.tlAll ? ranked.filter((x) => x.act) : ranked).map((x) => x.c);
  const rows = shown.map((c) => {
    const past = s.history.filter((e) => e.handle === c.handle && (e.kind === 'live' || e.kind === 'premiere_start'));
    let clips = past.map((e) => {
      const start = e.start && e.kind === 'live' ? e.start : e.at;
      const isNow = c.onAir && c.onAir.videoId === e.videoId;
      const end = isNow ? Date.now() : new Date(start).getTime() + (e.kind === 'live' ? 2 : 0.5) * 3600e3;
      return clip(pct(start), Math.max(pct(end) - pct(start), minW), isNow ? 'live' : '', e.title, e.url, `${e.channel} · ${when(start)}`);
    });
    clips = clips.concat(s.upcoming.filter((u) => u.handle === c.handle && u.start && !u.playing).map((u) =>
      clip(pct(u.start), Math.max(pct(+new Date(u.start) + 1800e3) - pct(u.start), minW), 'next', u.title, u.url, `${u.channel} · ${when(u.start)} 최초 공개`)));
    const ticks = s.marks.filter((m) => m.handle === c.handle).map((m) => {
      const x = pct(m.at);
      return x >= 0 && x <= 100 ? `<span class="tick" style="left:${x}%" title="마킹 ${when(m.at)}"></span>` : '';
    }).join('');
    return `<div class="tl-row">${clips.join('')}${ticks}</div>`;
  }).join('');
  const names = shown.map((c) => {
    const [cls] = chipState(c);
    const col = cls === 'live' ? 'var(--red)' : cls === 'soon' ? 'var(--green)' : cls === 'error' ? 'var(--amber)' : 'var(--dash)';
    return `<div class="tl-name"><span class="dot" style="background:${col}"></span><span class="ellipsis">${esc(c.name)}</span></div>`;
  }).join('');
  const nowX = pct(Date.now());
  const toggle = many && quiet ? `<button class="fchip" style="height:28px;font-size:12px" data-act="tl-all" aria-pressed="${S.tlAll}">${S.tlAll ? '활동 있는 채널만' : `조용한 채널 ${quiet}개 더 보기`}</button>` : '';
  const empty = !shown.length ? `<div class="empty-mini" style="height:100%">이 기간에 방송한 채널이 없어요</div>` : '';
  return `<section class="panel timeline ${many ? 'compact' : ''}" style="height:${tlHeight(shown.length, many)}px" aria-label="타임라인"><div class="tl-head"><span class="label">TIMELINE</span><div class="grow"></div>${toggle}
  <div class="seg" role="group" aria-label="기간">${[['day', '일'], ['week', '주'], ['month', '월']].map(([k, l]) => `<button aria-pressed="${S.scale === k}" data-act="scale" data-v="${k}">${l}</button>`).join('')}</div></div>
  ${empty || `<div class="tl-body" data-keep-scroll="tl"><div class="tl-names">${names}</div><div class="tl-grid"><div class="tl-days" style="grid-template-columns:repeat(${r.cols},minmax(0,1fr))">${days}</div>
  <div class="tl-rows">${rows}</div><span class="nowline" style="left:${nowX}%"></span></div></div>`}</section>`;
}

// 채널 수에 맞춰 타임라인 높이: 2~3개는 지금처럼, 많으면 줄을 얇게 하고 6줄까지 보이다가 스크롤
function tlHeight(n, many) {
  const row = many ? 36 : 56;
  return 40 + 28 + Math.max(1, Math.min(n, many ? 6 : 3)) * row + 8;
}

function clip(left, width, cls, label, url, tip) {
  if (left + width < 0 || left > 100) return '';
  const l = Math.max(left, 0), w = Math.min(width - (l - left), 100 - l);
  return `<button class="clip ${cls}" style="left:${l}%;width:${w}%" data-act="open" data-url="${esc(url)}" title="${esc(label)}\n${esc(tip)}"><span>${esc(label)}</span></button>`;
}

function thumbImg(id, big) {
  if (!id || !isApp) return '';
  const src = `https://i.ytimg.com/vi/${id}/${big ? 'maxresdefault' : 'mqdefault'}.jpg`;
  return `<img src="${src}" alt="" loading="lazy" onerror="if(!this.dataset.f){this.dataset.f=1;this.src='https://i.ytimg.com/vi/${id}/hqdefault.jpg'}else{this.remove()}">`;
}

// ---------------- 플레이어 ----------------
function playerInfo() {
  const id = (S.player.url.match(/[?&]v=([\w-]{11})/) || [])[1];
  const s = S.snap;
  const ch = s.channels.find((c) => c.onAir && c.onAir.videoId === id);
  const ev = s.history.find((e) => e.videoId === id) || s.upcoming.find((u) => u.videoId === id);
  return { id, live: !!ch, ch, title: ch ? ch.onAir.title : ev ? ev.title : '', channel: ch ? ch.name : ev ? ev.channel : '' };
}

function playerView() {
  const p = playerInfo(), s = S.snap;
  return `<div class="view player-view"><div class="player-bar">
    ${p.live ? '<span class="pill red">LIVE</span>' : ''}
    <div class="meta"><span class="t ellipsis">${esc(p.title || 'YouTube')}</span>${p.channel ? `<span class="s">${esc(p.channel)}</span>` : ''}</div>
    ${p.live ? `<button class="btn sm" data-act="mark" data-handle="${esc(p.ch.handle)}">${icon('flag', 16)}마킹${s.settings.markHotkey ? `<span class="kbd">${esc(s.settings.markHotkey)}</span>` : ''}</button>` : ''}
    <button class="ibtn sm" data-act="player-ext" aria-label="브라우저에서 열기" title="브라우저에서 열기">${icon('ext', 16)}</button>
    <button class="ibtn sm" data-act="player-close" aria-label="플레이어 닫기" title="플레이어 닫기">${icon('x', 16)}</button>
  </div><div id="player-slot" class="player-slot"><div class="empty-mini">불러오는 중</div></div></div>`;
}

// 플레이어 웹뷰를 화면이 비워둔 자리에 맞추기. 자리가 안 보이면 숨겨요.
let lastBounds = '';
function syncPlayer() {
  if (!isApp) return;
  const slot = document.getElementById('player-slot');
  const show = slot && S.player && !S.settingsOpen && !S.addOpen && S.snap.settings.onboarded;
  const r = show ? slot.getBoundingClientRect() : { x: 0, y: 0, width: 0, height: 0 };
  const b = [r.x, r.y, r.width, r.height].map(Math.round);
  const key = b.join(',');
  if (key === lastBounds) return;
  lastBounds = key;
  call('player_bounds', { x: b[0], y: b[1], w: b[2], h: b[3] });
}
new ResizeObserver(() => syncPlayer()).observe(document.documentElement);

// ---------------- 일정 ----------------
function scheduleView() {
  const up = S.snap.upcoming;
  if (!up.length) return `<div class="page"><div class="page-inner">${pageHead('일정', '채널에 최초 공개가 예약되면 여기에 모여요')}<div class="panel empty">${mascot('soon', 96, { bg: 'var(--panel)' })}<h3>예정된 최초 공개가 없어요</h3><p>새 최초 공개가 잡히면 바로 알려드리고 여기에 차례로 보여드릴게요.</p></div></div></div>`;
  const groups = groupBy(up, (u) => (u.playing ? '지금' : u.start ? dayLabel(u.start) : '시간 미정'));
  return `<div class="page" data-keep-scroll="page"><div class="page-inner">${pageHead('일정', `예정 ${up.length}개`)}
  ${groups.map(([g, list]) => `<div class="group-title">${esc(g)}</div><div class="panel rows">${list.map((u) => `<div class="row">
    <div class="thumb">${thumbImg(u.videoId)}</div>
    <div class="meta"><span class="t">${esc(u.title)}</span><span class="s">${esc(u.channel)} · ${u.start ? when(u.start) : '시간 미정'}</span></div>
    ${u.playing ? '<span class="pill red">최초 공개 중</span>' : u.start ? `<span class="countdown mono" data-until="${u.start}"></span>` : ''}
    <button class="btn sm" data-act="open" data-url="${esc(u.url)}">${u.playing ? '보러 가기' : '대기실 열기'}</button></div>`).join('')}</div>`).join('')}
  </div></div>`;
}

// ---------------- 마킹 ----------------
function marksView() {
  const s = S.snap;
  const live = s.channels.find((c) => c.onAir);
  const hint = `<div class="panel mark-hint">${mascot('mark', 44, { bg: 'var(--panel)' })}<div class="grow">${live
    ? `<b style="color:var(--text)">${esc(live.name)}</b> 방송 중이에요. ${s.settings.markHotkey ? `<span class="kbd">${esc(s.settings.markHotkey)}</span>를 누르거나 ` : ''}버튼을 누르면 지금 순간이 기록돼요.`
    : `방송을 보다가 ${s.settings.markHotkey ? `<span class="kbd">${esc(s.settings.markHotkey)}</span>를 누르면` : '마킹 버튼을 누르면'} 그 순간이 기록돼요. 누르면 다시보기의 그 지점이 바로 열려요.`}</div>
    ${live ? `<button class="btn red sm" data-act="mark" data-handle="${esc(live.handle)}">${icon('flag', 16)}지금 마킹</button>` : ''}</div>`;
  if (!s.marks.length) return `<div class="page"><div class="page-inner">${pageHead('마킹', '')}${hint}<div class="panel empty">${mascot('mark', 96, { bg: 'var(--panel)' })}<h3>아직 마킹한 순간이 없어요</h3><p>좋았던 장면을 놓치지 않게, 방송 중에 단축키 한 번만 눌러주세요.</p></div></div></div>`;
  const byVideo = groupBy(s.marks, (m) => m.videoId);
  return `<div class="page" data-keep-scroll="page"><div class="page-inner">${pageHead('마킹', `${s.marks.length}개`)}${hint}
  ${byVideo.map(([, list]) => {
    const m0 = list[0];
    const rows = [...list].sort((a, b) => (a.offsetSec ?? 0) - (b.offsetSec ?? 0)).map((m) => `<div class="markrow">
      <span class="flag">${icon('flag', 14)}</span>
      <button class="tc mono" data-act="open" data-url="${esc(m.url)}" title="이 지점부터 보기">${m.offsetSec != null ? clock(m.offsetSec) : hhmm(m.at)}</button>
      <input class="note" data-note="${esc(m.id)}" value="${esc(m.note)}" placeholder="메모 남기기" maxlength="500" aria-label="메모">
      <button class="ibtn sm" data-act="copy" data-url="${esc(m.url)}" aria-label="링크 복사" title="링크 복사">${icon('copy', 16)}</button>
      <button class="ibtn sm" data-act="del-mark" data-id="${esc(m.id)}" aria-label="삭제" title="삭제">${icon('trash', 16)}</button></div>`).join('');
    return `<div class="panel broadcast"><div class="bc-head"><div class="thumb sm">${thumbImg(m0.videoId)}</div>
      <div class="meta"><span class="t ellipsis">${esc(m0.title)}</span><span class="s">${esc(m0.channel)} · ${dayLabel(m0.at)} 방송 · ${list.length}개</span></div>
      <button class="btn sm" data-act="open" data-url="https://www.youtube.com/watch?v=${esc(m0.videoId)}">다시보기</button></div>${rows}</div>`;
  }).join('')}</div></div>`;
}

// ---------------- 아카이브 ----------------
const KIND = { live: ['라이브', 'red'], premiere_start: ['최초 공개', 'red'], premiere_scheduled: ['공개 예약', 'green'], test: ['테스트', 'gray'] };
function archiveView() {
  const s = S.snap;
  const list = s.history.filter((e) => S.filter === 'all' || (S.filter === 'live' ? e.kind === 'live' : e.kind !== 'live'));
  const filters = [['all', '전체'], ['live', '라이브'], ['premiere', '최초 공개']].map(([k, l]) => `<button class="fchip" aria-pressed="${S.filter === k}" data-act="filter" data-v="${k}">${l}</button>`).join('');
  const head = `<div class="page-head"><h2>아카이브</h2><span class="sub">받은 알림 ${s.history.length}개</span><div class="grow"></div><div class="filters">${filters}</div>
    ${s.history.length ? `<button class="ibtn sm" data-act="clear-history" aria-label="기록 지우기" title="기록 지우기">${icon('trash', 16)}</button>` : ''}</div>`;
  if (!list.length) return `<div class="page"><div class="page-inner">${head}<div class="panel empty">${mascot('sleep', 96, { bg: 'var(--panel)' })}<h3>아직 받은 알림이 없어요</h3><p>알림을 받으면 여기에 차곡차곡 쌓여요.</p></div></div></div>`;
  const groups = groupBy(list, (e) => dayLabel(e.at));
  return `<div class="page" data-keep-scroll="page"><div class="page-inner">${head}
  ${groups.map(([g, l]) => `<div class="group-title">${esc(g)}</div><div class="panel rows">${l.map((e) => {
    const [k, col] = KIND[e.kind] || ['알림', 'gray'];
    return `<div class="row"><div class="thumb sm">${thumbImg(e.videoId)}</div><div class="meta"><span class="t ellipsis">${esc(e.title)}</span>
    <span class="s">${esc(e.channel)} · ${hhmm(e.at)}${e.kind === 'premiere_scheduled' && e.start ? ` · ${when(e.start)} 공개` : ''}</span></div>
    <span class="pill ${col}">${k}</span><button class="ibtn sm" data-act="open" data-url="${esc(e.url)}" aria-label="열기" title="유튜브에서 열기">${icon('ext', 16)}</button></div>`;
  }).join('')}</div>`).join('')}</div></div>`;
}

function pageHead(t, sub) {
  return `<div class="page-head"><h2>${t}</h2>${sub ? `<span class="sub">${esc(sub)}</span>` : ''}</div>`;
}

function groupBy(list, key) {
  const m = new Map();
  list.forEach((x) => { const k = key(x); if (!m.has(k)) m.set(k, []); m.get(k).push(x); });
  return [...m.entries()];
}

// ---------------- 설정 ----------------
const SECTIONS = [['channels', '채널', 'video'], ['alerts', '알림', 'bell'], ['general', '일반', 'monitor'], ['about', '정보', 'info']];
function settingsView() {
  const sec = SECTIONS.map(([k, l, i]) => `<button aria-current="${S.setSec === k}" data-act="set-sec" data-v="${k}">${icon(i, 18)}${l}</button>`).join('');
  return `${titlebar('설정')}<div class="set-body"><nav class="set-nav" aria-label="설정 항목"><button data-act="settings-close" style="color:var(--text)">${icon('chevL', 18)}돌아가기</button><div style="height:8px"></div>${sec}</nav>
  <div class="set-main" data-keep-scroll="set"><div class="page-inner">${({ channels: setChannels, alerts: setAlerts, general: setGeneral, about: setAbout })[S.setSec]()}</div></div></div>`;
}

function sw(key, on, label) {
  return `<button class="switch" role="switch" aria-checked="${on}" aria-label="${esc(label)}" data-act="toggle" data-k="${key}"></button>`;
}
function srow(t, s, ctrl) {
  return `<div class="srow"><div class="meta"><span class="t">${t}</span>${s ? `<span class="s">${s}</span>` : ''}</div>${ctrl}</div>`;
}

function channelRows(withControls = true) {
  return S.snap.channels.map((c) => {
    const cfg = S.snap.settings.channels.find((x) => x.handle === c.handle) || {};
    return `<div class="chrow"><div class="avatar">${c.avatar && isApp ? `<img src="${esc(c.avatar)}" alt="">` : esc((c.name || '?').slice(0, 1))}</div>
    <div class="meta">${withControls ? `<span style="display:flex;align-items:center;gap:2px"><input class="name-input" data-rename="${esc(c.handle)}" value="${esc(cfg.name || '')}" placeholder="${esc(c.name)}" aria-label="${esc(c.name)} 표시 이름" title="눌러서 이름 바꾸기"><button class="ibtn sm" style="width:28px;height:28px;flex-shrink:0" data-act="edit-name" data-h="${esc(c.handle)}" aria-label="이름 바꾸기" title="이름 바꾸기">${icon('edit', 14)}</button></span>` : `<span class="t">${esc(c.name)}</span>`}
    <span class="s">${esc(c.handle)}${c.status === 'error' ? ` · <span style="color:var(--amber-text)">${esc(c.error || '확인 실패')}</span>` : ''}</span></div>
    ${withControls ? `<button class="mini-toggle r" aria-pressed="${c.live}" data-act="ch-flag" data-h="${esc(c.handle)}" data-k="live">라이브</button>
    <button class="mini-toggle g" aria-pressed="${c.premiere}" data-act="ch-flag" data-h="${esc(c.handle)}" data-k="premiere">최초 공개</button>
    <button class="switch" role="switch" aria-checked="${c.enabled}" aria-label="${esc(c.name)} 알림" data-act="ch-flag" data-h="${esc(c.handle)}" data-k="enabled"></button>` : ''}
    <button class="ibtn sm" data-act="remove-ch" data-h="${esc(c.handle)}" aria-label="${esc(c.name)} 삭제" title="삭제">${icon('trash', 16)}</button></div>`;
  }).join('');
}

function addLine(id) {
  return `<div class="add-line"><input class="input" id="${id}" placeholder="채널 주소 또는 @핸들 (예: youtube.com/@RESCENE_official)" aria-label="채널 주소" autocomplete="off" spellcheck="false">
  <button class="btn primary" data-act="add-submit" data-for="${id}" style="height:40px">추가</button></div><div class="field-err" role="alert">${esc(S.addErr)}</div>`;
}

function setChannels() {
  return `${pageHead('채널', '라이브와 최초 공개 중 받을 알림을 채널마다 고를 수 있어요')}
  <div>${addLine('add-set')}</div>
  ${S.snap.channels.length ? `<div class="panel onb-list">${channelRows()}</div>` : ''}`;
}

function setAlerts() {
  const s = S.snap.settings;
  return `${pageHead('알림', '')}<div class="panel section">
  ${srow('알림 소리', '알림이 뜰 때 짧은 소리를 내요', sw('sound', s.sound, '알림 소리'))}
  ${srow('알림 유지 시간', '마우스를 올려두면 사라지지 않아요', `<select class="select" data-set="popupSeconds">${[10, 20, 30, 60, 120].map((v) => `<option value="${v}" ${s.popupSeconds === v ? 'selected' : ''}>${v < 60 ? `${v}초` : `${v / 60}분`}</option>`).join('')}</select>`)}
  ${srow('최초 공개 예약도 알리기', '새 최초 공개가 잡히는 순간에도 알려요', sw('alertScheduled', s.alertScheduled, '최초 공개 예약 알림'))}
  ${srow('전체화면일 때는 미뤄두기', '게임이나 전체화면 영상 중에는 기다렸다가 끝나면 알려요', sw('deferFullscreen', s.deferFullscreen, '전체화면일 때 미뤄두기'))}
  ${srow('방송을 바로 열기', '시작 알림과 함께 브라우저에서 방송을 자동으로 열어요', sw('autoOpen', s.autoOpen, '방송 자동으로 열기'))}
  ${srow('테스트 알림', '알림이 어떻게 보이는지 확인해요', `<button class="btn sm" data-act="test">보내기</button>`)}
  </div>
  <div class="panel section">
  ${srow('마킹 단축키', '방송 중 이 키를 누르면 그 순간을 기록해요. 다른 프로그램을 쓰는 중에도 돼요.', `<button class="hotkey mono ${S.listening ? 'listening' : ''}" data-act="hotkey">${S.listening ? '키를 눌러주세요' : esc(s.markHotkey || '없음')}</button>`)}
  </div>`;
}

function setGeneral() {
  const s = S.snap.settings;
  return `${pageHead('일반', '')}<div class="panel section">
  ${srow('컴퓨터를 켤 때 실행', '트레이에서 조용히 시작해요', sw('launchAtStartup', s.launchAtStartup, '시작 시 실행'))}
  ${srow('방송을 앱 안에서 보기', '끄면 기본 브라우저로 열어요. 앱 안 플레이어에서도 채팅과 댓글을 쓸 수 있어요(유튜브 로그인 필요)', sw('openInApp', s.openInApp !== false, '방송을 앱 안에서 보기'))}
  ${srow('바깥 브라우저', '브라우저에서 열 때 쓸 브라우저예요', `<select class="select" data-set="browser">${[['default', '윈도우 기본 브라우저'], ['chrome', 'Chrome'], ['edge', 'Edge']].filter(([v]) => v === 'default' || S.browsers.includes(v) || s.browser === v).map(([v, l]) => `<option value="${v}" ${(s.browser || 'default') === v ? 'selected' : ''}>${l}</option>`).join('')}</select>`)}
  ${srow('확인 주기', '짧을수록 빨리 알지만 요청이 늘어요', `<select class="select" data-set="intervalSec">${[30, 60, 120, 300].map((v) => `<option value="${v}" ${s.intervalSec === v ? 'selected' : ''}>${v < 60 ? `${v}초` : `${v / 60}분`}마다</option>`).join('')}</select>`)}
  ${srow('테마', '', `<select class="select" data-set="theme">${[['system', '시스템 설정 따르기'], ['dark', '어둡게'], ['light', '밝게']].map(([v, l]) => `<option value="${v}" ${s.theme === v ? 'selected' : ''}>${l}</option>`).join('')}</select>`)}
  </div>`;
}

function setAbout() {
  return `${pageHead('정보', '')}<div class="panel about">${mascot('watch', 72, { bg: 'var(--panel)' })}<div class="meta"><span class="t" style="font-size:16px;font-weight:700">ON SCENE ${esc(S.snap.version)}</span>
  <span class="s">비공식 팬 제작 · 비상업 · 유튜브와 관련 없는 개인 프로젝트예요</span><span class="s">아무 데이터도 수집하거나 보내지 않아요. 모든 기록은 이 컴퓨터에만 저장돼요.</span></div></div>
  <div class="panel section">${srow('업데이트', S.update ? `새 버전 ${esc(S.update.version)}이 있어요` : '새 버전이 나오면 자동으로 알려드려요', `<button class="btn sm" data-act="${S.update ? 'install-update' : 'check-update'}">${S.update ? '지금 업데이트' : '확인'}</button>`)}${srow('오류 기록', '문제가 생기면 이 파일을 보내주세요', `<button class="btn sm" data-act="open-log">폴더 열기</button>`)}${srow('글꼴', 'Noto Sans KR · SIL Open Font License', '')}${srow('앱 종료', '트레이에서도 사라지고 알림이 멈춰요', `<button class="btn sm" data-act="quit">종료</button>`)}</div>`;
}

// ---------------- 채널 추가 창 ----------------
function addModal() {
  return `<div class="modal-bg" data-act="add-close"></div><div class="modal" role="dialog" aria-modal="true" aria-labelledby="add-title">
  <div style="display:flex;align-items:center;gap:12px">${mascot('watch', 44, { bg: 'var(--panel)' })}<h2 id="add-title" class="grow" style="margin:0;font-size:18px">채널 추가</h2>
  <button class="ibtn sm" data-act="add-close" aria-label="닫기">${icon('x', 16)}</button></div>
  <div>${addLine('add-quick')}</div>
  <div style="font-size:12.5px;color:var(--muted)">이름이나 알림 종류는 설정 > 채널에서 바꿀 수 있어요</div></div>`;
}

// ---------------- 첫 실행 ----------------
function onboarding() {
  const s = S.snap, step = S.onb;
  const steps = `<div class="steps" aria-hidden="true">${[0, 1, 2].map((i) => `<i class="${i <= step ? 'on' : ''}"></i>`).join('')}</div>`;
  let card;
  if (step === 0) {
    card = `${mascot('watch', 96, { bg: 'var(--bg)' })}${steps}<h1>어떤 채널을 지켜볼까요?</h1><p>유튜브 채널 주소나 @핸들을 넣어주세요. 나중에 설정에서 더 추가할 수 있어요.</p>
    <div>${addLine('add-onb')}</div>${s.channels.length ? `<div class="panel onb-list">${channelRows(false)}</div>` : ''}
    <div class="onb-foot"><button class="btn primary" data-act="onb-next" ${s.channels.length ? '' : 'disabled'}>다음</button></div>`;
  } else if (step === 1) {
    card = `${mascot('found', 96, { bg: 'var(--bg)' })}${steps}<h1>켜지면 이렇게 알려드려요</h1><p>화면 오른쪽 아래에 썸네일과 함께 알림이 떠요. 지금 한 번 받아보세요.</p>
    <div class="panel section">${srow('테스트 알림', '오른쪽 아래를 봐주세요', `<button class="btn sm" data-act="test">보내기</button>`)}${srow('알림 소리', '', sw('sound', s.settings.sound, '알림 소리'))}</div>
    <div class="onb-foot"><button class="btn" data-act="onb-prev">이전</button><button class="btn primary" data-act="onb-next">다음</button></div>`;
  } else {
    card = `${mascot('sleep', 96, { bg: 'var(--bg)' })}${steps}<h1>켜두기만 하면 끝이에요</h1><p>창을 닫아도 트레이에서 계속 지켜봐요. 방송 중에 <span class="kbd">${esc(s.settings.markHotkey)}</span>를 누르면 그 순간을 마킹해요.</p>
    <div class="panel section">${srow('컴퓨터를 켤 때 실행', '트레이에서 조용히 시작해요', sw('launchAtStartup', s.settings.launchAtStartup, '시작 시 실행'))}</div>
    <div class="onb-foot"><button class="btn" data-act="onb-prev">이전</button><button class="btn primary" data-act="onb-done">시작하기</button></div>`;
  }
  return `<div class="onb">${titlebar(' ')}<div class="onb-body"><div class="onb-card">${card}</div></div></div>`;
}

// ---------------- 동작 ----------------
async function saveSettings(patch) {
  const next = { ...S.snap.settings, ...patch };
  S.snap.settings = next;
  render();
  try { await call('save_settings', { settings: next }); } catch (e) { toast(String(e)); refresh(); }
}

async function refresh() {
  S.snap = await call('get_snapshot');
  render();
}

let toastTimer;
function toast(msg) {
  document.querySelector('.toast')?.remove();
  const el = document.createElement('div');
  el.className = S.tab === 'player' && S.player ? 'toast top' : 'toast'; el.setAttribute('role', 'status'); el.textContent = msg;
  document.body.appendChild(el);
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => el.remove(), 2400);
}

async function addChannel(inputId) {
  const el = document.getElementById(inputId);
  const v = el?.value.trim();
  if (!v) { el?.focus(); return; }
  try {
    await call('add_channel', { input: v });
    S.addErr = '';
    el.value = '';
    el.blur();
    if (inputId === 'add-quick') { S.addOpen = false; toast('채널을 추가했어요. 1분 안에 확인을 시작해요'); }
    await refresh();
    document.getElementById(inputId)?.focus();
  } catch (e) {
    S.addErr = String(e);
    el.blur();
    render();
    document.getElementById(inputId)?.focus();
  }
}

const actions = {
  tab: (el) => { S.tab = el.dataset.v; render(); },
  scale: (el) => { S.scale = el.dataset.v; render(); },
  filter: (el) => { S.filter = el.dataset.v; render(); },
  open: (el) => openUrl(el.dataset.url, el.dataset.ext === '1'),
  theme: () => saveSettings({ theme: document.documentElement.dataset.theme === 'dark' ? 'light' : 'dark' }),
  settings: () => { S.settingsOpen = true; render(); },
  'settings-close': () => { S.settingsOpen = false; S.listening = false; render(); },
  'set-sec': (el) => { S.setSec = el.dataset.v; S.listening = false; render(); },
  'add-channel': () => { S.addOpen = true; S.addErr = ''; render(); document.getElementById('add-quick')?.focus(); },
  'add-close': () => { S.addOpen = false; S.addErr = ''; render(); },
  'tl-all': () => { S.tlAll = !S.tlAll; render(); },
  'edit-name': (el) => { const i = document.querySelector(`[data-rename="${CSS.escape(el.dataset.h)}"]`); i?.focus(); i?.select(); },
  'add-submit': (el) => addChannel(el.dataset.for),
  'check-now': () => call('check_now'),
  pause: () => { const p = !S.snap.settings.paused; saveSettings({ paused: p }); toast(p ? '알림을 잠시 멈췄어요' : '알림을 다시 켰어요'); },
  mark: async (el) => { try { await call('add_mark', { handle: el.dataset.handle || null }); toast('마킹했어요'); } catch (e) { toast(String(e)); } },
  copy: async (el) => { try { await navigator.clipboard.writeText(el.dataset.url); toast('링크를 복사했어요'); } catch { toast('복사하지 못했어요'); } },
  'del-mark': (el) => call('delete_mark', { id: el.dataset.id }),
  'clear-history': () => { if (confirmTwice('clear')) call('clear_history'); },
  toggle: (el) => saveSettings({ [el.dataset.k]: el.getAttribute('aria-checked') !== 'true' }),
  'ch-flag': (el) => call('update_channel', { handle: el.dataset.h, patch: { [el.dataset.k]: el.getAttribute('aria-pressed') === 'false' || el.getAttribute('aria-checked') === 'false' } }),
  'remove-ch': (el) => { if (confirmTwice('rm:' + el.dataset.h)) call('remove_channel', { handle: el.dataset.h }); },
  test: () => (isApp ? call('test_alert') : toast('앱에서 실행하면 오른쪽 아래에 알림이 떠요')),
  hotkey: () => { S.listening = !S.listening; render(); },
  quit: () => call('quit_app'),
  'legacy-off': async () => { try { await call('disable_legacy'); S.legacy = false; render(); toast('다음부터 예전 버전은 실행되지 않아요. 트레이에 남은 예전 아이콘은 종료해 주세요.'); } catch (e) { toast(String(e)); } },
  'play-here': (el) => { S.playWhere = 'stage'; openUrl(el.dataset.url); },
  'play-big': () => { S.player.where = 'tab'; S.tab = 'player'; lastBounds = ''; render(); },
  'player-close': () => { call('player_close'); S.player = null; S.tab = 'home'; lastBounds = ''; render(); },
  'player-ext': async () => { const u = (await call('player_url')) || S.player.url; openUrl(u, true); },
  'open-log': () => call('open_log_folder').catch((e) => toast(String(e))),
  'check-update': async () => {
    try { const u = await call('check_update'); S.update = u; render(); toast(u ? `새 버전 ${u.version}이 있어요` : '지금이 최신 버전이에요'); } catch (e) { toast(String(e)); }
  },
  'install-update': async () => {
    S.updating = true; render(); toast('새 버전을 내려받는 중이에요');
    try { await call('install_update'); } catch (e) { S.updating = false; render(); toast(String(e)); }
  },
  'onb-next': () => { S.onb = Math.min(S.onb + 1, 2); S.addErr = ''; render(); },
  'onb-prev': () => { S.onb = Math.max(S.onb - 1, 0); render(); },
  'onb-done': () => saveSettings({ onboarded: true }),
  'win-min': () => currentWindow()?.minimize(),
  'win-max': () => currentWindow()?.toggleMaximize(),
  'win-close': () => currentWindow()?.hide(),
};

// 실수로 지우지 않게 두 번 누르기
let armed = null, armTimer;
function confirmTwice(key) {
  if (armed === key) { armed = null; return true; }
  armed = key; clearTimeout(armTimer); armTimer = setTimeout(() => (armed = null), 3000);
  toast('한 번 더 누르면 지워져요');
  return false;
}

document.addEventListener('click', (e) => {
  const el = e.target.closest('[data-act]');
  if (!el || el.disabled) return;
  const fn = actions[el.dataset.act];
  if (fn) { e.preventDefault(); fn(el); }
});

document.addEventListener('change', (e) => {
  const el = e.target;
  if (el.dataset.set) {
    const v = ['theme', 'browser'].includes(el.dataset.set) ? el.value : Number(el.value);
    saveSettings({ [el.dataset.set]: v });
  }
});

document.addEventListener('focusout', (e) => {
  const el = e.target;
  if (el.dataset.note !== undefined) call('update_mark_note', { id: el.dataset.note, note: el.value });
  if (el.dataset.rename !== undefined) {
    const cfg = S.snap.settings.channels.find((c) => c.handle === el.dataset.rename);
    if (cfg && (cfg.name || '') !== el.value.trim()) call('update_channel', { handle: el.dataset.rename, patch: { name: el.value } });
  }
  setTimeout(() => { if (S.pending && !document.activeElement?.matches?.('input')) render(); }, 0);
});

document.addEventListener('keydown', (e) => {
  if (S.listening) {
    e.preventDefault();
    if (e.key === 'Escape') { S.listening = false; render(); return; }
    if (e.key === 'Backspace' || e.key === 'Delete') { S.listening = false; saveSettings({ markHotkey: '' }); return; }
    if (['Control', 'Shift', 'Alt', 'Meta'].includes(e.key)) return;
    const mods = [e.ctrlKey && 'Ctrl', e.altKey && 'Alt', e.shiftKey && 'Shift'].filter(Boolean);
    if (!mods.length) { toast('Ctrl, Alt, Shift 중 하나와 같이 눌러주세요'); return; }
    let k = e.code.startsWith('Key') ? e.code.slice(3) : e.code.startsWith('Digit') ? e.code.slice(5) : /^F\d+$/.test(e.key) ? e.key : null;
    if (!k) { toast('글자, 숫자, F1~F12 키를 써주세요'); return; }
    S.listening = false;
    saveSettings({ markHotkey: [...mods, k].join('+') });
    return;
  }
  const el = e.target;
  if (e.key === 'Enter' && el.id?.startsWith('add-')) { e.preventDefault(); addChannel(el.id); }
  else if (e.key === 'Enter' && el.matches('.note, .name-input')) el.blur();
  else if (e.key === 'Escape' && S.addOpen) { S.addOpen = false; render(); }
  else if (e.key === 'Escape' && S.settingsOpen && !el.matches('input')) { S.settingsOpen = false; render(); }
});

// 1초마다 경과 시간·남은 시간만 고치기 (화면 전체는 다시 그리지 않음)
function tickClocks() {
  const now = Date.now();
  document.querySelectorAll('[data-since]').forEach((el) => (el.textContent = clock((now - new Date(el.dataset.since)) / 1000)));
  document.querySelectorAll('[data-until]').forEach((el) => {
    const s = (new Date(el.dataset.until) - now) / 1000;
    el.textContent = s <= 0 ? '곧 시작' : s < 86400 ? `${clock(s)} 남음` : relative(el.dataset.until, now);
  });
}
setInterval(tickClocks, 1000);
setInterval(() => { if (S.snap && !document.hidden) render(); }, 30000);
matchMedia('(prefers-color-scheme: dark)').addEventListener('change', render);

(async function init() {
  S.snap = await call('get_snapshot');
  S.legacy = await call('legacy_status').catch(() => false);
  render();
  on('snapshot', (snap) => { S.snap = snap; render(); });
  on('update', (u) => { S.update = u; render(); });
  on('notice', (m) => toast(m));
  on('player-open', (url) => {
    const where = S.playWhere || 'tab';
    S.playWhere = null;
    S.player = { url, where };
    if (where === 'tab') S.tab = 'player'; else S.tab = 'home';
    S.settingsOpen = false; S.addOpen = false; lastBounds = ''; render();
  });
  S.browsers = await call('browsers_installed').catch(() => []);
})();
