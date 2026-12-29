# Interface cohérente et palette plus lisible

**Statut** : terminé — voir [technical.md](technical.md)

## Contexte

- Deux systèmes d'interface cohabitent : egui (réglages, aide, assistant) et un rendu
  maison (onglets, palette, menus, dialogues). Les champs de texte et les styles existent
  en double.
- La palette recouvre l'aide sans assombrir le fond : les deux se confondent.
- La palette est une longue liste de texte, sans icône ni groupe.
- Trois mises en page proches sont calculées à part (`snippet_popup.rs`,
  `command_palette.rs`, `name_box.rs`).
- Dans les réglages, le champ de texte avec renommage est en double et le formulaire de
  l'assistant tient en une seule grande fonction.

## Objectif

Une seule apparence, et une seule façon d'écrire chaque composant.

## Décisions actées

- **egui pour toute l'interface** : onglets, barres de titre, barre de recherche, palette,
  menus et dialogues y compris. Seule la grille du terminal reste en rendu maison.
- **Une boîte modale commune** : palette, dialogues, snippets et saisie de nom
  assombrissent le fond. Les menus contextuels ne l'assombrissent pas.
- **Palette** : une icône par groupe. Champ vide : actions rangées en groupes titrés
  (onglets, panneaux, blocs, snippets, profils), précédées d'un groupe « Récentes » de
  5 actions au plus. Pendant une recherche : liste à plat triée par pertinence, l'icône
  indique le groupe.
- **Réglages** : composants partagés (champ de texte, renommage, sous-formulaires), sans
  changement visible.
- La police d'interface commune est déjà en place (egui utilise celle de la palette) :
  elle ne fait pas partie de la feature.
- **Budget d'egui** : au plus 10 Mo de plus au repos, 10 ms de plus sur la première image,
  et aucun redessin supplémentaire au repos. En cas de dépassement : optimiser, puis
  arbitrer avant de migrer la partie toujours visible.
- **Ordre** : modale commune et palette, puis menus, puis onglets, barres de titre et
  barre de recherche après une nouvelle mesure. Les composants des réglages sont
  indépendants.
- **Toasts** : ils accueillent les notifications ponctuelles et les échecs.
  - Y passent les bandeaux sans action (texte refusé pour ses caractères cachés, hôte SSH
    sans blocs, tmux trop ancien) et les échecs aujourd'hui seulement écrits dans le
    journal (copie, collage, ouverture d'adresse, éditeur ou shell, écriture de fichier,
    commande de l'assistant).
  - Les bandeaux de configuration, de programmes locaux, de redémarrage et de mise à jour
    restent des bandeaux.
  - 3 toasts visibles au plus, empilés ; le plus ancien part en premier.
  - Deux niveaux : information (5 s) et erreur (couleurs d'erreur, se ferme après 10 s ; clic
    pour fermer plus tôt). Le survol suspend le décompte du toast visé.
  - Une icône par niveau, pour que le niveau se lise sans la couleur, comme dans
    [high-contrast](../high-contrast/overview.md).

## Coût mesuré d'egui

Prototype jetable du 27/12/2026 (release, Linux X11, 20 lancements par cas) : egui
toujours actif, avec une bande de 8 onglets factices. Médianes, processus de la fenêtre :

| | Sans egui | egui créé | egui dessiné |
|---|---|---|---|
| Mémoire au repos (PSS) | 136 Mo | 140 Mo | 141 Mo |
| Première image après sortie du shell | 270 ms | 281 ms | 306 ms |
| Moyenne d'un rendu | 1,1 ms | 1,1 ms | 1,2 ms |

- Environ 30 ms du surcoût au démarrage viennent d'un second balayage des polices du
  système à la création d'egui. Réutiliser la base déjà chargée doit les supprimer (à
  vérifier) ; la couche egui seule coûte environ 3 ms.
- Une image egui coûte 0,17 ms de CPU.
- Deux passes egui par image relancent le rendu sans fin : toute la fenêtre doit tenir
  dans une seule passe.
- Non mesuré : latence de frappe, interface complète, Wayland, macOS, Windows.

### Mesure avec la couche permanente

29/12/2026, #701 : `develop` contre la branche (surfaces migrées, couche egui permanente,
barre d'onglets en egui), release, Linux X11, cache de shaders du pilote chaud, 16 lancements
par cas, médianes, processus de la fenêtre.

| | `develop` | Couche permanente | Écart | Budget |
|---|---|---|---|---|
| Mémoire au repos (PSS) | 130,7 Mo | 137,3 Mo | +6,6 Mo | +10 Mo |
| Première image après sortie du shell | 258 ms | 246 ms | dans le bruit | +10 ms |
| Images dessinées au repos (4 s) | 0 | 0 | 0 | 0 |

- Cache de shaders froid (premier lancement après installation ou mise à jour du pilote) :
  +54 ms en médiane sur la première image quand le shader d'egui était compilé à la
  création de la couche. Il est maintenant compilé sur un thread pendant le reste du
  démarrage : trois séries contre `develop` (20, 40 et 40 lancements à cache vidé) donnent
  +14 ms, -9 ms et +14 ms, soit autour du budget et dans la dispersion entre séries.
- Non mesuré : latence de frappe, Wayland, macOS, Windows.

## Ordre des features

- [presentation-mode](../presentation-mode/overview.md) dépend de cette feature.
