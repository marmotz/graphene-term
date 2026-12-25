# Fournisseurs d'IA personnalisés

**Statut** : tâches créées — voir [technical.md](technical.md)

## Contexte

L'[assistant IA](../ai-assistant/overview.md) est considéré comme livré. Il sait appeler une API au format OpenAI ou Anthropic à une adresse choisie, avec une clé, et sa conception prévoit un formulaire de fournisseur dans les réglages. Certains services demandent plus que cela : un en-tête HTTP supplémentaire ou une autre façon d'envoyer la clé. OpenCode Go est le cas de référence.

Constats sur OpenCode Go ([documentation](https://opencode.ai/docs/go/), [clients tiers](https://opencode.ai/docs/console/harnesses), consultées le 2026-12-25, pas encore essayées avec un compte) :

- Base `https://opencode.ai/inference/go`, avec un chemin par format : `/openai/v1/chat/completions`, `/anthropic/v1/messages`, et aussi les formats OpenAI Responses et Gemini.
- Clé envoyée en `Authorization: Bearer`, y compris dans les exemples. Rien n'indique que `x-api-key`, utilisé aujourd'hui pour le format Anthropic, soit accepté.
- En-tête `x-opencode-session: ses_...` demandé, stable pour une conversation et différent d'une conversation à l'autre. Un en-tête à valeur fixe ne suffit donc pas.
- Le client doit s'annoncer avec son propre `User-Agent` (Graphene envoie déjà `graphene/<version>`).
- L'offre est destinée aux agents de code. L'usage depuis un assistant de terminal reste à vérifier dans ses conditions d'utilisation.

## Objectif

Pouvoir configurer, depuis les réglages, l'accès à n'importe quel fournisseur compatible : format d'API, adresse, clé, en-têtes HTTP et modèle. Se connecter à OpenCode Go doit être possible sans outil intermédiaire.

## Décisions actées

- **Format d'API** : choisi par l'utilisateur, compatible OpenAI ou compatible Anthropic. Les formats OpenAI Responses et Gemini ne sont pas couverts pour l'instant.
- **Champs configurables** : adresse, clé d'API, en-têtes HTTP supplémentaires.
- **En-tête de session** : la variable `{session_id}`, placée dans la valeur de n'importe quel en-tête, est remplacée par un identifiant généré, stable pour une conversation et différent d'une conversation à l'autre.
- **Envoi de la clé** : choix `Authorization: Bearer` ou `x-api-key` dans le formulaire, prérempli selon le format d'API.
- **En-têtes secrets** : chaque en-tête a une case « secret ». Sa valeur va alors dans le trousseau, comme la clé. Les autres en-têtes restent en clair dans le fichier de configuration.
- **Pas de modèles préremplis de fournisseur** : l'utilisateur saisit lui-même les champs.
- **Choix du modèle** : liste chargée depuis l'API (`/models`), avec la saisie manuelle toujours possible.
- Les règles de l'assistant restent valables : aperçu avant un envoi distant, masquage des secrets, clé jamais en clair dans le fichier de configuration.
