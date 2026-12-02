# No rate limit on desktop notifications

**Statut** : tâches créées — voir [technical.md](technical.md)

## Contexte

Chaque notice d'un panneau que l'utilisateur ne regarde pas envoie une notification au
système (`src/app/notices.rs`). La notification est remplacée par panneau, donc l'écran
n'est pas inondé, mais un programme qui boucle provoque des appels au système sans
limite :

- **Notifications** : un appel D-Bus par notice. La sonnerie (`printf '\a'` en boucle)
  n'est concernée que si `bell = true` (désactivé par défaut), mais les demandes des
  programmes (OSC 9, OSC 777) sont actives par défaut et bouclent de la même façon.
- **Badge de l'icône** : un envoi supplémentaire à chaque changement du total non vu.
- **Demande d'attention de la fenêtre** : une par sonnerie, même avec `bell = false`.

## Objectif

Limiter le débit des notifications, du badge et des demandes d'attention envoyés au
système, sans gêner quelques messages rapprochés, sans perdre le dernier message d'une
rafale (tant que le panneau reste ouvert) ni le compteur de notices non vues.

## Décisions actées

### Limite

- La limite est un **taux avec rafale**, comme dans Synapse (Matrix), pas un simple délai
  entre deux envois :
  - `burst_count` : nombre d'envois possibles d'un coup avant d'être limité ;
  - `per_second` : nombre d'envois par seconde une fois la rafale épuisée.
- Exemple avec les valeurs par défaut : 2 messages en moins d'une seconde passent tous
  les deux ; sur 10, les 5 premiers partent, puis le dernier environ 1 s après.

### Notifications

- La limite s'applique **par panneau** : un panneau qui boucle ne retarde pas les autres.
- Toutes les sources (sonnerie, programmes, fins de commande) partagent la limite de leur
  panneau.
- Au-delà de la limite, seule **la notification la plus récente** est gardée ; elle part
  dès que le taux le permet. Les intermédiaires ne sont pas envoyées.
- Une notification en attente est abandonnée si l'utilisateur regarde le panneau
  entre-temps, ou si le panneau se ferme.
- Toutes les notices comptent dans les compteurs des onglets et des panneaux, mis à jour
  immédiatement, qu'elles soient envoyées ou non.

### Badge et demande d'attention

- Ils utilisent les mêmes réglages, mais chacun a **son propre décompte, pour la
  fenêtre** : ils ne consomment pas le quota des notifications, ni l'un celui de l'autre.
- Seules les hausses du badge sont limitées ; il rattrape le total exact dès que le taux
  le permet. Une baisse (panneau regardé ou fermé) est immédiate.
- Les demandes d'attention en trop sont ignorées : elles n'ont pas de contenu à rattraper.

### Configuration

```toml
[notifications.rate_limit]
per_second = 1.0
burst_count = 5
```

- `per_second` accepte les décimales (`0.2` = un envoi toutes les 5 s).
- `per_second = 0` **désactive la limite** (notifications, badge et demande d'attention).
- `per_second` négatif ou `burst_count` inférieur à 1 : valeur refusée, la précédente est
  conservée, comme pour `command_threshold`.
- Les deux réglages sont aussi dans la section des notifications de la fenêtre des
  paramètres, et documentés en anglais et en français.

## Hors périmètre

- Limite différente selon la source ou selon le panneau.
- Notifications de mise en arrière-plan des fenêtres (icône de la zone de notification).
