# Conception technique : image d'aperçu au partage du site

Décisions produit : voir [overview.md](overview.md).

## État actuel

Starlight émet déjà, sur toutes les pages, `og:title`, `og:type`, `og:url`, `og:locale`,
`og:description`, `og:site_name` et `twitter:card` = `summary_large_image` (vérifié dans
`site/dist/index.html` et `site/dist/fr/download/index.html`). Il manque uniquement
l'image : `summary_large_image` sans `og:image` donne un aperçu vide.

## Balises

Dans [astro.config.mjs](../../../site/astro.config.mjs), option `head` de `starlight({...})`,
qui s'applique à toutes les pages (guide, accueil, téléchargement) :

| Balise | Valeur |
|---|---|
| `meta property="og:image"` | `https://graphene.marmotz.dev/og-image.png` |
| `meta property="og:image:width"` | `1200` |
| `meta property="og:image:height"` | `630` |
| `meta property="og:image:alt"` | `Graphene Term: your terminal, block by block.` |

- L'URL est absolue, construite depuis la même constante que `site`.
- Pas de `twitter:image` : X reprend `og:image`.
- Le `head` des frontmatter de `Landing.astro` (le `title`) ne touche pas à ces balises.

Alternative écartée : ajouter les balises dans `Landing.astro` et `Download.astro`. Le
guide resterait sans image et le code serait dupliqué.

## Image

Nouveau script `site/scripts/og-image.mjs`, lancé à la main (`npm run og-image`), qui écrit
`site/public/og-image.png` (commité). Il compose avec `sharp` :

- un fond `#14161b` (`--sl-color-black` de `theme.css`), 1200x630 ;
- le logo `site/public/favicon.svg` ;
- le nom « Graphene Term » et le slogan, le second membre en `#22d3ee` (`--brand`), rendus
  avec `text.fontfile` = `assets/fonts/JetBrainsMono-Regular.ttf` ;
- la capture `site/src/assets/screenshots/en/overview-dark.png` (1200x720), réduite et
  coupée par le bas de l'image.

`sharp` 0.35.6 est déjà dans `site/package-lock.json` (dépendance d'Astro). L'ajouter en
`devDependencies` à cette version exacte, puisque le script l'importe.

Alternatives écartées :

- ImageMagick ou `rsvg-convert` : outils système hors des dépendances du site.
- Génération au build : image identique à chaque fois, et le rendu dépendrait de la CI.
- Image faite à la main : à refaire à la main quand la capture change.

La capture n'est pas régénérée par ce script : après `scripts/screenshots.mjs`, relancer
`npm run og-image` si la scène `overview` a changé. Le noter dans `docs/dev/` à côté de la
procédure des captures.

## Tests

Nouveau `site/test/og-image.test.mjs` (`node --test`, sans build) :

- `public/og-image.png` existe et son en-tête PNG donne 1200x630 ;
- `astro.config.mjs` déclare les quatre balises, avec ces dimensions et ce nom de fichier.

Vérification manuelle : `npm run build`, puis contrôler `og:image` dans `dist/index.html`,
`dist/fr/download/index.html` et une page du guide, et regarder le PNG.

## Conséquences

- Mise en ligne : [pages.yml](../../../.github/workflows/pages.yml) construit le site depuis
  le tag de la dernière release. Le correctif n'apparaît qu'à la release suivante.
- Changeset : `--type none`, le changelog décrit l'application et non le site.
- Pas de texte utilisateur à traduire ni de documentation utilisateur à changer.
- Un réseau social peut garder en cache l'ancien aperçu après la mise en ligne.

## Découpage en tâches d'implémentation

- [#761](https://github.com/marmotz/graphene-term/issues/761) : ajouter l'image d'aperçu Open Graph (script, balises, test).
