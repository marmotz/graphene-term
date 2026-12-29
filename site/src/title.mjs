export const SITE_NAME = 'Graphene Term';

/**
 * Gives the preview of a shared page the title of its tab, which Starlight leaves without the
 * name of the site. A title which already has the name does not get it twice.
 */
export function shareTitle(head) {
  const tab = head.find((entry) => entry.tag === 'title');
  if (!tab) return;
  const suffix = ` | ${SITE_NAME}`;
  const page = tab.content.endsWith(suffix) ? tab.content.slice(0, -suffix.length) : '';
  if (page.includes(SITE_NAME)) tab.content = page;
  const shared = head.find((entry) => entry.attrs?.property === 'og:title');
  if (shared) shared.attrs.content = tab.content;
}
