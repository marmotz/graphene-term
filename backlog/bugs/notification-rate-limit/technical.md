# No rate limit on desktop notifications — conception technique

Voir [overview.md](overview.md) pour les décisions produit. Numéros de ligne relevés au
commit `de72218`.

## État actuel

### Trois envois sans limite

| Envoi | Où | Déclencheur |
| --- | --- | --- |
| `Command::Show` | [`Session::notify`](../../../src/app/notices.rs) (ligne 10) | chaque notice voulue d'un panneau non regardé |
| `Command::Badge` | [`Session::sync_badge`](../../../src/app/notices.rs) (ligne 54) | chaque changement du total non vu, donc chaque notice |
| `request_user_attention` | [`Session::handle_terminal_event`](../../../src/app/terminal_events.rs) (ligne 99) | chaque `TermEvent::Bell`, sans lire la configuration |

- Sous Linux, les deux premiers passent par un `mpsc::channel` **non borné**
  ([`Notifier::channel`](../../../src/notifications/backend.rs), ligne 77), lu par un
  thread qui fait un appel D-Bus bloquant par commande
  ([`run`](../../../src/notifications/linux.rs)). Si le serveur de notifications est plus
  lent que le programme, la file grossit et le `Close` envoyé quand l'utilisateur regarde
  le panneau attend derrière tous les `Show` en retard.
- Sous macOS, les commandes s'exécutent directement sur le thread UI
  ([`macos.rs`](../../../src/notifications/macos.rs), ligne 191).

### Remise à zéro et fermeture

- [`Pane::clear_unseen`](../../../src/pane.rs) (ligne 223) remet le compteur à 0 et rend
  le `Close`. Appelé par `Session::clear_unseen` (focus, changement de panneau, clic).
- Un panneau fermé sort du `Workspace` avec son état, puis `sync_badge` est appelé
  ([panes.rs:238](../../../src/app/panes.rs)), de même à la réinitialisation du quick
  terminal ([quick.rs:608](../../../src/app/quick.rs)).

### Réveils

[`App::about_to_wait`](../../../src/app/application.rs) (ligne 690) combine avec
`earliest` les échéances des `*_tick(now) -> Option<Instant>` de la session. Aucun
nouveau thread ni timer n'est nécessaire.

### Configuration : aucune table imbriquée aujourd'hui

`[notifications.rate_limit]` serait la première table de second niveau. Le code suppose
partout `section` + `clé` :

| Endroit | Comportement avec `[notifications.rate_limit]` |
| --- | --- |
| [`Reader::read_section_key`](../../../src/config/reader.rs) | `rate_limit` signalé comme clé inconnue |
| [`Reader::unknown_key`](../../../src/config/reader.rs) | une section `a.b` serait citée (`"a.b".clé`) par `key_path` |
| [`commented_keys`](../../../src/config_edit/mod.rs) (ligne 89) | `value.get("notifications.rate_limit")` rend `None` : options jamais ajoutées aux fichiers existants |
| [`active_item`](../../../src/config_edit/prune.rs) (ligne 326) | option active vue comme absente, donc ajoutée en double en commentaire |
| [`pruned_text`](../../../src/config_edit/prune.rs) (ligne 134) | `--prune` échoue (`cannot locate unknown configuration key`) sur une clé inconnue de la sous-table |

Déjà compatibles :

- `ConfigEdit::set`, `value` et `remove` parcourent un chemin de longueur quelconque.
  L'algorithme de `set`, rejoué avec la version verrouillée de `toml_edit` (0.25.19),
  donne un TOML valide dans les trois cas : section absente (un en-tête
  `[notifications]` vide précède la sous-table), section présente, table en ligne.
- `field_of_key` et `section_of_key` ([model.rs:1032](../../../src/settings/model.rs))
  comparent le chemin complet et le premier segment.

## Conception retenue

### 1. Un seau pur : `src/notifications/limit.rs`

Nouveau module sans horloge ni E/S, le temps étant passé en argument comme dans
`progress.rs`.

```rust
/// Sends already counted against a rate limit, forgotten at `per_second`.
#[derive(Debug, Default)]
pub struct Bucket {
    used: f64,
    updated: Option<Instant>,
}

impl Bucket {
    /// Counts one send at `now` if `limit` allows it.
    pub fn take(&mut self, limit: RateLimit, now: Instant) -> bool;
    /// When the next send is allowed: `now` or earlier if it already is, `None` if too
    /// far to be represented.
    pub fn ready_at(&self, limit: RateLimit, now: Instant) -> Option<Instant>;
}
```

- À l'instant `now`, `used` vaut `max(0, used - écoulé * per_second)`. Un envoi est permis
  si `used + 1 <= burst_count`, et ajoute alors 1.
- On compte les envois **consommés** et non les jetons restants : un seau neuf vaut 0
  sans connaître la limite, et un changement de configuration s'applique sans conversion.
- `per_second == 0` : `take` rend toujours `true` sans rien compter.
- Comparaison avec une tolérance (`1e-6`), pour qu'un réveil exactement à `ready_at` ne
  soit pas refusé par l'arrondi des flottants.
- `ready_at` utilise `Duration::try_from_secs_f64` et `Instant::checked_add` :
  `from_secs_f64` paniquerait avec un `per_second` minuscule. Sans échéance
  représentable, l'envoi attend une notice suivante ou un changement de configuration.

Deux usages, dans le même module :

```rust
/// The notifications of a pane: the latest one waits when the limit is reached.
#[derive(Debug, Default)]
pub struct Outbox {
    bucket: Bucket,
    pending: Option<(String, String)>, // title, body
}

impl Outbox {
    /// Replaces the waiting notification.
    pub fn push(&mut self, title: String, body: String);
    /// The waiting notification, once the limit allows it.
    pub fn poll(&mut self, limit: RateLimit, now: Instant) -> Option<(String, String)>;
    /// When the waiting notification is due, `None` when nothing waits.
    pub fn deadline(&self, limit: RateLimit, now: Instant) -> Option<Instant>;
    /// Drops the waiting notification; the sends already made still count.
    pub fn clear(&mut self);
}
```

`push` puis `poll` immédiat couvre aussi bien l'envoi direct que l'attente. `clear` ne
remet pas le seau à zéro : sinon, alterner le focus rouvrirait une rafale complète.

### 2. Notifications : une `Outbox` par panneau

- `Pane` gagne un champ `outbox: Outbox`, à côté de `unseen`.
- `Session::notify` garde l'ordre actuel (`wanted`, `watched`, `add_unseen`, `content`),
  puis `push` et `poll` ; `Command::Show` n'est envoyé que si `poll` rend quelque chose.
  Compteurs et redessin restent immédiats.
- `Pane::clear_unseen` appelle `outbox.clear()` : une notification en attente n'est
  jamais envoyée après le `Close`.
- **Fermeture du panneau** : l'`Outbox` disparaît avec le `Pane`, sa notification en
  attente est abandonnée (décision de l'overview). Aucun code à ajouter.

### 3. Badge : hausses limitées, baisses immédiates

[`Badge`](../../../src/notifications/mod.rs) gagne un `Bucket`, et
`sync(total, limit, now)` :

| Cas | Résultat |
| --- | --- |
| `total == shown` | rien |
| `total < shown` | envoi immédiat, sans consommer le seau |
| `total > shown` | envoi si `take` l'accepte, sinon rien |

Pas d'état « en attente » : tant que `total > shown`, le badge est en retard et
`Badge::deadline(total, limit, now)` donne l'échéance. Le total envoyé est relu à ce
moment, donc exact. `sync_badge` garde ses appelants actuels.

### 4. Demande d'attention

`Session` gagne `attention: Bucket`. Dans la branche `TermEvent::Bell`,
`request_user_attention` n'est appelé que si `take` l'accepte ; sinon la demande est
ignorée, sans échéance. La notice `Notice::Bell` est toujours transmise à `notify`, qui
applique sa propre limite.

### 5. Réveil : `Session::notices_tick`

Dans `src/app/notices.rs`, appelé par `about_to_wait` avec les autres `*_tick` :

1. pour chaque panneau, `outbox.poll` et envoi du `Show` s'il est dû ;
2. `sync_badge` ;
3. retour de la plus proche échéance des `Outbox` et du badge, `None` si rien n'attend.

Sans rien en attente, la boucle garde `ControlFlow::Wait` : aucun réveil ajouté au repos.
`about_to_wait` suit aussi le rechargement de la configuration, donc
`per_second = 0` libère aussitôt ce qui attendait.

### 6. Configuration

[`values.rs`](../../../src/config/values.rs) :

```rust
/// `[notifications.rate_limit]`: how often a pane's notifications, the badge and the
/// attention requests reach the desktop.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RateLimit {
    /// Sends per second once the burst is used up; 0 turns the limit off.
    pub per_second: f32,
    /// Sends allowed at once before being limited (at least 1).
    pub burst_count: u32,
}
```

`NotificationsConfig` gagne `rate_limit: RateLimit` (défaut `1.0` et `5`). `f32` comme les
autres décimaux de la configuration : `SettingsModel::text` et `same` travaillent à cette
précision. `Session::apply_config` copie déjà `new.notifications`
([refresh.rs:130](../../../src/app/refresh.rs)).

Lecture (`reader.rs`) :

- `("notifications", "rate_limit")` exige une table (`ConfigMsg::MustBeTable` sinon, les
  valeurs précédentes étant conservées), puis lit ses clés une à une avec `Reader::set` et
  les segments `["notifications", "rate_limit", clé]`.
- `per_second` : fini et `>= 0`, sinon `ValueError::NotNegative` (couvre `nan` et `inf`,
  admis par TOML), comme `window.padding`.
- `burst_count` : `>= 1`, sinon `ValueError::AtLeast(1.0)`, comme `command_threshold`.
- Clé inconnue : `unknown_key(Some("notifications.rate_limit"), …)`, qui découpe
  désormais la section sur `.` pour former les segments. Les sections passées sont
  toujours des noms connus, sans point propre.

Édition (`config_edit`) : une fonction commune `section_table(table, "a.b")` descend les
segments. Elle est utilisée par `active_item` et `pruned_text` ; `commented_keys`, qui
travaille sur `toml::Value`, descend de la même façon.

[`config.default.toml`](../../../config.default.toml), juste après `# bell = false` :

```toml
# [notifications.rate_limit]
## Notifications a pane can send at once before being limited (at least 1). The badge and the attention requests of the window follow the same limit, each on its own.
# burst_count = 5
## Notifications per second once the burst is used up (0.2 is one every 5 seconds). 0 turns the limit off.
# per_second = 1.0
```

### 7. Fenêtre des paramètres

Deux champs numériques à la fin de la section Notifications, dans la grille existante :

| `SettingsField` | Chemin | `NumberRange` | Libellé (fr) |
| --- | --- | --- | --- |
| `NotificationsBurstCount` | `notifications.rate_limit.burst_count` | min 1, max `u32::MAX`, entier | Notifications d'affilée avant limitation |
| `NotificationsPerSecond` | `notifications.rate_limit.per_second` | min 0, sans max, décimal | Notifications par seconde ensuite (0 : sans limite) |

`SettingsField::ALL` passe de 37 à 39 ([i18n.rs:254](../../../src/i18n.rs)). Libellés à
ajouter dans `en-US`, `fr`, `es`, `de` et `it` ; `en-GB` et `fr-CA` n'ont pas les libellés
de cette section et héritent.

## Alternatives écartées

- **Délai minimal entre deux envois** : bloquerait deux messages rapprochés, refusé dans
  l'overview.
- **Crate `governor`** : une dépendance pour quelques lignes d'arithmétique, sans la règle
  « garder la dernière ».
- **Limiter dans le backend** : à écrire deux fois (thread sous Linux, thread UI sous
  macOS), sans couvrir la demande d'attention, et la file non bornée resterait.
- **Seau dans `Session`, par `PaneId`** : une table à nettoyer à chaque fermeture, alors
  que `Pane` porte déjà `unseen` et disparaît avec lui.
- **Clés à plat dans `[notifications]`** : éviterait le travail sur les tables imbriquées,
  mais la sous-table est une décision de l'overview.

## Conséquences

- **Usage normal** : inchangé jusqu'à 5 notifications d'affilée par panneau.
- **File du backend** : en régime limité, au plus `per_second` `Show` par seconde et par
  panneau ; le `Close` n'attend plus derrière un long retard. Avec `per_second = 0`, le
  comportement actuel revient.
- **Fichiers de configuration existants** : aucune migration. Les nouvelles options y sont
  ajoutées en commentaire, comme toute option manquante.
- **Ancienne version de Graphene** lisant un fichier avec la sous-table : clé inconnue
  signalée et ignorée, le reste est lu.

## Tests

- `notifications/limit.rs` : 2 envois rapprochés passent ; sur 10, 5 passent et le dernier
  part à l'échéance, une seule fois ; envoi accepté exactement à `ready_at` ; débit
  décimal (`0.2`) ; `per_second = 0` ; `per_second` minuscule sans panique ; changement de
  limite en cours ; `clear` abandonne l'attente sans rendre la rafale.
- `notifications/mod.rs` : badge limité à la hausse avec rattrapage du total exact, baisse
  immédiate même seau épuisé. Adapter `the_badge_is_sent_only_when_the_total_changes`.
- `config/mod.rs` : `every_key_is_read` ; entier accepté pour `per_second` ; valeurs
  refusées (`-1`, `nan`, `inf`, `burst_count = 0`, `1.5`) gardant la précédente ;
  `rate_limit = 3` ; clé inconnue avec le chemin `notifications.rate_limit.x`. Les deux
  tests du fichier par défaut couvrent `config.default.toml`.
- `config_edit` : complétion d'un fichier sans la sous-table, puis stable au second
  passage ; option active non dupliquée ; `--prune` d'une clé inconnue de la sous-table,
  en table et en ligne ; `set` sur la sous-table absente.
- `settings/model.rs` : lecture, édition et bornes des deux champs, ordre de
  `section_fields` ; rendu de la section pour vérifier la largeur des libellés.

## Documentation

- `docs/en/configuration.md` et `docs/fr/configuration.md`, section `[notifications]` :
  sous-table, exemple, effet sur le badge et la demande d'attention, notification en
  attente abandonnée si le panneau est regardé ou fermé.
- `docs/dev/architecture.md` : `notifications/limit.rs`, `notices_tick` dans
  `about_to_wait`.
- `docs/dev/decisions.md` : taux avec rafale côté UI, dernière notification gardée.
- `README.md` et `README.fr.md` : pas de changement, la fonctionnalité listée est la même.

## Découpage en tâches d'implémentation

1. [#309](https://github.com/marmotz/graphene-term/issues/309) : tables imbriquées dans la
   complétion et `--prune` de `config.toml` (section 6, partie édition).
2. [#310](https://github.com/marmotz/graphene-term/issues/310) : limite des notifications, du
   badge et des demandes d'attention, configuration et documentation (sections 1 à 6).
   Dépend de #309.
3. [#311](https://github.com/marmotz/graphene-term/issues/311) : champs de la fenêtre des
   paramètres et traductions (section 7). Dépend de #310.
