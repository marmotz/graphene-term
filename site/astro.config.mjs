import starlight from '@astrojs/starlight';
import { defineConfig } from 'astro/config';

// Written by `npm run sync`, which `dev` and `build` run first.
import sidebar from './src/generated/sidebar.json' with { type: 'json' };

export default defineConfig({
  site: 'https://graphene.marmotz.dev',
  integrations: [
    starlight({
      title: 'Graphene Term',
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
      customCss: ['./src/styles/theme.css', './src/styles/splash.css'],
    }),
  ],
});
