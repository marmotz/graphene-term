## Status: unreviewed

# French (Canada). Only the messages whose text differs from fr.ftl: every other
# message falls back to fr. Canadian typography puts no space before ? and !.

## Theme editor

confirm-delete-theme = Supprimer le thème { $name }? Son fichier est effacé.

## Close confirmation dialog

confirm-close-title = { $target ->
    [pane] Fermer ce panneau?
    [tab] Fermer cet onglet?
    [quick-terminal] Quitter le quick terminal?
    [restart] Redémarrer Graphene?
   *[window] Fermer la fenêtre?
}

## Dialogue avant un collage de plusieurs lignes

paste-dialog-title = { $count ->
    [one] Coller { $count } ligne?
   *[other] Coller { $count } lignes?
}
