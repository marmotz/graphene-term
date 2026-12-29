import starlight from '@astrojs/starlight';
import { defineConfig } from 'astro/config';

// Written by `npm run sync`, which `dev` and `build` run first.
import sidebar from './src/generated/sidebar.json' with { type: 'json' };
import { SITE_NAME } from './src/title.mjs';

const SITE = 'https://graphene.marmotz.dev';

// The preview shown when a page is shared, written by `npm run og-image`.
const ogImage = [
  { property: 'og:image', content: new URL('og-image.png', SITE).href },
  { property: 'og:image:width', content: '1200' },
  { property: 'og:image:height', content: '630' },
  { property: 'og:image:alt', content: 'Graphene Term: your terminal, block by block.' },
];

export default defineConfig({
  site: SITE,
  integrations: [
    starlight({
      title: SITE_NAME,
      routeMiddleware: './src/routeData.ts',
      social: [
        { icon: 'github', label: 'GitHub', href: 'https://github.com/marmotz/graphene-term' },
      ],
      // English is served from the root, the other languages from /<lang>/.
      defaultLocale: 'root',
      locales: {
        root: { label: 'English', lang: 'en' },
        fr: { label: 'Français', lang: 'fr' },
        es: { label: 'Español', lang: 'es' },
        de: { label: 'Deutsch', lang: 'de' },
        it: { label: 'Italiano', lang: 'it' },
      },
      sidebar,
      head: ogImage.map((attrs) => ({ tag: 'meta', attrs })),
      customCss: ['./src/styles/theme.css', './src/styles/splash.css'],
    }),
  ],
});
