# Effets visuels (curseur animé, shaders)

**Statut** : tâches créées — voir [technical.md](technical.md)

## Contexte

Kitty (`cursor_trail`) et Ghostty (shaders personnalisés, traînée du curseur) animent le curseur et exécutent des shaders de l'utilisateur. Le curseur de Graphene Term est dessiné sans animation (seulement un clignotement tout ou rien, `src/renderer/cursor_blink.rs`). Le moteur de rendu est wgpu avec des shaders WGSL, ce qui rend possibles des effets intégrés comme des shaders utilisateur. La demande dépasse le curseur : des effets sur toute la fenêtre (ancien écran cathodique, éclairs autour de la console ou du bloc) sont aussi voulus.

## Objectif

Permettre d'animer le curseur et la fenêtre avec des effets intégrés et ses propres shaders, sans coût visible quand tout est désactivé.

## Décisions actées

- Une seule feature, deux familles d'effets qui partagent le même système de shaders. Slug renommé de `animated-cursor` en `visual-effects`.
- **Effets de curseur** intégrés : traînée au déplacement, glissement lissé, clignotement en fondu, effet à chaque caractère tapé.
- **Effets à la frappe** intégrés : laser / éclair façon manga depuis le curseur, éclairs autour de la console ou du bloc.
- **Effet de fenêtre** intégré : ancien écran cathodique (CRT).
- **Easter egg du thème vert CRT** : il utilise l'effet de fenêtre `crt` au lieu de ses lignes de balayage actuelles. Un effet de fenêtre choisi par l'utilisateur l'emporte sur celui du thème.
- **Zone de l'effet de fenêtre** réglable, trois choix : zones de terminal seulement (défaut), panneaux et interface sous les dialogues, fenêtre entière.
- **Shaders utilisateur** : un ou plusieurs fichiers `.wgsl` dans la config, rechargés à chaud, avec des variables fournies (position du curseur, temps, dernière frappe). WGSL car le moteur est wgpu. Pas de compatibilité GLSL de Ghostty.
- **Animation d'un shader utilisateur** : redessiné à l'activité par défaut ; une option de la config (`animated = true`) demande un redessin continu à la fréquence de l'écran.
- **Défaut** : tout désactivé, comportement actuel inchangé.
- **Configuration** : une section `[effects]` à deux clés, `cursor` et `window`, chacune prenant un nom d'effet intégré ou un chemin `.wgsl`, plus `reduced_motion`. Contrôles dans la fenêtre des réglages.
- **Composition** : au plus un effet de fenêtre et un effet de curseur à la fois, combinables entre eux.
- **Shader cassé** : repli sans effet pour cet emplacement, terminal utilisable, erreur affichée (bannière) et journalisée.
- **Sobriété** : l'option `reduced_motion` coupe toutes les animations ; les effets sont aussi suspendus quand la fenêtre n'a pas le focus.
- **Ordre de livraison** : 1. effets de curseur intégrés (traînée, glissement, fondu), 2. shaders utilisateur, 3. effets à la frappe, 4. effet CRT.
