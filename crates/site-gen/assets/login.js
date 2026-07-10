/* Custom login: direct passkey + password via l42 auth.js (v0.22).
 * Config values are public client-side identifiers. */
import {
  configure, hydrate, isAuthenticated,
  loginWithPasskey, loginWithPassword, loginWithConditionalUI,
  isPasskeySupported, isConditionalMediationAvailable, AuthErrorCode,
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

const err = document.getElementById('err');
const form = document.getElementById('pw-form');
const passkeyBtn = document.getElementById('passkey-btn');

function fail(e) {
  const code = e && e.code;
  const messages = {
    [AuthErrorCode.USER_CANCELLED]: 'Passkey cancelled — try again or use your password.',
    [AuthErrorCode.CREDENTIAL_REJECTED]: 'That passkey was not recognized.',
    [AuthErrorCode.LOCKED_OUT]: 'Too many attempts — the dark suggests a pause.',
    [AuthErrorCode.MFA_REQUIRED]: 'MFA required — use the hosted sign-in below.',
  };
  err.textContent = (code && messages[code]) || (e && e.message) || 'Sign-in failed.';
  err.hidden = false;
}

function done() { location.href = '/table'; }

(async () => {
  await hydrate().catch(() => {});
  if (isAuthenticated()) return done();

  // Passkey autofill: offer saved passkeys the moment the email field focuses.
  if (await isConditionalMediationAvailable().catch(() => false)) {
    loginWithConditionalUI().then(done).catch(() => {/* user typed instead */});
  }
  if (!(await Promise.resolve(isPasskeySupported()).catch(() => false))) {
    passkeyBtn.hidden = true;
  }
})();

passkeyBtn.addEventListener('click', async () => {
  err.hidden = true;
  try {
    await loginWithPasskey(document.getElementById('email').value || undefined);
    done();
  } catch (e) { fail(e); }
});

form.addEventListener('submit', async (ev) => {
  ev.preventDefault();
  err.hidden = true;
  try {
    await loginWithPassword(
      document.getElementById('email').value,
      document.getElementById('password').value
    );
    done();
  } catch (e) {
    if (e && e.code === AuthErrorCode.MFA_REQUIRED) location.href = '/auth/login';
    else fail(e);
  }
});
