# Conception technique : terminal rapide sous Wayland

Produit : [overview.md](overview.md). Références de code relevées sur `develop` (`27dd706e`).

## Décision : XWayland sur tous les compositeurs

Le processus du terminal rapide (`graphene --quick`) crée ses fenêtres en X11 dès qu'un
serveur X répond (`DISPLAY` non vide), donc via XWayland sous Wayland. Les fenêtres
ordinaires restent en Wayland natif.

Alternatives écartées :

- **`layer-shell` hors `winit`** : `winit` 0.30.13 ne le gère pas
  ([issue 2582](https://github.com/rust-windowing/winit/issues/2582)). 56 fichiers
  dépendent de `winit`, et ses `KeyEvent` ne se construisent pas hors de la bibliothèque :
  il faudrait réabstraire clavier, souris, IME et egui.
- **Fork de `winit`** sur la [PR 4044](https://github.com/rust-windowing/winit/pull/4044),
  non fusionnée : fork à maintenir et resynchroniser.
- **Extension GNOME** : écartée au cadrage.

`layer-shell` pourra revenir quand `winit` le gèrera.

## Choix du backend

`src/app/application.rs:1505` (`run_quick`) : sous Linux, quand `DISPLAY` est non vide,
`builder.with_x11()` (`winit::platform::x11::EventLoopBuilderExtX11`). Sans effet sur une
session X11.

- L'environnement n'est pas modifié : les shells gardent `WAYLAND_DISPLAY`, le
  presse-papiers (`src/platform/clipboard/mod.rs:88`) garde son chemin actuel.
- `is_wayland(event_loop)` (`src/settings/mod.rs:740`) répond alors `false` dans ce
  processus : `quick_supported` (`src/app/quick.rs:699`), le type `Dock`
  (`application.rs:322`), le placement, le focus et `x11_window` fonctionnent sans
  changement. `wayland_drop` ne s'active pas, XDnD passe par XWayland.
- Sans serveur X (`DISPLAY` vide), comportement actuel : code de sortie 3. Le message de
  `ToggleError::Wayland` (`src/quick_terminal/control.rs:190`) précise que XWayland est
  requis.

`graphene --quick-toggle` (`src/lib.rs:95`) ne change pas : le processus démarré choisit
lui-même son backend.

## Fenêtres ordinaires sous Wayland

Elles restent en Wayland, donc la règle « disponible » ne peut plus être `!is_wayland`.
Nouvelle fonction pure dans `quick_terminal` : `supported(wayland, x_display)`
= `!wayland || x_display`. Elle alimente :

- `App::quick_supported` (`application.rs:934`), donc le démarrage caché pour la hotkey et
  l'entrée d'autostart (`src/app/hotkey.rs:122` et `:147`) ;
- les réglages : `model.set_wayland(...)` (`src/settings/mod.rs:98`) ne grise la section
  que sans serveur X. Le message `quick-terminal-unavailable-on-wayland` mentionne XWayland.

`src/app/control.rs:206` (`raised`) utilise `is_wayland` : correct tel quel dans les deux
processus.

## Raccourci global : portail XDG GlobalShortcuts

Le grab X11 (`src/platform/hotkey/x11.rs`) ne voit pas les touches des applications
Wayland. `Hotkey` (`src/platform/hotkey/mod.rs:108`) choisit à l'exécution sous Linux :

- session Wayland (`WAYLAND_DISPLAY` non vide) : nouveau module `platform/hotkey/portal.rs` ;
- sinon : grab X11 actuel.

Jamais les deux, pour éviter un double toggle quand une fenêtre X11 a le focus.

Le module utilise `zbus` (déjà utilisé par `src/theme/appearance.rs`), dans un thread à
lui qui appelle `on_press` :

1. `org.freedesktop.host.portal.Registry.Register(APP_ID)` avant tout autre appel ;
   interface absente ignorée. Vérifié sur GNOME 51 : `graphene` est accepté.
2. `CreateSession`, puis `BindShortcuts` avec un identifiant fixe, une description
   traduite et `preferred_trigger`.
3. Signal `Activated` : `on_press`.

`preferred_trigger` suit la
[spécification des raccourcis](https://specifications.freedesktop.org/shortcuts/latest/)
(`CTRL+ALT+Return`, modificateurs `CTRL`, `ALT`, `SHIFT`, `LOGO`, noms de keysym). Il faut
une traduction `Shortcut` vers nom de keysym, à côté de `x11_key`, testée sur toutes les
plateformes.

Conséquences :

- Le bureau affiche une demande de confirmation et peut imposer une autre touche.
  `quick_terminal.hotkey` devient une préférence : le réglage et la doc le disent.
- Une session ne se lie qu'une fois : changer la hotkey ferme la session et en ouvre une.
- Le résultat arrive après coup : l'erreur (refus, portail absent) revient par un
  `UserEvent` jusqu'à `hotkey_error` et au bandeau, au lieu du retour synchrone de `set`.
- Portail absent (Sway par exemple) : nouvelle variante `HotkeyError`, message qui demande
  de lier `graphene --quick-toggle` dans le bureau.

`Activated` peut porter un `activation_token`, inutile ici : la fenêtre est X11 et prend le
focus par `SetInputFocus` (`src/platform/x11_window.rs`).

## Limites connues et à vérifier

| Point | État |
|---|---|
| GNOME 51 : affichage, masquage, raccourci du bureau | Vérifié le 27/12/2026 |
| KDE, Sway, Hyprland : bord, fenêtre `Dock`, focus | Non testé |
| Écran sous la souris quand elle survole une application Wayland | Non testé, position possiblement périmée |
| Focus après une activation par le portail | Non testé |
| Changement de `preferred_trigger` pour un identifiant déjà lié (GNOME) | Non testé |
| Autostart : `DISPLAY` présent à l'ouverture de session | Non testé |
| Netteté en mise à l'échelle fractionnaire | Non testé |

Une limite confirmée est documentée, pas contournée en v1.

## Tests

- `supported` et le choix du backend hotkey : fonctions pures.
- Traduction `Shortcut` vers `preferred_trigger`.
- Construction des messages du portail et conversion des réponses en `HotkeyError`.
- Réglages : section active sous Wayland avec serveur X, grisée sans.
- Manuel : les lignes « Non testé » du tableau sur les bureaux disponibles.

## Documentation

`quick-terminal.md` (Plateformes, raccourci, autostart) et `configuration.md` dans les cinq
langues, `README.md` et `README.fr.md` (tableau comparatif), `config.default.toml`
(`hotkey`), `docs/dev/decisions.md` (XWayland, portail), `docs/dev/architecture/modules.md`
(`portal.rs`), changeset `feature`.

## Découpage en tâches d'implémentation

1. [#602](https://github.com/marmotz/graphene-term/issues/602) : terminal rapide par XWayland (backend, disponibilité, messages, doc).
2. [#603](https://github.com/marmotz/graphene-term/issues/603) : raccourci global par le portail XDG (dépend de #602).
