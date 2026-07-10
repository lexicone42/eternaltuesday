/* Passkey management: list, enroll, remove. Session required. */
import {
  configure, hydrate, isAuthenticated,
  listPasskeys, registerPasskey, deletePasskey, getUserEmail,
} from '/auth/auth.js';

configure({
  clientId: '2pstm8mtaksaqvpshs57fs05it',
  cognitoDomain: 'afterdark-auth.auth.us-east-1.amazoncognito.com',
  cognitoRegion: 'us-east-1',
  tokenEndpoint: '/auth/token',
  refreshEndpoint: '/auth/refresh',
  logoutEndpoint: '/auth/logout',
  sessionEndpoint: '/auth/session',
  loginEndpoint: '/auth/login',
  oauthCallbackUrl: '/auth/callback',
});

const list = document.getElementById('pk-list');
const status = document.getElementById('pk-status');

function esc(s) { const d = document.createElement('span'); d.textContent = s || ''; return d.innerHTML; }

async function render() {
  try {
    const creds = await listPasskeys();
    const items = creds && (creds.Credentials || creds.credentials || creds) || [];
    if (!items.length) {
      list.innerHTML = '<li class="pk-empty">No passkeys yet — enroll one below and skip passwords forever.</li>';
      return;
    }
    // Cognito returns PascalCase fields (CredentialId, FriendlyCredentialName, CreatedAt).
    list.innerHTML = items.map((c) => {
      const id = c.CredentialId || c.credentialId;
      const name = c.FriendlyCredentialName || c.friendlyCredentialName || 'passkey';
      const when = c.CreatedAt ? new Date(c.CreatedAt).toLocaleDateString() : '';
      return '<li class="pk-item"><span class="pk-name">' + esc(name) + '</span>'
        + '<span class="pk-when">' + esc(when) + '</span>'
        + '<button class="chip__x" data-id="' + esc(id) + '" title="remove">×</button></li>';
    }).join('');
    list.querySelectorAll('button[data-id]').forEach((b) => {
      b.addEventListener('click', async () => {
        if (!confirm('Remove this passkey?')) return;
        await deletePasskey(b.dataset.id).catch((e) => { status.textContent = e.message; });
        render();
      });
    });
  } catch (e) {
    status.textContent = 'Could not list passkeys: ' + (e.message || e);
  }
}

(async () => {
  await hydrate().catch(() => {});
  if (!isAuthenticated()) { location.href = '/login'; return; }
  status.textContent = 'Signed in as ' + (getUserEmail() || 'you') + '.';
  await render();
})();

document.getElementById('pk-add').addEventListener('click', async () => {
  status.textContent = '';
  try {
    await registerPasskey();
    status.textContent = 'Passkey enrolled. One touch from now on.';
    render();
  } catch (e) {
    status.textContent = 'Enrollment failed: ' + (e.message || e);
  }
});
