# Spanish. Same identifiers as en-US.ftl, which documents each message.

## Terminal actions

copy = Copiar
paste = Pegar
scroll-page-up = Subir una página
scroll-page-down = Bajar una página
scroll-line-up = Subir una línea
scroll-line-down = Bajar una línea
move-tab-left = Mover la pestaña a la izquierda
move-tab-right = Mover la pestaña a la derecha
move-tab-to-new-window = Mover la pestaña a una ventana nueva
move-tab-to-window = Mover la pestaña a una ventana…
move-tab = Mover a la ventana
add-to-tab-group = Añadir a un grupo
move-to-tab-group = Mover al grupo
move-to-new-window = Ventana nueva
move-to-other-window = { $title } ({ $tabs ->
    [one] 1 pestaña
   *[other] { $tabs } pestañas
})
move-tab-placeholder = Elige una ventana
untitled-window = Ventana sin título
scroll-to-top = Ir al principio
scroll-to-bottom = Ir al final
font-size-increase = Aumentar el tamaño de fuente
font-size-decrease = Reducir el tamaño de fuente
font-size-reset = Restablecer el tamaño de fuente
font-size-reset-all = Restablecer el tamaño de fuente en todos los paneles

## Command blocks actions

previous-block = Bloque de comando anterior
next-block = Bloque de comando siguiente
select-all-blocks = Seleccionar todos los bloques
clear-block-selection = Deseleccionar todo
select-block = Seleccionar el bloque
deselect-block = Deseleccionar el bloque
select-up-to-here = Seleccionar hasta aquí
copy-command = Copiar el comando del bloque
copy-output = Copiar la salida del bloque
copy-block = Copiar el bloque
toggle-fold = Plegar / desplegar el bloque
toggle-fold-all = Plegar / desplegar todos los bloques
fold-block = Plegar el bloque
unfold-block = Desplegar el bloque
rerun-block = Volver a ejecutar el bloque
ssh-reconnect = Reconectar SSH
watch-block = Volver a ejecutar el bloque con cada cambio
stop-watch = Detener la vigilancia
block-submenu = Bloque
data-submenu = Datos
toggle-bookmark = Poner / quitar marcador
toggle-structured-view = Vista estructurada / texto
show-as-format = Mostrar como { $format }
show-as-text = Mostrar el texto
toggle-filter = Filtrar la salida / texto
filter-output = Filtrar la salida
copy-result = Copiar el resultado
copy-as-command = Copiar como comando
copy-value = Copiar el valor
copy-row = Copiar la fila
copy-subtree = Copiar el subárbol
copy-path = Copiar la ruta
copy-all = Copiar todo
copy-all-shown = Copiar todo: lo mostrado
copy-all-data = Copiar todo: completo
export-data = Exportar los datos
export-data-shown = Exportar: lo mostrado
export-data-all = Exportar: completo
structured-text = Texto
structured-table = Tabla
structured-filter = Filtro:
structured-slow = Salida grande: la vista estructurada puede ser lenta
filter-label = Filtrar
filter-keep = conservar
filter-exclude = excluir
filter-before = antes
filter-after = después
filter-add-text = + texto
filter-waiting = esperando el final del JSON
filter-not-json = la entrada no es JSON
filter-truncated = salida cortada: demasiado grande
filter-lines = { $shown ->
    [one] { $shown } línea
   *[other] { $shown } líneas
}
# $shown: the lines the filter leaves; $total: the lines of the output.
filter-count = { $total ->
    [one] { $shown } / { $total } línea
   *[other] { $shown } / { $total } líneas
}
block-menu = Menú del bloque
rerun-no-command = Este bloque no tiene ningún comando que volver a ejecutar.
rerun-other-host = El indicador no está en el host en el que se ejecutó este comando.
reconnect-no-connection = No hay ninguna conexión cortada que restablecer.
rerun-no-directory-change = Este shell no puede ir al directorio del bloque.
rerun-directory-title = ¿Ejecutar en el directorio del bloque?
rerun-directory-message = El indicador ya no está en el directorio en el que se ejecutó este comando.
rerun-directory-unavailable = Este shell no puede volver allí para un solo comando. Abra uno nuevo.
rerun-directory-original = Bloque:    { $path }
rerun-directory-current = Indicador: { $path }
rerun-here = Ejecutar aquí
rerun-original = Directorio original
rerun-directory-failed = Comando no ejecutado: no se puede entrar en { $path }
watch-remote = No se pueden vigilar los archivos de un host remoto.
watch-no-thread = No se pueden vigilar los archivos.
watch-indicator = Vigilando
watch-stop-tooltip = Detener la vigilancia de { $path }
watch-box-title = Volver a ejecutar con cada cambio de archivos
watch-box-directory = Directorio vigilado
watch-box-patterns = Ignorar además
watch-box-patterns-hint = Patrones como en .gitignore, uno por línea. Los archivos que .gitignore excluye ya se ignoran.
watch-box-keys = { $modifier }+Enter: empezar   Tab: campo siguiente   Escape: cancelar
watch-no-directory = Este directorio no existe.
watch-invalid-pattern = Patrón no válido: { $pattern }
watch-directory-gone = Vigilancia detenida: se ha eliminado el directorio.
watch-limit = Vigilancia detenida: se ha alcanzado el límite del sistema de archivos vigilados. Ignore más archivos o vigile un directorio más pequeño.
watch-failed = Vigilancia detenida: { $error }
watch-stopped-cleared = Vigilancia detenida: se ha borrado la pantalla.
watch-stopped-host = Vigilancia detenida: el shell ha cambiado de host.
blocks-selected = { $count ->
    [one] 1 bloque seleccionado
   *[other] { $count } bloques seleccionados
}
selection-export = Exportar
block-status-bar = Clic: seleccionar el bloque · Shift+clic: rango · { $modifier }+clic: añadir o quitar
name-bookmark = Nombrar el marcador
previous-bookmark = Marcador anterior
next-bookmark = Marcador siguiente
list-bookmarks = Lista de marcadores
create-trigger = Crear un disparador
bookmark-block = Marcar el bloque
remove-bookmark = Quitar el marcador
lines-hidden = { $rows ->
    [one] { $rows } línea oculta
   *[other] { $rows } líneas ocultas
}
# Explicaciones bajo el último comando fallido y el botón que inserta el comando sugerido
# en el prompt.
failure-command-not-found = No se encontró el comando «{ $name }». Puede que no esté instalado o que su nombre esté mal escrito.
failure-command-unknown = No se encontró un comando. Puede que no esté instalado o que su nombre esté mal escrito.
failure-not-executable = «{ $path }» no tiene permiso de ejecución. Déselo y vuelva a ejecutarlo.
failure-permission = No tiene permiso para acceder a «{ $path }». Compruebe su propietario y sus permisos.
failure-permission-unknown = No tiene permiso para hacer esto. Compruebe los permisos de los archivos afectados.
failure-no-such-file = «{ $path }» no existe. Compruebe el nombre y la carpeta en la que está.
failure-no-such-file-unknown = Un archivo o una carpeta no existe. Compruebe los nombres y la carpeta en la que está.
failure-port-in-use = Otro programa ya usa el puerto { $port }. Deténgalo o elija otro puerto.
failure-port-in-use-unknown = Otro programa ya usa el puerto de red. Deténgalo o elija otro puerto.
failure-disk-full = El disco está lleno. Libere espacio y vuelva a ejecutar el comando.
failure-insert = Insertar
failure-run = Ejecutar

## Search bar

open-search = Buscar en el historial del panel
open-history = Buscar en el historial de bloques
hints = Etiquetar los objetivos en pantalla
copy-mode = Modo copia
copy-left = Cursor a la izquierda
copy-right = Cursor a la derecha
copy-up = Cursor arriba
copy-down = Cursor abajo
copy-word-next = Palabra siguiente
copy-word-previous = Palabra anterior
copy-word-end = Final de la palabra
copy-line-start = Principio de la línea
copy-line-end = Final de la línea
copy-first-non-blank = Primer carácter de la línea
copy-page-up = Cursor una página arriba
copy-page-down = Cursor una página abajo
copy-block-start = Principio del bloque
copy-block-end = Final del bloque
copy-select = Seleccionar caracteres
copy-select-lines = Seleccionar líneas
copy-select-block = Seleccionar un rectángulo
copy-extend-left = Ampliar la selección a la izquierda
copy-extend-right = Ampliar la selección a la derecha
copy-extend-up = Ampliar la selección hacia arriba
copy-extend-down = Ampliar la selección hacia abajo
hint-open = Abrir
hint-insert = Insertar
# Name of the global shortcut, shown by the desktop under Wayland.
global-shortcut-description = Mostrar u ocultar el terminal rápido
hint-help = Modo de etiquetas · Escribe una etiqueta y luego c copiar · o abrir · i insertar · Espacio marcar varias · Esc salir
hint-check = Marcar / desmarcar
hint-checked = Modo de etiquetas · { $count } marcada(s) · Escribe otra etiqueta y Espacio, o Intro para actuar · Esc salir
search-placeholder = Buscar
invalid-regex = Expresión regular no válida
search-zone-both = Todo
search-zone-command = Comandos
search-zone-output = Salidas
search-status-all = Todos
search-status-success = Éxitos
search-status-failure = Fallos

## Tabs and panes actions

new-window = Ventana nueva
toggle-fullscreen = Activar o desactivar la pantalla completa
toggle-presentation-mode = Activar o desactivar el modo presentación
reopen-closed = Reabrir la pestaña o el panel cerrado
new-tab = Nueva pestaña
close-tab = Cerrar la pestaña
close-pane = Cerrar el panel
next-tab = Pestaña siguiente
previous-tab = Pestaña anterior
go-to-tab = Ir a la pestaña { $tab }
split-right = Dividir a la derecha
split-down = Dividir hacia abajo
focus-pane = { $direction ->
    [left] Ir al panel de la izquierda
    [right] Ir al panel de la derecha
    [up] Ir al panel de arriba
   *[down] Ir al panel de abajo
}
resize-pane = { $direction ->
    [left] Redimensionar el panel hacia la izquierda
    [right] Redimensionar el panel hacia la derecha
    [up] Redimensionar el panel hacia arriba
   *[down] Redimensionar el panel hacia abajo
}
next-pane = Panel siguiente
previous-pane = Panel anterior
toggle-zoom = Ampliar / reducir el panel
toggle-broadcast-all = Difundir la entrada a todos los paneles / detener
toggle-pane-private = Panel privado: no registrar nada / detener
toggle-tab-private = Pestaña privada: no registrar nada / detener
zoom-pane = Ampliar el panel
unzoom-pane = Reducir el panel
split-vertical = Dividir verticalmente
split-horizontal = Dividir horizontalmente
equalise-panes = Igualar los paneles
detach-pane = Mover el panel a una pestaña nueva
rename-tab = Renombrar la pestaña
tab-color = { $color ->
    [red] Colorear la pestaña en rojo
    [green] Colorear la pestaña en verde
    [yellow] Colorear la pestaña en amarillo
    [blue] Colorear la pestaña en azul
    [magenta] Colorear la pestaña en magenta
    [cyan] Colorear la pestaña en cian
    [custom] Colorear la pestaña con un color libre...
   *[default] Quitar el color de la pestaña
}
tab-color-menu = Color
tab-color-name = { $color ->
    [red] Rojo
    [green] Verde
    [yellow] Amarillo
    [blue] Azul
    [magenta] Magenta
    [cyan] Cian
    [custom] Otro...
   *[default] Predeterminado
}
tab-color-heading = Color de la pestaña
tab-color-hint = Escriba un color #rrggbb, o déjelo vacío para el predeterminado.
tab-color-invalid = Esto no es un color: escriba # y seis dígitos hexadecimales.
# Entradas del menú de pestaña, del menú de la etiqueta de un grupo y de la paleta.
new-tab-group = Nuevo grupo de pestañas
remove-tab-from-group = Quitar del grupo
rename-tab-group = Renombrar el grupo
collapse-tab-group = Contraer el grupo
expand-tab-group = Desplegar el grupo
ungroup-tabs = Desagrupar las pestañas
tab-group-menu = Grupo
tab-group-color = { $color ->
    [red] Colorear el grupo de pestañas en rojo
    [green] Colorear el grupo de pestañas en verde
    [yellow] Colorear el grupo de pestañas en amarillo
    [blue] Colorear el grupo de pestañas en azul
    [magenta] Colorear el grupo de pestañas en magenta
    [cyan] Colorear el grupo de pestañas en cian
   *[custom] Colorear el grupo de pestañas con un color personalizado...
}
tab-group-color-heading = Color del grupo
tab-group-color-hint = Escriba un color #rrggbb.
tab-icon = { $icon ->
    [shell] Icono de la pestaña: Shell
    [editor] Icono de la pestaña: Editor
    [ssh] Icono de la pestaña: SSH
    [docker] Icono de la pestaña: Contenedores
    [kubernetes] Icono de la pestaña: Kubernetes
    [git] Icono de la pestaña: Git
    [python] Icono de la pestaña: Python
    [rust] Icono de la pestaña: Rust
    [javascript] Icono de la pestaña: JavaScript
    [java] Icono de la pestaña: Java
    [database] Icono de la pestaña: Base de datos
    [build] Icono de la pestaña: Compilación
    [packages] Icono de la pestaña: Paquetes
    [files] Icono de la pestaña: Gestor de archivos
    [pager] Icono de la pestaña: Paginador
    [monitor] Icono de la pestaña: Monitor del sistema
    [network] Icono de la pestaña: Red
    [assistant] Icono de la pestaña: Asistente
    [program] Icono de la pestaña: Otro programa
   *[automatic] Icono de pestaña automático
}
tab-icon-menu = Icono
tab-icon-name = { $icon ->
    [shell] Shell
    [editor] Editor
    [ssh] SSH
    [docker] Contenedores
    [kubernetes] Kubernetes
    [git] Git
    [python] Python
    [rust] Rust
    [javascript] JavaScript
    [java] Java
    [database] Base de datos
    [build] Compilación
    [packages] Paquetes
    [files] Gestor de archivos
    [pager] Paginador
    [monitor] Monitor del sistema
    [network] Red
    [assistant] Asistente
    [program] Otro programa
   *[automatic] Automático
}
themes = Temas
more-themes = Más...
command-palette = Paleta de comandos
insert-snippet = Insertar un snippet
snippets-placeholder = Escribe un snippet
bookmarks-placeholder = Escribe un marcador o un comando
startup-placeholder = Elige qué abrir
restore-last-session = Restaurar la última sesión
empty-window = Ventana vacía
layout-tag = Disposición
snippet-popup-keys = Tab: siguiente valor · Mayús+Tab: anterior · Intro: insertar · Esc: cancelar
snippet-global = global
add = Añadir
remove = Quitar
snippets-global-root = Snippets globales
snippets-project-root = Proyecto { $name }
# $path: the current folder of the active pane.
snippets-current-root = Carpeta actual: { $path }
snippets-current-pending = .graphene/snippets se crea con el primer snippet
snippets-add-folder = Añadir una ubicación
snippets-add-folder-hint = Una carpeta de snippets, o un proyecto con una carpeta .graphene/snippets. ~ es la carpeta personal.
snippets-folder-missing = Esta carpeta no existe
snippets-new-category = Nueva categoría
snippets-subcategory = Subcategoría
snippets-no-category = Sin categoría
snippets-search = Buscar un snippet
snippets-move = Mover
snippets-warnings = Avisos
snippets-advanced = Opciones avanzadas
snippets-new-snippet = Nuevo snippet
snippets-name-invalid = Escribe un nombre sin barra
snippets-name-taken = Este nombre ya está en uso
snippets-confirm-delete = ¿Eliminar { $name }? No se puede deshacer.
snippets-empty = Todavía no hay nada
snippet-save = Guardar
edit = Editar
# Short help under a field of the snippet form.
snippet-hint = { $hint ->
    [name] Se muestra en la paleta de comandos. Único en su ubicación.
    [command] Enter hace un salto de línea. Escriba {"{{"}nombre{"}}"} donde se pida un valor.
    [description] Se muestra junto al nombre y se busca con él.
    [tags] Palabras para encontrar el snippet por tema.
    [credits] Autor, URL y correo son opcionales: acreditan un snippet compartido.
   *[params] Encontrados en el comando. El valor por defecto queda preseleccionado al pedir el valor, y la ayuda se muestra bajo el campo.
}
snippet-params-hint = Los parámetros son los nombres entre llaves dobles en el comando.
snippet-notice-duplicate = { $name } ya está definido por un archivo anterior: este se ignora.
snippet-notice-unused = El parámetro { $param } de { $snippet } no se usa en el comando.
snippet-label = { $label ->
    [name] Nombre
    [category] Categoría
    [command] Comando
    [description] Descripción
    [tags] Etiquetas (separadas por comas)
    [author] Autor
    [url] URL
    [mail] Correo
    [params] Parámetros
    [param-default] Valor por defecto
   *[param-help] Ayuda
}
open-settings = Ajustes
quit = Salir de Graphene
quit-quick-terminal = Salir del quick terminal
restart-graphene = Reiniciar Graphene
toggle-help = Ayuda
show-shortcuts = Atajos de teclado
show-welcome = Página de bienvenida
show-onboarding = Primeros pasos

## Settings window

settings-section = { $section ->
    [language] Idioma
    [font] Fuente
    [window] Ventana
    [scrollback] Historial
    [blocks] Bloques
    [history] Historial de bloques
    [cursor] Cursor
    [effects] Efectos
    [selection] Selección
    [tabs] Pestañas
    [presentation] Presentación
    [theme] Tema
    [keyboard] Teclado
    [triggers] Disparadores
    [notifications] Notificaciones
    [quick-terminal] Quick terminal
    [help] Ayuda
    [snippets] Snippets
    [ssh] SSH
    [profiles] Perfiles
    [layouts] Diseños
    [links] Enlaces
    [hints] Hints
    [secrets] Secretos
   *[updates] Actualizaciones
    [assistant] Asistente de IA
}
settings-sidebar-group = { $group ->
    [appearance] Apariencia
    [terminal] Terminal
    [automation] Teclado y automatización
    [sessions] Sesiones
   *[application] Aplicación
}
settings-field = { $field ->
    [language] Idioma
    [font-family] Familia
    [font-size] Tamaño
    [font-line-height] Interlineado
    [font-letter-spacing] Espaciado de caracteres
    [font-ligatures] Ligaduras
    [font-features] Funciones OpenType
    [font-bold-family] Fuente de la negrita
    [font-bold-style] Estilo de la negrita
    [font-italic-family] Fuente de la cursiva
    [font-italic-style] Estilo de la cursiva
    [font-bold-italic-family] Fuente de la negrita cursiva
    [font-bold-italic-style] Estilo de la negrita cursiva
    [startup-mode] Tamaño de la ventana
    [window-startup] Al iniciar
    [default-layout] Disposición predeterminada
    [window-width] Ancho
    [window-height] Alto
    [padding] Margen interior
    [background-opacity] Opacidad del fondo
    [window-progress] Mostrar el progreso de los programas
    [on-close] Al cerrar una ventana
    [remote-control] Permitir el control remoto
    [scrollback-lines] Líneas conservadas
    [standard-marks] Bloques por las marcas estándar
    [subshell-integration] Integrar subshells
    [history-enabled] Guardar el historial
    [history-max-size-mb] Tamaño máximo (MiB)
    [history-max-age-days] Antigüedad máxima (días)
    [blocks-show-duration] Duración
    [blocks-show-exit-code] Código de salida
    [blocks-show-start-time] Hora de inicio
    [blocks-rerun-button] Botón de volver a ejecutar
    [blocks-copy-command-button] Botón de copiar el comando
    [blocks-copy-output-button] Botón de copiar la salida
    [blocks-menu-button] Botón del menú
    [blocks-failure-dashes] Barra discontinua
    [cursor-shape] Forma
    [cursor-blinking] Parpadeo
    [effects-cursor] Efecto del cursor
    [effects-window] Efecto de ventana
    [effects-window-scope] Zona del efecto de ventana
    [effects-animated] Animar tus shaders
    [effects-reduced-motion] Reducir el movimiento
    [keyboard-ime] Método de entrada (IME)
    [keyboard-sequence-timeout] Tiempo entre las teclas de una secuencia (ms)
    [keyboard-key-hints-delay] Espera antes de la ayuda de teclas (ms)
    [word-separators] Separadores de palabras
    [program-write] Escritura en el portapapeles por programas
    [confirm-paste] Confirmar el pegado de varias líneas
    [tab-position] Posición
    [tab-icons] Iconos de programas
    [theme-follow] Seguir la apariencia del sistema
    [theme-name] Tema
    [theme-light] Tema claro
    [theme-dark] Tema oscuro
    [theme-minimum-contrast] Contraste mínimo
    [updates-check] Buscar actualizaciones
    [updates-interval] Intervalo de búsqueda
    [updates-whats-new] Mostrar las novedades tras una actualización
    [notifications-program] Notificaciones de los programas
    [notifications-command-finished] Avisar cuando termine un comando largo
    [notifications-command-threshold] Umbral de un comando largo (segundos)
    [notifications-bell] Avisar del timbre del terminal
    [notifications-burst-count] Notificaciones seguidas antes de limitar
    [notifications-per-second] Notificaciones por segundo después (0: sin límite)
    [quick-terminal-enabled] Activar el quick terminal
    [quick-terminal-hotkey] Atajo global
    [quick-terminal-edge] Borde de la pantalla
    [quick-terminal-size] Tamaño (% de la pantalla)
    [quick-terminal-screen] Pantalla
    [quick-terminal-animation] Duración del deslizamiento (ms)
    [quick-terminal-hide-on-focus-loss] Ocultar al perder el foco
    [help-tips] Consejos y explicaciones
    [presentation-text-size] Tamaño del texto (%)
    [presentation-show-keys] Mostrar las teclas pulsadas
    [presentation-mute-notifications] Silenciar las notificaciones
    [presentation-mask-secrets] Ocultar secretos
    [snippets-project] Cargar los snippets de los proyectos
    [ssh-integration] Integración
    [default-profile] Perfil predeterminado
    [file-paths] Rutas de archivos clicables
   *[quick-terminal-autostart] Iniciar con la sesión
    [ai-enabled] Activar el asistente
    [ai-provider] Proveedor predeterminado
}
# Title of a group of fields in a section of the settings window.
settings-group = { $group ->
    [layout-list] Diseños
    [profile-list] Perfiles
    [rules] Reglas
    [built-in-triggers] Disparadores incluidos
    [own-triggers] Sus disparadores
    [startup] Inicio
    [appearance] Apariencia
    [effects] Efectos
    [closing] Cierre
    [remote-control] Control remoto
    [clipboard] Portapapeles
    [triggers] Activadores
    [limits] Límites
    [display] Visualización
    [hosts] Hosts
    [history-state] Estado
    [font-faces] Negrita y cursiva
    [font-fallback] Fuentes de respaldo
    [history-hosts] Hosts SSH registrados
    [history-commands] Comandos excluidos
    [history-directories] Carpetas excluidas
    [open-rules] Reglas de apertura
    [hint-patterns] Patrones propios
    [secret-rules] Reglas de detección
   *[behavior] Comportamiento
    [providers] Proveedores
    [failed-blocks] Bloques fallidos
}
# Línea bajo cada campo de la ventana de ajustes: su efecto y su valor predeterminado.
# $default: valor predeterminado de un campo numérico, con el formato del idioma.
settings-field-hint = { $field ->
    [language] Idioma de los menús, la paleta y los ajustes. Predeterminado: el del sistema.
    [font-family] Fuente del texto del terminal. Predeterminado: la fuente monoespaciada del sistema.
    [font-size] Tamaño del texto del terminal, en puntos. Predeterminado: { $default }.
    [font-line-height] Altura de una línea, como múltiplo del tamaño de fuente, de 1 a 2. Predeterminado: { $default }.
    [font-letter-spacing] Píxeles añadidos entre caracteres, o quitados si es negativo, de -2 a 10. Predeterminado: { $default }.
    [font-ligatures] -> o === como un solo símbolo, si la fuente lo permite. Predeterminado: activado.
    [font-features] Funciones OpenType de la fuente, como zero o ss01. Predeterminado: ninguna.
    [font-bold-family] Fuente del texto en negrita. Predeterminado: la fuente del terminal.
    [font-bold-style] Grosor e inclinación del texto en negrita. Predeterminado: Bold.
    [font-italic-family] Fuente del texto en cursiva. Predeterminado: la fuente del terminal.
    [font-italic-style] Grosor e inclinación del texto en cursiva. Predeterminado: Italic.
    [font-bold-italic-family] Fuente del texto en negrita cursiva. Predeterminado: la fuente del terminal.
    [font-bold-italic-style] Grosor e inclinación del texto en negrita cursiva. Predeterminado: Bold Italic.
    [startup-mode] Tamaño de una ventana nueva. Predeterminado: tamaño configurado.
    [window-startup] Lo que abre Graphene al iniciarse. Predeterminado: ventana vacía.
    [default-layout] Diseño que se abre al iniciar si Ventana › Al iniciar pide un diseño. Predeterminado: ninguno.
    [window-width] Ancho de una ventana nueva, en píxeles. Predeterminado: { $default }.
    [window-height] Alto de una ventana nueva, en píxeles. Predeterminado: { $default }.
    [padding] Espacio alrededor del texto, en píxeles. Predeterminado: { $default }.
    [background-opacity] De 0 (transparente) a 1 (opaco). Predeterminado: { $default }.
    [window-progress] Progreso en las pestañas y la barra de tareas. Predeterminado: activado.
    [on-close] Qué hace el cierre de una ventana con los programas aún en marcha. Predeterminado: preguntar.
    [remote-control] El comando graphene ctl puede listar las ventanas, pestañas y paneles. Predeterminado: activado.
    [scrollback-lines] Líneas de historial que guarda cada panel. Predeterminado: { $default }.
    [standard-marks] Los shells sin la integración, también dentro de uno integrado (kubectl exec), separan bloques con sus marcas OSC 133 e indican su directorio con OSC 7. Predeterminado: activado.
    [subshell-integration] Un bash, zsh o fish escrito en un shell de Graphene, o abierto con sudo, su, docker o podman, conserva bloques de comandos completos, historial y directorio. Predeterminado: activado.
    [history-enabled] Comandos y salidas, cifrados en este equipo, secretos reconocidos ocultos. Predeterminado: no.
    [history-max-size-mb] Al superarlo se eliminan los bloques más antiguos. Predeterminado: { $default }.
    [history-max-age-days] Se eliminan los bloques más antiguos. Predeterminado: { $default }.
    [blocks-show-duration] Duración del comando en la cabecera del bloque, desde 1 s. Predeterminado: sí.
    [blocks-show-exit-code] Código de salida de un comando fallido en la cabecera. Predeterminado: sí.
    [blocks-show-start-time] Inicio del comando, con la fecha si no fue hoy. Predeterminado: sí.
    [blocks-rerun-button] Vuelve a ejecutar el comando del bloque bajo el puntero. Predeterminado: sí.
    [blocks-copy-command-button] Copia el comando del bloque bajo el puntero. Predeterminado: sí.
    [blocks-copy-output-button] Copia la salida del bloque bajo el puntero. Predeterminado: sí.
    [blocks-menu-button] Abre el menú del bloque bajo el puntero. Predeterminado: sí.
    [blocks-failure-dashes] Dibuja discontinua la barra de estado de un comando fallido. Predeterminado: sí.
    [cursor-shape] Forma del cursor; los programas pueden cambiarla. Predeterminado: bloque.
    [cursor-blinking] Hace parpadear el cursor; los programas pueden cambiarlo. Predeterminado: desactivado.
    [effects-cursor] Anima el cursor de texto. Predeterminado: desactivado.
    [effects-window] Cambia el aspecto de la ventana. Predeterminado: desactivado.
    [effects-window-scope] Parte de la ventana que cubre el efecto. Predeterminado: texto del terminal.
    [effects-animated] Redibuja tus shaders continuamente. Predeterminado: desactivado.
    [effects-reduced-motion] Desactiva todas las animaciones. Predeterminado: desactivado.
    [keyboard-ime] Escribe mediante el método de entrada del sistema: texto CJK, emoji. Predeterminado: activado.
    [keyboard-sequence-timeout] Tiempo para pulsar la siguiente tecla de una secuencia; 0 espera sin límite. Por defecto: { $default }.
    [keyboard-key-hints-delay] Espera antes de mostrar las teclas siguientes de una secuencia o de un modo. Por defecto: { $default }.
    [word-separators] Caracteres que terminan una palabra al hacer doble clic.
    [program-write] Lo que puede hacer un programa que copia texto, desde el panel activo de la ventana con el foco. Predeterminado: permitir.
    [confirm-paste] Pregunta antes de pegar varias líneas en un programa que ejecutaría cada una al momento. Predeterminado: activado.
    [tab-position] Borde de la ventana donde está la barra de pestañas. Predeterminado: arriba.
    [tab-icons] Muestra en cada pestaña un icono del programa de su panel activo. Un icono elegido para una pestaña se muestra siempre. Predeterminado: activado.
    [theme-follow] Cambia entre un tema claro y uno oscuro con el sistema. Predeterminado: desactivado.
    [theme-name] Tema del terminal y de la interfaz. Predeterminado: Graphene Night.
    [theme-light] Tema usado cuando el sistema está en modo claro.
    [theme-dark] Tema usado cuando el sistema está en modo oscuro.
    [theme-minimum-contrast] Corrige el texto del terminal poco legible sobre su fondo. Predeterminado: desactivado.
    [updates-check] Consulta en GitHub si hay versión nueva. Predeterminado: activado.
    [updates-interval] Tiempo entre dos comprobaciones. Predeterminado: automático, cada 24 horas.
    [updates-whats-new] Lista los cambios tras actualizar, sin red. Predeterminado: activado.
    [notifications-program] Muestra las notificaciones que envían los programas. Predeterminado: activado.
    [notifications-command-finished] Avisa cuando termina un comando largo. Predeterminado: activado.
    [notifications-command-threshold] Los comandos más cortos no avisan. Predeterminado: { $default }.
    [notifications-bell] Convierte la campana del terminal en una notificación. Predeterminado: desactivado.
    [notifications-burst-count] Notificaciones que un panel puede enviar de golpe. Predeterminado: { $default }.
    [notifications-per-second] Ritmo de las notificaciones pasado ese número. Predeterminado: { $default }.
    [quick-terminal-enabled] Permite a Graphene iniciar el quick terminal. Predeterminado: desactivado.
    [quick-terminal-hotkey] Lo muestra u oculta desde cualquier aplicación. En Wayland, el escritorio te pide confirmarlo y puede usar otra tecla. Predeterminado: ninguno.
    [quick-terminal-edge] Borde de la pantalla desde el que se desliza. Predeterminado: arriba.
    [quick-terminal-size] Su alto, o su ancho desde un borde lateral. Predeterminado: { $default }.
    [quick-terminal-screen] Pantalla en la que aparece. Predeterminado: la pantalla bajo el puntero del ratón.
    [quick-terminal-animation] Duración del deslizamiento; 0 para ninguno. Predeterminado: { $default }.
    [quick-terminal-hide-on-focus-loss] Lo oculta cuando otra ventana toma el foco. Predeterminado: activado.
    [help-tips] Algunos consejos y la explicación de los comandos fallidos. Predeterminado: activado.
    [presentation-text-size] Texto de los paneles en modo presentación; 100 mantiene su tamaño. Por defecto: { $default }.
    [presentation-show-keys] Atajos y teclas especiales en modo presentación, nunca el texto escrito. Por defecto: activado.
    [presentation-mute-notifications] Sin notificaciones de escritorio ni insignia en modo presentación. Por defecto: activado.
    [presentation-mask-secrets] Los secretos reconocidos se dibujan como viñetas en modo presentación. La detección no encuentra todos los secretos. Por defecto: activado.
    [snippets-project] Lee .graphene/snippets aquí y más arriba. Por defecto: activado.
    [ssh-integration] Bloques de comandos en los hosts alcanzados por ssh. Predeterminado: en caché.
    [default-profile] Perfil de los paneles abiertos sin ninguno, de la carpeta profiles. Predeterminado: ninguno.
    [file-paths] Las rutas de archivos existentes en la salida se abren en su editor, en la línea indicada. Activado por defecto.
   *[quick-terminal-autostart] Lo inicia oculto al abrir la sesión. Predeterminado: desactivado.
    [ai-enabled] Pedir a un modelo que explique, corrija o proponga un comando. Predeterminado: desactivado.
    [ai-provider] Proveedor con el que empieza una conversación. Predeterminado: el primero.
}
choice-effect = { $effect ->
   *[off] Ninguno
    [glide] Deslizamiento
    [fade] Fundido
    [crt] Pantalla CRT
}
choice-window-scope = { $scope ->
   *[terminal] Texto del terminal
    [interface] También paneles y barras
    [window] Toda la ventana
}
effect-file = Archivo…
not-a-shader-file = Escribe la ruta de un archivo .wgsl
effects-guide = Los efectos y tus shaders en la guía
system-monospace = Monoespaciada del sistema
no-profile = Ninguno
no-layout = Ninguna
active-screen = Pantalla bajo el puntero del ratón
primary-screen = Pantalla principal
unknown-keys = Claves desconocidas
key-at-line = { $key } (línea { $line })
fix-file-by-hand = El archivo no se puede leer: corríjalo a mano. Los ajustes permanecen desactivados hasta entonces.
quick-terminal-unavailable-on-wayland = El quick terminal necesita XWayland en Wayland, y no hay ninguno disponible
quick-terminal-disabled = Actívelo para cambiar los ajustes de abajo. Se aplica la próxima vez que se inicie Graphene.
cannot-save = No se puede guardar el cambio: { $error }
not-a-number = Introduzca un número
not-a-whole-number = Introduzca un número entero
at-least = Debe ser al menos { $min }
at-most = Debe ser como máximo { $max }

## Keyboard shortcuts

add-shortcut = Añadir
add-shortcut-hint = Añadir un atajo
change-shortcut = Cambiar
remove-shortcut = Quitar este atajo
no-shortcut = Sin atajo
# $value: the default value of the setting, as its control shows it.
reset-to-default = Restablecer el valor predeterminado ({ $value })
modified-only = Solo modificados
no-modified-settings = Ningún ajuste difiere de su valor predeterminado.
no-modified-shown = No hay ajustes modificados que mostrar en esta sección.
reset-section = Restablecer la sección…
# $names: the names of the modified settings of the section, separated by commas.
confirm-reset-section = ¿Restablecer el valor predeterminado de estos ajustes: { $names }?
reset-section-confirm = Restablecer
default-on = activado
default-off = desactivado
default-empty = vacío
press-shortcut = Pulse un atajo · Esc para cancelar
press-keys = Pulse las teclas · Intro para confirmar · Esc para cancelar
already-used-by = { $shortcut }: ya lo usa { $action }
# $shortcut: the captured keys, $other: the sequence they overlap with.
sequence-conflict = { $shortcut } entra en conflicto con { $other }: un atajo no puede además iniciar una secuencia
replace = Reemplazar
filter-actions = Filtrar las acciones
no-action-matches = Ninguna acción coincide
search-shortcut = Buscar un atajo
no-action-for-shortcut = Ninguna acción usa este atajo
action-group = { $group ->
    [tabs] Pestañas
    [panes] Paneles
    [clipboard] Portapapeles
    [blocks] Bloques
    [scroll] Desplazamiento y búsqueda
    [font] Fuente
   *[application] Aplicación
}
action-group-count = { action-group } ({ $count })
settings-shortcuts-title = Atajos de teclado
unfold-all = Desplegar todo
fold-all = Plegar todo

## Theme editor

theme-editor = Editor de temas
theme-editor-intro = Cambie los colores de sus propios temas. Los temas integrados no se pueden cambiar: duplique uno para obtener una copia editable.
theme-colors-hint = Haga clic en una muestra para elegir un color, o escriba o pegue su código #rrggbb. Cada cambio se guarda al instante en el archivo del tema.
invalid-hex-color = Introduzca un color con el formato #rrggbb
open-themes-folder = Abrir la carpeta de temas
import-theme = Importar un tema…
theme-import = Importación de temas
theme-import-intro = Use un archivo de tema de iTerm2, Kitty, Alacritty o Ghostty. Sus colores se muestran en el editor de temas de abajo y no se escribe nada hasta que guarde.
theme-import-preview = Aún sin guardar: el terminal muestra los colores de este tema importado hasta que lo guarde o cancele.
theme-import-name = Nombre del tema
theme-import-save = Guardar
theme-import-colors-hint = Haga clic en una muestra para elegir un color, o escriba o pegue su código #rrggbb. No se escribe nada hasta que guarde.
theme-import-taken = Ya tiene un tema llamado { $name }. Reemplácelo o escriba otro nombre.
theme-import-built-in = { $name } es un tema integrado: escriba otro nombre.
theme-import-replace = Reemplazar
theme-import-read-error = No se puede leer el archivo: { $error }
theme-import-too-large = Este archivo supera 1 MiB: no es un tema.
theme-import-syntax-error = Este archivo no es un tema válido: { $error }
theme-import-no-colors = Este archivo no tiene color de fondo ni de texto: no es un tema que Graphene pueda importar.
theme-import-unsupported-color = { $key }: el color { $value } no es compatible y se ha omitido.
theme-import-include = El archivo incluido { $file } no se lee.
theme-import-more-warnings = { $count ->
    [one] Se ha omitido { $count } elemento más.
   *[other] Se han omitido { $count } elementos más.
}
edited-theme = Tema que editar
duplicate = Duplicar
rename = Renombrar
delete = Eliminar
new-theme-name = Nombre nuevo
confirm = Confirmar
confirm-delete-theme = ¿Eliminar el tema { $name }? Su archivo se borra.
built-in-theme = Este tema integrado no se puede cambiar. Haga clic en Duplicar para crear una copia editable.
keep-text-color = Conservar el color del texto
theme-color-group = { $group ->
    [terminal] Colores del terminal
    [normal] Colores ANSI normales
    [bright] Colores ANSI brillantes
   *[interface] Colores de la interfaz
}
theme-color = { $key ->
    [foreground] Texto
    [background] Fondo
    [cursor] Cursor
    [cursor-text] Texto bajo el cursor
    [selection-background] Fondo de la selección
    [selection-foreground] Texto seleccionado
    [normal-black] Negro normal
    [normal-red] Rojo normal
    [normal-green] Verde normal
    [normal-yellow] Amarillo normal
    [normal-blue] Azul normal
    [normal-magenta] Magenta normal
    [normal-cyan] Cian normal
    [normal-white] Blanco normal
    [bright-black] Negro brillante
    [bright-red] Rojo brillante
    [bright-green] Verde brillante
    [bright-yellow] Amarillo brillante
    [bright-blue] Azul brillante
    [bright-magenta] Magenta brillante
    [bright-cyan] Cian brillante
    [bright-white] Blanco brillante
    [tab-bar-background] Fondo de la barra de pestañas
    [tab-active-background] Fondo de la pestaña activa
    [tab-active-text] Texto de la pestaña activa
    [tab-inactive-text] Texto de las pestañas inactivas
    [pane-border] Borde de los paneles
    [pane-broadcast] Barra de título de los paneles difundidos
    [palette-background] Fondo de la paleta de comandos
    [palette-text] Texto de la paleta de comandos
    [palette-match] Coincidencias en la paleta de comandos
    [palette-selection-background] Selección en la paleta de comandos
    [banner-background] Fondo del banner
    [banner-text] Texto del banner
    [search-match-background] Coincidencias de la búsqueda
    [hint-label-foreground] Texto de las etiquetas de sugerencia
    [hint-label-background] Fondo de las etiquetas de sugerencia
    [hint-target-background] Fondo de los objetivos
    [hint-checked-background] Fondo de los objetivos marcados
   *[search-current-background] Coincidencia actual de la búsqueda
}
theme-name-error = { $error ->
    [empty] Introduzca un nombre
    [invalid] Un nombre no puede contener / ni \ ni empezar por un punto
   *[taken] Ya existe un tema con este nombre
}

## Help panel

help-back = Atrás
help-forward = Adelante
help-online = Abrir esta página en línea
help-search = Buscar en la guía
help-no-results = Sin resultados
help-learn-more = Más información
help-light-theme = Cambiar al tema claro
help-dark-theme = Cambiar al tema oscuro
help-clear-search = Borrar la búsqueda
# $count: sections the search found, at least 1.
help-results = { $count ->
    [one] 1 resultado
   *[other] { $count } resultados
}
help-shortcuts-intro = Todos los atajos tal como están configurados, con tus cambios.
help-filter-shortcuts = Filtrar por nombre o tecla
help-edit-shortcuts = Editar
help-no-shortcut = Sin atajo
help-or = o
help-shortcuts-guide = Los atajos en la guía
# $group: a group of the cheat sheet whose keys cannot be changed.
help-sheet-group = { $group ->
    [prompt] En el prompt
   *[palette] En la paleta de comandos
}
# $key: keys of the prompt or of the command palette, in the cheat sheet.
help-sheet-key = { $key ->
    [word] Inicio de la palabra anterior / siguiente
    [delete-word] Borrar la palabra antes / después del cursor
    [line] Inicio / final de la línea
    [buffer] Inicio / final de un comando de varias líneas
    [select-char] Ampliar la selección un carácter
    [select-line] Ampliar la selección una línea
    [select-to-line] Ampliar la selección hasta el inicio / final de la línea
    [select-word] Ampliar la selección hasta el inicio / final de una palabra
    [select-all] Seleccionar toda la línea de comandos
    [new-line] Nueva línea, sin ejecutar el comando
    [palette-choose] Elegir una entrada
    [palette-run] Ejecutar la entrada
    [palette-split-host] Abrir el host SSH a la derecha / debajo
    [palette-help] Abrir la ayuda de la entrada
   *[palette-close] Cerrar la paleta
}

## Command palette

palette-placeholder = Escriba un comando, una pestaña o un panel
# Títulos de los grupos de la paleta de comandos, junto a los de las acciones (action-group).
palette-recent = Recientes
palette-snippets = Snippets
palette-launch = Perfiles y disposiciones
palette-modes = Modos
palette-bookmarks = Marcadores
palette-hosts = Hosts SSH
# $host: a host name of the SSH configuration, or a destination such as user@server.
connect-host = Conectar a { $host }
# Foot of the command palette, after the keys opening the selected SSH host.
palette-host-tab = Pestaña nueva
palette-host-right = A la derecha
palette-host-down = Debajo
secret-answer = La respuesta a la pregunta fundamental
secret-author = marmotz en GitHub
secret-graphene = Graphene
tab-entry = Pestaña { $tab }: { $title }
pane-entry = Pestaña { $tab } > panel { $pane }: { $title }
action-description = { $action ->
    [new-window] Abre otra ventana, en la carpeta del panel activo.
    [toggle-fullscreen] Hace que la ventana ocupe la pantalla, o le devuelve su tamaño.
    [toggle-presentation-mode] Amplía el texto de los paneles para mostrar la ventana, o lo restaura.
    [reopen-closed] Vuelve a abrir la última pestaña o panel cerrado, con shells nuevos.
    [new-tab] Abre una pestaña después de la última, con un shell nuevo.
    [close-tab] Cierra la pestaña y sus paneles, pidiendo confirmación si un programa se ejecuta.
    [rename-tab] Da a la pestaña un nombre propio en lugar de su título.
    [tab-color-red] Tiñe la pestaña con el rojo del tema.
    [tab-color-green] Tiñe la pestaña con el verde del tema.
    [tab-color-yellow] Tiñe la pestaña con el amarillo del tema.
    [tab-color-blue] Tiñe la pestaña con el azul del tema.
    [tab-color-magenta] Tiñe la pestaña con el magenta del tema.
    [tab-color-cyan] Tiñe la pestaña con el cian del tema.
    [tab-color-custom] Tiñe la pestaña con un color escrito como #rrggbb.
    [tab-color-default] Devuelve a la pestaña su aspecto predeterminado.
    [tab-icon-shell] Muestra en la pestaña el icono que representa un terminal, sea cual sea el programa.
    [tab-icon-editor] Muestra en la pestaña el icono que representa un lápiz, sea cual sea el programa.
    [tab-icon-ssh] Muestra en la pestaña el icono que representa un globo terráqueo, sea cual sea el programa.
    [tab-icon-docker] Muestra en la pestaña el icono que representa un contenedor, sea cual sea el programa.
    [tab-icon-kubernetes] Muestra en la pestaña el icono que representa un cubo, sea cual sea el programa.
    [tab-icon-git] Muestra en la pestaña el icono que representa una rama, sea cual sea el programa.
    [tab-icon-python] Muestra en la pestaña el icono que representa Python, sea cual sea el programa.
    [tab-icon-rust] Muestra en la pestaña el icono que representa Rust, sea cual sea el programa.
    [tab-icon-javascript] Muestra en la pestaña el icono que representa JavaScript, sea cual sea el programa.
    [tab-icon-java] Muestra en la pestaña el icono que representa una taza de café, sea cual sea el programa.
    [tab-icon-database] Muestra en la pestaña el icono que representa una base de datos, sea cual sea el programa.
    [tab-icon-build] Muestra en la pestaña el icono que representa un martillo, sea cual sea el programa.
    [tab-icon-packages] Muestra en la pestaña el icono que representa un paquete, sea cual sea el programa.
    [tab-icon-files] Muestra en la pestaña el icono que representa una carpeta, sea cual sea el programa.
    [tab-icon-pager] Muestra en la pestaña el icono que representa un libro, sea cual sea el programa.
    [tab-icon-monitor] Muestra en la pestaña el icono que representa un indicador, sea cual sea el programa.
    [tab-icon-network] Muestra en la pestaña el icono que representa una señal, sea cual sea el programa.
    [tab-icon-assistant] Muestra en la pestaña el icono que representa un robot, sea cual sea el programa.
    [tab-icon-program] Muestra en la pestaña el icono que representa un engranaje, sea cual sea el programa.
    [tab-icon-automatic] Vuelve a seguir el programa del panel activo.
    [new-tab-group] Coloca la pestaña en un grupo nuevo, con el nombre que escriba.
    [remove-tab-from-group] Saca la pestaña de su grupo.
    [rename-tab-group] Renombra el grupo de la pestaña.
    [collapse-tab-group] Oculta las pestañas del grupo tras su etiqueta.
    [ungroup-tabs] Disuelve el grupo; sus pestañas se quedan.
    [tab-group-color-red] Da al grupo el rojo del tema.
    [tab-group-color-green] Da al grupo el verde del tema.
    [tab-group-color-yellow] Da al grupo el amarillo del tema.
    [tab-group-color-blue] Da al grupo el azul del tema.
    [tab-group-color-magenta] Da al grupo el magenta del tema.
    [tab-group-color-cyan] Da al grupo el cian del tema.
    [tab-group-color-custom] Da al grupo el valor #rrggbb que escriba.
    [close-pane] Cierra el panel, pidiendo confirmación si un programa se ejecuta.
    [split-right] Divide el panel en dos, el nuevo a la derecha.
    [split-down] Divide el panel en dos, el nuevo debajo.
    [next-tab] Muestra la pestaña siguiente de la barra de pestañas.
    [previous-tab] Muestra la pestaña anterior de la barra de pestañas.
    [next-pane] Da el teclado al panel siguiente de la pestaña.
    [previous-pane] Da el teclado al panel anterior de la pestaña.
    [focus-pane-left] Da el teclado al panel de la izquierda.
    [focus-pane-right] Da el teclado al panel de la derecha.
    [focus-pane-up] Da el teclado al panel de arriba.
    [focus-pane-down] Da el teclado al panel de abajo.
    [resize-pane-left] Mueve el borde del panel hacia la izquierda.
    [resize-pane-right] Mueve el borde del panel hacia la derecha.
    [resize-pane-up] Mueve el borde del panel hacia arriba.
    [resize-pane-down] Mueve el borde del panel hacia abajo.
    [toggle-zoom] Muestra el panel en toda la pestaña, o lo devuelve a su sitio.
    [toggle-broadcast-all] Envía lo que escribe a todos los paneles de la pestaña, o se detiene.
    [toggle-pane-private] Deja las órdenes del panel fuera del historial de bloques, o se detiene.
    [toggle-tab-private] Deja las órdenes de todos los paneles de la pestaña fuera del historial de bloques, o se detiene.
    [equalise-panes] Da el mismo tamaño a todos los paneles de la pestaña.
    [detach-pane] Mueve el panel a una pestaña propia.
    [copy] Copia la selección, o el bloque seleccionado, al portapapeles.
    [paste] Pega el texto del portapapeles en el panel.
    [copy-command] Copia el comando del bloque seleccionado, o del último.
    [copy-output] Copia la salida del bloque seleccionado, o del último.
    [export-block] Abre una ventana para copiar los bloques seleccionados, o el último, como Markdown, HTML, texto ANSI o imagen.
    [compare-blocks] Muestra las diferencias entre las salidas de los dos bloques seleccionados, en una pestaña propia.
    [compare-previous] Muestra qué ha cambiado desde la ejecución anterior del mismo comando en el bloque seleccionado (o el último), según el historial de bloques cuando el panel no tiene ninguna.
    [mark-for-compare] Marca el bloque seleccionado (o el último) para comparar otro con él.
    [compare-with-marked] Muestra las diferencias entre el bloque marcado y el seleccionado (o el último).
    [previous-block] Selecciona el bloque de comando de arriba.
    [next-block] Selecciona el bloque de comando de abajo.
    [select-all-blocks] Selecciona todos los bloques terminados y el comando en ejecución.
    [clear-block-selection] Deselecciona los bloques seleccionados.
    [toggle-fold] Pliega la salida del bloque seleccionado (o del último), o la despliega.
    [toggle-fold-all] Pliega todos los bloques terminados, o los despliega todos.
    [toggle-structured-view] Muestra la salida del bloque seleccionado (o del último) como árbol o tabla, o vuelve a su texto.
    [toggle-filter] Filtra la salida del bloque seleccionado (o del último) con pasos de texto o regex, o vuelve a su texto.
    [watch-block] Vuelve a ejecutar el comando de un bloque con cada cambio de archivos.
    [stop-watch] Deja de ejecutar un bloque con cada cambio de archivos.
    [rerun-block] Vuelve a ejecutar el comando del bloque seleccionado, o del último.
    [ssh-reconnect] Vuelve a ejecutar el comando ssh de la última conexión que falló o se cortó.
    [toggle-bookmark] Marca el bloque seleccionado (o el último), o quita su marcador. Los bloques marcados se conservan cuando el historial está lleno.
    [name-bookmark] Nombra el marcador del bloque seleccionado (o el último), marcándolo si hace falta.
    [previous-bookmark] Selecciona el bloque marcado de arriba.
    [next-bookmark] Selecciona el bloque marcado de abajo.
    [list-bookmarks] Lista los bloques marcados del panel para saltar a uno.
    [open-search] Busca un texto en el historial del panel.
    [open-history] Encuentra comandos pasados y su salida en el historial de bloques.
    [hints] Etiqueta las URL, identificadores y números en pantalla, para copiarlos, abrirlos o insertarlos.
    [copy-mode] Mueve un cursor por el historial con el teclado.
    [copy-left] Modo copia: mueve el cursor un carácter a la izquierda.
    [copy-right] Modo copia: mueve el cursor un carácter a la derecha.
    [copy-up] Modo copia: mueve el cursor una línea arriba.
    [copy-down] Modo copia: mueve el cursor una línea abajo.
    [copy-word-next] Modo copia: mueve el cursor a la palabra siguiente.
    [copy-word-previous] Modo copia: mueve el cursor a la palabra anterior.
    [copy-word-end] Modo copia: mueve el cursor al final de la palabra.
    [copy-line-start] Modo copia: mueve el cursor al principio de la línea.
    [copy-line-end] Modo copia: mueve el cursor al final de la línea.
    [copy-first-non-blank] Modo copia: mueve el cursor al primer carácter de la línea.
    [copy-page-up] Modo copia: mueve el cursor una página arriba en su bloque.
    [copy-page-down] Modo copia: mueve el cursor una página abajo en su bloque.
    [copy-block-start] Modo copia: mueve el cursor al principio de su bloque.
    [copy-block-end] Modo copia: mueve el cursor al final de su bloque.
    [copy-select] Modo copia: empieza o abandona una selección de caracteres.
    [copy-select-lines] Modo copia: empieza o abandona una selección de líneas enteras.
    [copy-select-block] Modo copia: empieza o abandona una selección en rectángulo.
    [copy-extend-left] Modo copia: selecciona al moverse un carácter a la izquierda.
    [copy-extend-right] Modo copia: selecciona al moverse un carácter a la derecha.
    [copy-extend-up] Modo copia: selecciona al subir una línea.
    [copy-extend-down] Modo copia: selecciona al bajar una línea.
    [create-trigger] Crea un disparador a partir del texto seleccionado, con su primera línea como patrón.
    [scroll-page-up] Sube una página, en el bloque seleccionado o el historial.
    [scroll-page-down] Baja una página, en el bloque seleccionado o el historial.
    [scroll-line-up] Sube una línea, en el bloque seleccionado o en el historial.
    [scroll-line-down] Baja una línea, en el bloque seleccionado o en el historial.
    [move-tab-left] Mueve la pestaña activa un puesto a la izquierda.
    [move-tab-right] Mueve la pestaña activa un puesto a la derecha.
    [move-tab-to-new-window] Mueve la pestaña activa a su propia ventana, sin detener sus programas.
    [move-tab-to-window] Mueve la pestaña activa a otra ventana, sin detener sus programas.
    [scroll-to-top] Va al principio del historial.
    [scroll-to-bottom] Vuelve al final del historial, en el prompt.
    [font-size-increase] Agranda el texto del panel.
    [font-size-decrease] Reduce el texto del panel.
    [font-size-reset] Devuelve el panel al tamaño de fuente configurado.
    [font-size-reset-all] Devuelve todos los paneles al tamaño de fuente configurado.
    [open-settings] Ajusta Graphene en una ventana propia, sin editar ningún archivo.
    [toggle-help] Abre la guía junto al terminal, o la cierra.
    [toggle-assistant] Abre el asistente junto al terminal, o lo cierra.
    [assistant-explain] Pide al asistente que explique la selección, o el comando seleccionado o el último.
    [assistant-fix] Pide al asistente que corrija el comando fallido, el seleccionado o el último.
    [assistant-suggest] Pide al asistente un comando a partir de su descripción.
    [show-shortcuts] Lista todos los atajos por grupo, tal como están definidos.
    [show-welcome] Abre la ayuda en la página de bienvenida: las funciones clave de un vistazo.
    [show-onboarding] Abre la ventana de primeros pasos que se muestra en el primer inicio.
    [changelog] Abre la ayuda en el registro de versiones: lo que cambió cada versión, de la más reciente a la primera.
    [quit] Cierra la ventana, pidiendo confirmación si un programa se ejecuta.
    [restart] Reinicia Graphene con la versión instalada, conservando los programas de las ventanas.
   *[quit-quick-terminal] Termina el quick terminal en lugar de ocultarlo.
}
palette-help = Ayuda
mode-resize = Redimensionar
mode-panes = Paneles
mode-tabs = Pestañas
mode-scroll = Desplazamiento
mode-copy = Copia
switch-to-mode = Modo: { $name }
enter-mode = Entrar en el modo { $name }
exit-mode = Salir del modo
modes-title = Modos
modes-hint = Teclas sueltas que sustituyen a los atajos hasta Escape.
new-mode = Modo nuevo
mode-shortcut = Atajos para entrar en este modo
mode-name = Nombre
mode-name-error = { $error ->
    [empty] Escriba un nombre
    [invalid] Solo letras sin acento, cifras y «_»
   *[taken] Ya existe un modo con este nombre
}
leave-after = Salir después
add-mode-key = Añadir una tecla para…
# $name: the name of the mode.
confirm-delete-mode = ¿Eliminar el modo «{ $name }»? También se quitan las teclas que entran en él.
restore = Restablecer
# Consejos contextuales: la etiqueta sobre el título, el título y el texto de cada consejo.
tip-badge = Consejo
tip-title = { $tip ->
    [create-split] Dos programas lado a lado
    [split] Organiza tus paneles
    [long] Cada comando es un bloque
    [tabs] Ve directamente a una pestaña
    [search] Busca en lugar de desplazarte
    [hints] Modo de etiquetas
   *[palette] Todas las acciones en un solo lugar
}
tip-text = { $tip ->
    [create-split] Divide el panel para abrir otro shell junto a este. Arrastra el separador entre ellos para repartir el espacio.
    [split] Arrastra un panel por su barra de título para moverlo a otro lugar de la ventana o a una pestaña. Amplía uno a toda la pestaña un momento, o escribe en todos a la vez.
    [long] Su salida queda aparte: salta de un bloque a otro, pliega una salida larga que estorba, o copia solo lo que mostró el comando.
    [tabs] Las nueve primeras pestañas tienen cada una su atajo. La paleta de comandos también encuentra una pestaña o un panel por su nombre.
    [search] La búsqueda encuentra cualquier texto en el historial del panel, resalta cada coincidencia y te lleva de una a otra.
    [hints] Cada dirección, ruta, identificador o número en pantalla tiene una letra. Escríbela y elige: c copiar, o abrir, i insertar. Espacio marca varias. Esc sale. Este aviso solo se muestra una vez.
   *[palette] La paleta de comandos lista todas las acciones con su atajo: escribe unas letras para encontrar una y ejecutarla.
}
# Antes de las teclas de la paleta de comandos, para una acción sin atajo propio.
tip-via-palette = Paleta

## Aviso en la esquina inferior derecha de los paneles
presentation-started = El modo presentación está activado.
presentation-started-masked = El modo presentación está activado. Los secretos se ocultan, pero la detección no los encuentra todos.
paste-cleaned = Se han eliminado caracteres de control del texto pegado.
program-copied = Un programa ha copiado texto en el portapapeles.
tab-not-moved = No se ha podido mover la pestaña.
tab-left-detached = No se ha podido abrir la pestaña en la otra ventana. Se conserva en una ventana separada.
program-copy-refused = No se ha permitido a un programa escribir en el portapapeles.
copied = El texto se ha copiado en el portapapeles.
copy-failed = No se ha podido copiar el texto: { $error }
image-not-copied = No se ha podido copiar la imagen: { $error }
paste-refused = No se ha pegado: hay un cuadro abierto sobre la ventana.
address-refused = No se ha abierto, { $reason ->
    [remote-file] un archivo de otra máquina
    [no-scheme] una dirección sin esquema
   *[scheme] un tipo de dirección no admitido
}: { $address }
address-not-opened = No se ha abierto la dirección: hay un cuadro abierto sobre la ventana.
path-refused = No se ha insertado, la ruta no es UTF-8 o contiene un carácter de control: { $name }
shell-not-started = No se ha podido iniciar el shell: { $error }
editor-not-started = No se ha podido iniciar el editor { $name }: { $error }
file-not-written = No se ha podido escribir { $file }: { $error }
command-not-inserted = Orden no insertada. { $reason }
command-not-run = Orden no ejecutada. { $reason }

## Version log page of the help panel
whats-new-title = Registro de versiones
whats-new-since = Novedades desde la versión { $version }
whats-new-all = Ver todo el historial
whats-new-all-changes = Todos los cambios en GitHub
change-group = { $kind ->
    [feature] Novedades
    [breaking] Cambios incompatibles
    [removed] Eliminaciones
    [deprecated] Obsolescencias
    [change] Cambios
    [performance] Rendimiento
    [security] Seguridad
   *[fix] Correcciones
}
fixes-count = { $count ->
    [one] 1 corrección
   *[other] { $count } correcciones
}

## Close confirmation dialog

confirm-close-title = { $target ->
    [pane] ¿Cerrar este panel?
    [tab] ¿Cerrar esta pestaña?
    [quick-terminal] ¿Salir del quick terminal?
    [restart] ¿Reiniciar Graphene?
   *[window] ¿Cerrar la ventana?
}
programs-running = { $count ->
    [one] { $programs } sigue en ejecución
   *[other] { $count } programas siguen en ejecución: { $programs }
}
close = Cerrar
# La ventana de primeros pasos, mostrada en el primer inicio.
onboarding-title = Primeros pasos
onboarding-theme = Tema
onboarding-theme-hint = Elija los colores. El terminal de detrás cambia enseguida.
onboarding-font = Fuente
onboarding-font-hint = La fuente del terminal y su tamaño.
onboarding-shortcuts = Atajos clave
onboarding-shortcuts-hint = Lo suficiente para orientarse. La paleta de comandos encuentra todo lo demás.
onboarding-help = Consejos y asistente
onboarding-help-hint = Lo que te ayuda mientras trabajas.
onboarding-assistant = Asistente (opcional)
onboarding-assistant-hint = Pregunte a un modelo sobre sus comandos, en un panel junto al terminal. Pruebe su proveedor y guárdelo para conservarlo.
onboarding-open-help = Abrir la ayuda
onboarding-previous = Anterior
onboarding-next = Siguiente
onboarding-finish = Finalizar
onboarding-skip = Omitir
cancel = Cancelar
keep-in-background = Mantener en segundo plano
stop-all = Detener todo
dont-ask-again = No volver a preguntar

## Diálogo antes de pegar varias líneas

# $count: las líneas del texto.
paste-dialog-title = { $count ->
    [one] ¿Pegar { $count } línea?
   *[other] ¿Pegar { $count } líneas?
}
paste-dialog-message = El programa puede ejecutar cada línea en cuanto la reciba.
clipboard-dialog-title = Un programa quiere copiar
clipboard-dialog-message = Este texto sustituirá el contenido del portapapeles.
open-links-dialog-title = { $count ->
    [one] ¿Abrir esta dirección?
   *[other] ¿Abrir estas { $count } direcciones?
}
open-links-dialog-message = La aplicación asignada a este tipo de dirección la recibirá.
# $count: las líneas que la vista previa no muestra.
preview-more-lines = { $count ->
    [one] + { $count } línea
   *[other] + { $count } líneas
}

ssh-dialog-title = Integración del shell en { $host }
ssh-dialog-origin = Solicitado desde { $host }
ssh-dialog-message = Bloques de comandos en este host. La elección se recuerda; Esc conecta sin ellos.
ssh-keep-cache = Guardar en caché
ssh-no-trace = Sin dejar rastro
# A host reached by ssh without command blocks. $host: user@host, $detail: a shell name.
ssh-unsupported = Bloques no disponibles en { $host }: { $reason ->
    [shell] shell { $detail } no compatible
    [base64] falta base64
    [write] no se pudieron escribir los scripts
   *[package] scripts de integración no válidos
}
ssh-disable = Desactivar

## Card of a tmux control pane, the one tmux -CC runs in

# $name: the tmux session.
tmux-session = Sesión de tmux { $name }
# Title of the card until tmux answers.
tmux-connecting = Conectando con tmux…
tmux-host = Host
# Label of the number of windows of the session.
tmux-windows = Ventanas
tmux-hint = Al desacoplar, la sesión y sus programas siguen ejecutándose en tmux. Fuerza la salida solo si tmux ya no responde.
tmux-detach = Desacoplar
# The button after a click, until tmux leaves.
tmux-detaching = Desacoplando…
tmux-force-exit = Forzar la salida
# Banner. $version: the version of tmux.
tmux-too-old = tmux { $version } es demasiado antiguo para tmux -CC: se requiere la versión 3.2 o posterior
# Banner of a snippet or a hint not inserted. $text: the part of it showing its hidden characters.
hidden-characters-refused = No insertado, caracteres ocultos: { $text }
tmux-unreadable = No se puede leer la versión de tmux: tmux -CC requiere la versión 3.2 o posterior
# Tooltip of a tmux tab. $session: the tmux session, $host: the machine it runs on.
tmux-tab = Sesión de tmux { $session } en { $host }
# Written in a pane of tmux where tmux -CC is started again.
tmux-nested = tmux -CC no funciona en un panel de tmux: inicie tmux sin -CC

## Icono de las ventanas mantenidas en segundo plano

reopen = Reabrir
windows-in-background = { $count ->
    [one] Una ventana mantenida en segundo plano
   *[other] { $count } ventanas mantenidas en segundo plano
}

## Update banner

update-available = Graphene { $tag } está disponible
open-release = Ver la versión
ignore-version = Ignorar esta versión

## Banner of a newer version installed while Graphene runs

version-installed = Graphene { $version } está instalado
restart = Reiniciar

## Banner of a window that runs its programs itself

local-programs = Los programas de esta ventana se detendrán al cerrarla
local-programs-refused = Los programas se detendrán con esta ventana, { $reason ->
    [symlink] enlace simbólico rechazado
    [not-a-directory] no es una carpeta
   *[other-owner] carpeta de otro usuario rechazada
}: { $dir }

## Desktop notifications

command-finished = Comando terminado
command-failed = Comando fallido (código { $code })
bell = Timbre
show-pane = Mostrar el panel
duration-seconds = { $s } s
duration-minutes = { $s ->
    [0] { $min } min
   *[other] { $min } min { $s } s
}
duration-hours = { $min ->
    [0] { $h } h
   *[other] { $h } h { $min } min
}

## Comparison tab

compare-blocks = Comparar las salidas
compare-previous-run = Comparar con la ejecución anterior
mark-for-compare = Marcar para comparar
compare-with-marked = Comparar con el bloque marcado
compare-no-previous-run = No hay ninguna ejecución anterior de este comando en este panel.
compare-no-recorded-run = No hay ninguna ejecución anterior de este comando en este panel ni en el historial de bloques.
compare-secrets-hidden = Un lado viene del historial de bloques, que oculta los secretos: están ocultos en ambos lados.
compare-marked = Bloque marcado para comparar.
compare-tab = Diff: { $command }
compare-tab-unnamed = Diff
compare-older = Anterior
compare-newer = Reciente
compare-no-command = Sin comando
compare-succeeded = Correcto
compare-computing = Comparando…
compare-identical = Las dos salidas son idénticas.
compare-identical-noise = Las dos salidas son idénticas, salvo fechas, duraciones e identificadores.
compare-folded = { $count } líneas idénticas
compare-unified = Unificada
compare-side-by-side = En paralelo
compare-swap = Intercambiar lados
compare-copy = Copiar el diff
compare-ignore-noise = Ignorar fechas, duraciones, identificadores
compare-previous = Anterior
compare-previous-tip = Diferencia anterior (p)
compare-next = Siguiente
compare-next-tip = Diferencia siguiente (n)

## Export window

export-block = Exportar bloque…
# $count: selected blocks exported, two or more.
export-blocks = Exportar { $count } bloques…
# $count: blocks exported.
export-title = { $count ->
    [one] Exportar un bloque
   *[other] Exportar { $count } bloques
}
# $format: what the blocks are exported as.
export-format = { $format ->
    [html] HTML
    [ansi] Texto ANSI
    [png] Imagen PNG
   *[markdown] Markdown
}
export-mask-secrets = Ocultar secretos
export-mask-identity = Ocultar mi identidad
export-mask-hint = La detección no lo encuentra todo: revisa la vista previa antes de compartir.
export-mask-selection = Ocultar selección
export-mark-restore = Haz clic para mostrarlo
export-mark-hide = Haz clic para ocultarlo de nuevo
export-picture-corrections = Para corregir lo que está oculto, elige un formato de texto: la imagen lo sigue.
# $max: longest side of a picture, in pixels.
export-too-large = La imagen superaría los { $max } píxeles que puede dibujar la tarjeta gráfica. Exporta menos bloques o elige un formato de texto.
# $error: what went wrong, from the system.
export-picture-failed = No se pudo dibujar la imagen: { $error }
export-copy-failed = Error al copiar: { $error }
export-save = Guardar…
export-save-failed = No se pudo guardar el archivo: { $error }

## History window
history-window-title = Historial de bloques
history-window-search = Buscar en comandos y salidas
history-window-failed-only = Solo fallidos
history-window-this-folder = Solo esta carpeta
history-window-all-hosts = Todos los hosts
history-window-local-host = Este equipo
history-window-period = { $period ->
    [day] Últimas 24 horas
    [week] Últimos 7 días
    [month] Últimos 30 días
    [quarter] Últimos 90 días
   *[any] Cualquier fecha
}
history-window-count = { $count ->
    [one] { $count } bloque
   *[other] { $count } bloques
}
history-window-count-more = Los { $count } bloques más recientes
history-window-loading = Leyendo el historial…
history-window-empty = Todavía no hay nada guardado.
history-window-no-match = Ningún bloque coincide.
history-window-exit = código { $code }
history-window-interrupted = interrumpido
restored-output = ── Salida anterior al cierre del panel ──
restored-output-hint = Active el historial de bloques para conservar la salida de las pestañas y paneles reabiertos.
history-window-turn-on = Activar
history-window-locked = El llavero está bloqueado: no se puede leer el historial.
history-window-start-over = Borrar y empezar de nuevo…
history-window-start-over-confirm = Borrar y empezar de nuevo
history-window-reinsert = Reinsertar
history-window-reinsert-hint = Pone el comando en el prompt sin ejecutarlo (Intro)
history-window-copy = Copiar
history-window-copy-command = Comando
history-window-copy-output = Salida
history-window-copy-both = Comando y salida
history-window-export = Exportar…
history-window-compare = Comparar
history-window-erase = Borrar
history-window-erase-block = Este bloque…
history-window-erase-period = Bloques de este periodo…
history-window-erase-block-ask = ¿Borrar este bloque? No se puede deshacer.
history-window-erase-period-ask = ¿Borrar los bloques de este periodo que coinciden con la búsqueda y los filtros? No se puede deshacer.
history-window-erase-confirm = Borrar
history-window-erase-failed = No se han podido borrar los bloques.

## Program run by -E

program-exited = { $exit ->
    [code] Programa terminado (código { $value }). Pulse una tecla para cerrar.
    [signal] Programa terminado (señal { $value }). Pulse una tecla para cerrar.
   *[unknown] Programa terminado. Pulse una tecla para cerrar.
}

## Configuration errors

config-syntax = sintaxis no válida: { $detail }
config-cannot-read = no se puede leer el archivo: { $detail }
config-cannot-read-theme = no se puede leer el tema: { $detail }
config-cannot-write = no se puede escribir el archivo: { $detail }
config-no-config-dir = no se puede determinar la ruta del archivo de configuración
config-unknown-key = clave desconocida `{ $path }`
config-must-be-table = `{ $path }` debe ser una tabla
config-must-be-table-list = `{ $path }` debe ser una lista de tablas: escriba `[[{ $path }]]`
config-unknown-profile = `profiles.default`: no hay ningún perfil llamado «{ $name }»
config-unknown-profile-theme = no hay ningún tema llamado «{ $name }»: se mantienen los colores de la ventana
config-keybindings-moved = atajos de teclado trasladados a { $file }
config-invalid-value = valor no válido para `{ $path }`: { $reason ->
    [not-a-number] no es un número
    [not-negative] debe ser un número positivo o cero
    [at-least] debe ser al menos { $min }
    [greater-than-zero] debe ser mayor que 0
    [not-empty] no debe estar vacío
    [not-string] debe ser una cadena
    [direction] se esperaba "right" o "down"
    [ratio] se esperaba un número entre 0 y 1
    [tab-tables] se esperaban tablas [[tab]]
    [group-tables] se esperaban tablas [[group]]
    [duplicate-group] otro grupo ya tiene este nombre
    [unknown-group] ningún [[group]] se llama «{ $name }»
    [invalid-feature] función no válida "{ $item }", se espera "tag", "+tag", "-tag" o "tag=N" con un tag de 4 caracteres ASCII
    [font-style] estilo "{ $style }" desconocido, se espera un grosor como "Regular" o "Bold", seguido o no de "Italic" u "Oblique"
    [empty-screen] no debe estar vacío, se espera "active", "primary" o un nombre de pantalla
    [unknown-modifier] modificador desconocido "{ $modifier }" en "{ $shortcut }"
    [missing-key] falta la tecla en "{ $shortcut }"
    [unknown-key-name] tecla desconocida "{ $key }" en "{ $shortcut }"
    [unknown-action] acción desconocida "{ $action }"
    [sequence-prefix] una tecla no puede ser a la vez un atajo y el comienzo de una secuencia: "{ $shortcut }"
    [escape-reserved] «Escape» cancela las secuencias y los modos, no se puede asignar en ellos
    [sequence-in-mode] un modo solo admite teclas sueltas
    [unknown-mode] modo desconocido "{ $mode }"
    [mode-name] el nombre de un modo solo admite letras sin acento, cifras y "_"
    [color-not-string] se espera un texto "#rrggbb"
    [not-a-color] `{ $text }` no es un color "#rrggbb"
    [not-a-tab-color] `{ $text }` no es red, green, yellow, blue, magenta, cyan ni un color "#rrggbb"
    [variable-name] no es un nombre de variable
    [header-name] no es un nombre de cabecera HTTP
    [header-reserved] Graphene escribe esta cabecera por sí mismo
    [header-secret] su valor es secreto y no puede escribirse en claro
    [header-value] solo caracteres sin acentos en una línea
    [header-twice] esta cabecera ya está definida, sin distinguir mayúsculas
    [model-list] una lista de tablas, cada una con un name y, si se quiere, images = true o false
    [model-twice] este modelo ya está en la lista
    [header-list] se esperaba una lista de nombres de cabeceras
    [font-size] un tamaño de { $min } a { $max }, o una cadena con signo como "+2"
    [number-range] un número de { $min } a { $max }
    [not-one-of] valor no válido «{ $value }», valores posibles: { $expected }
    [provider-name] el nombre de un proveedor solo admite letras sin acento, cifras, «-» y «_»
    [base-url] se espera una dirección https:// sin nombre de usuario, «?» ni «#»
    [remote-http] http solo se acepta hacia este equipo, use https
   *[detail] { $detail }
}
config-out-of-range = `{ $path }`: { $value } está fuera del intervalo de { $min } a { $max }, se usa { $used }
config-above-maximum = `{ $path }`: { $value } supera el máximo, se usa { $max }
config-unknown-interval = `{ $path }`: valor no válido "{ $value }", valores posibles: { $expected }; se usa "{ $used }"
config-effect-shader = `{ $path }`: shader no válido: { $message }; no se usa ningún efecto
config-unknown-effect = `{ $path }`: valor no válido "{ $value }", valores posibles: { $expected } o una ruta .wgsl; se usa "{ $used }"
config-unknown-ssh-mode = `{ $path }`: valor no válido "{ $value }", valores posibles: { $expected }; se usa "{ $used }"
config-unknown-ssh-host-mode = `{ $path }`: valor no válido "{ $value }", valores posibles: { $expected }; se ignora la entrada
config-unknown-theme = tema desconocido `{ $name }`, se usa `{ $fallback }`
config-theme-not-found = tema desconocido `{ $name }`
config-invalid-theme-name = nombre de tema no válido `{ $name }`
config-theme-exists = ya existe un tema llamado `{ $name }`
config-hotkey-no-key = el atajo global "{ $hotkey }" no tiene tecla en este sistema
config-hotkey-taken = el atajo global "{ $hotkey }" ya lo usa otra aplicación
config-hotkey-failed = no se puede registrar el atajo global: { $detail }
config-hotkey-no-portal = este escritorio no tiene portal de atajos globales: asigna `graphene --quick-toggle` a "{ $hotkey }" en sus atajos de teclado
config-hotkey-refused = el escritorio no ha concedido el atajo global "{ $hotkey }": asigna `graphene --quick-toggle` en sus atajos de teclado
more-config-errors = { $first } (+{ $more } más)
config-key-ignored = { $error }, ignorada
view-settings = Ver

## Settings lists

language-auto = Idioma del sistema
choice-cursor-shape = { $shape ->
   *[block] Bloque
    [beam] Barra
    [underline] Subrayado
}
choice-side = { $side ->
   *[top] Arriba
    [bottom] Abajo
    [left] Izquierda
    [right] Derecha
}
choice-startup-mode = { $mode ->
   *[default] Tamaño configurado
    [maximized] Maximizada
    [remember] Tamaño de la última ventana
}
choice-window-startup = { $mode ->
    [session] Última sesión
    [layout] Disposición predeterminada
    [picker] Preguntar
   *[fresh] Ventana vacía
}
choice-on-close = { $choice ->
   *[ask] Preguntar
    [keep] Mantener los programas en segundo plano
    [stop] Detener los programas
}
choice-minimum-contrast = { $choice ->
   *[off] Desactivado
    [readable] Legible (4,5:1)
    [strong] Fuerte (7:1)
}
choice-program-write = { $choice ->
   *[allow] Permitir
    [ask] Preguntar
    [deny] Rechazar
}
choice-update-interval = { $interval ->
   *[auto] Automático
    [hours-6] Cada 6 horas
    [hours-12] Cada 12 horas
    [hours-24] Cada 24 horas
    [days-2] Cada 2 días
    [days-3] Cada 3 días
    [week-1] Cada semana
}
choice-ssh-mode = { $mode ->
   *[cache] En caché en el host
    [ephemeral] Sin rastro
    [ask] Preguntar por cada host nuevo
    [off] Desactivada
}
ssh-host-placeholder = usuario@host o host
ssh-host-new = Nueva excepción
ssh-host-add = Añadir
ssh-host-remove = Eliminar esta excepción
ssh-hosts-empty = Ninguna excepción: todos los hosts siguen el modo de arriba.
ssh-hosts-hint = Excepciones al modo de arriba. usuario@host prevalece sobre host.
history-state-off = Desactivado: no se guarda nada.
history-state-starting = Abriendo el historial…
history-state-active = Activado: se registran los comandos terminados.
history-state-paused = En pausa: el llavero está bloqueado. { $count ->
    [one] { $count } bloque espera
   *[other] { $count } bloques esperan
} en memoria.
history-no-keychain = No disponible: no hay llavero del sistema (GNOME Keyring, KWallet, KeePassXC…). Sin él no se escribe nada.
history-locked = No activado: el llavero siguió bloqueado.
history-key-missing = No disponible: el llavero no tiene la clave del historial guardado. Borra todo para empezar de nuevo.
history-failed = No disponible: { $detail }
history-size = Tamaño ocupado: { $size } MiB
history-unlock = Desbloquear
history-retry = Reintentar
history-erase-ask = Borrar todo…
history-erase-all = Borrar todo
history-erase-confirm = ¿Borrar todos los bloques guardados? No se puede deshacer.
history-erase-cancel = Cancelar
terminal-font = Fuente del terminal
default-style = Predeterminado ({ $style })
font-fallback-hint = Se prueban en este orden para los caracteres que no tiene la fuente del terminal, antes que las fuentes del sistema.
font-fallback-empty = Sin fuente de respaldo: el sistema elige una para los caracteres que faltan.
font-fallback-add = Añadir una fuente
font-fallback-remove = Quitar esta fuente
history-hosts-hint = Se registran los comandos locales. Añade un host remoto para registrar también los suyos, escrito como aparece en sus bloques.
history-hosts-empty = Ningún host: no se registra nada de un shell remoto.
history-host-add = Añadir un host
history-host-invalid = Sin guardar: escríbelo como user@host.
history-commands-hint = Líneas de comando que no se registran. * sustituye cualquier texto.
history-commands-empty = Ningún comando excluido.
history-command-add = Añadir un comando
history-directories-hint = Los comandos ejecutados en estas carpetas, incluidas sus subcarpetas, no se registran. ~ es tu carpeta personal.
history-directories-empty = Ninguna carpeta excluida.
history-directory-add = Añadir una carpeta
history-directory-invalid = Sin guardar: escribe una ruta completa, o que empiece por ~/.
history-entry-remove = Quitar esta entrada
open-rules-hint = Comando que abre un archivo según su extensión; gana la primera regla que coincide. Se sustituyen {"{file}"}, {"{line}"} y {"{column}"}.
open-rules-empty = Sin reglas: Graphene elige la aplicación.
open-rule-extensions = Extensiones
open-rule-command = Comando
open-rule-mode = Dónde
open-rule-add = Añadir una regla
open-rule-remove = Eliminar esta regla
open-rule-needs-extensions = No guardada: indique al menos una extensión.
open-rule-needs-command = No guardada: indique un comando.
open-rule-open-quote = No guardada: hay una comilla sin cerrar.
hint-patterns-hint = El texto que coincide con un patrón también recibe una etiqueta. La misma sintaxis que la búsqueda con expresiones regulares.
hint-patterns-empty = Sin patrones: solo los objetivos integrados reciben una etiqueta.
hint-pattern-name = Nombre
hint-pattern-regex = Expresión regular
hint-pattern-add = Añadir patrón
hint-pattern-remove = Quitar patrón
hint-pattern-needs-name = Ponga un nombre al patrón.
hint-pattern-needs-regex = Ponga una expresión regular al patrón.
hint-pattern-invalid = Expresión regular no válida.
hint-pattern-matches-empty = Esta expresión acepta un texto vacío.
secret-rules-hint = Lo que reconocen estas reglas se oculta en las exportaciones, en el historial y en lo que se envía al asistente. El secreto es el grupo llamado v, d, s, od u os; si no, toda la coincidencia. Ninguna regla lo encuentra todo.
secret-rules-own = Sus reglas
secret-rules-built-in = Reglas integradas
secret-rule-new = Regla nueva
secret-rule-name = Nombre
secret-rule-ignore = Valores que ignorar
secret-rule-ignore-hint = Un secreto que encuentre esta expresión queda visible. Vacía para no ignorar ninguno.
secret-rule-ignore-invalid = Expresión de los valores que ignorar no válida.
secret-rule-regex = Expresión regular
secret-rule-add = Añadir regla
secret-rule-remove = Quitar regla
secret-rule-reset = Restablecer
secret-rule-needs-name = Dé un nombre a la regla.
secret-rule-name-taken = Otra regla tiene este nombre.
secret-rule-needs-regex = Dé una expresión regular a la regla.
secret-rule-invalid = Expresión regular no válida.
secret-rule-matches-empty = Esta expresión coincide con un texto vacío.
choice-open-mode = { $mode ->
    [pane] En un panel dividido
    [external] Fuera de Graphene
   *[auto] Automático
}
save-as-layout = Guardar como disposición
open-layout-named = Abrir la disposición { $name }
new-tab-with-profile = Nueva pestaña: { $name }
split-right-with-profile = Dividir a la derecha: { $name }
split-down-with-profile = Dividir abajo: { $name }
default-profile-entry = { $name } (predeterminado)
layouts-and-profiles = Disposiciones y perfiles
replace-layout-title = ¿Reemplazar la disposición «{ $name }»?
replace-layout-message = Su archivo se reescribe con las pestañas de esta ventana.
config-unknown-layout = no hay ninguna disposición llamada «{ $name }»
config-unknown-layout-profile = no hay ningún perfil llamado «{ $name }»: el panel se abre sin él
config-layout-not-opened = la disposición «{ $name }» no pudo abrir ningún panel
config-invalid-layout-name = «{ $name }» no puede nombrar una disposición: sin /, \\ ni punto inicial
config-rule-expected-condition = { $path }, columna { $column }: se esperaba una condición. Se ignora la regla
config-rule-unknown-field = { $path }, columna { $column }: campo «{ $name }» desconocido: user, host, dir o command. Se ignora la regla
config-rule-expected-operator = { $path }, columna { $column }: se esperaba ==, !=, ~ o !~. Se ignora la regla
config-rule-expected-string = { $path }, columna { $column }: se esperaba una cadena entre comillas. Se ignora la regla
config-rule-unterminated-string = { $path }, columna { $column }: falta la comilla de cierre. Se ignora la regla
config-rule-expected-parenthesis = { $path }, columna { $column }: se esperaba ). Se ignora la regla
config-rule-unexpected = { $path }, columna { $column }: «{ $character }» inesperado. Se ignora la regla
config-rule-too-deep = { $path }, columna { $column }: demasiados paréntesis anidados. Se ignora la regla
config-rule-missing-key = { $path }: la regla no tiene «{ $key }» y se ignora
config-open-rule-extensions = `{ $path }`: se espera una lista no vacía de extensiones de archivo; se ignora la regla
config-open-rule-command = `{ $path }`: se espera un comando; se ignora la regla
config-open-rule-quote = `{ $path }`: unas comillas no están cerradas; se ignora la regla
config-open-rule-mode = `{ $path }`: valor «{ $value }» no válido, se espera uno de { $expected }; se ignora la regla
config-hint-pattern-missing-key = { $path }: el patrón no tiene «{ $key }» y se ignora
config-hint-pattern-name = `{ $path }`: se esperaba un nombre; se ignora el patrón
config-hint-pattern-regex = `{ $path }`: expresión regular no válida; se ignora el patrón
config-hint-pattern-empty = `{ $path }`: la expresión regular acepta un texto vacío; se ignora el patrón
config-secret-rule-missing-key = { $path }: la regla de secretos no tiene «{ $key }» y se ignora
config-secret-rule-name = `{ $path }`: se esperaba un nombre; la regla de secretos se ignora
config-secret-rule-regex = `{ $path }`: expresión regular no válida; la regla de secretos se ignora
config-secret-rule-empty = `{ $path }`: la expresión regular coincide con un texto vacío; la regla de secretos se ignora
config-secret-rule-ignore = `{ $path }`: expresión no válida; la regla de secretos se ignora
config-secret-rule-enabled = `{ $path }`: se esperaba true o false; la regla de secretos se ignora
config-unknown-provider = `ai.provider`: no hay ningún proveedor llamado «{ $name }»
config-provider-missing-key = `{ $path }`: el proveedor no tiene «{ $key }» y se ignora
config-provider-unused-key = `{ $path }`: un proveedor de tipo «{ $type }» no usa esta clave; se ignora
config-api-key-in-file = `{ $path }`: una clave de API no se escribe en este archivo y se ignora; guárdela en el llavero del sistema o indique el nombre de una variable de entorno en `api_key_env`
config-no-default-layout = no hay ninguna disposición predeterminada

layout-editor = { $label ->
    [new] Nuevo diseño
    [save-window] Guardar la ventana…
    [no-layouts] Todavía no hay ningún diseño. Crea uno o guarda la ventana abierta.
    [broken] Este archivo contiene errores: corrígelos a mano para editarlo aquí.
    [name-taken] Ya existe un diseño con este nombre
    [add-tab] Añadir pestaña
    [remove-tab] Quitar pestaña
    [move-tab-left] Mover la pestaña a la izquierda
    [move-tab-right] Mover la pestaña a la derecha
    [tab-title] Título de la pestaña
    [tab-title-example] p. ej. api
    [tab-shown] Visible al abrir el diseño
    [hint] Haz clic en un panel para editarlo, arrastra un borde para cambiar su tamaño.
    [split-right] Dividir a la derecha
    [split-down] Dividir abajo
    [remove-pane] Quitar panel
    [pane-profile] Perfil
    [default-pane-profile] Perfil predeterminado
    [pane-active] Panel activo
    [no-group] Sin grupo
    [new-group-name] Nombre de un grupo nuevo
    [group-name] Nombre del grupo
    [group-color] Color del grupo
    [group-collapsed] Contraído al abrir
   *[shell] Shell
}
confirm-delete-layout = ¿Eliminar el diseño «{ $name }»?

profile-editor = { $label ->
    [command] Comando
    [command-example] p. ej. ssh prod
    [command-unterminated] Falta cerrar una comilla
    [directory] Directorio
    [directory-example] p. ej. ~/work
    [environment] Variables de entorno
    [variable-name] Nombre
    [variable-value] Valor
    [theme] Tema
    [window-theme] Tema de la ventana
    [font-family] Fuente
    [global-font] Fuente de los ajustes
    [font-size] Tamaño de fuente
    [line-height] Interlineado
    [letter-spacing] Espaciado de caracteres
    [fallback-fonts] Fuentes de respaldo
    [global-value] Valor de los ajustes
    [custom-value] Personalizado
    [line-height-invalid] Introduce un número de 1 a 2
    [letter-spacing-invalid] Introduce un número de -2 a 10
    [global-size] Tamaño de los ajustes
    [points] Puntos
    [relative] Relativo al tamaño
    [size-invalid] Introduzca un tamaño de 6 a 72, o un cambio como +2 o -1
    [colors] Colores
    [add-color] Añadir un color
    [tab-color] Color de pestaña
    [no-tab-color] Sin color
    [tab-color-hint] Tiñe las pestañas cuyo panel activo usa este perfil. Un color dado a la pestaña tiene prioridad.
    [remove] Quitar
    [add] Añadir
    [new] Perfil nuevo
    [new-name] Nombre del perfil
    [no-profiles] Todavía no hay perfiles. Cree uno para elegir qué inician sus paneles y qué aspecto tienen.
    [rules-hint] Cambie el aspecto de un panel según lo que ejecuta. Se aplican todas las reglas que coinciden; la de más arriba gana si dos fijan el mismo valor.
    [no-rules] No hay reglas.
    [condition-example] p. ej. user == "root"
    [new-rule] Regla nueva
    [add-rule] Añadir
    [move-up] Subir
    [move-down] Bajar
   *[remove-rule] Eliminar esta regla
}
confirm-delete-profile = ¿Eliminar el perfil «{ $name }»?
profile-name-error = { $error ->
    [empty] Introduzca un nombre
    [invalid] Un nombre no puede contener / ni \ ni empezar por un punto
   *[taken] Ya existe un perfil con este nombre
}
trigger-preset-errors = Errores
trigger-preset-warnings = Advertencias
trigger-preset-build-finished = Compilación o pruebas terminadas
trigger-preset-password = Solicitud de contraseña
trigger-preset-description = { $preset ->
    [errors] Resalta en rojo las líneas de error.
    [warnings] Resalta en amarillo las líneas de advertencia.
    [build-finished] Le avisa cuando termina una compilación o una ejecución de pruebas.
   *[password] Le avisa cuando un comando pide una contraseña.
}
trigger-highlights-match = Resalta la coincidencia ({ $color ->
    [red] rojo
    [yellow] amarillo
    [green] verde
    [blue] azul
    [magenta] magenta
   *[cyan] cian
})
trigger-highlights-line = Resalta la línea ({ $color ->
    [red] rojo
    [yellow] amarillo
    [green] verde
    [blue] azul
    [magenta] magenta
   *[cyan] cian
})
trigger-notifies = Avisa
trigger-bookmarks = Marca el bloque
trigger-does-nothing = No hace nada
triggers-empty = Todavía no tienes ningún trigger propio.
triggers-guide = Cómo escribir un disparador
confirm-delete-trigger = ¿Eliminar el disparador «{ $name }»?
trigger-add = Añadir un trigger
trigger-edit = Editar
trigger-customize = Personalizar
trigger-editor-new = Nuevo trigger
trigger-editor-existing = Editar el trigger
trigger-name = Nombre
trigger-pattern = Patrón
trigger-regex = Regex
trigger-case-sensitive = Distinguir mayúsculas
trigger-invalid-regex = Expresión regular no válida
trigger-highlight = Resaltar
trigger-notify = Notificar
trigger-bookmark = Marcar el bloque
trigger-save = Guardar
trigger-preview-title = Vista previa
trigger-preview-none = No hay salida que previsualizar
trigger-highlight-mode = { $mode ->
    [match] Coincidencia
   *[line] Línea
}
trigger-color = { $color ->
    [red] Rojo
    [yellow] Amarillo
    [green] Verde
    [blue] Azul
    [magenta] Magenta
   *[cyan] Cian
}
trigger-preview-count = { $count ->
    [one] { $count } coincidencia en los bloques recientes
   *[other] { $count } coincidencias en los bloques recientes
}
trigger-preview-capped = Más de { $count } coincidencias en los bloques recientes
config-trigger-missing-key = { $path }: el disparador no tiene "{ $key }" y se ignora
config-trigger-text = `{ $path }`: se esperaba un texto no vacío; el disparador se ignora
config-trigger-boolean = `{ $path }`: se esperaba true o false; el disparador se ignora
config-trigger-regex = `{ $path }`: expresión regular no válida; el disparador se ignora
config-trigger-preset-key = `{ $path }`: un disparador integrado mantiene el suyo; la clave se ignora
config-trigger-unknown = `{ $path }`: valor "{ $value }" no válido, se esperaba uno de { $expected }; el disparador se ignora

## Assistant

toggle-assistant = Asistente
assistant-explain = Explicar con el asistente
assistant-fix = Corregir con el asistente
assistant-suggest = Proponer un comando
assistant-ask-about = Hacer una pregunta al asistente
assistant-title = Asistente
assistant-local = local
assistant-remote = remoto
assistant-checking = comprobando…
assistant-no-provider = No hay ningún proveedor configurado. Añada uno en los ajustes, en Asistente de IA.
assistant-you = Tú
assistant-default-model = Modelo predeterminado
assistant-sent = Contenido enviado
assistant-will-send = Contenido que se enviará
assistant-history = Mensajes anteriores, también se envían
assistant-send-clear = Enviar [secret { $number }] sin ocultar
assistant-secrets-hint = La detección no encuentra todos los secretos.
assistant-also-sends = El comando también envía: { $list }.
assistant-addition-email = el correo de tu cuenta
assistant-addition-directory = un directorio de trabajo
assistant-addition-system = el sistema
assistant-addition-shell = el shell
assistant-addition-model = el modelo
assistant-addition-date = la fecha
assistant-addition-codex = sus propias instrucciones (varios miles de tokens)
assistant-image-not-accepted = Este modelo no acepta imágenes. Quítalas o elige otro modelo («Acepta imágenes» en los ajustes).
assistant-image-too-many = Demasiadas imágenes: 4 como máximo por pregunta y 16 por conversación.
assistant-image-too-large = Esta imagen es demasiado grande.
assistant-image-unreadable = No se puede leer este archivo: solo se admiten imágenes PNG.
assistant-image-hint = Pega una imagen para adjuntarla
assistant-images-not-masked = Los secretos de las imágenes no se ocultan: compruébalas antes de enviar.
assistant-remove-image = Quitar esta imagen
assistant-remove-images = Quitar las imágenes
assistant-placeholder = Haz una pregunta
assistant-send = Enviar
assistant-waiting = Esperando la respuesta…
assistant-cancelled = Solicitud cancelada.
assistant-error-missing-key = No hay clave de API: guárdala en el llavero del sistema o define api_key_env.
assistant-error-missing-variable = La variable { $name } no está definida.
assistant-error-keychain-unavailable = No hay ningún llavero del sistema disponible.
assistant-error-keychain-locked = El llavero del sistema está bloqueado.
assistant-error-keychain = El llavero ha fallado: { $detail }
assistant-error-network = El servidor no respondió: { $detail }
assistant-error-redirected = El servidor redirigió la solicitud y no se sigue.
assistant-error-no-model-list = El servidor no respondió con una lista de modelos.
assistant-error-status = Error HTTP { $code }: { $detail }
assistant-error-server = El servidor informó de un error: { $detail }
assistant-error-interrupted = La respuesta se interrumpió.
assistant-error-refused = El modelo se negó a responder.
assistant-error-truncated = La respuesta se cortó al alcanzar su tamaño máximo.
assistant-error-not-found = No se encontró el comando { $name }. Indica su ruta con la clave command.
assistant-error-missing-header = El llavero no tiene ningún valor para la cabecera { $name }. Escríbelo en los ajustes del proveedor.
assistant-error-old-version = La versión { $found } del comando es demasiado antigua: se necesita la { $needed } o una posterior.
assistant-error-unrestricted = El comando no estaba limitado a responder y se detuvo.
assistant-error-unsupported = Este comando no es compatible con este sistema.
assistant-error-command = El comando falló: { $detail }
assistant-insert = Insertar
assistant-insert-hidden-character = Esta orden contiene caracteres ocultos, mostrados como <U+…>: solo se puede copiar.
assistant-insert-not-at-prompt = El shell debe estar esperando en su prompt, con la integración del shell.
assistant-insert-control-character = Esta orden contiene caracteres de control: cópiela y revísela.
assistant-insert-several-lines = Varias líneas: sin «bracketed paste», se ejecutarían.
assistant-execute = Ejecutar
assistant-execute-cannot-keep-line = Este shell no puede apartar lo escrito: abra un panel nuevo, con la integración del shell y el pegado entre corchetes.

## Assistant section of the settings

choice-ai-type = { $kind ->
   *[claude-code] Claude Code
    [codex] Codex
    [openai] API compatible con OpenAI
    [anthropic] API de Anthropic
}
choice-ai-auth = { $auth ->
   *[bearer] Authorization: Bearer
    [x-api-key] x-api-key
}
choice-ai-preview = { $preview ->
   *[auto] Antes de enviar a un proveedor remoto
    [always] Antes de cada envío
}
settings-ai-first-provider = El primero de la lista
settings-ai-last-used-provider = El último utilizado
settings-ai-providers-hint = Los modelos que el asistente puede consultar: un comando ya instalado o una API.
settings-ai-no-providers = Todavía no hay ningún proveedor.
settings-ai-new-provider = Nuevo proveedor
settings-ai-name = Nombre
settings-ai-name-hint = Letras, cifras, - y _. No se puede cambiar después.
settings-ai-name-taken = Ya hay un proveedor con este nombre.
settings-ai-type = Tipo
settings-ai-type-hint = Un comando usa su propia cuenta; una API necesita una clave, salvo si es local.
settings-ai-model = Modelo
settings-ai-model-hint = Obligatorio. Escriba un nombre o cargue la lista del servidor.
settings-ai-model-hint-claude = Vacío para el modelo predeterminado del comando, un alias como sonnet u opus, o un nombre completo como claude-sonnet-5-6.
settings-ai-model-hint-codex = Vacío para el modelo predeterminado del comando, o el nombre completo de un modelo.
settings-ai-models-load = Cargar modelos
settings-ai-models-loading = Cargando los modelos…
settings-ai-models-filter = Filtrar los modelos
settings-ai-models-empty = El servidor no lista ningún modelo.
settings-ai-models-no-match = Ningún modelo coincide.
settings-ai-address = Dirección
settings-ai-address-hint = Predeterminado: la dirección pública de la API. http solo hacia este equipo.
settings-ai-key-variable = Variable de la clave
settings-ai-key-variable-hint = Variable de entorno que contiene la clave. Si se indica, no se lee el llavero.
settings-ai-auth = Cabecera de la clave
settings-ai-auth-hint = Cómo se envía la clave. Cada formato tiene la suya habitual.
settings-ai-headers = Cabeceras HTTP
settings-ai-headers-hint = Se envían con cada petición. {"{session_id}"} representa un identificador de la conversación. El valor de una cabecera secreta se guarda en el llavero del sistema, no en el archivo, y no vuelve a mostrarse.
settings-ai-header-name = Nombre
settings-ai-header-value = Valor
settings-ai-header-add = Añadir una cabecera
settings-ai-header-remove = Quitar
settings-ai-header-secret = Secreta
settings-ai-header-stored = Guardado en el llavero
settings-ai-offered = Modelos propuestos
settings-ai-offered-hint = Aparecen en el panel, con el modelo predeterminado. Escriba sus nombres, o cargue la lista del servidor y márquelos.
settings-ai-offered-add = Añadir un modelo
settings-ai-offered-images = Acepta imágenes
settings-ai-key = Clave de API
settings-ai-key-hint = Se guarda en el llavero del sistema y no se vuelve a mostrar.
settings-ai-key-placeholder = Escriba una clave para guardarla
settings-ai-key-remove = Quitar la clave
settings-ai-key-stored = Guardado en el llavero.
settings-ai-key-removed = Quitado del llavero.
settings-ai-use-variable = Sin llavero, ponga la clave en una variable de entorno e indique su nombre arriba.
settings-ai-command = Comando
settings-ai-command-hint = Ruta del comando. Predeterminado: se busca en PATH.
settings-ai-preview = Mostrar el contenido
settings-ai-preview-hint = Una API local lo recibe directamente, salvo con «antes de cada envío».
settings-ai-save = Guardar
settings-ai-delete = Eliminar
settings-ai-delete-confirm = ¿Eliminar este proveedor y lo que el llavero guarda para él?
settings-ai-cancel = Cancelar
settings-ai-test = Probar
settings-ai-test-hint = Envía una frase fija, nada de su terminal.
settings-ai-testing = Probando…
settings-ai-test-ok = El proveedor respondió.
