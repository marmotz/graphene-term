# Terminal rapide sous Wayland

**Statut** : tâches créées, voir [technical.md](technical.md)

## Contexte

Le terminal rapide ne marche que sous macOS et X11. Sous Wayland, `--quick-toggle` affiche
une erreur et sort avec le code 1. Wayland est la session par défaut des grands bureaux
Linux récents.

## Objectif

Le même terminal rapide sous Wayland.

## Décisions actées

- **Tous les compositeurs** (GNOME, KDE, Sway, Hyprland) : le terminal rapide passe par
  XWayland, sans préfixe ni réglage à ajouter. `layer-shell` natif plus tard, quand `winit`
  le gèrera. Pas d'extension GNOME.
- `graphene --quick-toggle` marche tel quel sous Wayland, y compris au premier lancement.
- **Raccourci global** (`quick_terminal.hotkey`) : portail XDG GlobalShortcuts quand il
  existe, GNOME compris. Sinon, message clair et liaison de `graphene --quick-toggle` dans
  les raccourcis du bureau, documentée.
- **Parité complète** avec X11 (glissement, choix de l'écran, masquage à la perte de focus,
  démarrage avec la session), sauf limite imposée par le compositeur, alors documentée.
- Les réglages du terminal rapide ne sont plus grisés sous Wayland quand il est disponible.

## Essai du 27/12/2026 (GNOME Shell 51.2, XWayland)

Lancé avec `WAYLAND_DISPLAY=` et un raccourci GNOME : affichage et masquage jugés
parfaitement fonctionnels. Le portail GlobalShortcuts (version 2) est présent. Non testé :
netteté avec une mise à l'échelle fractionnaire, programmes lancés depuis ses shells (ils
ne doivent pas hériter d'un `WAYLAND_DISPLAY` vide).
