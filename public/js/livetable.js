/* live-table.js — the resilient client for /sheet and /dm.
 *
 * Guarantees for a flaky phone at the table:
 *  - optimistic UI: local apply() is instant; server reconciles on reply
 *  - offline queue: actions persist to localStorage before send; a flush loop
 *    drains them when back online; survives tab close / reload
 *  - retry with backoff; server version-locking makes double-sends harmless
 *  - token auto-refresh via auth.js; a 401 refreshes-and-retries once
 *  - visibility-aware polling: pauses when backgrounded (battery + cost)
 *  - server-version reconciliation: the authoritative state always wins
 *
 * The rules (apply) live in the WASM sheet; this module is transport + queue.
 */
import {
  configure, hydrate, isAuthenticated, getTokens, ensureValidTokens,
  getUserGroups, getIdTokenClaims, startAutoRefresh,
} from '/js/auth.js';

const CFG = {
  clientId: '2pstm8mtaksaqvpshs57fs05it',
  cognitoDomain: 'afterdark-auth.auth.us-east-1.amazoncognito.com',
  cognitoRegion: 'us-east-1',
  tokenEndpoint: '/auth/token',
  refreshEndpoint: '/auth/refresh',
  logoutEndpoint: '/auth/logout',
  sessionEndpoint: '/auth/session',
  loginEndpoint: '/auth/login',
  oauthCallbackUrl: '/auth/callback',
};

const QKEY = 'afterdark-action-queue';

export async function initAuth() {
  configure(CFG);
  await hydrate().catch(() => {});
  if (!isAuthenticated()) { location.href = '/login'; throw new Error('redirect'); }
  startAutoRefresh?.();
}

/** Like initAuth, but for public pages that merely get BETTER when logged in
 *  (the Darkness Clock): returns true if authenticated, never redirects. */
export async function tryAuth() {
  configure(CFG);
  await hydrate().catch(() => {});
  if (!isAuthenticated()) return false;
  startAutoRefresh?.();
  return true;
}

export function claims() {
  try { return getIdTokenClaims?.() || {}; } catch { return {}; }
}
export function isGm() {
  try { return (getUserGroups() || []).includes('gm'); } catch { return false; }
}

async function bearer() {
  await ensureValidTokens?.().catch(() => {});
  const t = await getTokens().catch(() => null);
  return t && (t.id_token || t.idToken);
}

async function api(method, path, body) {
  const token = await bearer();
  const res = await fetch('/api' + path, {
    method,
    credentials: 'include',
    headers: {
      'Content-Type': 'application/json',
      ...(token ? { Authorization: 'Bearer ' + token } : {}),
    },
    body: body ? JSON.stringify(body) : undefined,
  });
  if (res.status === 401) {
    // One transparent refresh-and-retry.
    await ensureValidTokens?.(true).catch(() => {});
    const t2 = await bearer();
    const retry = await fetch('/api' + path, {
      method, credentials: 'include',
      headers: { 'Content-Type': 'application/json', ...(t2 ? { Authorization: 'Bearer ' + t2 } : {}) },
      body: body ? JSON.stringify(body) : undefined,
    });
    if (!retry.ok) throw Object.assign(new Error('http ' + retry.status), { status: retry.status });
    return retry.status === 204 ? null : retry.json();
  }
  if (!res.ok) throw Object.assign(new Error('http ' + res.status), { status: res.status });
  return res.status === 204 ? null : res.json();
}

function pathFor(slug) { return slug === 'darkness' ? '/darkness' : '/state/' + slug; }
export const getState = (slug) => api('GET', pathFor(slug));
export const getDarkness = () => api('GET', '/darkness');
export const getTreasury = () => api('GET', '/treasury');
export const getAll = () => api('GET', '/state');

// ---- offline-durable action queue ----
function loadQueue() { try { return JSON.parse(localStorage.getItem(QKEY)) || []; } catch { return []; } }
export function pendingCount() { return loadQueue().length; }
function saveQueue(q) { localStorage.setItem(QKEY, JSON.stringify(q)); }

let flushing = false;
let onReconcile = () => {};
let onStatus = () => {};

/** Register a callback invoked with the authoritative {state,version} after
 *  each successful PATCH, and a status callback ('online'|'syncing'|'offline'). */
export function onServerState(fn) { onReconcile = fn; }
export function onSyncStatus(fn) { onStatus = fn; }

/** Enqueue an action for a character; returns immediately (optimistic). */
export function enqueue(slug, action) {
  const q = loadQueue();
  q.push({ slug, action, id: Date.now() + '-' + Math.random().toString(36).slice(2, 7) });
  saveQueue(q);
  flush();
}

let backoff = 500;
async function flush() {
  if (flushing) return;
  flushing = true;
  try {
    let q = loadQueue();
    while (q.length) {
      if (!navigator.onLine) { onStatus('offline'); break; }
      onStatus('syncing');
      const job = q[0];
      try {
        const resp = await api('PATCH', pathFor(job.slug), { action: job.action });
        q.shift(); saveQueue(q);
        backoff = 500;
        if (resp) onReconcile(job.slug, resp);
      } catch (e) {
        // 4xx (except 409) = permanent; drop it so the queue can't wedge.
        if (e.status && e.status >= 400 && e.status < 500 && e.status !== 409) {
          console.warn('dropping rejected action', job, e.status);
          q.shift(); saveQueue(q);
          continue;
        }
        onStatus('offline');
        await new Promise((r) => setTimeout(r, backoff));
        backoff = Math.min(backoff * 2, 15000);
        q = loadQueue();
      }
    }
    if (!loadQueue().length) onStatus('online');
  } finally {
    flushing = false;
  }
}

window.addEventListener('online', flush);
window.addEventListener('focus', flush);

/** Poll a fetcher on an interval; pauses when the tab is hidden. onData(data),
 *  onErr() for a subtle "reconnecting" pip. Returns a stop() function. */
export function poll(fetcher, onData, intervalMs, onErr) {
  let stopped = false;
  async function tick() {
    if (stopped) return;
    if (document.visibilityState === 'visible') {
      try { onData(await fetcher()); } catch (e) { onErr && onErr(e); }
    }
    if (!stopped) setTimeout(tick, intervalMs);
  }
  document.addEventListener('visibilitychange', () => {
    if (document.visibilityState === 'visible') tick();
  });
  tick();
  return () => { stopped = true; };
}
