# Assistant IA optionnel

**Statut** : tâches créées — voir [technical.md](technical.md)

## Contexte

Warp et Wave intègrent une IA qui lit les sorties du terminal : expliquer une erreur, proposer une commande, corriger une commande ratée. Une partie des utilisateurs se méfie d'une IA imposée ou qui envoie leur terminal dans le cloud. Les blocs de commande de Graphene donnent un contexte précis (commande, sortie, statut, répertoire) à transmettre.

## Objectif

Proposer un assistant IA entièrement optionnel, désactivé par défaut, qui travaille sur un bloc ou une sélection, ou à partir d'une description en langage naturel. L'utilisateur choisit le modèle et voit ce qui est envoyé.

## Décisions actées

### Activation et accès

- **Optionnel** : l'assistant est désactivé par défaut. Tant qu'il l'est, il n'apparaît que dans la fenêtre de réglages : aucun menu, bouton ni raccourci ailleurs.
- **Accès une fois activé** : menu contextuel d'un bloc ou d'une sélection, palette de commandes, raccourci modifiable, et bouton discret sur la carte d'un bloc en échec. Rien n'est envoyé sans action de l'utilisateur.

### Actions

- **Expliquer** un bloc ou une sélection.
- **Corriger** la commande d'un bloc en échec.
- **Proposer** une commande à partir d'une description en langage naturel.
- **Question libre** sur un bloc ou une sélection.
- **Commande proposée** : **Insérer** la met au prompt sans l'exécuter, **Exécuter** l'insère et la lance au clic de l'utilisateur, sans confirmation, en remettant ensuite ce qu'il avait saisi. L'IA n'exécute jamais rien.

### Panneau

- **Panneau latéral** : les réponses s'affichent à côté du terminal, qui rétrécit pour lui laisser la place.
- **Conversation par pane** : les questions de suivi sont possibles. La conversation est perdue à la fermeture du pane.

### Fournisseurs

- **Trois types** : une CLI déjà installée (Claude Code, Codex, etc.) avec son propre compte, une API locale (Ollama, etc.), ou une API distante avec la clé de l'utilisateur. Les API acceptées sont celles au format OpenAI ou Anthropic.
- **Choix** : un fournisseur par défaut dans les réglages, et un sélecteur dans le panneau pour en changer.
- **CLI limitée à répondre** : elle ne reçoit que le contenu de l'aperçu, sans accès aux fichiers ni aux commandes. Une CLI qui ne permet pas cette restriction n'est pas prise en charge.
- **Clé d'API** : dans le trousseau du système, ou dans une variable d'environnement désignée par la configuration. Jamais en clair dans le fichier de configuration.

### Données envoyées

- **Contexte d'un bloc** : commande, sortie, statut, répertoire, shell et système. Aucun autre bloc n'est joint.
- **Aperçu** : le contenu exact est à valider avant chaque envoi à une API distante ou à une CLI, toujours traitée comme distante. Avec une API locale, l'envoi est direct et le contenu reste consultable ensuite. Un modèle distant servi par un Ollama local compte comme distant.
- **Ajouts des CLI** : une CLI peut ajouter ses propres informations (Claude Code envoie l'e-mail du compte, le système et la date). L'aperçu montre ce que Graphene transmet et signale ces ajouts.
- **Secrets** : ceux qui sont reconnus sont masqués par défaut avant l'envoi et signalés dans l'aperçu. La détection ne peut pas tout repérer, et l'interface ne doit pas laisser croire le contraire.
- **Sortie trop longue** : le début et la fin sont gardés, le milieu est coupé, et la coupe est indiquée dans l'aperçu. Pour viser un passage précis, l'utilisateur le sélectionne.

## Ordre des features

- [Aide dans l'application](../in-app-help/overview.md) : cette feature dépend de sa tâche [#399](https://github.com/marmotz/graphene-term/issues/399) (couche egui partagée), qui remplace l'ancienne tâche #348 de l'assistant. Les deux features ouvrent un panneau à droite : leur cohabitation reste à décider quand l'assistant sera repris.
- [Chemins de fichiers cliquables](../clickable-file-paths/overview.md) : cette feature dépend de sa tâche [#341](https://github.com/marmotz/graphene-term/issues/341) (répertoire de chaque commande), pas du reste de la feature.
