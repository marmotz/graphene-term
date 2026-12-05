# Nouveautés après une mise à jour

**Statut** : tâches créées — voir [technical.md](technical.md)

## Contexte

Chaque version apporte des nouveautés, des changements et des correctifs, décrits dans
`CHANGELOG.md`. Mais ce journal vit dans le dépôt et sur GitHub : l'utilisateur qui met
Graphene à jour ne voit rien de ce qui a changé, et les nouvelles fonctions passent
inaperçues. La fenêtre d'aide intégrée prévue par `in-app-help` offre un endroit naturel
pour les montrer.

## Objectif

Au premier lancement d'une nouvelle version, montrer à l'utilisateur ce qui a changé
depuis la version qu'il utilisait, dans sa langue, et lui permettre de consulter à tout
moment l'historique complet des versions.

## Décisions actées

- **Fenêtre d'aide** : les nouveautés s'affichent dans la fenêtre d'aide de la feature
  `in-app-help`, pas dans une fenêtre à part.
- **À chaque nouvelle version** : la fenêtre s'ouvre d'elle-même la première fois que
  l'utilisateur lance une version plus récente que la précédente.
- **Toutes les versions intermédiaires** : l'affichage couvre toutes les versions entre
  la version précédente et la version actuelle, pas seulement la dernière.
- **Tout le contenu** : nouveautés, changements, correctifs et changements incompatibles,
  regroupés par type comme dans le journal.
- **5 langues** : le journal affiché est traduit dans les 5 langues de l'interface, et
  suit la langue de l'interface.
- **Changesets en 5 langues** : chaque changeset porte son texte dans les 5 langues de
  l'interface. La commande de release produit un journal par langue.
- **Journal existant traduit une fois** : les versions déjà publiées reçoivent un
  journal par langue, généré à partir du `CHANGELOG.md` anglais actuel.
- **Nouvel utilisateur** : au tout premier lancement (aucune version précédente connue),
  les nouveautés ne s'affichent pas : l'accueil de `in-app-help` s'en charge.
- **Retour à une version antérieure** : rien ne s'affiche, et Graphene garde en mémoire
  la version la plus récente déjà vue.
- **Réglage dédié** : un réglage propre aux nouveautés, activé par défaut, coupe leur
  ouverture automatique. Il est indépendant de celui des astuces et de l'accueil.
- **Sans liens techniques** : les références aux pull requests (`#323`...) du journal ne
  sont pas affichées dans l'application.
- **Présentation soignée** : la vue des nouveautés est agréable à lire, claire et
  compréhensible, pas austère. Chaque type de modification porte une icône propre et
  facile à reconnaître.
- **Huit types de modification** : aux 4 types actuels des changesets (changement
  incompatible, nouveauté, changement, correctif) s'ajoutent suppression, dépréciation,
  sécurité et performance. Le journal publié les distingue aussi.
- **Mise en avant** : les nouveautés viennent en tête et ressortent le plus. Les
  changements incompatibles sont signalés par une couleur d'alerte. Une longue liste de
  correctifs est repliée par défaut. Une nouveauté peut renvoyer à sa page du guide dans
  la fenêtre d'aide.
- **Historique complet** : le journal de toutes les versions reste accessible à la
  demande depuis la fenêtre d'aide, la palette de commandes et la fenêtre de réglages.

## Dépend de

- [`in-app-help`](../in-app-help/overview.md) : les nouveautés s'affichent dans sa
  fenêtre d'aide. `whats-new` ne démarre qu'une fois cette fenêtre livrée.
