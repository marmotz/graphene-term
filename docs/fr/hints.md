[English](../en/hints.md) · [Español](../es/hints.md) · [Deutsch](../de/hints.md) · [Italiano](../it/hints.md)

# Hints

Le mode hints étiquette les URL, chemins de fichiers, identifiants et nombres affichés à l'écran, pour en
copier, ouvrir ou insérer un sans la souris.

Les raccourcis de l'application cités sur cette page sont ceux de Linux. Sous macOS ils utilisent `Cmd` : voir [Raccourcis macOS](keybindings.md#raccourcis-macos).

## Entrer dans le mode

Appuyez sur `Ctrl+Shift+Space`, ou choisissez **Étiqueter les cibles à l'écran** dans la
[palette de commandes](tabs-and-panes.md#palette-de-commandes). L'écran du panneau actif
est figé pendant le mode : les programmes continuent, et leur sortie s'affiche à la
sortie du mode. Entre-temps, aucune touche n'atteint le programme ni ne déclenche de
raccourci.

`Échap` quitte le mode. Un clic, un changement de panneau ou d'onglet, un
redimensionnement ou la perte du focus de la fenêtre le quittent aussi. Rien ne se passe
quand il n'y a rien à étiqueter, ni dans la fenêtre des réglages.

## Choisir une cible

Les étiquettes sont de petites pastilles posées sur l'écran, qui ne bouge pas : chacune se
place dans l'espace libre avant sa cible, ou dans la marge, et ne couvre les premiers
caractères que si du texte y est collé. Le reste de l'écran est estompé. La première fois,
une astuce explique le mode.

Tapez les lettres d'une étiquette. Les étiquettes qui ne correspondent plus
disparaissent, et `Retour arrière` efface une lettre. Une fois l'étiquette tapée en entier,
le menu d'action s'ouvre sous sa cible.

Les étiquettes suivent l'alphabet de haut en bas (`a`, `b`, `c`...), avec deux lettres pour les
dernières au-delà de 26 cibles. Une ligne sur la barre d'onglets rappelle les touches.

Les couleurs du mode se règlent avec le
[thème](themes.md).

## Le menu d'action

| Touche   | Entrée  | Effet                                                                        |
|----------|---------|------------------------------------------------------------------------------|
| `c`      | Copier  | Copie le texte dans le presse-papiers et la sélection primaire               |
| `o`      | Ouvrir  | Ouvre liens, URL et fichiers ; affichée seulement si tout peut l'être        |
| `i`      | Insérer | Colle le texte dans le seul panneau actif, même en diffusion                 |

`Entrée` copie. Les flèches parcourent le menu, et `Échap` revient aux étiquettes.

**Insérer** ne colle rien quand le texte contient des [caractères cachés](snippets.md#caractères-cachés),
qu'un programme peut avoir affichés pour qu'il se lise autrement : un encart en bas à droite des panneaux le signale
et montre la partie concernée, et un clic le ferme. **Copier** n'est pas concerné.
Un texte de plusieurs lignes peut être [d'abord confirmé](selection-and-clipboard.md#coller-plusieurs-lignes).

## Sélectionner plusieurs cibles

Une cible tapée passe au vert aussitôt, et son menu s'ouvre sous elle. Tapez une étiquette, puis `Espace` dans le menu (ou son entrée **Cocher**) : le menu se ferme,
la cible et son étiquette reçoivent un ✓ et la ligne sur la barre d'onglets compte les cibles
cochées. Tapez l'étiquette suivante puis `Espace` à nouveau. `Espace` après une étiquette
cochée la décoche. `Entrée` ouvre le menu pour toutes les cibles cochées ; une étiquette tapée
en entier leur ajoute aussi sa cible. Les textes sont copiés ou insérés séparés par une espace. Dès qu'une cible est cochée, les suivantes reçoivent le ✓ dès la saisie.

## Ce qui est détecté

Rien n'est étiqueté sur un prompt : d'une commande déjà lancée, seul ce que vous avez tapé ;
du prompt en cours, rien. Cela demande l'[intégration shell](command-blocks.md).

| Cible     | Exemples                                                              |
|-----------|-----------------------------------------------------------------------|
| Liens     | Hyperliens posés par un programme (OSC 8) et URL du texte             |
| Chemins   | Fichiers existants, avec ou sans `:ligne:colonne`                     |
| UUID      | `123e4567-e89b-12d3-a456-426614174000`                                |
| Adresses  | IPv4, avec ou sans port, et IPv6                                      |
| Hashs git | 7 à 40 chiffres hexadécimaux avec au moins une lettre                 |
| Nombres   | 4 chiffres ou plus                                                    |
| Les vôtres | Les `patterns` de [`[hints]`](configuration.md#hints)                |

Seules les lignes à l'écran sont parcourues, sorties repliées exclues.

Les chemins sont détectés comme les
[chemins cliquables](images-and-links.md#chemins-de-fichiers) : seuls les fichiers
existants sont étiquetés, aucun dans une session distante ni sur la commande en cours de
saisie, et **Ouvrir** les ouvre comme un clic, à leur ligne. Les liens qui
[demandent avant de s'ouvrir](images-and-links.md#liens-cliquables) sont réunis dans une seule boîte. Les étiquettes attendent le
disque au plus 150 ms : passé ce délai, elles s'affichent sans les chemins non vérifiés.
