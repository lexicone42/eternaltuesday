import { defineConfig } from 'astro/config';

// https://astro.build/config
export default defineConfig({
  // Static site generation (SSG)
  output: 'static',

  // Site URL - set via environment variable for different environments
  site: process.env.SITE_URL || 'https://ondergang.eternaltuesday.com',

  build: {
    // Clean URLs (e.g. /page instead of /page.html)
    format: 'directory',
    // Content-hashed asset filenames for cache busting
    assets: '_assets',
    // Inline all CSS - the teaser is a single small page
    inlineStylesheets: 'always',
  },

  image: {
    service: {
      entrypoint: 'astro/assets/services/sharp',
      config: {
        limitInputPixels: false,
      },
    },
  },

  server: {
    port: 4330,
    host: true,
  },
});
