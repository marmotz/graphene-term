import { docsLoader } from '@astrojs/starlight/loaders';
import { docsSchema } from '@astrojs/starlight/schema';
import { glob } from 'astro/loaders';
import { z } from 'astro/zod';
import { defineCollection } from 'astro:content';
import { SCENES } from './landing.mjs';

const text = z.string().trim().min(1);

// A page of docs/<lang>/, with an anchor if wanted.
const page = z.string().regex(/^[a-z0-9-]+\.md(#.+)?$/);
const format = z.strictObject({ name: text, text });

// The content of the download page, one file per language.
const download = defineCollection({
  loader: glob({ pattern: '*.yaml', base: './src/content/download' }),
  schema: z.strictObject({
    title: text,
    intro: text,
    version: text,
    releaseNotes: text,
    download: text,
    proposal: z.strictObject({ linux: text, macos: text }),
    macHelp: text,
    unsupported: text,
    buildLink: text,
    // Pages of docs/<lang>/: the anchor is translated.
    buildPage: page,
    macLaunch: text,
    macLaunchLink: text,
    macLaunchPage: page,
    formats: z.strictObject({
      deb: format,
      rpm: format,
      appimage: format,
      tarball: format,
      dmg: format,
      macosTarball: format,
    }),
    checksums: z.strictObject({ title: text, text }),
    fallback: z.strictObject({ text, link: text }),
    installGuide: text,
  }),
});

// The content of the landing page, one file per language.
const landing = defineCollection({
  loader: glob({ pattern: '*.yaml', base: './src/content/landing' }),
  schema: z.strictObject({
    tagline: text,
    headline: text,
    headlineAccent: text,
    note: text,
    source: text,
    ctaTitle: text,
    ctaText: text,
    download: text,
    guide: text,
    learnMore: text,
    more: text,
    heroAlt: text,
    features: z
      .array(
        z.strictObject({
          id: text,
          title: text,
          text,
          // A feature with a capture gets a section of its own, the others a card.
          screenshot: z.strictObject({ scene: z.enum(SCENES), alt: text }).optional(),
          page,
        }),
      )
      .min(1),
  }),
});

export const collections = {
  docs: defineCollection({ loader: docsLoader(), schema: docsSchema() }),
  landing,
  download,
};
