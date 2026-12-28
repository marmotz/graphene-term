# Site web de Graphene Term : conception technique

Voir [overview.md](overview.md). Versions relevées sur npm le 2026-12-27 : `astro` 7.5.3
(Node ≥ 22.23.4), `@astrojs/starlight` 0.43.4 (pair `astro ^7.2.10`,
`@astrojs/markdown-remark ^7.3.0`).

## 1. Générateur : Astro Starlight dans `site/`

Projet npm isolé (`site/package.json`, `package-lock.json`), seul du dépôt. `cargo build`
et `cargo test` n'en dépendent pas.

Starlight fournit la sélection de langue, le thème clair, sombre ou automatique, la
navigation et la recherche dans la doc. Écartés : un générateur Rust maison (thème, i18n
et recherche à écrire) et Zola.

| URL                             | Contenu                             |
|---------------------------------|-------------------------------------|
| `/`, `/fr/`, `/es/`, `/de/`, `/it/` | accueil (`template: splash`)    |
| `/download/`, `/<lang>/download/`   | téléchargement                  |
| `/docs/…`, `/<lang>/docs/…`         | documentation                   |
| `/apt/`, `/rpm/`                    | index de paquets (`more-packages`) |

L'anglais est la locale racine (`root`). Pas de redirection automatique selon la langue
du navigateur : le sélecteur suffit et les liens partagés restent stables.

## 2. Documentation : copie générée de `docs/<lang>/`

Les pages n'ont pas de frontmatter, que Starlight exige (`title`), et leurs liens visent
des fichiers. `site/scripts/sync-docs.mjs` écrit avant chaque build des copies ignorées
par Git dans `site/src/content/docs/` :

- `title` tiré du premier titre `#`, retiré du corps ;
- liste et ordre des pages lus dans `docs/<lang>/README.md` pour la barre latérale ;
  `README.md` devient l'index de `/docs/` ;
- ligne de liens entre langues (ligne 1 des index) retirée : le sélecteur la remplace ;
- `page.md#ancre` réécrit en route du site ;
- liens sortant de `docs/` (`../../themes/`, `../../i18n/CONTRIBUTING.md`) réécrits en
  URL GitHub au tag de la release ;
- la note « non relu » des pages es, de, it est conservée.

`docs/` reste inchangé : [guide.rs](../../../src/help/guide.rs) continue d'embarquer les
mêmes fichiers (`pages!`, ligne 24). Les ancres de l'application suivent la règle
de GitHub (`guide::slug`) ; la compatibilité avec celles d'Astro est à vérifier par le
contrôle de liens du build (`site/scripts/check-links.mjs`, sur `site/dist`), qui échoue
sur une page ou une ancre absente.

## 3. Contenu de présentation

Contenu propre au site, court : `site/src/content/landing/<lang>.yaml` (accroche, liste
des fonctionnalités avec titre, texte, capture, page de doc), validé par un schéma. Un
test Node vérifie que les 5 fichiers ont les mêmes entrées. La capture `overview` ouvre
la page ; une fonctionnalité avec capture a sa section, les autres une carte. Les pages
`/` et `/<lang>/` sont dans `site/src/pages/`, au gabarit `StarlightPage`.

`AGENTS.md`, section « Documentation » : ajouter que tout ajout, modification ou
suppression d'une fonctionnalité mise en avant met à jour ces 5 fichiers, avec la même
règle d'étapes que les traductions (anglais pendant le ticket, les autres à la fin).
`site/` est ajouté à la liste des fichiers écrits en anglais pendant un ticket.

## 4. Téléchargement

Au build, la CI écrit `site/src/data/release.json` avec
`gh release view <tag> --json tagName,assets` : la page ne propose que des fichiers qui
existent, sans recopier les noms de [package.sh](../../../scripts/package.sh) ni appeler
l'API depuis le navigateur. En local sans ce fichier, la page renvoie vers les releases
GitHub.

Un script client met en avant le système détecté (Linux ou macOS) et, pour Linux,
l'architecture quand le navigateur la donne. L'architecture d'un Mac n'est pas détectable
de façon fiable : les deux `.dmg` sont proposés avec une phrase d'aide. Tous les fichiers
restent listés, avec `SHA256SUMS`, et la page fonctionne sans JavaScript. Les dépôts apt,
dnf, AUR, Homebrew et Nix y sont ajoutés quand `more-packages` les livre.

## 5. Captures

[screenshots.mjs](../../../scripts/screenshots.mjs) produit aujourd'hui 2 images
(`SHOTS`) avec `language = "en-US"` (`configToml`). Il passe à 5 langues (`en-US`, `fr`,
`es`, `de`, `it`) × 2 thèmes × 4 scènes, soit 40 images, avec une instance par couple
langue et thème :

1. `overview` : le scénario actuel, puis capture ;
2. `structured` : `cat forecast.json`, puis `Ctrl+Shift+J` ;
3. `palette` : `Ctrl+Shift+P`, capture, `Échap` ;
4. `settings` : `Ctrl+,` (en dernier). Une fenêtre neuve ouvre les réglages sur la section
   des thèmes, la première de la liste : aucun texte traduit à chercher (un test Rust
   garde cette section par défaut).

- Sortie : `site/src/assets/screenshots/<lang>/<scène>-<dark|light>.png`, commitée.
  Astro optimise les images au build.
- `docs/images/` est supprimé ; `README.md` et `README.fr.md` pointent vers
  `en/overview-*.png` (une seule source).
- `--languages en` sert de repli si la capture est trop longue. Le dossier de sortie est
  remplacé en entier, et le site affiche l'image anglaise quand celle d'une langue
  manque. La liste doit contenir `en`.
- Le binaire est construit avec `GRAPHENE_CHANNEL=stable`, pour que la version affichée
  dans les réglages n'ait pas le suffixe `-dev`.
- Mesure du 2026-12-28 : 158 s de capture pour les 40 images (compilation en plus), 32 s
  pour l'anglais seul. Les 5 langues sont gardées.
- Coût dans l'historique Git : environ 4 Mo par release (40 images, de 50 à 180 Ko).
  Accepté, contre une branche dédiée.

## 6. `scripts/release.mjs`

Il s'arrête **avant le commit** : commit, merge, tag, push et lancement du workflow
restent manuels ([Release.md](../../../docs/Release.md)).

1. Vérifie que l'arbre de travail est propre, puis calcule la version avec
   `changeset.mjs release --dry-run`, ce qui signale avant la capture ce qui ferait échouer
   la release.
2. Capture dans un dossier temporaire (`screenshots.mjs` vérifie ses prérequis avant de
   compiler). `GRAPHENE_RELEASE_VERSION=X.Y.Z`, lu par `build.rs`, fait afficher la
   version à venir dans les réglages sans modifier de fichier suivi.
3. Lance `changeset.mjs release --as X.Y.Z` (changelogs, `Cargo.toml`, `Cargo.lock`).
4. Installe les captures (les dossiers des 5 langues sont remplacés), puis affiche les
   commandes restantes.

Un échec avant l'étape 3 ne change aucun fichier. Options : `--as`, `--dry-run` (sans
vérification de l'arbre ni capture), `--no-screenshots`, `--languages`.

`changeset.mjs release` ne fait plus que la version et les changelogs.

## 7. CI et déploiement

- `ci.yml`, job `site` : `npm ci`, `npm test`, `npm run build`, contrôle des liens.
  Actions épinglées par SHA ([workflow_actions.rs](../../../tests/workflow_actions.rs)).
- `dependabot.yml` : écosystème `npm` sur `/site`.
- `pages.yml`, partagé avec `more-packages` : construit le site, y copie `dist/pages/`
  (`apt/`, `rpm/`) quand `build-repos.sh` existe, puis `upload-pages-artifact` et
  `deploy-pages`. Appelé par `release.yml` après `publish`, et lançable à la main.
- Le contenu vient toujours du tag de la dernière release, y compris au lancement manuel :
  une correction de doc ou de site n'est publiée qu'à la release suivante.
- La première des deux features livrée crée `pages.yml`.

**Prérequis manuels** : enregistrement DNS `CNAME` de `graphene.marmotz.dev` vers
`marmotz.github.io` (aucune réponse DNS aujourd'hui) ; activer Pages (source « GitHub
Actions ») avec ce domaine et HTTPS ; autoriser les tags `v*` dans l'environnement
`github-pages`.

**Effet sur `more-packages`** : les URL publiées (`mirrors.txt`, `.repo`, instructions
d'installation) utilisent `https://graphene.marmotz.dev/` et non
`https://marmotz.github.io/graphene-term/`, avant toute première publication (#653,
#654).

## 8. Tests et documentation

- Node (`node --test`, dans `site/`) : synchronisation de la doc, parité du contenu,
  choix du téléchargement.
- Rust : `tests/screenshots_script.rs` (langues, scènes, sortie),
  `tests/changeset_script.rs` (capture retirée), nouveau `tests/release_script.rs`,
  `tests/release_workflow.rs` (appel de `pages.yml`).
- `docs/Release.md`, `docs/dev/development.md` (site, captures, release), `README.md`,
  `README.fr.md`, `CONTRIBUTING.md` (lancer le site), `AGENTS.md`.
- Changeset `--type none` : le site ne change pas le comportement de l'application.

## Découpage en tâches d'implémentation

- [#744](https://github.com/marmotz/graphene-term/issues/744) : Publish the guide as an Astro Starlight site
- [#745](https://github.com/marmotz/graphene-term/issues/745) : Capture the site screenshots in five languages and two themes
- [#746](https://github.com/marmotz/graphene-term/issues/746) : Add a release script which prepares version, changelog and screenshots
- [#747](https://github.com/marmotz/graphene-term/issues/747) : Present the features on the site landing page
- [#748](https://github.com/marmotz/graphene-term/issues/748) : Add a download page which proposes the right file for the system
- [#749](https://github.com/marmotz/graphene-term/issues/749) : Deploy the site to GitHub Pages on graphene.marmotz.dev
