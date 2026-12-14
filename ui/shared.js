// 메인 창과 알림 창이 같이 쓰는 것들: 백엔드 연결, 빼꼼이, 아이콘, 시간 표시

const T = window.__TAURI__;
export const isApp = !!T;

export async function call(cmd, args = {}) {
  if (T) return T.core.invoke(cmd, args);
  const { mockCall } = await import('./mock.js');
  return mockCall(cmd, args);
}

export async function on(event, fn) {
  if (T) return T.event.listen(event, (e) => fn(e.payload));
  const { mockOn } = await import('./mock.js');
  mockOn(event, fn);
}

export function currentWindow() {
  return T ? T.window.getCurrentWindow() : null;
}

/** 방송·채널 열기. 설정에 따라 앱 안 플레이어 또는 브라우저. external이면 항상 브라우저. */
export function openUrl(url, external = false) {
  if (!url || url === '#') return;
  if (T) return call('open_video_cmd', { url, external });
  window.open(url, '_blank', 'noopener');
}

// ---------- 빼꼼이 ----------
const RED = '#F0303A', GREEN = '#2FCB7E';
const BASE = 'M28 142C26 102 54 68 96 64C134 60 168 90 172 142Z';
const UP = 'M34 142C30 88 58 46 98 42C138 38 168 76 166 142Z';
const LOW = 'M24 142C24 116 54 96 96 94C138 92 174 112 176 142Z';
const line = (f) => `<rect x="16" y="148" width="168" height="8" rx="4" fill="${f}"/>`;
const xEye = (cx, cy, s, c, w) => `<path d="M${cx - s} ${cy - s}L${cx + s} ${cy + s}M${cx + s} ${cy - s}L${cx - s} ${cy + s}" stroke="${c}" stroke-width="${w}" stroke-linecap="round"/>`;
const FACES = {
  watch: (f, b) => `<path d="${BASE}" fill="${f}"/><g class="eyes"><ellipse cx="90" cy="102" rx="15" ry="19" fill="${b}"/><ellipse cx="127" cy="98" rx="9.5" ry="12.5" fill="${RED}"/></g>`,
  found: (f, b) => `<path d="${UP}" fill="${f}"/><ellipse cx="88" cy="84" rx="17" ry="21" fill="${b}"/><ellipse cx="128" cy="80" rx="11.5" ry="14.5" fill="${RED}"/><rect x="158" y="12" width="8" height="22" rx="4" fill="${RED}"/><circle cx="162" cy="42" r="4.5" fill="${RED}"/>`,
  soon: (f, b) => `<path d="${BASE}" fill="${f}"/><g class="eyes"><ellipse cx="90" cy="102" rx="15" ry="19" fill="${b}"/><ellipse cx="127" cy="98" rx="9.5" ry="12.5" fill="${GREEN}"/></g>`,
  mark: (f, b) => `<path d="${BASE}" fill="${f}"/><path d="M76 106Q90 92 104 106" fill="none" stroke="${b}" stroke-width="7" stroke-linecap="round"/><ellipse cx="127" cy="98" rx="9.5" ry="12.5" fill="${RED}"/><path d="M181 148V104" stroke="${f}" stroke-width="4" stroke-linecap="round"/><path d="M183 104L198 111L183 118Z" fill="${RED}"/>`,
  sleep: (f, b) => `<path d="${LOW}" fill="${f}"/><path d="M76 120Q90 130 104 120" fill="none" stroke="${b}" stroke-width="6" stroke-linecap="round"/><path d="M119 118Q127 124 135 118" fill="none" stroke="${b}" stroke-width="5" stroke-linecap="round"/><path d="M146 62H160L146 78H160" fill="none" stroke="${f}" stroke-width="4" stroke-linecap="round" stroke-linejoin="round"/><path d="M164 44H172L164 54H172" fill="none" stroke="${f}" stroke-width="3" stroke-linecap="round" stroke-linejoin="round"/>`,
  off: (f, b) => `<path d="${BASE}" fill="${f}"/>${xEye(90, 102, 10, b, 6)}${xEye(127, 98, 7, b, 5)}`,
};

/** 빼꼼이 SVG. fg/bg는 CSS 변수를 그대로 받을 수 있어요. */
export function mascot(face = 'watch', size = 64, { fg = 'var(--text)', bg = 'var(--panel)', ground = true, label = '' } = {}) {
  const h = ground ? 200 : 148;
  const a = label ? `role="img" aria-label="${esc(label)}"` : 'aria-hidden="true"';
  return `<svg class="mascot m-${face}" width="${size}" height="${Math.round((size * h) / 200)}" viewBox="0 0 200 ${h}" ${a}>${FACES[face](fg, bg)}${ground ? line(fg) : ''}</svg>`;
}

export function logoTile(size = 30) {
  return `<svg width="${size}" height="${size}" viewBox="0 0 200 200" aria-hidden="true"><rect width="200" height="200" rx="44" fill="var(--logo-bg)"/>${FACES.watch('var(--text)', 'var(--logo-bg)')}${line('var(--text)')}</svg>`;
}

// ---------- 아이콘 ----------
const I = {
  gear: 'M12.22 2h-.44a2 2 0 0 0-2 2v.18a2 2 0 0 1-1 1.73l-.43.25a2 2 0 0 1-2 0l-.15-.08a2 2 0 0 0-2.73.73l-.22.38a2 2 0 0 0 .73 2.73l.15.1a2 2 0 0 1 1 1.72v.51a2 2 0 0 1-1 1.74l-.15.09a2 2 0 0 0-.73 2.73l.22.38a2 2 0 0 0 2.73.73l.15-.08a2 2 0 0 1 2 0l.43.25a2 2 0 0 1 1 1.73V20a2 2 0 0 0 2 2h.44a2 2 0 0 0 2-2v-.18a2 2 0 0 1 1-1.73l.43-.25a2 2 0 0 1 2 0l.15.08a2 2 0 0 0 2.73-.73l.22-.39a2 2 0 0 0-.73-2.73l-.15-.08a2 2 0 0 1-1-1.74v-.5a2 2 0 0 1 1-1.74l.15-.09a2 2 0 0 0 .73-2.73l-.22-.38a2 2 0 0 0-2.73-.73l-.15.08a2 2 0 0 1-2 0l-.43-.25a2 2 0 0 1-1-1.73V4a2 2 0 0 0-2-2zM15 12a3 3 0 1 1-6 0a3 3 0 0 1 6 0z',
  sun: 'M12 8a4 4 0 1 0 0 8a4 4 0 0 0 0-8zM12 2v2M12 20v2M4.9 4.9l1.4 1.4M17.7 17.7l1.4 1.4M2 12h2M20 12h2M4.9 19.1l1.4-1.4M17.7 6.3l1.4-1.4',
  moon: 'M12 3a6 6 0 0 0 9 9a9 9 0 1 1-9-9z',
  min: 'M5 12h14', max: 'M5 5h14v14H5z', x: 'M6 6l12 12M18 6L6 18', plus: 'M12 5v14M5 12h14',
  pause: 'M8 5v14M16 5v14', play: 'M7 4v16l13-8z', flag: 'M5 21V4h11l-2 4l2 4H5',
  copy: 'M8 8h11v11H8zM5 16V5h11', trash: 'M4 7h16M10 11v6M14 11v6M5 7l1 13h12l1-13M9 7V4h6v3',
  ext: 'M14 4h6v6M20 4l-9 9M18 14v5a1 1 0 0 1-1 1H5a1 1 0 0 1-1-1V7a1 1 0 0 1 1-1h5',
  bell: 'M6 16V11a6 6 0 1 1 12 0v5l2 2H4zM10 21h4', bellOff: 'M6 16V11a6 6 0 0 1 9-5M18 11v5l2 2H8M10 21h4M3 3l18 18',
  cal: 'M4 6h16v15H4zM16 3v4M8 3v4M4 11h16', archive: 'M3 4h18v4H3zM5 8v12h14V8M10 12h4',
  check: 'M5 12l5 5l9-10', refresh: 'M20 11a8 8 0 1 0-2.3 5.7M20 4v7h-7', clock: 'M12 3a9 9 0 1 0 0 18a9 9 0 0 0 0-18zM12 7v5l3 2',
  video: 'M3 6h13v12H3zM16 10l5-3v10l-5-3', info: 'M12 3a9 9 0 1 0 0 18a9 9 0 0 0 0-18zM12 11v6M12 7.5h.01',
  offline: 'M3 3l18 18M8.5 16a5 5 0 0 1 7 0M5 12.5a10 10 0 0 1 4-2.4M19 12.5a10 10 0 0 0-3-2M2 9a15 15 0 0 1 4.5-2.8M22 9a15 15 0 0 0-11-3.9M12 19.5h.01',
  edit: 'M4 20h4L19 9l-4-4L4 16zM13.5 6.5l4 4', chevR: 'M9 6l6 6l-6 6', chevL: 'M15 6l-6 6l6 6', grip: 'M9 6h.01M15 6h.01M9 12h.01M15 12h.01M9 18h.01M15 18h.01',
  volume: 'M4 9h4l5-4v14l-5-4H4zM17 9a4 4 0 0 1 0 6', key: 'M3 7h18v10H3zM7 11h.01M11 11h.01M15 11h.01M8 14h8',
  monitor: 'M3 4h18v12H3zM8 20h8M12 16v4', home: 'M4 11l8-7l8 7M6 9.5V20h12V9.5',
};
export function icon(name, size = 18, sw = 2) {
  return `<svg width="${size}" height="${size}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="${sw}" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="${I[name]}"/></svg>`;
}

// ---------- 글자·시간 ----------
export function esc(s) {
  return String(s ?? '').replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));
}

const DOW = ['일', '월', '화', '수', '목', '금', '토'];
const pad = (n) => String(n).padStart(2, '0');

export function hhmm(d) {
  d = new Date(d);
  const h = d.getHours();
  return `${h < 12 ? '오전' : '오후'} ${h % 12 || 12}:${pad(d.getMinutes())}`;
}

export function dayLabel(d, now = new Date()) {
  d = new Date(d);
  const a = new Date(d.getFullYear(), d.getMonth(), d.getDate());
  const b = new Date(now.getFullYear(), now.getMonth(), now.getDate());
  const diff = Math.round((a - b) / 86400000);
  if (diff === 0) return '오늘';
  if (diff === 1) return '내일';
  if (diff === -1) return '어제';
  return `${d.getMonth() + 1}월 ${d.getDate()}일 (${DOW[d.getDay()]})`;
}

export function when(d, now = new Date()) {
  return `${dayLabel(d, now)} ${hhmm(d)}`;
}

export function relative(d, now = Date.now()) {
  const s = Math.round((new Date(d) - now) / 1000);
  const a = Math.abs(s);
  let t;
  if (a < 60) return s >= 0 ? '곧' : '방금';
  if (a < 3600) t = `${Math.round(a / 60)}분`;
  else if (a < 86400) t = `${Math.floor(a / 3600)}시간${a % 3600 >= 600 ? ` ${Math.round((a % 3600) / 60)}분` : ''}`;
  else t = `${Math.round(a / 86400)}일`;
  return s >= 0 ? `${t} 뒤` : `${t} 전`;
}

export function clock(sec) {
  sec = Math.max(0, Math.floor(sec));
  const h = Math.floor(sec / 3600), m = Math.floor((sec % 3600) / 60), s = sec % 60;
  return h ? `${h}:${pad(m)}:${pad(s)}` : `${m}:${pad(s)}`;
}

/** 설정의 테마를 화면에 적용 */
export function applyTheme(theme) {
  const dark = theme === 'dark' || (theme !== 'light' && matchMedia('(prefers-color-scheme: dark)').matches);
  document.documentElement.dataset.theme = dark ? 'dark' : 'light';
  return dark;
}
