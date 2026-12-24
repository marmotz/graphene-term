# Réorganisation des paramètres

**Statut** : tâches créées, voir [technical.md](technical.md)

## Contexte

La fenêtre des paramètres compte 21 sections dans une barre latérale à plat, sans
hiérarchie. On ne s'y retrouve plus.

## Objectif

Trouver un réglage rapidement, sans connaître à l'avance la section qui le contient.

## Décisions actées

- Pas de refonte complète : les sections et leurs pages restent.
- Les sections sont regroupées sous des titres dans la barre latérale.
- Une recherche globale permet de trouver un réglage depuis toute la fenêtre.
- La recherche suit le modèle des paramètres de WebStorm (JetBrains) :
  - un champ de recherche en haut de la barre latérale ;
  - les sections sans correspondance sont masquées, ainsi que les groupes devenus
    vides ;
  - en ouvrant une section, les réglages qui correspondent sont mis en évidence ; les
    autres restent affichés ;
  - pas de liste de résultats séparée.
- La recherche couvre les textes de la fenêtre, les actions clavier, les clés de
  configuration et les noms créés par l'utilisateur (profils, layouts, snippets,
  triggers).
- Le champ de recherche a le focus à l'ouverture des paramètres ; le raccourci de
  recherche y revient.
- La fusion de sections n'est pas prévue ici ; à réévaluer après usage.

## Groupes proposés

| Groupe | Sections |
|---|---|
| Apparence | Thème, Police, Curseur, Effets, Fenêtre, Onglets |
| Terminal | Historique, Sélection, Liens, Hints, Notifications |
| Clavier et automatisation | Clavier, Snippets, Triggers, Quick terminal |
| Sessions | Profils, Layouts, SSH |
| Application | Langue, Mises à jour, Aide |
