# Fournisseurs d'IA personnalisés : conception technique

Décisions produit : [overview.md](overview.md). Cette feature complète l'[assistant IA](../ai-assistant/technical.md).

## État actuel

- `AiProvider` (`src/config/ai.rs`) a déjà `type` (`openai`, `anthropic`), `model`, `base_url`, `api_key_env` et `preview`. Les tables `[ai.providers.<nom>]` sont libres, et un fournisseur avec une valeur invalide est écarté en entier.
- `Api::run` (`src/assistant/provider/mod.rs`) envoie `content-type`, `user-agent: graphene/<version>`, puis les en-têtes du format : `Authorization: Bearer` pour OpenAI (`openai::headers`), `x-api-key` et `anthropic-version` pour Anthropic (`anthropic::headers`). Aucun en-tête n'est configurable.
- `Api::key` exige une clé pour une adresse distante (`Failure::MissingKey`).
- Le trousseau (`src/platform/keychain.rs`) range un secret par compte, le compte étant le nom du fournisseur.
- `AiOp` (`src/config/edit/ai.rs`) écrit et supprime les fournisseurs. La section des réglages n'existe pas encore ([#352](https://github.com/marmotz/graphene-term/issues/352)).
- La conversation d'un pane (`src/assistant/chat.rs`) n'a pas d'identifiant. `uuid` est déjà une dépendance (`Cargo.toml:68`, v7).
- Les redirections ne sont pas suivies (`Api::agent`) : les en-têtes ne partent que vers l'hôte configuré.

## Configuration

```toml
[ai.providers.opencode]
type = "openai"
base_url = "https://opencode.ai/inference/go/openai/v1"
model = "<model>"
auth = "bearer"                     # "bearer" ou "x-api-key"
secret_headers = ["x-team-token"]   # valeurs dans le trousseau

[ai.providers.opencode.headers]
x-opencode-session = "ses_{session_id}"
```

- `auth` absent : `bearer` pour `openai`, `x-api-key` pour `anthropic`. Les fichiers existants gardent leur comportement.
- `headers` : table de chaînes, envoyées en clair. `secret_headers` : noms des en-têtes dont la valeur est dans le trousseau.
- `auth`, `headers` et `secret_headers` ne valent que pour les API (`AiProviderType::takes`).
- Validation : nom au format d'un en-tête HTTP (token), valeur sans caractère de contrôle. Les noms sont comparés sans tenir compte de la casse, et un nom présent deux fois est refusé.
- Refusés : `content-type`, `content-length`, `host`, `connection`, `transfer-encoding`, gérés par Graphene.
- `authorization`, `x-api-key`, `api-key` et `cookie` sont refusés dans `headers` : leur valeur doit être secrète, comme pour `api_key` aujourd'hui. Le message ne cite jamais la valeur.

**Écarté : un tableau `[[...headers]]` avec `name`, `value`, `secret`.** Plus long à écrire à la main, et il permet une valeur secrète en clair dans le fichier.

## Envoi

- Les en-têtes sont réunis dans une liste où un en-tête configuré **remplace** celui de même nom envoyé par Graphene (`anthropic-version`, `user-agent`, `authorization`, `x-api-key`). `ureq` ajoute au lieu de remplacer : la fusion se fait avant.
- Avec un en-tête configuré `authorization`, `x-api-key` ou `api-key` (secret), la clé devient facultative. Un fournisseur qui s'authentifie par son propre en-tête fonctionne ainsi.
- Un secret d'en-tête absent du trousseau arrête la demande avec une nouvelle erreur `Failure::MissingHeader(name)`, avant tout envoi.
- Les valeurs secrètes sont retirées des textes d'erreur, comme la clé (`detail`), qui reçoit la liste des secrets.

## Identifiant de session

- `{session_id}` est remplacé dans les valeurs, secrètes ou non, par un UUID v7 sans préfixe. Le préfixe attendu par un service (`ses_`) s'écrit dans la valeur.
- `Chat` crée l'identifiant à la première demande et le garde jusqu'à la fermeture du pane. `Sending` et `Request` le transportent.
- Changer de fournisseur ne change pas l'identifiant : c'est la même conversation.
- Les demandes hors conversation (liste des modèles, **Tester**) en reçoivent un à usage unique.

## Trousseau

- Compte d'un en-tête : `<fournisseur>/<en-tête en minuscules>`. Un nom de fournisseur ne contient pas `/` (`is_provider_name`), donc aucune collision avec le compte de la clé.
- Supprimer un fournisseur ou un en-tête secret, ou décocher « secret », efface son entrée. Renommer un fournisseur, si les réglages le permettent, déplace ses entrées.
- Les accès restent hors du thread UI (`in_background`).

## Liste des modèles

- `GET <base_url>/models` au format OpenAI, `GET <base_url>/v1/models` au format Anthropic, avec les mêmes en-têtes et la même clé qu'une demande. Réponse lue dans `data[].id`, corps limité à `BODY_LIMIT`.
- Demandée par un bouton des réglages, jamais automatiquement : rien ne part sans action de l'utilisateur.
- En cas d'échec, l'erreur est affichée et la saisie du modèle reste libre.
- Vérifié le 2026-12-25 sans clé : `https://opencode.ai/inference/go/openai/v1/models` répond 200 avec ce format.

## Réglages

La section de [#352](https://github.com/marmotz/graphene-term/issues/352) reçoit, pour une API : la liste `auth`, les lignes d'en-têtes (nom, valeur, case « secret », suppression, **Ajouter**), une aide courte sur `{session_id}`, et à côté du champ modèle un bouton **Charger les modèles** avec une liste filtrable. La valeur d'un en-tête secret n'est jamais réaffichée, comme la clé.

Libellés et aides dans toutes les langues.

## OpenCode Go

- Format OpenAI, base ci-dessus, `auth = "bearer"`, en-tête de session ci-dessus. Le `User-Agent` de Graphene convient.
- Non vérifié : un envoi réel avec un compte, et les [conditions d'utilisation](https://opencode.ai/legal/terms-of-service), l'offre visant les agents de code. La documentation ne présente pas OpenCode Go comme testé tant que ce n'est pas fait.

## Tests

- Purs : lecture et erreurs de `auth`, `headers`, `secret_headers` (noms refusés, casse, valeur secrète non citée), écriture par `AiOp` avec commentaires conservés, fusion des en-têtes, remplacement de `{session_id}`, lecture de la liste des modèles.
- Serveur HTTP local : en-têtes reçus, secrets lus d'un trousseau factice, secret absent, secret masqué dans une erreur, `/models` en succès, 404 et JSON inattendu.
- Conversation : même identifiant d'une demande à l'autre, différent d'un pane à l'autre.
- Interface : lignes d'en-têtes et bouton des modèles dans les réglages.

## Documentation

`assistant.md` et `configuration.md` dans les cinq langues, `config.default.toml`, `docs/dev/decisions.md`, `README.md` et `README.fr.md`, un changeset.

## Découpage en tâches d'implémentation

- [#528](https://github.com/marmotz/graphene-term/issues/528) : feat(assistant): choose how the API key is sent
- [#529](https://github.com/marmotz/graphene-term/issues/529) : feat(assistant): send custom HTTP headers
- [#530](https://github.com/marmotz/graphene-term/issues/530) : feat(assistant): keep secret HTTP headers in the keychain
- [#531](https://github.com/marmotz/graphene-term/issues/531) : feat(settings): load the models of a provider

Préalable : [#352](https://github.com/marmotz/graphene-term/issues/352), section des réglages de l'assistant.
