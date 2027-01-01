[English](../en/assistant.md) · [Español](../es/assistant.md) · [Deutsch](../de/assistant.md) · [Italiano](../it/assistant.md)

# Assistant

L'assistant répond aux questions à côté du terminal, avec le modèle que vous choisissez.
Il est facultatif et désactivé par défaut : tant qu'il l'est, rien n'en apparaît hors des
réglages et rien n'est jamais envoyé.

Les raccourcis de l'application cités sur cette page sont ceux de Linux. Sous macOS ils utilisent `Cmd` : voir [Raccourcis macOS](keybindings.md#raccourcis-macos).

- [L'activer](#lactiver)
- [Le panneau](#le-panneau)
- [Depuis un bloc](#depuis-un-bloc)
- [Ce qui est envoyé](#ce-qui-est-envoyé)
- [Réponses et commandes](#réponses-et-commandes)
- [Avec le panneau d'aide](#avec-le-panneau-daide)

## L'activer

La troisième étape de la [fenêtre des premiers pas](getting-started.md#la-fenêtre-des-premiers-pas)
propose le même formulaire, et y enregistrer un fournisseur active l'assistant. Sinon, ouvrez les réglages, section
**Assistant IA** (sous *Automatisation*), puis :

1. Activez **Activer l'assistant**.
2. Cliquez sur **Nouveau fournisseur** et remplissez son formulaire : une commande que vous
   utilisez déjà (Claude Code, Codex), une API locale comme Ollama, ou une API distante avec
   votre clé.
3. Cliquez sur **Tester**, puis sur **Enregistrer**. Le test envoie une phrase fixe, rien de
   votre terminal.

Une clé d'API est enregistrée dans le trousseau du système et n'est jamais réaffichée. Sans
trousseau, placez-la dans une variable d'environnement et indiquez son nom dans **Variable de
la clé**. Avec plusieurs fournisseurs, **Fournisseur par défaut** désigne celui avec lequel
commence une conversation. **Supprimer** retire un fournisseur et ce que le trousseau garde pour
lui, après confirmation.

Une API la reçoit dans l'en-tête habituel de son format ; **En-tête de la clé** choisit l'autre,
pour un service qui l'attend.

Pour une API, **Charger les modèles**, à côté de **Modèle**, demande au serveur ses modèles,
avec la clé et les en-têtes saisis : choisissez-en un dans la liste, qu’un filtre réduit, ou
continuez à saisir le nom vous-même. Rien n’est demandé tant que vous n’appuyez pas sur le
bouton.

Une commande n’a pas de telle liste : laissez **Modèle** vide pour son modèle par défaut.
Claude Code accepte aussi un alias comme `sonnet` ou `opus`, ou un nom complet comme
`claude-sonnet-5-6`.

Le **Modèle** d’un fournisseur est celui qui lui est demandé par défaut. **Modèles proposés** en
ajoute d’autres à choisir dans le panneau, sans configurer le fournisseur une seconde fois :
cliquez sur **Charger les modèles** sous cette ligne et cochez-les, ou saisissez leurs noms avec **Ajouter un modèle** (la seule façon
pour une commande). Cochez **Accepte les images** pour un modèle qui sait en lire.

**En-têtes HTTP** ajoute des en-têtes à chaque demande, pour un service qui les exige. Leurs
valeurs sont écrites en clair dans le fichier de configuration.
`{session_id}` dans une valeur désigne un identifiant qui reste le même pour une conversation et
change à chaque nouvelle.

Cochez **Secret** pour un en-tête dont la valeur ne doit pas être lue, comme un jeton : sa
valeur est gardée dans le trousseau du système et non dans le fichier, et n’est jamais
réaffichée. Un en-tête qui authentifie à lui seul (`authorization`, `x-api-key` ou
`api-key`) rend la clé d’API facultative.

La même chose s'écrit dans le fichier de configuration :

```toml
[ai]
enabled = true

[ai.providers.ollama]
type = "openai"
base_url = "http://localhost:11434/v1"
model = "<model>"
```

Chaque clé est décrite dans [Configuration](configuration.md). Codex n'est pas disponible
sous macOS.

## Le panneau

`Ctrl+Shift+A` ouvre le panneau à droite de la fenêtre, ou le ferme ; la palette de
commandes propose aussi **Assistant**. Les panneaux du terminal rétrécissent pour lui
laisser la place. Tirez son bord gauche pour changer sa largeur.

- Chaque panneau du terminal a sa conversation : l'assistant montre celle du panneau actif,
  et la fermeture du panneau la perd.
- La liste du haut choisit le fournisseur, indiqué **local** ou **distant**.
- Quand le fournisseur a des modèles proposés, une seconde liste choisit le modèle. Le choix
  appartient à la conversation ; après un changement, l’aperçu revient, avec l’historique, avant
  un envoi à un modèle distant.
- Saisissez une question, puis `Entrée` pour l'envoyer ; `Maj+Entrée` ajoute une ligne.
- **Annuler** arrête la réponse en cours de réception.
- `Échap`, ou un clic dans un panneau du terminal, rend le clavier au terminal.

## Depuis un bloc

Quand l'assistant est activé, vous pouvez l'interroger sur ce que le terminal affiche :

- Le menu contextuel d'un bloc ou d'une sélection a un sous-menu **Assistant** qui propose **Expliquer avec l’assistant**,
  **Poser une question à l’assistant** et, sur une commande en échec, **Corriger avec
  l’assistant**.
- Une commande en échec a un bouton `?` à droite de sa carte, sous le chevron de
  repliage : il demande une correction.
- La palette de commandes liste **Expliquer avec l’assistant**, **Corriger avec
  l’assistant** et **Proposer une commande**. Elles n'ont pas de raccourci par défaut :
  voir [Raccourcis clavier](keybindings.md).

Sans sélection, la palette et les raccourcis prennent la dernière commande. Une demande
envoie un bloc ou une sélection, jamais les autres blocs. **Proposer une commande**
n'envoie que votre description, le répertoire, le shell et le système.

## Ce qui est envoyé

Le brouillon sous la conversation est l'aperçu : il montre exactement ce qui part, et rien
ne part vers un fournisseur distant avant **Envoyer**. Un fournisseur est local quand son
adresse est cet ordinateur, sauf pour les modèles distants qu'un Ollama local sert. Une
commande compte toujours comme distante, et le panneau liste ce qu'elle ajoute d'elle-même,
comme l'e-mail de votre compte et la date.

Les secrets reconnus (clés, jetons, mots de passe) sont remplacés par `[secret N]`.
Graphene cherche les clés privées, les jetons de GitHub, GitLab, AWS, Slack, Stripe, OpenAI,
Anthropic, Google, npm et Hugging Face, les JWT, les en-têtes `Authorization`, les mots de
passe d'une URL ou donnés à `curl -u`, les valeurs affectées à un nom comme `API_KEY` ou
`DB_PASS`, et la valeur qui suit une option comme `--password` ou `--token`.
Ce sont les règles fournies : vous pouvez les modifier et ajouter les vôtres dans [`[secrets]`](configuration.md#secrets).

Vous pouvez en envoyer un en clair, pour cette demande seulement, quand il a été reconnu à
tort. La détection ne repère pas tous les secrets : relisez l'aperçu.

Après un changement de fournisseur, l'aperçu montre aussi les messages précédents, que le
nouveau n'a jamais reçus.

## Images

Vous pouvez joindre des captures d'écran ou d'autres images à une question :

- Copiez l'image, puis collez-la avec `Ctrl+V` (ou votre raccourci de collage) quand le
  panneau a le clavier.
- Ou déposez un fichier PNG sur la fenêtre quand le panneau a le clavier. Quand c'est le
  terminal qui l'a, le [chemin du fichier](selection-and-clipboard.md#déposer-des-fichiers)
  y est inséré.

Chaque image apparaît en vignette au-dessus de la question ; `×` la retire. Une question
prend au plus 4 images et une conversation 16. Les images de plus de 2576 pixels sont
réduites.

Un modèle ne reçoit des images que si **Accepte les images** est coché pour lui dans les
réglages. Avec un autre modèle, rien n'est joint, et une conversation qui contient des images
ne peut pas lui être envoyée tant que vous n'avez pas choisi **Retirer les images** ou
repris le précédent.

**Les secrets dans les images ne sont pas masqués** : regardez-les avant d'envoyer. Une
question avec des images ne part jamais d'elle-même, et l'aperçu les montre. Elles sont
renvoyées avec chaque question suivante de la conversation.

Graphene garde les images en mémoire seulement et les perd avec le volet. Codex ne lit les
images que dans des fichiers : ils sont écrits dans le répertoire privé et vide de la demande,
lisibles par vous seul, et supprimés à la fin.

## Réponses et commandes

Les réponses sont mises en forme : texte, listes et code. Les images et le HTML restent du
texte et rien n'est téléchargé. L'adresse d'un lien est affichée sous son paragraphe et ne
s'ouvre qu'au clic.

Chaque commande proposée a trois boutons. Ce sont vos actions : l'assistant n'exécute
rien.

- **Exécuter** l'insère à l'invite du panneau actif, et de lui seul, puis la lance, à
  votre clic et sans confirmation. Ce que vous y aviez saisi sans le valider est mis de
  côté et revient à l'invite suivante.
- **Insérer** l'écrit au curseur de l'invite du panneau actif, et de lui seul, même quand la
  saisie est diffusée. Elle n'est pas exécutée : relisez-la, puis appuyez vous-même sur
  `Entrée`.
- **Copier** la met dans le presse-papiers.

**Insérer** est grisé, avec la raison au survol, quand la commande pourrait s'exécuter
d'elle-même : le shell n'attend pas à son invite (ou n'a pas
[l'intégration shell](command-blocks.md#intégration-shell)), la commande contient des caractères de
contrôle, ou elle tient sur plusieurs lignes que le shell ne reçoit pas comme un collage.

**Exécuter** suit les mêmes règles et demande en plus un shell capable de mettre votre
saisie de côté : zsh, fish, ou bash 4.4 ou plus récent avec le collage entre crochets, avec
une [intégration shell](command-blocks.md#intégration-shell) lancée par cette version de Graphene (ouvrez
un nouveau panneau après une mise à jour). Dans une commande inachevée (ligne de
continuation) ou dans la recherche du shell, rien n'est exécuté et la cloche sonne.

Une commande contenant des caractères cachés (contrôles bidirectionnels, qui réordonnent le
texte affiché, ou caractères invisibles) n'est peut-être pas celle que vous lisez : elle
n'est ni insérée ni exécutée, quel que soit l'état du shell. Chacun de ces caractères est
montré sous la forme `<U+202E>`, avec la raison sous la commande, et **Copier** copie la
commande telle qu'elle est affichée. Les emoji et les écritures qui lient ou font varier
leurs caractères sont acceptés. Les drapeaux de subdivision, comme celui de l'Écosse, et un
liant en fin de mot sont refusés.

## Avec le panneau d'aide

Quand le [panneau d'aide](getting-started.md#le-panneau-daide) est ouvert aussi, la fenêtre
montre le terminal, l'assistant, puis l'aide. S'il devait rester moins de 60 colonnes au
terminal, ils partagent une seule place avec un onglet pour chacun ; rien n'est perdu en passant de
l'un à l'autre.
