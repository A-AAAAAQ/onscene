// 브라우저에서 화면만 미리 볼 때 쓰는 가짜 백엔드. 실제 앱에서는 불리지 않아요.
// 주소 뒤에 ?empty 를 붙이면 첫 실행 화면, ?quiet 를 붙이면 방송 없는 상태로 보여줘요.

const q = new URLSearchParams(location.search);
const now = Date.now();
const iso = (ms) => new Date(ms).toISOString();
const H = 3600e3, D = 86400e3;
const listeners = {};

const vid = (n) => `MOCKVIDEO${String(n).padStart(2, '0')}`;
const ev = (n, kind, handle, channel, title, at, start) => ({
  id: `${kind}:${vid(n)}`, kind, handle, channel, title, videoId: vid(n),
  url: `https://www.youtube.com/watch?v=${vid(n)}`, thumb: '', at: iso(at), start: start ? iso(start) : null,
});

const live = !q.has('quiet');
const snap = {
  version: '0.1.0',
  checking: false,
  lastRun: iso(now - 20e3),
  nextRun: iso(now + 40e3),
  settings: {
    intervalSec: 60, popupSeconds: 20, sound: true, theme: q.get('theme') || 'dark', launchAtStartup: true,
    autoOpen: false, alertScheduled: true, markHotkey: 'Ctrl+Shift+M', onboarded: !q.has('empty'), paused: false, deferFullscreen: true, openInApp: true, browser: 'default',
    channels: q.has('empty') ? [] : [
      { handle: '@RESCENE_official', name: '리센느', live: true, premiere: true, enabled: true },
      { handle: '@helloiamwoninicetomeetyou', name: '원이', live: false, premiere: true, enabled: true },
    ],
  },
  channels: [],
  upcoming: q.has('empty') ? [] : [
    { videoId: vid(11), handle: '@helloiamwoninicetomeetyou', channel: '원이', title: '[영상 제목]', url: '#', thumb: '', start: iso(now + 5 * H), playing: false },
    { videoId: vid(12), handle: '@RESCENE_official', channel: '리센느', title: '[뮤직비디오 제목]', url: '#', thumb: '', start: iso(now + 2 * D + 3 * H), playing: false },
  ],
  history: q.has('empty') ? [] : [
    ...(live ? [ev(1, 'live', '@RESCENE_official', '리센느', '[라이브 방송 제목]', now - 47 * 60e3, now - 48 * 60e3)] : []),
    ev(11, 'premiere_scheduled', '@helloiamwoninicetomeetyou', '원이', '[영상 제목]', now - 2 * H, now + 5 * H),
    ev(2, 'live', '@RESCENE_official', '리센느', '[지난 방송 제목]', now - 2 * D - 4 * H),
    ev(3, 'premiere_start', '@helloiamwoninicetomeetyou', '원이', '[지난 영상 제목]', now - 3 * D - 2 * H),
    ev(4, 'live', '@RESCENE_official', '리센느', '[지난 방송 제목]', now - 5 * D - 1 * H),
  ],
  marks: [],
};
const mark = (n, video, title, ch, offset, at, note) => ({
  id: `m${n}`, at: iso(at), handle: '@RESCENE_official', channel: ch, title, videoId: video, offsetSec: offset, note,
  url: `https://www.youtube.com/watch?v=${video}&t=${offset}s`, thumb: '',
});
if (!q.has('empty')) {
  snap.marks = [
    ...(live ? [mark(1, vid(1), '[라이브 방송 제목]', '리센느', 1460, now - 23 * 60e3, '')] : []),
    mark(2, vid(2), '[지난 방송 제목]', '리센느', 3720, now - 2 * D - 3 * H, '[메모]'),
    mark(3, vid(2), '[지난 방송 제목]', '리센느', 812, now - 2 * D - 3.8 * H, ''),
  ];
}

if (q.has('many')) {
  ['아이브', '르세라핌', '뉴진스', '엔믹스', '키키', '하츠투하츠', '이즈나', '아일릿'].forEach((n, i) =>
    snap.settings.channels.push({ handle: '@ch' + i + 'xx', name: n, live: true, premiere: true, enabled: true }));
  snap.history.push(ev(30, 'live', '@ch2xx', '뉴진스', '[지난 방송 제목]', now - D - 3 * H), ev(31, 'live', '@ch5xx', '하츠투하츠', '[지난 방송 제목]', now - 2 * D));
}

function views() {
  snap.channels = snap.settings.channels.map((c, i) => {
    const onAir = live && i === 0 ? { videoId: vid(1), title: '[라이브 방송 제목]', url: '#', thumb: '', startedAt: iso(now - 48 * 60e3) } : null;
    return {
      handle: c.handle, name: c.name || c.handle, avatar: null, enabled: c.enabled, live: c.live, premiere: c.premiere,
      status: !c.enabled ? 'idle' : q.has('error') && i === 1 ? 'error' : onAir ? 'live' : 'idle',
      onAir, lastChecked: iso(now - 20e3),
      lastLive: (snap.history.find((e) => e.handle === c.handle && (e.kind === 'live' || e.kind === 'premiere_start')) || {}).at || null,
      error: q.has('error') && i === 1 ? '인터넷 연결 안 됨' : null, failures: 0,
    };
  });
  return structuredClone(snap);
}

function emit(name, payload) {
  (listeners[name] || []).forEach((fn) => fn(payload));
}

export function mockOn(name, fn) {
  (listeners[name] ||= []).push(fn);
}

export async function mockCall(cmd, a) {
  switch (cmd) {
    case 'get_snapshot': return views();
    case 'add_channel': {
      const h = a.input.includes('@') ? '@' + a.input.split('@').pop().split(/[/?#]/)[0] : '@' + a.input.trim();
      if (!/^@[\w.\-]{3,30}$/.test(h)) throw '유튜브 채널 주소나 @핸들을 넣어주세요';
      if (snap.settings.channels.some((c) => c.handle.toLowerCase() === h.toLowerCase())) throw '이미 추가된 채널이에요';
      snap.settings.channels.push({ handle: h, name: null, live: true, premiere: true, enabled: true });
      break;
    }
    case 'remove_channel': snap.settings.channels = snap.settings.channels.filter((c) => c.handle !== a.handle); break;
    case 'update_channel': Object.assign(snap.settings.channels.find((c) => c.handle === a.handle) || {}, a.patch); break;
    case 'save_settings': snap.settings = a.settings; break;
    case 'add_mark': {
      if (!live) throw '지금 켜진 방송이 없어요';
      const m = mark(Date.now(), vid(1), '[라이브 방송 제목]', '리센느', Math.round((Date.now() - now) / 1000) + 2870, Date.now(), '');
      snap.marks.unshift(m);
      emit('snapshot', views());
      return m;
    }
    case 'update_mark_note': snap.marks.find((m) => m.id === a.id).note = a.note; break;
    case 'delete_mark': snap.marks = snap.marks.filter((m) => m.id !== a.id); break;
    case 'clear_history': snap.history = []; break;
    case 'legacy_status': return q.has('legacy');
    case 'browsers_installed': return ['chrome'];
    default: return null;
  }
  setTimeout(() => emit('snapshot', views()), 0);
  return null;
}
