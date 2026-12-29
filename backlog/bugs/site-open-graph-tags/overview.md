# Aperçu vide lors du partage du site (balises Open Graph manquantes)

**Statut** : terminé, voir [technical.md](technical.md)

## Contexte

Sur le nouveau site https://graphene.marmotz.dev, l'aperçu d'un lien partagé sur
Twitter est vide et peu présentable. Cause constatée : les pages ont des balises Open
Graph textuelles, mais aucune image (`og:image`).

## Objectif

Un lien vers le site partagé sur les réseaux sociaux affiche un aperçu complet et soigné.

## Décisions actées

- L'aperçu utilise une image dédiée de 1200x630 pixels, et non une capture existante.
- L'image montre le logo, le slogan et une capture du terminal.
- Une seule image en anglais sert à toutes les langues du site.
- Le slogan est « Your terminal, block by block. ».
- L'image concerne tout le site : accueil, téléchargement et guide.
- L'image est produite par un script du site, et le PNG est commité.
