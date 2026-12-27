import { docsLoader } from '@astrojs/starlight/loaders';
import { docsSchema } from '@astrojs/starlight/schema';
import { glob } from 'astro/loaders';
import { z } from 'astro/zod';
import { defineCollection } from 'astro:content';
import { SCENES } from './landing.mjs';

const text = z.string().trim().min(1);

// The content of the landing page, one file per language.
const landing = defineCollection({
  loader: glob({ pattern: '*.yaml', base: './src/content/landing' }),
  schema: z.strictObject({
    tagline: text,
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
          // A page of docs/<lang>/, with an anchor if wanted.
          page: z.string().regex(/^[a-z0-9-]+\.md(#.+)?$/),
        }),
      )
      .min(1),
  }),
});

export const collections = {
  docs: defineCollection({ loader: docsLoader(), schema: docsSchema() }),
  landing,
};
