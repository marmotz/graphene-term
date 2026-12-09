# Commande de redémarrage `--restart`

**Statut** : tâches créées — voir [technical.md](technical.md)

## Contexte

Le bug de l'affichage après redémarrage vient d'être corrigé
([bugs/affichage-terminal-apres-redemarrage](../../bugs/affichage-terminal-apres-redemarrage/overview.md)) :
reprise après mise à jour, après plantage, ou d'une fenêtre détachée. Mais ce chemin
reste difficile à exercer en local : le bouton « Redémarrer » n'apparaît qu'après
l'installation d'une nouvelle version, et le client ne demande automatiquement le
handoff du serveur que lorsqu'il détecte une version plus récente. Aujourd'hui, tester
consiste à détacher et reprendre des fenêtres à la main, ou à jouer les tests automatisés.

Une commande dédiée rendrait ce chemin reproductible à volonté.

## Objectif

Redémarrer Graphene à la demande : le processus en cours s'arrête, le serveur est
passé au binaire courant et les fenêtres reviennent avec leurs programmes — le même
chemin qu'une mise à jour (passation du serveur, reprise des fenêtres, rejoué des
journaux), mais déclenchable n'importe quand, sans attendre une nouvelle version.

## Décisions actées

- Le redémarrage passe le serveur au **binaire courant**, descripteurs de PTY compris :
  version identique ou nouvelle, la commande ne suppose rien sur la version et la
  passation l'accepte quand elle est demandée explicitement.
- Le redémarrage se déclenche de deux endroits :
  - la ligne de commande, `graphene --restart` ;
  - la palette de commandes de la fenêtre (`Ctrl+Shift+P`).
- Toutes les fenêtres attachées au serveur qui étaient ouvertes reviennent, leurs
  programmes poursuivis par le serveur pendant l'interruption.
- Depuis un shell, si le serveur tourne déjà, `graphene --restart` ne crée pas de
  fenêtre supplémentaire : il commande la passation puis quitte ; les fenêtres qui
  étaient ouvertes reviennent. Les fenêtres déjà détachées restent détachées, comme
  lors d'une mise à jour.
- Si le handoff échoue depuis la palette, seule la fenêtre qui a lancé l'action se
  relance sur le serveur existant ; les autres fenêtres restent ouvertes. Depuis le
  CLI, l'échec est signalé avec un code de sortie non nul, sans toucher aux fenêtres.
- C'est une commande documentée, fonctionnalité utilisateur assumée : relancer
  Graphene sans perdre ses programmes. Documentation dans les cinq langues et
  changeset `feature`.
- Sans serveur ni fenêtre en cours, `graphene --restart` démarre comme un lancement
  ordinaire : rien à reprendre.
- Les fenêtres locales (programmes dans leur propre processus, serveur injoignable à
  leur ouverture) ne sont pas touchées par `graphene --restart`, qui ne concerne que les
  fenêtres attachées au serveur. Depuis la palette, une fenêtre locale se redémarre
  elle-même comme aujourd'hui (disposition et répertoires restaurés, programmes
  arrêtés, avec la confirmation existante quand un programme tourne).
- `--restart` n'accepte aucune autre option que `--help` : toute combinaison (`-e`,
  `--columns`, `--no-restore`, `--quick`...) est une erreur claire avec un code de sortie
  non nul, pour que la commande ne devienne jamais un lancement ordinaire ambigu.
- Depuis la palette, le redémarrage est immédiat, sans confirmation : les programmes
  survivent, comme avec le bouton « Redémarrer » de la bannière.
- Les fenêtres reconnaissent le handoff même à version identique par l'identité du
  socket Unix conservé à travers le remplacement du processus serveur ; un serveur
  nouvellement créé après un plantage a une autre identité.
