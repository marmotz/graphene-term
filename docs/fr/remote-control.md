[English](../en/remote-control.md) · [Español](../es/remote-control.md) · [Deutsch](../de/remote-control.md) · [Italiano](../it/remote-control.md)

# Pilotage

La commande `graphene ctl` s'adresse au Graphene en cours d'exécution depuis un shell ou un
script. Elle liste les fenêtres, les onglets et les panneaux, avec leurs dossiers et leurs
commandes en cours.

`graphene ctl --help` liste les actions, et `graphene ctl <action> --help` les options de
l'une d'elles.

## Lister les fenêtres, onglets et panneaux

```bash
graphene ctl list
```

```text
window 0197a3c2-5f10-7c1e-9b7a-3d2f8e6a1b04  build  [focused]
├─ tab 0197a3c2-5f12-7a90-8c55-0e1d2c3b4a59  build  [active]
│  ├─ pane 0197a3c2-5f11-7b3d-a1e2-6f7a8b9c0d1e  build  cwd:/home/ada/app  cmd:cargo build  [active]
│  └─ pane 0197a3c4-08d7-7e42-b6c1-5a4b3c2d1e0f  ~/app  cwd:/home/ada/app
└─ tab 0197a3c5-91aa-7f03-9d8e-1b2c3d4e5f60  ~
   └─ pane 0197a3c5-91a9-7d14-8e9f-7c6b5a493827  ~  cwd:/home/ada  [active]
```

Chaque ligne donne un identifiant, un titre et, pour un panneau, son dossier (`cwd:`) et la
commande qui y tourne (`cmd:`). Sans
l'[intégration shell](command-blocks.md#intégration-shell), la commande n'est que le nom du
programme. Les marques entre crochets signalent ce qui est particulier :

| Marque                    | Signification                                                        |
|---------------------------|----------------------------------------------------------------------|
| `focused`                 | La fenêtre a le focus du clavier                                     |
| `active`                  | L'onglet affiché par la fenêtre, le panneau qui a le focus dans son onglet |
| `quick terminal`          | La fenêtre est le [quick terminal](quick-terminal.md)                |
| `detached`                | La fenêtre est fermée, ses programmes gardés en arrière-plan         |
| `not responding`          | La fenêtre n'a pas répondu en 2 secondes : ses onglets ne sont pas listés |
| `too old to be controlled` | La fenêtre a une version sans pilotage : ses onglets ne sont pas listés |

Un identifiant reste le même tant que sa fenêtre, son onglet ou son panneau existe, même
quand la fenêtre est fermée en gardant ses programmes puis reprise. Les programmes d'un
panneau trouvent son identifiant dans la variable `GRAPHENE_PANE_ID`.

## Choisir ce qui est listé

| Option            | Garde                                                                   |
|-------------------|-------------------------------------------------------------------------|
| `--window <id>`   | La fenêtre qui a cet identifiant                                        |
| `--tab <id>`      | L'onglet qui a cet identifiant                                          |
| `--pane <id>`     | Le panneau qui a cet identifiant                                        |
| `--match <filtre>` | Les panneaux qui correspondent ; répétez-la pour ajouter des conditions, toutes à remplir |

| Filtre          | Correspond à                                                              |
|-----------------|---------------------------------------------------------------------------|
| `title:<texte>` | Un titre du panneau ou de son onglet qui contient le texte                |
| `cwd:<texte>`   | Un dossier qui contient le texte ; un `~` au début est votre dossier personnel |
| `cmd:<texte>`   | Une commande en cours qui contient le texte                               |
| `kind:<genre>`  | `quick` pour le quick terminal, `normal` pour les autres fenêtres         |

```bash
graphene ctl list --match cwd:~/app
graphene ctl list --match title:build --match cmd:cargo
graphene ctl list --match kind:quick
graphene ctl list --pane "$GRAPHENE_PANE_ID"
```

Le texte est cherché tel quel, en distinguant majuscules et minuscules. Quand rien ne
correspond, la commande affiche une erreur et se termine avec le code 1.

## L'utiliser dans un script

`--json` affiche un objet JSON : `windows`, chacune avec ses `tabs`, chacun avec ses
`panes`.

```bash
graphene ctl list --json
```

| Objet   | Champs                                                                            |
|---------|-----------------------------------------------------------------------------------|
| Fenêtre | `id`, `kind` (`normal` ou `quick`), `title`, `attached` (`false` quand elle est détachée), `focused`, `focused_at_ms` (dernier focus, en millisecondes depuis 1970, ou `null`), `controllable`, `responding`, `tabs` |
| Onglet  | `id`, `title`, `active`, `panes`                                                  |
| Panneau | `id`, `title`, `cwd` et `command` (`null` quand ils sont inconnus), `active`      |

Les erreurs vont sur la sortie d'erreur, et le code de sortie les distingue :

| Code | Signification                                                                        |
|------|--------------------------------------------------------------------------------------|
| 0    | Fait                                                                                 |
| 1    | Refusé : rien ne correspond, ou le Graphene en cours ne peut pas répondre            |
| 2    | Arguments incorrects                                                                 |
| 3    | Graphene ne tourne pas : `graphene ctl list` ne le démarre jamais                    |
| 4    | Le pilotage est désactivé                                                            |

## Le désactiver

Seul votre propre utilisateur peut se servir de `graphene ctl` sur vos fenêtres. Pour le
refuser aussi à vos programmes, désactivez **Autoriser le pilotage** dans la section
**Fenêtre** de l'[onglet des paramètres](configuration.md#onglet-des-paramètres), ou
écrivez dans `config.toml` :

```toml
[window]
remote_control = false
```

Le changement s'applique à la commande suivante, sans redémarrer Graphene.

## Limites

- Une fenêtre qui fait tourner ses programmes elle-même, comme le dit le bandeau en haut
  (voir [Fermeture](tabs-and-panes.md#fermeture-et-confirmation)), n'est pas listée.
- Après une mise à jour de Graphene, le premier `graphene ctl` fait passer le processus
  d'arrière-plan à la nouvelle version, comme l'ouverture d'une fenêtre : les fenêtres de
  l'ancienne version se ferment et se rouvrent, leurs programmes toujours en cours.
