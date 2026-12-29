/**
 * Writes public/og-image.png, the preview shown when a link to the site is shared.
 * Run by hand (`npm run og-image`) and commit the image.
 */
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import sharp from 'sharp';

const site = join(dirname(fileURLToPath(import.meta.url)), '..');
const fontfile = join(site, '../assets/fonts/JetBrainsMono-Regular.ttf');

const WIDTH = 1200;
const HEIGHT = 630;
const BACKGROUND = '#14161b';
const WHITE = '#f2f4f8';
const BRAND = '#22d3ee';

const LOGO_SIZE = 128;
const HEADER_TOP = 56;
const GAP = 32;
const SHOT_WIDTH = 1040;
const SHOT_TOP = 240;
const SHOT_LEFT = (WIDTH - SHOT_WIDTH) / 2;
const SHOT_VISIBLE = HEIGHT - SHOT_TOP;
const RADIUS = 12;

/** Renders Pango markup; at 72 dpi the font size is in pixels. */
async function text(markup, size) {
  const { data, info } = await sharp({
    text: { text: markup, font: `JetBrains Mono ${size}`, fontfile, dpi: 72, rgba: true },
  })
    .png()
    .toBuffer({ resolveWithObject: true });
  return { input: data, height: info.height };
}

const colored = (color, content) => `<span foreground="${color}">${content}</span>`;

const logo = await sharp(join(site, '../packaging/graphene.svg'), { density: 288 })
  .resize(LOGO_SIZE, LOGO_SIZE)
  .png()
  .toBuffer();

const name = await text(colored(WHITE, 'Graphene Term'), 68);
const slogan = await text(
  colored(WHITE, 'Your terminal, ') + colored(BRAND, 'block by block.'),
  38,
);

// The rounded top corners and the border of the screenshot: its bottom is cut off by the
// image, so the frame goes past it.
const frame = (attributes) =>
  Buffer.from(
    `<svg xmlns="http://www.w3.org/2000/svg" width="${SHOT_WIDTH}" height="${SHOT_VISIBLE}">
      <rect x="1" y="1" width="${SHOT_WIDTH - 2}" height="${SHOT_VISIBLE + RADIUS}"
        rx="${RADIUS}" ${attributes}/>
    </svg>`,
  );

const resized = await sharp(join(site, 'src/assets/screenshots/en/overview-dark.png'))
  .resize({ width: SHOT_WIDTH })
  .toBuffer();
const shot = await sharp(resized)
  .extract({ left: 0, top: 0, width: SHOT_WIDTH, height: SHOT_VISIBLE })
  .composite([
    { input: frame('fill="#fff"'), blend: 'dest-in' },
    { input: frame('fill="none" stroke="#3a3f4b" stroke-width="2"') },
  ])
  .png()
  .toBuffer();

// The name and the slogan are centered on the height of the logo, next to it.
const textLeft = SHOT_LEFT + LOGO_SIZE + GAP;
const textTop = HEADER_TOP + Math.round((LOGO_SIZE - name.height - slogan.height - 20) / 2);

await sharp({ create: { width: WIDTH, height: HEIGHT, channels: 3, background: BACKGROUND } })
  .composite([
    { input: logo, left: SHOT_LEFT, top: HEADER_TOP },
    { input: name.input, left: textLeft, top: textTop },
    { input: slogan.input, left: textLeft, top: textTop + name.height + 20 },
    { input: shot, left: SHOT_LEFT, top: SHOT_TOP },
  ])
  .png({ compressionLevel: 9 })
  .toFile(join(site, 'public/og-image.png'));
