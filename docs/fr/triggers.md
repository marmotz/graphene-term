[English](../en/triggers.md) · [Español](../es/triggers.md) · [Deutsch](../de/triggers.md) · [Italiano](../it/triggers.md)

# Triggers

Un trigger cherche un motif dans la sortie de vos commandes. Chacun dit ce que fait une
correspondance : la surligner, vous notifier, ou poser un signet sur le bloc de la commande.

Activez les triggers prêts à l'emploi dans les paramètres, ou écrivez `triggers.toml`, un
fichier à part à côté de [`config.toml`](configuration.md#emplacement-des-fichiers). Vos
propres triggers s'y créent aussi. Les changements enregistrés s'appliquent sans
redémarrer.

## Dans les paramètres

La section **Triggers** de la [fenêtre des paramètres](configuration.md#fenêtre-des-paramètres)
liste les triggers prêts à l'emploi, chacun avec son interrupteur et ce qu'il cherche : en
activer un écrit son entrée dans `triggers.toml` ; le désactiver retire l'entrée, ou la
garde avec `enabled = false` quand elle change les actions. En dessous viennent vos
triggers, dans l'ordre du fichier, chacun avec son interrupteur, ses actions et un bouton
**Supprimer**, à confirmer. Les commentaires du fichier sont conservés. Tant que le fichier
n'est pas un TOML valide, la section ne peut pas être modifiée : corrigez le fichier à la
main.

### L'éditeur de trigger

**Ajouter un trigger** ouvre l'éditeur, comme **Modifier** sur un de vos triggers et
**Personnaliser** sur un trigger intégré : ce dernier part d'une copie et, à
l'enregistrement, désactive le trigger intégré. L'éditeur contient le nom, le motif avec
ses interrupteurs **Regex** et **Casse**, les actions (**Surligner**, la correspondance ou
la ligne avec sa couleur, **Notifier** et **Poser un signet**), puis **Enregistrer** et
**Annuler** (`Escape`). Une expression régulière invalide est signalée sous le motif et ne
peut pas être enregistrée.

L'aperçu, en dessous, liste les lignes de la sortie des commandes du panneau actif qui
correspondent, la plus récente en haut (50 au plus), avec le nombre de correspondances. Il
suit chaque modification du motif.

### Créer un trigger depuis une sélection

Sélectionnez du texte dans un panneau, puis **Créer un trigger** dans le
[menu du clic droit](selection-and-clipboard.md#copier), sous **Copier**, ou dans la
[palette de commandes](tabs-and-panes.md#palette-de-commandes). L'éditeur s'ouvre sur un nouveau
trigger dont le motif est la première ligne de la sélection, rognée, avec **Regex**
désactivé : le texte est cherché tel quel. Donnez-lui un nom, choisissez ce qu'il fait et
enregistrez. L'action est `create_trigger` ; elle n'a
[aucun raccourci par défaut](keybindings.md#noms-des-actions). Les deux entrées ne sont
proposées que si du texte est sélectionné.

## Le fichier des triggers

```toml
# Un trigger intégré : son motif vient de Graphene.
[[trigger]]
preset = "errors"

[[trigger]]
name = "Déploiement terminé"
pattern = 'deployed to (\w+)'
regex = true
case_sensitive = false
highlight = "line"
color = "green"
notify = true
bookmark = false
enabled = true
```

| Clé | Défaut | Valeurs |
|---|---|---|
| `preset` | non défini | Nom d'un trigger intégré, ci-dessous. |
| `name` | obligatoire | Nom de votre trigger. |
| `pattern` | obligatoire | Ce qui est cherché. |
| `regex` | `false` | `true` : le motif est une expression régulière, avec la syntaxe de la [recherche dans l'historique](command-blocks.md). `false` : il est cherché tel quel. |
| `case_sensitive` | `false` | `true` : majuscules et minuscules diffèrent. |
| `highlight` | non défini | `"match"` ou `"line"` : ce qui est surligné. Non défini : rien. |
| `color` | `"yellow"` | `"red"`, `"yellow"`, `"green"`, `"blue"`, `"magenta"` ou `"cyan"`. |
| `notify` | `false` | `true` : envoie une notification. |
| `bookmark` | `false` | `true` : pose un signet sur le bloc de la commande. |
| `enabled` | `true` | `false` : le trigger ne fait rien. |

Une entrée invalide (nom ou motif absent, expression régulière invalide, trigger intégré ou
valeur inconnus) est signalée avec sa ligne et ignorée ; les autres restent actives. Un
fichier qui n'est pas du TOML valide garde les triggers chargés auparavant.

## Triggers intégrés

Aucun n'est actif tant que le fichier ne le nomme pas.

| `preset` | Cherche | Par défaut |
|---|---|---|
| `errors` | `error:`, `error[E0308]:`, `panicked at`, les traces Python, les lignes commençant par `FAIL`, les erreurs de npm et de make | surligne la ligne en rouge |
| `warnings` | `warning:`, `WARN:`, les avertissements de npm | surligne la ligne en jaune |
| `build-finished` | la ligne de bilan d'une compilation ou de tests : cargo, Jest, pytest, Node.js, Gradle et Maven | notifie |
| `password` | une invite qui demande un mot de passe ou une phrase secrète, comme celles de sudo et ssh | notifie |

Une entrée `preset` peut changer `highlight`, `color`, `notify`, `bookmark` et `enabled`.
Les autres clés sont refusées : le motif reste celui de Graphene et suit ses versions.

## Surlignage

Un trigger avec `highlight` teinte le fond de ce qu'il trouve avec sa couleur du
[thème](themes.md) : la correspondance seule (`"match"`) ou la ligne entière, repliements
compris (`"line"`). Le texte garde ses couleurs. Quand deux triggers couvrent le même
texte, le dernier du fichier l'emporte, et les correspondances de la
[recherche dans l'historique](command-blocks.md#rechercher-dans-lhistorique) passent
par-dessus.

Seule la sortie des commandes est surlignée, jamais l'invite ni la commande saisie, et
rien pendant qu'un programme plein écran est affiché. Le surlignage s'applique à tout
l'historique dès que le fichier est enregistré. Il a besoin de
l'[intégration shell](command-blocks.md#intégration-shell) : un panneau sans elle n'a
aucune sortie de commande à parcourir.

## Notifications

Un trigger avec `notify` envoie une notification quand la sortie d'une commande lui
correspond : son titre est le nom du trigger, son corps la ligne, coupée à 200 caractères.
Il notifie une fois par commande, à la première correspondance, dès que la ligne apparaît,
invite sans retour à la ligne comme `Password:` comprise.

Comme les autres notifications, elle n'apparaît pas pour le panneau que vous regardez,
elle est comptée sur son onglet et respecte la
[limite de débit](configuration.md#notificationsrate_limit). Rien n'est envoyé pour le
texte de l'invite, pour un programme plein écran ni sans l'intégration shell.

Quand une commande se termine alors que vous n'avez pas encore consulté la notification
de son trigger, celle de [fin de commande](configuration.md#notifications) n'est pas
envoyée : elle remplacerait celle du trigger.

## Signets

Un déclencheur avec `bookmark` pose un [signet](command-blocks.md#signets) sur le bloc de
la commande dès que la sortie correspond, au nom du déclencheur. Un signet sans nom
reçoit ce nom ; un signet que vous avez nommé reste tel quel. Il n'agit qu'une fois par
commande : un signet que vous retirez pendant la commande ne revient pas.

## Limites

Une correspondance tient dans une ligne, repliements compris.
