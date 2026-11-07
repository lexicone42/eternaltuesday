/* live-table.js — the resilient client for /sheet and /dm.
 *
 * Guarantees for a flaky phone at the table:
 *  - optimistic UI: local apply() is instant; server reconciles on reply
 *  - offline queue: actions persist to localStorage before send; a flush loop
 *    drains them when back online; survives tab close / reload
 *  - retry with backoff; server version-locking makes double-sends harmless
 *  - token auto-refresh via auth.js; a 401 force-refreshes and retries once
 *  - visibility-aware polling: one timer per poll(), parked while the tab is
 *    hidden and restarted on return (battery + cost)
 *  - server-version reconciliation: the authoritative state always wins
 *
 * The rules (apply) live in the WASM sheet; this module is transport + queue.
 */
import {
  configure, hydrate, isAuthenticated, getTokens, ensureValidTokens, refreshTokens,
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
  // auth.js re-asks the token handler for the session every time this
  // expires; the default 30 s meant a backgrounded DM tab paid a Lambda
  // call twice a minute. Tokens live an hour; four minutes is plenty.
  handlerCacheTtl: 240000,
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
  const send = (token) => fetch('/api' + path, {
    method,
    credentials: 'include',
    headers: {
      'Content-Type': 'application/json',
      ...(token ? { Authorization: 'Bearer ' + token } : {}),
    },
    body: body ? JSON.stringify(body) : undefined,
  });
  let res = await send(await bearer());
  if (res.status === 401) {
    // One transparent refresh-and-retry. ensureValidTokens() would hand
    // back the same cached (rejected) token; force a real refresh.
    await refreshTokens().catch(() => {});
    res = await send(await bearer());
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

/** Poll a fetcher on an interval; parks while the tab is hidden and resumes
 *  on return. onData(data), onErr() for a subtle "reconnecting" pip.
 *  Returns a stop() function.
 *
 *  Exactly one timer and at most one in-flight fetch per poll(): an earlier
 *  version rescheduled while hidden AND restarted on every visibilitychange,
 *  so each phone app-switch added another permanent polling chain. */
export function poll(fetcher, onData, intervalMs, onErr) {
  let stopped = false;
  let timer = null;
  let busy = false;
  function schedule() {
    clearTimeout(timer);
    timer = null;
    if (stopped || document.visibilityState !== 'visible') return;
    timer = setTimeout(tick, intervalMs);
  }
  async function tick() {
    timer = null;
    if (stopped || busy) return;
    busy = true;
    try { onData(await fetcher()); } catch (e) { onErr && onErr(e); }
    finally { busy = false; }
    schedule();
  }
  function onVis() {
    // Resume only when idle: a fetch still in flight reschedules itself.
    if (document.visibilityState === 'visible' && !busy && timer === null) tick();
  }
  document.addEventListener('visibilitychange', onVis);
  tick();
  return () => {
    stopped = true;
    clearTimeout(timer);
    timer = null;
    document.removeEventListener('visibilitychange', onVis);
  };
}
