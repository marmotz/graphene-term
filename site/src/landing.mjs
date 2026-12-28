// What the landing page computes, apart from its markup, so that node can test it.
import { route } from '../scripts/sync-docs.mjs';

/** The scenes captured by scripts/screenshots.mjs. */
export const SCENES = [
  'overview',
  'structured',
  'palette',
  'settings',
  'command-blocks',
  'prompt-editor',
  'tabs-and-panes',
  'persistence',
  'ssh',
  'profiles-and-layouts',
  'tmux',
  'remote-control',
  'assistant',
];
export const THEMES = ['dark', 'light'];

/**
 * The capture of `scene` in `lang` and `theme` among `files`, keyed by their path: the
 * English one when the language has none.
 */
export function screenshot(files, lang, scene, theme) {
  const find = (folder) =>
    Object.entries(files).find(([path]) =>
      path.endsWith(`/screenshots/${folder}/${scene}-${theme}.png`),
    )?.[1];
  const image = find(lang) ?? find('en');
  if (image === undefined) throw new Error(`no English capture ${scene}-${theme}.png`);
  return image;
}

/** The address of the download page in `lang`. */
export function downloadLink(lang) {
  return `${lang === 'en' ? '' : `/${lang}`}/download/`;
}

/** The address of the page of the guide `page` (`file.md#anchor`) in `lang`. */
export function guideLink(lang, page) {
  const [file, anchor] = page.split('#');
  return `${route(lang, file)}${anchor === undefined ? '' : `#${anchor}`}`;
}
