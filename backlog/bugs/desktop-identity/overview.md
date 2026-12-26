# Graphene ne s'identifie pas complètement auprès du bureau et des programmes

**Statut** : tâches créées, voir [technical.md](technical.md)

## Contexte

- **Wayland** : la fenêtre n'a pas d'`app_id`. `winit` ne le définit que par `with_name`,
  jamais appelé. L'icône et le regroupement dans le dock sont donc probablement absents.
  Déduit du code, pas encore observé sur un bureau Wayland.
- **Programmes** : `TERM_PROGRAM_VERSION` n'est pas défini (`src/terminal/mod.rs:588`),
  alors que des programmes s'en servent pour adapter leur comportement à la version.

## Objectif

Que le bureau et les programmes reconnaissent Graphene et sa version.

## Décisions actées

- La fenêtre porte l'identifiant `graphene` (`app_id` Wayland et classe X11), égal au nom
  du fichier `.desktop` installé par les paquets, qui ne change pas. L'identifiant macOS
  (`dev.marmotz.graphene`) ne change pas non plus.
- Le terminal rapide garde le même identifiant que les fenêtres ordinaires.
- Les compilations debug (`cargo run`, `cargo build` sans `--release`) portent
  `graphene-dev`, pour ne pas être regroupées avec la version installée. Aucun `.desktop`
  ne leur est fourni : elles n'ont donc pas d'icône dans le dock. Tout ce qui est
  empaqueté, préversions comprises, porte `graphene`.
- `TERM_PROGRAM_VERSION` est défini à côté de `TERM_PROGRAM`, avec la version du paquet.
- Graphene répond à la requête XTVERSION avec son nom et sa version, pour les programmes
  distants (SSH) qui ne reçoivent pas les variables d'environnement. La faisabilité est à
  vérifier en conception technique.
