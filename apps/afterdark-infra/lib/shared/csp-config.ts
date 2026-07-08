/**
 * Centralized Content Security Policy Configuration
 *
 * Single source of truth for CSP on the CloudFront ResponseHeadersPolicy.
 *
 * The Afterdark teaser is a static site with no client-side JavaScript and no
 * external API connections. CSP is therefore tight: self-hosted assets only,
 * with 'unsafe-inline' allowed for styles because Astro inlines scoped/global CSS.
 */

export const CSP_DIRECTIVES: Record<string, string[]> = {
  // Default fallback for unspecified directives
  'default-src': ["'self'"],

  // Scripts: self-hosted only. 'unsafe-inline' kept as a safety margin for any
  // Astro-emitted inline snippet; the teaser currently ships no client JS.
  'script-src': ["'self'", "'unsafe-inline'"],

  // Styles: 'unsafe-inline' required for Astro's inlined styles
  'style-src': ["'self'", "'unsafe-inline'"],

  // Images: self, data URIs, and any HTTPS (favicon/OG assets)
  'img-src': ["'self'", 'data:', 'https:'],

  // Fonts: self-hosted / data URIs only (teaser uses system fonts)
  'font-src': ["'self'", 'data:'],

  // Connections: static site only needs self
  'connect-src': ["'self'"],

  // Clickjacking protection
  'frame-ancestors': ["'none'"],

  // Restrict base URI to prevent base tag injection
  'base-uri': ["'self'"],

  // Restrict form submissions
  'form-action': ["'self'"],
};

/**
 * Additional CSP directives that don't take source values.
 */
export const CSP_FLAGS = ['upgrade-insecure-requests'];

/**
 * Build the complete CSP string from directives and flags.
 * Used by the CloudFront ResponseHeadersPolicy.
 */
export function buildCSPString(): string {
  const directiveParts = Object.entries(CSP_DIRECTIVES).map(
    ([directive, values]) => `${directive} ${values.join(' ')}`
  );

  return [...directiveParts, ...CSP_FLAGS].join('; ');
}
