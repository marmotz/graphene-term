# Assistant IA optionnel : conception technique

Décisions produit : [overview.md](overview.md).

## État actuel

- Un bloc fini garde sa commande, sa sortie et son statut (`src/timeline/mod.rs:74`). `block_actions::text` en donne le texte nettoyé. **Son répertoire n'est pas conservé** : `Terminal::current_dir` (`src/terminal/mod.rs:571`) donne seulement celui du shell au moment de l'appel.
- `paste_bytes` (`src/input/mod.rs:295`) ne protège le texte qu'en mode bracketed paste. Sinon, chaque saut de ligne devient une touche Entrée et **exécuterait** la commande. `paste_text` (`src/app/copy_paste.rs:27`) écrit dans tous les panes en diffusion.
- egui est déjà dessiné dans la fenêtre par `SettingsTab` (`src/settings/mod.rs`), via le `ContentPainter` de `Renderer::render_with` (`src/renderer/mod.rs:813`).
- `Session::geometry` (`src/app/geometry.rs`) donne l'aire partagée entre les panes. `settings_area` renvoie la même aire.
- Le client HTTP est `ureq` 3, bloquant, appelé depuis un thread (`src/update/checker.rs`).
- La configuration est lue clé par clé (`src/config/reader.rs`). Seul `[keybindings]` a des clés libres.

## Modules

Nouvelle famille `src/assistant/`, à ajouter à `docs/dev/architecture.md` :

| Module | Rôle |
|---|---|
| `mod.rs` | conversation d'un pane : messages, brouillon, état de la demande (pur) |
| `context.rs` | contexte d'un bloc ou d'une sélection, coupe des sorties longues (pur) |
| `secrets.rs` | détection et masquage (pur) |
| `prompt.rs` | consigne système et texte de chaque action (pur) |
| `answer.rs` | Markdown de la réponse, extraction des commandes proposées (pur) |
| `worker.rs` | thread d'une demande, annulation, événements vers l'UI |
| `provider/` | `mod.rs` (type commun, local ou distant), `openai.rs`, `anthropic.rs`, `claude_code.rs`, `codex.rs`, `sse.rs` |
| `panel/` | panneau egui |

Le trousseau va dans `src/platform/keychain.rs`.

## Contexte envoyé

`Context` contient la commande, la sortie, le statut, le répertoire, le nom du shell (`Terminal::shell_name`) et le système (`std::env::consts::OS`). Une sélection remplace la commande, la sortie et le statut. « Proposer une commande » n'envoie que la description, le répertoire, le shell et le système.

### Répertoire d'un bloc

Le répertoire de chaque bloc (`Block::directory`, signal `cwd`) vient de la feature [Chemins de fichiers cliquables](../clickable-file-paths/technical.md#répertoire-dun-bloc), tâche [#341](https://github.com/marmotz/graphene-term/issues/341). Un bloc sans répertoire connu est envoyé sans.

### Sortie longue

Au-delà de 24 Kio, garder les 8 premiers et les 16 derniers, coupés à une fin de ligne. Le milieu devient `[... N lines omitted ...]`, visible dans l'aperçu. Une ligne unique trop longue est coupée à une limite de caractère. La même règle vaut pour une sélection.

### Secrets

Le masquage passe **avant** la coupe, pour qu'un secret à cheval sur la limite soit reconnu. Il s'applique à la commande, à la sortie, au répertoire et au texte tapé par l'utilisateur.

Motifs, avec la crate `regex` (déjà dans `Cargo.lock`) : clés privées PEM, jetons à préfixe connu (GitHub, GitLab, AWS, Slack, OpenAI, Anthropic, Stripe), JWT, en-têtes `Authorization`, mots de passe dans une URL, et affectations dont le nom contient `password`, `secret`, `token` ou `api_key`.

Chaque valeur devient `[secret 1]`, avec le même numéro pour la même valeur. L'aperçu les met en évidence et permet de rétablir une valeur reconnue à tort, pour cette demande seulement. Un texte court rappelle que la détection ne repère pas tout.

Le contenu envoyé et les valeurs masquées ne vont ni dans les journaux ni sur le disque.

## Fournisseurs

```rust
pub enum Event { Text(String), Done, Failed(Failure) }

pub trait Provider: Send {
    fn locality(&self) -> Locality; // Local or Remote
    fn run(&self, request: &Request, cancel: &Cancel, emit: &mut dyn FnMut(Event));
}
```

`Request` porte la consigne système et tous les messages de la conversation. Graphene renvoie l'historique à chaque demande, sans session côté fournisseur : le comportement est le même partout et rien n'est conservé par les CLI.

### API

| Type | Requête | Réponse |
|---|---|---|
| `openai` | `POST <base_url>/chat/completions`, `stream: true` | SSE, `choices[0].delta.content`, fin `[DONE]` |
| `anthropic` | `POST <base_url>/v1/messages`, `x-api-key`, `anthropic-version: 2026-10-21`, `max_tokens: 16000`, `stream: true` | SSE, `content_block_delta` de type `text_delta`, fin `message_stop` |

- `openai` couvre OpenAI, Ollama (`http://localhost:11434/v1`) et les services compatibles.
- `anthropic` n'envoie ni `temperature`, ni `top_p`, ni `top_k`, refusés avec cette version. Un `stop_reason` à `refusal` ou `max_tokens` est signalé dans le panneau.
- `ureq` : délai de connexion de 10 s, 120 s par lecture, pas de délai global qui couperait une longue réponse. Aucune redirection suivie, pour que la clé et le contenu n'aillent qu'à l'hôte configuré.
- Une `base_url` en `http` n'est acceptée que vers la machine locale.

**Écarté** : un SDK. Il n'en existe pas d'officiel en Rust pour Anthropic, et les deux formats se limitent à une requête JSON et un flux SSE.

### Local ou distant

Une API est locale si son hôte est `localhost`, `127.0.0.0/8` ou `::1`. Tout le reste, réseau privé compris, est distant.

**Exception : Ollama sert aussi des modèles distants depuis `localhost`.** Ils sont distants si leur nom finit par `:cloud` ou `-cloud`, ou si `GET /api/tags` leur donne un `remote_host`. Si cette vérification échoue sur un serveur reconnu comme Ollama, le modèle est traité comme distant.

Un relais local vers un service externe n'est pas détectable. `preview = "always"` force l'aperçu pour un fournisseur.

### CLI : règles communes

- Lancement par `std::process::Command`, sans shell. Le texte passe par l'entrée standard, jamais en argument : il serait visible dans la liste des processus.
- Dossier de travail : un dossier vide créé pour la demande, puis supprimé.
- Toujours distante, donc aperçu à chaque envoi.
- Annuler tue le groupe de processus.
- Recherche dans le `PATH`, ou chemin donné par `command`. Lancé depuis le bureau, Graphene peut avoir un `PATH` plus court que le shell : l'erreur « introuvable » propose de renseigner `command`.

### Claude Code

Vérifié avec la version 2.1.335 et un compte connecté :

```text
claude -p --tools "" --strict-mcp-config --setting-sources "" --disable-slash-commands
       --no-session-persistence --system-prompt <consigne>
       --output-format stream-json --include-partial-messages --verbose
```

- L'événement `init` annonce `"tools":[]` et `"mcp_servers":[]`. Graphene le contrôle et tue le processus si l'une des listes n'est pas vide.
- Le texte arrive par les `stream_event` de type `text_delta`, la fin par `result`.
- **La CLI ajoute elle-même** l'e-mail du compte, le dossier de travail, le système, le shell, le modèle et la date. `--safe-mode`, `--restricted` et un environnement vidé n'y changent rien. L'aperçu montre exactement ce que Graphene transmet, et une ligne énumère ces ajouts.
- `--bare` est écarté : il ignore le compte connecté et exige une clé d'API.

### Codex

Vérifié avec la version 0.174.0 sous Linux. Les requêtes ont été capturées par un faux serveur local, puis un appel réel a confirmé que le compte ChatGPT fonctionne avec ces options :

```text
codex exec --json --ephemeral --ignore-user-config --ignore-rules --skip-git-repo-check
  -c approval_policy="never" -c web_search="disabled" -c agents.enabled=false
  -c skills.include_instructions=false -c project_doc_max_bytes=0
  -c include_environment_context=false -c include_permissions_instructions=false
  -c default_permissions="graphene"
  -c permissions.graphene.filesystem={":minimal"="read"}
  --disable <fonction>... -
```

Fonctions désactivées : `shell_tool`, `unified_exec`, `view_image`, `multi_agent`, `apps`, `plugins`, `hooks`, `browser_use`, `computer_use`, `image_generation`, `goals`, `sleep_tool`, `tool_suggest`, `in_app_browser`, `code_mode_host`, `skill_mcp_dependency_install`, `workspace_dependencies`, `shell_snapshot`.

Les outils ne disparaissent pas tous de la requête, mais les appels simulés échouent :

| Appel simulé | Résultat |
|---|---|
| Commande (`exec_command`) | refusée, `unsupported call` |
| Code (`exec`) | refusé, `code-mode host is disabled` |
| Image (`view_image`) | refusée, `unsupported call` |
| Création ou modification d'un fichier (`apply_patch`) | refusée |
| Deviner une ligne d'un fichier (`apply_patch`) | fichier invisible |

- **Le profil `graphene` est nécessaire.** Avec `-s read-only` à la place, `apply_patch` distingue une ligne devinée juste d'une ligne fausse. `:minimal` laisse lisibles les fichiers système de base.
- Codex n'a pas d'événement équivalent à `init`. Graphene arrête donc la demande au premier `item` autre que `agent_message`, `reasoning` ou `error`. Un `item` de type `error` n'est pas un échec : un avertissement sur le mode code arrive à chaque lancement. L'échec est `turn.failed` ou un code de sortie non nul.
- La réponse arrive en un seul `item.completed`, sans affichage progressif : le panneau montre une attente.
- La consigne de Graphene est placée en tête du texte envoyé. Codex y ajoute sa propre consigne, environ 6 000 jetons par demande pour l'appel d'essai. L'aperçu le signale.

### Versions des CLI

Ces garanties dépendent de la version. Graphene lit `--version` avant la première demande et refuse une version antérieure à celles vérifiées ici. Une version plus récente est acceptée sous les contrôles ci-dessus.

Un test `#[ignore]` par CLI rejoue la vérification, à lancer avant chaque version de Graphene. Celui de Codex utilise le faux serveur, sans compte. **À vérifier pendant l'implémentation : Codex et Claude Code sous macOS**, non testés. Codex y reste désactivé tant que son test n'y passe pas.

## Configuration

```toml
[ai]
enabled = false
provider = "claude"

[ai.providers.claude]
type = "claude-code"      # "claude-code", "codex", "openai", "anthropic"

[ai.providers.ollama]
type = "openai"
base_url = "http://localhost:11434/v1"
model = "<model>"

[ai.providers.work]
type = "anthropic"
model = "<model>"
api_key_env = "ANTHROPIC_API_KEY"
```

- `model` est obligatoire pour une API et facultatif pour une CLI. Autres clés : `command` (CLI) et `preview` (`auto` ou `always`).
- `reader.rs` et `config::edit` acceptent des tables `[ai.providers.<nom>]` libres, avec les mêmes erreurs par clé qu'ailleurs. Une clé `api_key` est refusée avec un message qui renvoie au trousseau.
- Le sélecteur du panneau change le fournisseur de la conversation en cours, pas le défaut. Après un changement, l'aperçu affiche aussi l'historique : le nouveau fournisseur ne l'a jamais reçu, et il a pu être envoyé jusque-là sans validation à une API locale.

### Clé d'API

Ordre de recherche : `api_key_env` si elle est renseignée, sinon le trousseau (service `graphene-term`, compte égal au nom du fournisseur). Une API locale peut n'avoir aucune clé.

- Linux : `secret-service` 6, qui utilise `zbus` 6 comme Graphene. macOS : `security-framework` 3.
- **Écarté : `keyring` 4**, dont le backend Linux dépend de `zbus` 5, en double de la version actuelle.
- Les accès se font hors du thread UI, car le trousseau peut demander à être déverrouillé. Sans service de trousseau, les réglages proposent la variable d'environnement.

## Interface

### Panneau

Panneau egui à droite des panes. La partie commune avec `SettingsTab` (état egui, rendu, `prepare`, `paint`, polices, couleurs) devient un `EguiLayer` (`renderer::egui_layer`, tâche [#399](https://github.com/marmotz/graphene-term/issues/399) de [in-app-help](../in-app-help/technical.md)) partagé. Les deux ne sont jamais visibles ensemble : l'onglet des réglages masque les panes et le panneau, donc un seul `ContentPainter` suffit.

- **Écarté : des composants `renderer/chrome`.** Ils n'ont ni texte riche défilant, ni champ multiligne, ni sélection de texte.
- `Session::geometry` retire la largeur du panneau, et `relayout` redimensionne les panes à l'ouverture et à la fermeture. `settings_area` garde l'aire complète.
- Largeur : 380 px logiques par défaut, réglable en tirant le bord, conservée tant que la fenêtre vit. Pendant le geste, les panes ne sont redimensionnés qu'au relâchement. Minimum de 280 px, maximum de la moitié de la fenêtre. Une fenêtre trop étroite pour les deux affiche le panneau sur toute la largeur.
- Le panneau suit le pane actif. Son ouverture vaut pour la fenêtre.
- Clavier : un clic dans le panneau ou l'ouverture lui donne le clavier, `Échap` ou un clic dans un pane le rend. `ImeTarget` gagne un cas pour le panneau, et le routage reprend la forme de `settings_route` (`src/app/settings_tab.rs`).

De haut en bas : titre, sélecteur de fournisseur avec la mention « local » ou « distant », fermeture ; conversation ; brouillon avec le contexte joint, la question et **Envoyer**.

### Aperçu et envoi

Le brouillon **est** l'aperçu : il n'y a pas de dialogue en plus.

- **Distant** : une action (expliquer, corriger) remplit le brouillon et montre le contenu exact, déplié. Rien ne part avant **Envoyer**. Une question de suivi suit la même règle : son texte est déjà sous les yeux de l'utilisateur, et l'historique a été validé.
- **Local** : l'action part aussitôt. « Contenu envoyé » reste consultable sous chaque demande.
- Le contenu est figé dans le brouillon. Si un masque, le fournisseur ou le texte change, l'aperçu est recalculé avant de réactiver **Envoyer**.

### Accès

- **Menu contextuel** : `pane_menu` (`src/renderer/chrome/context_menu.rs:159`) gagne « Expliquer », « Corriger la commande » (bloc en `Status::Failure`) et « Poser une question », sur un bloc ou une sélection.
- **Palette et raccourci** : actions `ToggleAssistant`, `AssistantExplain`, `AssistantFix` et `AssistantSuggest`. Seule la première a un raccourci par défaut, `Ctrl+Shift+A`.
- **Bouton d'un bloc en échec** : dans la marge droite de la carte, déjà réservée au chevron. Il prend la première ligne si le bloc n'a pas de chevron (aucune sortie), sinon la deuxième, qui existe toujours quand il y a une sortie ou un résumé de repli. La grille ne change pas de taille. `GridLayout::hit` (`src/terminal/layout.rs:254`) gagne `Hit::Assistant`.
- **Assistant désactivé** : `pane_menu`, `palette::available`, les cartes et `Keybindings::action` l'ignorent. Le raccourci est alors transmis au programme. Seules restent la section des réglages et les lignes de la section des raccourcis.

### Commande proposée

La consigne demande une commande par bloc de code ` ```sh `. Chacun a les boutons **Exécuter**, **Insérer** et **Copier**.

**Insérer** écrit dans le pane de la conversation seul, jamais dans les panes en diffusion, et seulement si :

1. le shell est au prompt : `Phase::Prompt` et `editing` (`src/timeline/mod.rs`) ;
2. la commande ne contient aucun caractère de contrôle hors saut de ligne et tabulation ;
3. elle tient sur une ligne, ou le pane est en bracketed paste.

Sinon le bouton est grisé, avec la raison en infobulle. Les sauts de ligne finaux sont retirés. Le texte s'insère au curseur, sans effacer la saisie en cours. Sans intégration shell, seul **Copier** est disponible.

**Exécuter** est une action de l'utilisateur, aux mêmes conditions. Graphene demande d'abord à l'intégration shell de mettre la saisie de côté et n'envoie la commande qu'à sa réponse (`stashed`) ; le shell remet ensuite la saisie au prompt suivant (`src/timeline/run.rs`). Le bouton est grisé si l'intégration ne l'annonce pas (`prompt;run`).

### Réponse

Le Markdown est lu par `pulldown-cmark` 0.13 et dessiné par Graphene : paragraphes, listes, gras, code, blocs de code. Les images et le HTML sont affichés comme du texte, rien n'est téléchargé. Un lien montre son adresse et ne s'ouvre qu'au clic.

**Écarté : `egui_commonmark`** 0.27, qui demande egui 0.38 alors que Graphene utilise la 0.37.

Le texte du modèle passe par `UiText::user`, car `clippy.toml` interdit les méthodes de texte d'egui.

### Réglages

Nouvelle section « Assistant IA » (`SettingsSection`, `src/i18n.rs:176`) : interrupteur en haut, fournisseur par défaut, puis la liste des fournisseurs avec leur formulaire et un bouton **Tester**. Le test envoie une phrase fixe, sans donnée du terminal.

## Déroulement d'une demande

1. L'UI lit le contexte sous les verrous `Term` puis `Timeline`, et les relâche.
2. Elle masque, coupe et remplit le brouillon.
3. À l'envoi, un thread `assistant` exécute le fournisseur.
4. Il envoie `UserEvent::Assistant(PaneId, RequestId, Event)`, en regroupant les textes reçus dans un intervalle de 30 ms.
5. L'UI ignore un événement dont le `RequestId` n'est plus le courant.

Une seule demande à la fois par pane. Fermer le pane, la fenêtre ou désactiver l'assistant annule la demande. Pour une API, l'annulation est vue à la prochaine lecture : l'UI passe à l'état annulé sans attendre le thread.

La conversation est dans `Pane`, en mémoire seulement. Elle suit un pane déplacé, mais est perdue si la fenêtre est fermée ou redémarrée, même quand ses programmes continuent.

## Sécurité

- La sortie d'un terminal peut contenir des instructions destinées au modèle. La consigne la présente comme des données, mais la protection réelle est ailleurs : aucun outil, aucune exécution, insertion relue par l'utilisateur.
- La clé d'API n'apparaît ni dans les journaux ni dans les erreurs affichées. Le corps d'une erreur HTTP est limité à 500 caractères et passe par le masquage.

## Tests

- Purs : contexte, coupe, masquage (chaque motif et ses faux positifs), localité, Markdown, conditions d'insertion, états de la conversation.
- Fournisseurs : flux enregistrés, coupés à chaque octet, et serveur HTTP local (succès, 401, 429, flux interrompu, redirection refusée).
- CLI : faux exécutables qui contrôlent les arguments, l'entrée et l'arrêt, dont un `init` avec des outils.
- Interface : géométrie du panneau, routage des événements, bouton d'échec, et absence de toute entrée quand l'assistant est désactivé.

## Documentation

Nouvelle page `assistant.md` en anglais et en français, index, `README`, tableau de comparaison (après vérification des autres terminaux), pages des raccourcis et de la configuration, `config.default.toml`, `docs/dev/architecture.md` et `docs/dev/decisions.md`.

## Découpage en tâches d'implémentation

Préalable, dans les chemins de fichiers cliquables : [#341](https://github.com/marmotz/graphene-term/issues/341), répertoire de chaque bloc.

- [#342](https://github.com/marmotz/graphene-term/issues/342) : Contexte, masquage des secrets et consignes
- [#343](https://github.com/marmotz/graphene-term/issues/343) : Configuration `[ai]`
- [#344](https://github.com/marmotz/graphene-term/issues/344) : Trousseau du système
- [#345](https://github.com/marmotz/graphene-term/issues/345) : Fournisseurs API et thread des demandes
- [#346](https://github.com/marmotz/graphene-term/issues/346) : Fournisseur Claude Code
- [#347](https://github.com/marmotz/graphene-term/issues/347) : Fournisseur Codex
- ~~[#348](https://github.com/marmotz/graphene-term/issues/348) : Hôte egui partagé~~ : fermée comme doublon de [#399](https://github.com/marmotz/graphene-term/issues/399) (feature [in-app-help](../in-app-help/technical.md#1-une-couche-egui-partagée-par-fenêtre)), dont dépendent #349 et #352
- [#349](https://github.com/marmotz/graphene-term/issues/349) : Panneau latéral, aperçu et envoi
- [#350](https://github.com/marmotz/graphene-term/issues/350) : Réponse mise en forme et insertion d'une commande
- [#351](https://github.com/marmotz/graphene-term/issues/351) : Accès depuis les blocs et la palette
- [#352](https://github.com/marmotz/graphene-term/issues/352) : Section « Assistant IA » des réglages
