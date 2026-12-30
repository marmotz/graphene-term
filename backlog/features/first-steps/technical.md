# Premiers pas : conception technique

Voir [overview.md](overview.md). Les deux volets sont indépendants.

## A. Assistant de démarrage

### Existant

- `Session::appear` (`src/app/help_panel.rs:122`) ouvre la page d'accueil à la première
  apparition d'une fenêtre visible, puis écrit `welcome_seen` dans `help.json`.
- `WelcomeGate` (`src/help/welcome.rs:8`) décide une seule fois, si `help.tips` est actif
  et la page jamais vue.
- `HelpState` (`src/state/help.rs:26`) fusionne les écritures de la fenêtre et du terminal
  quick (`merge`, ligne 54).
- `Overlay` (`src/app/mod.rs:166`) : boîtes modales, dont `Export`, dessinée avec egui
  (`src/app/export/mod.rs:387`).
- L'onglet des réglages (`SettingsTab`, `src/settings/mod.rs:84`) sait écrire la
  configuration (`write`, ligne 243), prévisualiser un thème (`take_preview`, ligne 151) et
  gérer le formulaire fournisseur (`assistant_providers`,
  `src/settings/view/assistant.rs:193`).

### Déclenchement

- `HelpState` gagne `onboarding_seen` (fusionné par `|=`). `welcome_seen` est supprimé : la
  page d'accueil ne s'ouvre plus seule, et serde ignore la clé restée dans le fichier.
- `WelcomeGate` devient `OnboardingGate` (`src/help/onboarding.rs`), mêmes règles. Les
  utilisateurs existants n'ont pas `onboarding_seen` : ils voient l'assistant une fois.
- `help.tips = false` : pas d'ouverture automatique, comme l'accueil aujourd'hui.
- Si un calque est déjà ouvert (choix d'une disposition au lancement), la décision est
  reportée à sa fermeture.
- `onboarding_seen` est écrit à l'ouverture, pas à la fin : une fermeture de la fenêtre ne
  relance pas l'assistant.
- Nouvelle action `ShowOnboarding` (`show_onboarding`) dans la palette, déclarée aux mêmes
  endroits que `ShowWelcome` (`src/input/mod.rs:106`, `src/i18n/actions.rs:130`,
  `src/help/actions.rs:66`, `command_palette.rs:324`, `keyboard.rs:77` et `:1026`,
  `settings_tab.rs:35` et `:137`).

### Calque

`Overlay::Onboarding(Box<Onboarding>)`, fenêtre egui centrée sur le modèle de l'export.

| Étape | Contenu |
|---|---|
| Thème | champs `ThemeFollow`, `ThemeName`, `ThemeLight`, `ThemeDark` |
| Police | champs `FontFamily`, `FontSize` |
| Raccourcis | palette, partage, nouvel onglet, recherche, aide, avec leurs touches réelles (`Keybindings::rows`) ; lien vers la page d'accueil |
| Assistant | le formulaire fournisseur des réglages, marqué facultatif |

- Boutons Précédent, Suivant, Passer ; `Échap` passe tout. Passer n'annule pas les réglages
  déjà appliqués.
- `Onboarding` possède son propre `SettingsTab` : mêmes champs, mêmes écritures, même
  aperçu, mêmes fils de test et de liste des modèles. La vue des réglages expose le dessin
  d'un groupe de champs (`field_rows`, `src/settings/view/mod.rs:969`) et des fournisseurs.
- Les rechargements de configuration et les réponses de l'assistant (`assistant_reply`,
  `src/settings/mod.rs:476`) sont aussi transmis à ce `SettingsTab`.
- Le texte saisi (dont la clé) suit les règles du formulaire existant (trousseau).

**Écarté** : un formulaire propre à l'assistant (duplique la validation, le trousseau et le
test) ; l'ouverture de l'onglet des réglages (pas de parcours par étapes).

## B. Explications d'erreurs

### Diagnostic

Module pur `src/timeline/diagnosis.rs`. Calculé à la fin d'un bloc (`Timeline::finish`,
`src/timeline/mod.rs:1097`) si `Status::Failure(code)`, à partir des dernières lignes de la
sortie, et rangé dans `Block::diagnosis`. Le rejeu du journal le recalcule : rien à
persister.

| Cas | Reconnaissance | Commande suggérée |
|---|---|---|
| Commande introuvable | code 127 ; nom lu dans le message du shell | recherche de paquet |
| Droits refusés | code 126, ou message | `chmod +x` sur un script lancé par son chemin, sinon `ls -l` |
| Fichier absent | message | `ls -la` du dossier parent |
| Port occupé | message portant le port | `ss -ltnp 'sport = :N'` (Linux), `lsof -nP -iTCP:N -sTCP:LISTEN` (macOS) |
| Disque plein | message | `df -h` |

- Les messages en, fr, es, de, it sont relevés sur de vraies sorties (bash, zsh, fish,
  coreutils), enregistrées dans `fixtures/`, comme pour les préréglages des déclencheurs.
  Aucune chaîne n'est écrite de mémoire.
- Si le code ou le message ne permet pas de conclure, pas d'explication.
- Recherche de paquet : `apt search`, `dnf provides`, `pacman -F`, `zypper search` ou
  `brew search`, selon le gestionnaire trouvé dans le `PATH`, cherché une fois.
- Bloc distant (`Block::host`) : pas de recherche de paquet ni de commande de port, le
  système distant étant inconnu. `ls`, `chmod` et `df` restent proposés.

### Sécurité

Les noms, chemins et ports viennent de la sortie, donc d'un contenu non fiable.

- Nom de commande limité à `[A-Za-z0-9._+-]`, sans `-` initial ; port entre 1 et 65535.
- Chemin refusé s'il contient un caractère de contrôle, une barre oblique inverse (fish
  l'interprète entre apostrophes) ou commence par `-` ; sinon mis entre apostrophes, comme
  `src/app/layouts.rs:462`.
- Refusé : l'explication reste, sans commande.
- Insertion par `insert_untyped` (`src/app/copy_paste.rs:107`) dans le pane du bloc, qui
  écarte les caractères cachés. Jamais de retour à la ligne : rien n'est exécuté.

### Affichage

- Visible sous le dernier bloc terminé en échec ; les blocs `Empty` et `Cancelled` qui
  suivent ne la retirent pas, la commande terminée suivante si. Masquée si le bloc est
  replié, sur l'écran alternatif, ou avec `help.tips = false`.
- Nouvelles lignes de vue `RowSource::Explanation` (`src/timeline/view.rs:28`) au bas de la
  carte, sur le modèle de `Summary` : texte replié selon les colonnes, puis la commande avec
  un bouton **Insérer**, actif seulement à l'invite (`Phase::Prompt`).
- Ces lignes ne sont ni sélectionnables, ni exportées, ni lues par `graphene ctl`.
- Textes dans `i18n/*.ftl`.

**Écarté** : une bulle flottante (masque la sortie, et l'astuce occupe déjà ce coin) ; un
badge à ouvrir (un débutant ne le trouve pas) ; les déclencheurs (ils n'ont ni code de
sortie ni texte sous le bloc).

## Réglages, documentation, tests

- Aucune nouvelle clé. Le libellé et l'aide de `help.tips`, son commentaire
  (`src/config/values.rs:390`) et `config.default.toml` mentionnent l'assistant et les
  explications.
- Documentation : `getting-started.md` (premier lancement, page d'accueil),
  `command-blocks.md`, `configuration.md`, `keybindings.md`, les README et
  `docs/dev/architecture/modules.md`.
- Tests : porte d'ouverture et fusion de `help.json` ; diagnostic sur les fixtures, dont les
  noms piégés ; disposition des lignes d'explication ; étapes de l'assistant.

## Découpage en tâches d'implémentation

- [#668](https://github.com/marmotz/graphene-term/issues/668) : Calque de l'assistant de démarrage et étape raccourcis
- [#669](https://github.com/marmotz/graphene-term/issues/669) : Étapes thème et police (après #668)
- [#670](https://github.com/marmotz/graphene-term/issues/670) : Étape fournisseur de l'assistant (après #669)
- [#671](https://github.com/marmotz/graphene-term/issues/671) : Diagnostic des échecs courants
- [#672](https://github.com/marmotz/graphene-term/issues/672) : Affichage des explications (après #671)

## Retours de revue (après #672)

- Ordre des étapes : thème, police, astuces et assistant, raccourcis (avec « Ouvrir l'aide »).
- `help.tips` ne conditionne plus la fenêtre ; son interrupteur est dans l'étape assistant.
- Pas d'interrupteur `ai.enabled` dans la fenêtre : enregistrer un fournisseur l'active.
- Bouton **Exécuter** à côté d'**Insérer** (`Pane::execute_command`), omis si la commande
  n'est pas affichée telle quelle.
- Les messages suivis de `(os error N)` (`bat`, `rg`) sont diagnostiqués.
