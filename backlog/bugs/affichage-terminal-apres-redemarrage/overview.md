# Affichage incorrect du terminal après redémarrage

**Statut** : terminé — voir [technical.md](technical.md)

## Contexte

Après l'installation d'une nouvelle version, cliquer sur le bouton « Redémarrer » relance correctement Graphene avec cette version, mais le contenu affiché auparavant dans le terminal n'est pas restauré fidèlement. Le problème a été observé sur Debian après une mise à niveau du paquet `.deb` avec nala, de la version 0.6.0 à la 0.6.1 : des lignes qu'un programme réécrit normalement sur place (remontée de curseur, effacement, réécriture) apparaissent comme du texte brut accumulé, chaque étape intermédiaire étant conservée l'une sous l'autre.

Les trois scénarios suspects (mise à jour, plantage, programme laissé tourner dans tmux) passent par le même mécanisme : le serveur de multiplexage garde la sortie brute des panes, et la fenêtre qui revient (`--attach`) la rejoue pour reconstruire l'écran.

## Reproduction

Rejoué avec le harnais de tests headless du dépôt (`src/mux/client.rs`), qui simule ce rejoué :

- un flux redessiné sur place et rejoué **à la même taille** que l'origine est restitué fidèlement, écran et historique compris ;
- le même flux rejoué **à une taille plus petite** reproduit exactement le symptôme : les lignes plus larges que la grille se replient, les remontées de curseur du programme atterrissent au mauvais endroit, et toutes les étapes intermédiaires s'empilent, bordures repliées au milieu des lignes comme dans le cas nala.

La cause n'est pas un changement de police entre versions (rien de tel au changelog) : la lecture du flux d'attachement dans `src/app/application.rs` montre que le rejoué se fait **avant** l'affichage de la fenêtre, donc sur X11 avant que le gestionnaire de fenêtres ne la maximise. La fenêtre est créée cachée à sa taille de création (la dernière taille non maximisée), la grille des panes est calculée sur cette taille, les journaux sont rejoués dedans, et la maximisation n'arrive qu'ensuite : le contenu mutilé est alors reflué dans le scrollback. Le commentaire « Replayed at their final size, the window having its final shape » traduit l'intention, fausse sur X11 ; le `MaximizeHold` qui attend la maximisation ne protège que le premier dessin, pas le rejoué. Aucune largeur ne change du point de vue de l'utilisateur : sa fenêtre était maximisée avant et après, c'est le rejoué qui a tourné trop tôt, dans une grille trop étroite.

## Objectif

Après le retour de Graphene, réafficher le contenu du terminal conformément à ce qui était visible avant l'interruption, sans accumuler comme des lignes distinctes les réécritures d'une même ligne.

## Décisions actées

- Le périmètre couvre la reprise après une mise à jour, après un plantage de Graphene, ainsi que les programmes laissés tourner dans tmux.
- La garantie attendue couvre l'écran visible **et** le scrollback : un rejoué à taille identique le restitue déjà fidèlement.
- Le rejoué se fait à la taille enregistrée du pane — celle que le serveur lit dans son PTY — puis un unique redimensionnement reflow le contenu vers la taille réelle. Rejouer dans une grille d'une autre taille, même d'une colonne, détruit tout affichage redessiné sur place.
- Pour tmux, ce bug concerne la fidélité de l'affichage à la reprise ; la persistance et le rattachement des sessions sont décrits dans [Intégration tmux -CC](../../features/tmux-control-mode/overview.md).
