# Quadratic cost of the mux frame decoder on many buffered frames

**Statut** : tâches créées — voir [technical.md](technical.md)

## Contexte

`FrameDecoder` (`src/mux/protocol.rs`) retire chaque trame décodée du début de son tampon
par un `drain`, qui déplace tout le reste du tampon. Le coût devient quadratique en
nombre de trames accumulées. Les deux côtés de la connexion n'y sont pas exposés
pareil :

- **Fenêtre** : elle décode après chaque lecture de 64 Kio au plus. Le surcoût reste
  borné, sous 1 ms par lecture.
- **Serveur** : il lit le socket jusqu'à l'épuiser avant de décoder, sans limite. Le
  tampon peut grossir sans borne, et le serveur ne s'occupe de rien d'autre pendant ce
  temps.

Ordres de grandeur, mesurés sur une reproduction isolée de la boucle de décodage (pas
sur l'application) :

| Tampon | Contenu par trame | `drain` | Curseur de lecture |
|--------|-------------------|---------|--------------------|
| 64 Kio | 20 octets         | 0,9 ms  | 0,02 ms            |
| 1 Mio  | 100 octets        | 68 ms   | 0,09 ms            |
| 1 Mio  | 20 octets         | 300 ms  | 0,4 ms             |

Le rattachement n'est pas un cas de lenteur : le journal d'un panneau arrive en une
seule trame. Il révèle un autre défaut : le tampon ne rend jamais sa mémoire. Après le
rejeu d'un journal plein (64 Mio), la fenêtre garde au moins cette capacité tant que la
connexion vit.

## Objectif

Décoder un lot de trames en temps linéaire, avec un tampon dont la taille reste
maîtrisée des deux côtés, sans changer le format du protocole.

## Décisions actées

- **Décodage linéaire** : retirer une trame ne déplace plus le reste du tampon.
- **Lecture du serveur bornée, dans ce bug** : le serveur traite les trames au fil des
  lectures au lieu de tout accumuler d'abord. Une fenêtre bavarde ne doit plus bloquer
  les autres fenêtres ni les panneaux.
- **Mémoire rendue** : après une très grosse trame, le tampon revient à une taille
  modeste. Les lectures courantes ne doivent pas réallouer pour autant.
- **Protocole inchangé** : même format de trame, même taille maximale, mêmes erreurs.
- **Garde-fou** : un test unitaire déterministe sur le comportement du tampon, sans
  mesure de durée. Pas de benchmark.

## Hors périmètre

- Les files de sortie et d'entrée du serveur (`VecDeque`) : en retirer le début ne
  déplace pas le reste.
- Le journal des panneaux.
