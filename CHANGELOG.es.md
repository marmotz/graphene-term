# Changelog

_Este archivo se genera desde `changelog.toml`: no lo edite a mano._

## 0.10.0 - 2026-12-28

### Cambios incompatibles

- En macOS, los atajos por defecto usan `Cmd` en lugar de `Ctrl`, y las teclas `Ctrl` liberadas van al programa de la terminal. Sus propios atajos se siguen aplicando: si prefiere los de `Ctrl`, vuelva a ponerlos en `keybindings.toml`, donde se puede escribir `Cmd` en lugar de `Super`.
- En macOS, los gestos del ratón usan `Cmd` en lugar de `Ctrl` (enlaces en programas que usan el ratón, tamaño de letra con la rueda, clics de difusión y de selección de bloques), y `Opción` + arrastrar selecciona un rectángulo.

### Novedades

- Integración con tmux: con `tmux -CC`, las ventanas y los paneles de una sesión se convierten en pestañas y paneles de Graphene, incluso a través de `ssh`, con su historial, los atajos habituales y el ratón. Vuelven solos tras un fallo o una actualización, y al cerrar la ventana la sesión sigue en marcha.
- Asistente de IA opcional, desactivado por defecto, en un panel junto a la terminal (`Ctrl+Shift+A`): muestra lo que se envía, con los secretos ocultos. Puede explicar o corregir un comando desde su bloque, ejecutar o insertar los comandos que propone y leer capturas de pantalla. Los proveedores y las claves se configuran en los ajustes.
- Los bloques de comandos tienen una línea de encabezado con la hora de inicio, la duración (que avanza mientras el comando se ejecuta) y el código de salida de un comando fallido, además de botones para copiar el comando o su salida.
- Mueva una pestaña a una ventana nueva o a otra, arrastrándola fuera o desde su menú, sin detener sus programas. Abra ventanas nuevas, reabra pestañas y paneles cerrados y pase a pantalla completa con `F11` (`Ctrl+Cmd+F` en macOS), que ya no llega al programa de la terminal.
- La terminal rápida funciona en Wayland. Su atajo global también funciona desde las aplicaciones Wayland, a través del escritorio, que puede pedir que lo confirme y usar otra tecla.
- Más formas de instalar y actualizar: repositorios apt y dnf firmados, un cask de Homebrew en macOS y paquetes de Linux para ARM64. Las descargas se pueden comprobar (paquetes `.rpm` firmados, atestación de procedencia).

### Cambios

- En macOS, los atajos se muestran con los símbolos de las teclas de Mac, y los campos de texto y la línea de comandos del prompt usan las teclas de edición del sistema; sus teclas `Ctrl` ya no se interceptan.
- Los ajustes desconocidos se muestran en los ajustes con un botón para eliminarlos, y su aviso es ahora neutro.

### Seguridad

- Integración SSH reforzada: cada conexión tiene ahora su propio token, limitado a esa conexión. Vuelva a conectar las sesiones SSH abiertas antes de la actualización.
- El texto pegado ya no puede actuar sobre el shell como una pulsación de tecla: se eliminan los caracteres de control, salvo las tabulaciones y los saltos de línea. Pegar varias líneas en un programa que ejecutaría cada una al momento pide ahora una confirmación, con una vista previa.
- Los snippets, la acción Insertar de los hints y el asistente ya no pegan, insertan ni ejecutan un texto con caracteres ocultos (bidireccionales o invisibles), que podría leerse de otro modo que lo que hace. El asistente también oculta más secretos antes de enviarlos.
- Ninguna ruta de archivo ni enlace `file:` se puede pulsar en la salida de una sesión remota o de un comando ssh integrado. Un enlace con un esquema poco habitual muestra su dirección completa y pregunta antes de abrirse; una dirección sin esquema nunca se abre.
- Un programa solo puede copiar en el portapapeles desde el panel activo de la ventana con el foco, y una nota lo avisa; un ajuste permite además preguntar antes o rechazar siempre.
- Corregido un fallo por el que un solo mensaje recibido por D-Bus podía dejar a Graphene sin conexión con los servicios del escritorio Linux.

### Correcciones

- Soltar un archivo o una carpeta en la terminal inserta su ruta, entrecomillada para el shell, también en Wayland.
- Los programas pueden reconocer Graphene y su versión, también a través de SSH (XTVERSION y `TERM_PROGRAM_VERSION`).
- La última salida de un programa que termina ya no se pierde, se corrige un fallo con algunas imágenes animadas y, en macOS, **Quit** pide confirmación cuando un programa sigue en marcha.

<details>
<summary>Todos los cambios</summary>

### Cambios incompatibles

- En macOS, los atajos por defecto usan ahora `Cmd` en lugar de `Ctrl` (`Cmd+C`, `Cmd+V`, `Cmd+T`, `Cmd+W`...), y las teclas `Ctrl` liberadas van al programa de la terminal. Tus propios atajos siguen aplicándose: recupera los de `Ctrl` en `keybindings.toml` si los prefieres. Allí se puede escribir `Cmd` en lugar de `Super`. ([#694](https://github.com/marmotz/graphene-term/pull/694))
- En macOS, los gestos del ratón usan Cmd en lugar de Ctrl (enlace en un programa que usa el ratón, tamaño de fuente con la rueda, clics de difusión y de selección de bloques), y Opción + arrastrar selecciona un rectángulo. ([#694](https://github.com/marmotz/graphene-term/pull/694))

### Novedades

- Abra una sesión de tmux con `tmux -CC`: sus ventanas y paneles son pestañas y paneles de Graphene, con su historial, incluso a través de `ssh`. ([#527](https://github.com/marmotz/graphene-term/pull/527))
- Divida, cierre, mueva, redimensione, amplíe y renombre las pestañas y paneles de una sesión de tmux desde Graphene, con los atajos habituales y el ratón. Su tamaño de letra cambia en toda la sesión. ([#527](https://github.com/marmotz/graphene-term/pull/527))
- Las pestañas de una sesión de tmux vuelven solas tras un fallo, una actualización de Graphene o una ventana mantenida en segundo plano. Cerrar la ventana deja la sesión, cuyos programas siguen. ([#527](https://github.com/marmotz/graphene-term/pull/527))
- Un comando propuesto por el asistente se ejecuta con un clic; lo que había escrito en el prompt vuelve después. ([#535](https://github.com/marmotz/graphene-term/pull/535))
- Pida al asistente que explique o corrija un comando desde su bloque: menú contextual, paleta de comandos y un botón en los comandos fallidos. ([#535](https://github.com/marmotz/graphene-term/pull/535))
- Adjunte capturas de pantalla a una pregunta del asistente: péguelas o suelte archivos PNG, para los modelos que aceptan imágenes ([#535](https://github.com/marmotz/graphene-term/pull/535))
- Elija cómo recibe su clave una API del asistente de IA: Authorization: Bearer o x-api-key. ([#535](https://github.com/marmotz/graphene-term/pull/535))
- Elija el modelo del asistente de IA en su panel, entre los que liste para un proveedor. ([#535](https://github.com/marmotz/graphene-term/pull/535))
- Configure el asistente de IA en los ajustes: actívelo, añada, modifique o elimine proveedores, guarde una clave de API en el llavero del sistema y pruebe un proveedor. ([#535](https://github.com/marmotz/graphene-term/pull/535))
- Cargue en la configuración los modelos de un proveedor API del asistente y elija uno en una lista filtrable. ([#535](https://github.com/marmotz/graphene-term/pull/535))
- Marque como secreta una cabecera HTTP de un proveedor del asistente: su valor se guarda en el llavero del sistema y no en el archivo de configuración. ([#535](https://github.com/marmotz/graphene-term/pull/535))
- Asistente de IA opcional: haga preguntas a un modelo en un panel junto al terminal (Ctrl+Shift+A), con vista previa de lo que se envía y los secretos ocultos. Desactivado de forma predeterminada. ([#535](https://github.com/marmotz/graphene-term/pull/535))
- Envíe sus propias cabeceras HTTP a un proveedor API del asistente, con {session_id} como identificador de la conversación. ([#535](https://github.com/marmotz/graphene-term/pull/535))
- Las respuestas del asistente se muestran con formato, y cada comando propuesto se copia, o se inserta en el prompt sin ejecutarlo. ([#535](https://github.com/marmotz/graphene-term/pull/535))
- Cuando se eliminan caracteres de control de un pegado, un pequeño aviso en la esquina inferior derecha de los paneles lo indica; se cierra a los 5 segundos o con un clic. ([#569](https://github.com/marmotz/graphene-term/pull/569))
- Debian y Ubuntu: un repositorio apt firmado trae las nuevas versiones de Graphene Term con las actualizaciones del sistema. ([#754](https://github.com/marmotz/graphene-term/pull/754))
- Fedora y RHEL: un repositorio dnf firmado trae las nuevas versiones de Graphene Term con las actualizaciones del sistema. ([#754](https://github.com/marmotz/graphene-term/pull/754))
- Paquetes de Linux para equipos ARM64: `.deb`, `.rpm`, AppImage y `.tar.gz`, además de los de x86_64. ([#754](https://github.com/marmotz/graphene-term/pull/754))
- macOS: instala Graphene Term con Homebrew (`brew install --cask marmotz/tap/graphene-term`) y recibe las nuevas versiones con `brew upgrade`. ([#754](https://github.com/marmotz/graphene-term/pull/754))
- El paquete de AUR `graphene-term-bin` también se instala en equipos ARM64 (aarch64). ([#754](https://github.com/marmotz/graphene-term/pull/754))
- Los paquetes `.rpm` están firmados con la clave de repositorio de Graphene Term: `rpm --checksig` muestra que una descarga es auténtica. ([#754](https://github.com/marmotz/graphene-term/pull/754))
- Cada bloque de comando tiene una línea de cabecera que muestra cuánto duró el comando y el código de salida de uno fallido. La sección **Bloques** de los ajustes desactiva cada uno de ellos. ([#755](https://github.com/marmotz/graphene-term/pull/755))
- El bloque bajo el puntero ofrece botones para copiar su comando, copiar su salida y abrir su menú. La sección **Bloques** de los ajustes desactiva cada uno de ellos. ([#755](https://github.com/marmotz/graphene-term/pull/755))
- La línea de cabecera de un comando en ejecución cuenta cuánto tiempo lleva, desde 1 s. ([#755](https://github.com/marmotz/graphene-term/pull/755))
- La línea de cabecera de un bloque de comando muestra ahora cuándo empezó el comando, con la fecha si no fue hoy. La sección **Bloques** de los ajustes permite desactivarlo. ([#755](https://github.com/marmotz/graphene-term/pull/755))
- Arrastra una pestaña fuera de la ventana para moverla a una ventana nueva: sus programas siguen en marcha. ([#756](https://github.com/marmotz/graphene-term/pull/756))
- Mueve una pestaña a una ventana nueva o a otra ventana desde su menú o la paleta de comandos: sus programas siguen en marcha. ([#756](https://github.com/marmotz/graphene-term/pull/756))
- Abre una ventana nueva con `Ctrl+Shift+N` (`Cmd+N` en macOS) o desde la paleta de comandos, en la carpeta del panel activo. ([#756](https://github.com/marmotz/graphene-term/pull/756))
- Reabra las últimas pestañas y paneles cerrados con `Ctrl+Alt+U` (`Cmd+Shift+T` en macOS) o desde la paleta de comandos, con su disposición, sus directorios y su nombre, en shells nuevos. ([#756](https://github.com/marmotz/graphene-term/pull/756))
- Activa o desactiva la pantalla completa con `F11` (`Ctrl+Cmd+F` en macOS) o desde la paleta de comandos. `F11` ya no llega al programa que se ejecuta en el terminal. ([#756](https://github.com/marmotz/graphene-term/pull/756))
- El quick terminal ya funciona con Wayland, a través de XWayland: `graphene --quick-toggle` lo muestra y lo oculta sin nada que configurar. ([#757](https://github.com/marmotz/graphene-term/pull/757))
- En Wayland, el atajo global del quick terminal funciona ahora también desde las aplicaciones Wayland, a través del escritorio: puede pedirle que lo confirme y usar otra tecla. ([#757](https://github.com/marmotz/graphene-term/pull/757))

### Cambios

- La pestaña de ajustes lista los ajustes desconocidos de todos los archivos de configuración, de tema y de perfil con su archivo, y cada uno tiene un botón **Eliminar**. ([#540](https://github.com/marmotz/graphene-term/pull/540))
- Cuando los únicos problemas de configuración son ajustes desconocidos, el aviso es ahora neutro, indica que se ignoran y ofrece **Ver** para abrir los ajustes y **×** para ocultarlo. ([#540](https://github.com/marmotz/graphene-term/pull/540))
- El diálogo de integración SSH indica de qué host viene la solicitud cuando ssh se ha iniciado desde un host remoto. ([#574](https://github.com/marmotz/graphene-term/pull/574))
- En macOS, los atajos se muestran con los símbolos de las teclas Mac en la paleta de comandos, los menús, los ajustes, la ayuda de teclas y la hoja de referencia. ([#694](https://github.com/marmotz/graphene-term/pull/694))
- En macOS, los campos de texto y la línea de comandos del prompt usan las teclas de edición del sistema: `Cmd+A`, `Cmd+Left` / `Right`, `Option+Left` / `Right` por palabras, y en los campos de texto `Cmd+C`, `Cmd+X`, `Cmd+V`. Sus teclas `Ctrl` ya no se interceptan. ([#694](https://github.com/marmotz/graphene-term/pull/694))
- En X11, una pestaña arrastrada fuera de su ventana se convierte en una ventana que el escritorio mueve y acopla; suéltala sobre una barra de pestañas para moverla allí o cancelar. ([#756](https://github.com/marmotz/graphene-term/pull/756))
- En el tema graphene-night, la pestaña mostrada se distingue más de la barra de pestañas. ([#759](https://github.com/marmotz/graphene-term/pull/759))
- Las barras de título de los paneles son más finas y se distinguen ligeramente del fondo del terminal: con varios paneles, el panel activo se reconoce por su marco y un título con más contraste. Los paneles en difusión conservan su barra de color. ([#759](https://github.com/marmotz/graphene-term/pull/759))

### Seguridad

- Los caracteres de control, salvo las tabulaciones y los saltos de línea, se eliminan del texto pegado, que ya no puede actuar sobre el shell como una pulsación de tecla. ([#569](https://github.com/marmotz/graphene-term/pull/569))
- Los snippets y la acción Insertar de los hints ya no pegan un texto con caracteres ocultos (bidireccionales o invisibles), que podría leerse de otro modo que lo que hace; un aviso muestra dónde están. ([#572](https://github.com/marmotz/graphene-term/pull/572))
- El asistente ya no inserta ni ejecuta un comando con caracteres ocultos (bidireccionales o invisibles), que podría leerse de otro modo que lo que hace; los muestra por su código, como U+202E. ([#572](https://github.com/marmotz/graphene-term/pull/572))
- El asistente oculta más secretos antes de enviar: los tokens de Google, npm y Hugging Face, los valores de opciones como `--password` y de nombres como `DB_PASS`, y la contraseña que se pasa a `curl -u`. ([#572](https://github.com/marmotz/graphene-term/pull/572))
- Refuerza la integración SSH: cada conexión tiene ahora su propio token, limitado a esa conexión. Vuelva a conectar las sesiones SSH abiertas antes de la actualización. ([#574](https://github.com/marmotz/graphene-term/pull/574))
- Ninguna ruta de archivo ni enlace file: se puede pulsar en la salida de una sesión remota, ni en el bloque de un comando ssh integrado, aunque se inicie mediante un alias. ([#574](https://github.com/marmotz/graphene-term/pull/574))
- Un enlace definido por un programa con un esquema poco habitual, como `ssh:`, ahora muestra su dirección completa y pregunta antes de abrirse. Una dirección sin esquema nunca se abre. ([#576](https://github.com/marmotz/graphene-term/pull/576))
- Pegar un texto con un salto de línea en un programa que ejecutaría cada línea al momento pide ahora una confirmación, con una vista previa. **No volver a preguntar** la desactiva, y **Confirmar el pegado de varias líneas** en los ajustes la recupera. ([#576](https://github.com/marmotz/graphene-term/pull/576))
- Ahora un programa solo puede copiar texto en el portapapeles desde el panel activo de la ventana con el foco, y una nota avisa de cada copia o rechazo. **Escritura en el portapapeles por programas**, en los ajustes, permite además preguntar antes o rechazar siempre. ([#576](https://github.com/marmotz/graphene-term/pull/576))
- Corrige un fallo por el que un solo mensaje recibido por D-Bus podía dejar a Graphene sin conexión con los servicios del escritorio Linux. ([#657](https://github.com/marmotz/graphene-term/pull/657))
- Una política de seguridad explica cómo notificar una vulnerabilidad en privado en GitHub. Solo la última versión recibe correcciones de seguridad. ([#750](https://github.com/marmotz/graphene-term/pull/750))
- Los archivos de las versiones tienen una atestación de procedencia: `gh attestation verify` muestra que una descarga la ha construido el flujo de publicación del proyecto. ([#750](https://github.com/marmotz/graphene-term/pull/750))

### Correcciones

- El error que aparece cuando `links.open`, `profiles.rules`, `hints.patterns` o `trigger` no es una lista de tablas ahora dice qué escribir, por ejemplo `[[links.open]]`. ([#566](https://github.com/marmotz/graphene-term/pull/566))
- Graphene ahora responde a la consulta XTVERSION con su nombre y su versión, para que los programas ejecutados por SSH lo reconozcan. ([#567](https://github.com/marmotz/graphene-term/pull/567))
- En Linux, la ventana ahora se identifica ante el escritorio, para que el dock pueda mostrar el icono de Graphene y agrupar sus ventanas. ([#567](https://github.com/marmotz/graphene-term/pull/567))
- Los programas ya pueden leer la versión de Graphene en la variable de entorno TERM_PROGRAM_VERSION, para adaptar su comportamiento. ([#567](https://github.com/marmotz/graphene-term/pull/567))
- Al soltar un archivo o una carpeta en el terminal se inserta su ruta, entrecomillada para el shell, también en Wayland, donde el asistente recibe además las imágenes soltadas. ([#570](https://github.com/marmotz/graphene-term/pull/570))
- Una acción elegida en la paleta de comandos abierta desde la pestaña de ajustes ya no actúa sobre el terminal oculto detrás: primero se sale de los ajustes, para ver lo que ocurre. ([#571](https://github.com/marmotz/graphene-term/pull/571))
- Los atajos de pestañas y la paleta de comandos funcionan desde la pestaña de ajustes, en lugar de escribir en su campo de búsqueda. ([#571](https://github.com/marmotz/graphene-term/pull/571))
- La última salida de un programa que termina ya no se pierde. ([#573](https://github.com/marmotz/graphene-term/pull/573))
- Una ventana recuperada conserva la integración de sus sesiones SSH, y sus bloques mantienen su host, aunque ya no esté la salida más antigua. ([#574](https://github.com/marmotz/graphene-term/pull/574))
- El aviso que indica que los bloques de comandos no están disponibles en un host ya no muestra caracteres invisibles en su motivo. ([#574](https://github.com/marmotz/graphene-term/pull/574))
- En macOS, la entrada **Quit** del menú de aplicación pide ahora confirmación cuando un programa sigue en ejecución, como al cerrar la ventana, y `Cmd+Q` sigue tus atajos. ([#694](https://github.com/marmotz/graphene-term/pull/694))
- Corrige un cierre inesperado con algunas imágenes animadas. ([#750](https://github.com/marmotz/graphene-term/pull/750))
- Un comando graphene ctl enviado mientras se vuelve a conectar una ventana ya no se rechaza ([#753](https://github.com/marmotz/graphene-term/pull/753))
- Un valor desconocido de un efecto, del intervalo de actualizaciones o de la integración SSH conserva el valor anterior, y un ajuste de tipo incorrecto se señala con un mensaje claro ([#753](https://github.com/marmotz/graphene-term/pull/753))
- Los avisos de la parte superior de la ventana ahora se muestran sobre la pestaña de ajustes en lugar de dejar una franja vacía ([#753](https://github.com/marmotz/graphene-term/pull/753))
- Una pestaña arrastrada por la barra oculta ahora los títulos sobre los que pasa en lugar de mezclarse con ellos. ([#756](https://github.com/marmotz/graphene-term/pull/756))

</details>

## 0.9.0 - 2026-12-25

### Novedades

- Controle Graphene desde la línea de comandos y sus scripts con `graphene ctl`: liste, abra, divida y cierre ventanas, pestañas y paneles, escriba en ellos, lea su salida y siga los eventos. También lee, escribe y cierra en las ventanas mantenidas en segundo plano. El ajuste **Permitir el control remoto** lo desactiva.
- Vista estructurada: muestre una salida JSON, YAML, TOML, CSV o alineada en columnas como árbol o tabla, y después ordénela, fíltrela, pliéguela, cópiela o expórtela. Las salidas CSV, TSV, JSON Lines y las tablas alineadas se pueden seguir mientras el comando se ejecuta.
- El modo hints (`Ctrl+Shift+Space`) etiqueta las URL, rutas de archivos, identificadores, números y sus propios patrones en pantalla, para copiarlos, abrirlos o insertarlos con el teclado. Al hacer clic en una ruta como `src/main.rs:12:5` se abre en su línea en su editor.
- Ponga marcadores en los bloques de comandos (`Ctrl+Shift+M`), póngales nombre, enumérelos y salte entre ellos. Los bloques marcados se conservan cuando el historial está lleno.
- Disparadores: resalte texto en la salida, reciba una notificación de escritorio o marque el bloque cuando sus patrones coincidan. Créelos en los ajustes o a partir de una selección.
- Asigne acciones a secuencias de teclas como `Ctrl+A V` y use modos en los que una sola tecla redimensiona paneles, se mueve entre ellos, gestiona pestañas o desplaza, con la lista de las teclas siguientes en pantalla.
- Busque en los ajustes (`Ctrl+Shift+F`), con las coincidencias resaltadas; sus secciones están ahora ordenadas en grupos con título.

### Cambios

- Los enlaces `file:` se abren ahora como las rutas de archivos: en su editor si es un archivo de texto, o según su regla para su extensión.

### Correcciones

- Los campos de texto (paleta de comandos, cuadro de nombre, barra de búsqueda, valores de los snippets) permiten colocar el cursor, seleccionar, copiar y pegar.
- Al desplazarse más allá del principio de una salida larga se sigue con los comandos anteriores, una expresión regular que empieza por `^` encuentra todas las líneas y las exportaciones ANSI conservan los estilos de subrayado.

<details>
<summary>Todos los cambios</summary>

### Novedades

- Haga clic en una ruta de archivo de la salida, como `src/main.rs:12:5`, para abrirla en su línea en su editor, en un panel dividido para un editor de terminal. ([#507](https://github.com/marmotz/graphene-term/pull/507))
- Los ajustes tienen una nueva sección **Enlaces**: active o desactive las rutas de archivos clicables y edite las reglas que eligen cómo se abren los archivos según su extensión. ([#507](https://github.com/marmotz/graphene-term/pull/507))
- Etiqueta las URL, identificadores, números y tus propios patrones en pantalla con Ctrl+Shift+Space y copia, abre o inserta uno o varios desde el teclado. ([#508](https://github.com/marmotz/graphene-term/pull/508))
- El modo de etiquetas marca también las rutas de archivos existentes en pantalla, para copiarlas, insertarlas o abrirlas en su línea. ([#508](https://github.com/marmotz/graphene-term/pull/508))
- Sus propios patrones de hints se editan en la nueva sección Hints de los ajustes. ([#508](https://github.com/marmotz/graphene-term/pull/508))
- Marcadores en los bloques de comandos: márquelos con su icono o Ctrl+Shift+M, vaya de marcador en marcador con Ctrl+Alt+PageUp/PageDown y consérvelos cuando el historial está lleno. ([#513](https://github.com/marmotz/graphene-term/pull/513))
- Los marcadores, sus nombres y sus bloques vuelven cuando se recupera una ventana tras un fallo, un cierre que conserva sus programas o una actualización. ([#513](https://github.com/marmotz/graphene-term/pull/513))
- Lista los bloques marcados de un panel con Ctrl+Alt+B o la paleta de comandos, fíltralos y salta a uno. ([#513](https://github.com/marmotz/graphene-term/pull/513))
- Ponga nombre a un marcador: desde el menú del clic derecho o la paleta de comandos, o con doble clic en el nombre, que aparece arriba a la derecha del bloque. ([#513](https://github.com/marmotz/graphene-term/pull/513))
- En la vista estructurada, pliegue los nodos de un árbol, ordene una tabla haciendo clic en el encabezado de una columna y filtre las filas o los nodos desde la línea superior de la vista. ([#515](https://github.com/marmotz/graphene-term/pull/515))
- Haga clic derecho en la vista estructurada para copiar un valor, una fila, un subárbol, una ruta jq o toda la salida, o exportarla como JSON, YAML, TOML, CSV o Markdown, tal como se muestra o completa. ([#515](https://github.com/marmotz/graphene-term/pull/515))
- Muestra una salida JSON, YAML, TOML, CSV o alineada en columnas como árbol o tabla dentro de su bloque, con la etiqueta de su línea de comando, el menú contextual o Ctrl+Shift+J. ([#515](https://github.com/marmotz/graphene-term/pull/515))
- Muestra la vista estructurada de un comando en ejecución para CSV, TSV, JSON Lines y tablas alineadas; sigue la salida a medida que llega. ([#515](https://github.com/marmotz/graphene-term/pull/515))
- Cree un disparador a partir del texto seleccionado, con el menú del clic derecho o la paleta de comandos. ([#518](https://github.com/marmotz/graphene-term/pull/518))
- Reciba una notificación cuando la salida de un comando en ejecución coincida con un trigger, como una petición de contraseña o el fin de una compilación. ([#518](https://github.com/marmotz/graphene-term/pull/518))
- Resalte las coincidencias de sus propios patrones, o la línea entera, en la salida de los comandos. ([#518](https://github.com/marmotz/graphene-term/pull/518))
- Los disparadores pueden poner un marcador, con su nombre, en el bloque del comando cuya salida coincide. ([#518](https://github.com/marmotz/graphene-term/pull/518))
- Active o desactive los disparadores incluidos, y desactive o elimine los suyos, en la sección Disparadores de los ajustes. ([#518](https://github.com/marmotz/graphene-term/pull/518))
- Escriba sus propios disparadores en los ajustes, con una vista previa en directo de las líneas del panel activo que coinciden, o personalice uno incluido. ([#518](https://github.com/marmotz/graphene-term/pull/518))
- Asigne acciones a secuencias de teclas como Ctrl+A V y entre en modos donde teclas simples redimensionan los paneles, se mueven entre ellos, gestionan las pestañas o desplazan la vista (keybindings.toml). ([#519](https://github.com/marmotz/graphene-term/pull/519))
- Capture secuencias de teclas en los ajustes: haga clic en +, teclee las teclas y pulse Intro. Se rechaza un atajo que además iniciaría una secuencia. ([#519](https://github.com/marmotz/graphene-term/pull/519))
- Gestione los modos en la sección Teclado de los ajustes: cambie sus teclas, elija cuáles salen del modo, cree, renombre y elimine sus modos y restablezca los integrados. ([#519](https://github.com/marmotz/graphene-term/pull/519))
- Nuevas acciones para asignar a una tecla: desplazar una línea arriba o abajo y mover la pestaña a la izquierda o a la derecha. ([#519](https://github.com/marmotz/graphene-term/pull/519))
- La paleta de comandos ofrece entrar en cada modo, con el atajo asignado. ([#519](https://github.com/marmotz/graphene-term/pull/519))
- Durante una secuencia de teclas o en un modo, una insignia indica dónde está y la lista de las teclas siguientes aparece tras una breve espera. ([#519](https://github.com/marmotz/graphene-term/pull/519))
- Encuentre una acción o un modo desde la búsqueda de los ajustes: la lista de atajos solo conserva las acciones encontradas, y los modos encontrados se despliegan con sus teclas. ([#525](https://github.com/marmotz/graphene-term/pull/525))
- Encuentre sus perfiles, diseños, snippets y disparadores por su nombre desde la búsqueda de los ajustes, así como los colores del editor de temas, los disparadores integrados, los campos de un perfil o de un diseño y los textos de las demás listas. Un snippet encontrado se muestra en su ubicación, con sus carpetas abiertas. ([#525](https://github.com/marmotz/graphene-term/pull/525))
- Busque en los ajustes: el campo sobre la barra lateral conserva las secciones que contienen un nombre, un ajuste o una clave del archivo de configuración. Tiene el teclado al abrir los ajustes, y `Ctrl+Shift+F` vuelve a él. ([#525](https://github.com/marmotz/graphene-term/pull/525))
- Vea lo que una búsqueda encuentra en los ajustes: el texto se resalta en la página, que se desplaza hasta la primera coincidencia. También se buscan los títulos de los recuadros. ([#525](https://github.com/marmotz/graphene-term/pull/525))
- La barra lateral de los ajustes ordena sus secciones en grupos con título: Apariencia, Terminal, Teclado y automatización, Sesiones y Aplicación. ([#525](https://github.com/marmotz/graphene-term/pull/525))
- Controle Graphene desde la línea de comandos: `graphene ctl list` lista las ventanas, pestañas y paneles con sus identificadores, directorios y comandos en ejecución, en árbol o en JSON para sus scripts, y acota la lista con `--match`. El nuevo ajuste **Permitir el control remoto** permite desactivarlo. ([#526](https://github.com/marmotz/graphene-term/pull/526))
- Controle una ventana cerrada cuyos programas siguen en segundo plano: `graphene ctl` lee sus paneles (`get-text`), escribe en ellos (`send-text`, `send-key`) y los cierra (`close`) sin abrirla, y `graphene ctl show` la vuelve a abrir. ([#526](https://github.com/marmotz/graphene-term/pull/526))
- Controle sus ventanas desde un script: `graphene ctl` abre pestañas (`new-tab`), divide, cierra y da el foco a los paneles (`split`, `close`, `focus`), y escribe texto o teclas en ellos (`send-text`, `send-key`). Elija el destino por identificador o con `--match`; los nuevos identificadores se muestran, en JSON con `--json`. ([#526](https://github.com/marmotz/graphene-term/pull/526))
- Siga lo que ocurre en sus ventanas desde un script: `graphene ctl watch` muestra una línea, o un objeto JSON con `--json`, cuando termina un comando, cuando se abre o se cierra una ventana, una pestaña o un panel, y cuando cambia el foco. `--event` solo conserva los tipos que quiera. ([#526](https://github.com/marmotz/graphene-term/pull/526))
- Abra una ventana desde un script: `graphene ctl new-window` inicia Graphene si hace falta, ejecuta su programa en la carpeta elegida y muestra los identificadores de la ventana, la pestaña y el panel. `graphene ctl new-tab` también abre una ventana cuando no hay ninguna abierta. ([#526](https://github.com/marmotz/graphene-term/pull/526))
- Abra sus perfiles y disposiciones desde un script: `graphene ctl new-window`, `new-tab` y `split` aceptan `--profile <nombre>`, `new-window --layout <nombre>` abre una ventana con una disposición, y `open-layout <nombre>` añade sus pestañas a una ventana abierta. Se muestran los identificadores de todas las pestañas y paneles abiertos. ([#526](https://github.com/marmotz/graphene-term/pull/526))
- Lea un panel desde un script: `graphene ctl get-text` muestra su pantalla, todo su historial (`--history`) o un bloque de comando con su salida y su código de salida (`--block 1` para el último), con sus colores si añade `--ansi`, o en JSON con `--json`. ([#526](https://github.com/marmotz/graphene-term/pull/526))
- Muestre u oculte el quick terminal desde un script: `graphene ctl show --match kind:quick` lo hace aparecer, iniciándolo si es necesario, y `graphene ctl hide --match kind:quick` lo oculta, sea cual sea su estado. ([#526](https://github.com/marmotz/graphene-term/pull/526))

### Cambios

- Los enlaces `file:` a un archivo se abren ahora como las rutas de archivos: en su editor para un archivo de texto, o según su regla para su extensión. ([#507](https://github.com/marmotz/graphene-term/pull/507))
- El campo del patrón del editor de triggers ocupa todo el ancho y ajusta en varias líneas. ([#518](https://github.com/marmotz/graphene-term/pull/518))
- La barra lateral de la pestaña de ajustes es más ancha. ([#518](https://github.com/marmotz/graphene-term/pull/518))

### Correcciones

- Haga clic en el campo de la paleta de comandos, del cuadro de nombre, de la barra de búsqueda o en un valor de snippet para colocar allí el cursor. ([#514](https://github.com/marmotz/graphene-term/pull/514))
- En la paleta de comandos y en el cuadro que nombra una pestaña, un marcador o una disposición, mueva el cursor, seleccione, copie, corte y pegue para corregir el texto escrito. ([#514](https://github.com/marmotz/graphene-term/pull/514))
- En la barra de búsqueda, seleccione parte del texto, muévase por palabras, copie y corte para corregir la consulta escrita. ([#514](https://github.com/marmotz/graphene-term/pull/514))
- En los valores de un snippet, seleccione parte del texto, muévase por palabras, copie, corte y pegue. ([#514](https://github.com/marmotz/graphene-term/pull/514))
- Al llegar al principio de una salida larga, el desplazamiento sigue hacia los comandos anteriores. ([#517](https://github.com/marmotz/graphene-term/pull/517))
- La búsqueda en el historial de una expresión regular que empieza por ^ encuentra ahora todas las líneas, no solo las primeras. ([#518](https://github.com/marmotz/graphene-term/pull/518))
- La notificación de un trigger ya no la sustituye la del comando terminado. ([#518](https://github.com/marmotz/graphene-term/pull/518))
- La exportación de los bloques de comando como texto ANSI conserva los subrayados dobles, ondulados, punteados y discontinuos en lugar de convertirlos en simples. ([#526](https://github.com/marmotz/graphene-term/pull/526))
- Salir del quick terminal mientras se muestra ya no lo vuelve a deslizar en la pantalla antes de pedir la confirmación. ([#526](https://github.com/marmotz/graphene-term/pull/526))

</details>

## 0.8.0 - 2026-12-14

### Novedades

- Los bloques de comandos y el editor de entrada funcionan en las sesiones SSH, sin instalar nada en el equipo remoto.
- Los perfiles definen el comando, el directorio, las variables, los colores y la fuente de un panel, y unas reglas pueden cambiar los colores y la fuente automáticamente, por ejemplo cuando es root o en un equipo ssh concreto.
- Las disposiciones describen las pestañas, las divisiones y lo que inicia cada panel; ábralas al arrancar o desde la ventana. Los perfiles y las disposiciones se editan en los ajustes.
- Exporte bloques de comandos como Markdown, HTML en color, texto ANSI o imagen PNG, y seleccione varios bloques para copiarlos o plegarlos a la vez.

### Cambios

- El ajuste `window.startup` sustituye a `window.restore_session`; una configuración existente se actualiza al arrancar.

### Correcciones

- Los archivos de configuración que son enlaces simbólicos siguen siéndolo cuando Graphene los guarda, y se recargan cuando cambia su destino.

<details>
<summary>Todos los cambios</summary>

### Novedades

- Los bloques de comando y el editor de entrada ahora funcionan en las sesiones SSH, sin instalar nada en el host remoto. El modo y las excepciones por host se ajustan en la sección SSH de los ajustes. ([#501](https://github.com/marmotz/graphene-term/pull/501))
- Una sección Diseños de los ajustes crea, renombra y edita las disposiciones en una vista previa a escala, o guarda la ventana abierta como disposición. ([#502](https://github.com/marmotz/graphene-term/pull/502))
- Edite los perfiles y sus reglas de cambio automático en los ajustes: cree, duplique, renombre y elimine perfiles, defina su comando, directorio, variables, tema, fuente y colores, y ordene las reglas. ([#502](https://github.com/marmotz/graphene-term/pull/502))
- Disposiciones: describa pestañas, divisiones y lo que inicia cada panel en un archivo de la carpeta `layouts`, para abrirlas en pestañas nuevas o capturarlas de la ventana. ([#502](https://github.com/marmotz/graphene-term/pull/502))
- Abra una disposición al iniciar con `graphene --layout <nombre>`, o elija qué abre un inicio: una disposición predeterminada, una lista que pregunta, la última sesión o una ventana vacía. ([#502](https://github.com/marmotz/graphene-term/pull/502))
- Abra una disposición o un panel de un perfil desde el menú junto al + de la barra de pestañas, la paleta de comandos o un atajo propio. ([#502](https://github.com/marmotz/graphene-term/pull/502))
- Los perfiles pueden definir un tema y colores propios: sus paneles los toman, por ejemplo un fondo rojo para producción. ([#502](https://github.com/marmotz/graphene-term/pull/502))
- Perfiles: defina una orden, un directorio y variables de entorno en un archivo de la carpeta `profiles`, y elija en los ajustes el de los paneles nuevos. ([#502](https://github.com/marmotz/graphene-term/pull/502))
- Los perfiles pueden definir una fuente y un tamaño propios: sus paneles los usan, y el zoom de un panel se aplica encima. ([#502](https://github.com/marmotz/graphene-term/pull/502))
- Las reglas pueden cambiar solas los colores y la fuente de un panel según el usuario, el host ssh, el directorio o la orden en ejecución: por ejemplo un fondo rojo mientras es root. ([#502](https://github.com/marmotz/graphene-term/pull/502))
- Exporte los bloques de comando seleccionados, o el último, como Markdown, HTML en color, texto ANSI o imagen PNG, desde una ventana con vista previa (Ctrl+Shift+Alt+S o el menú del clic derecho). ([#504](https://github.com/marmotz/graphene-term/pull/504))
- Guarde en un archivo los bloques de comando exportados desde la ventana de exportación. ([#504](https://github.com/marmotz/graphene-term/pull/504))
- Seleccione varios bloques de comando con Shift o Ctrl + clic en sus barras de estado y cópielos o pliéguelos juntos. ([#504](https://github.com/marmotz/graphene-term/pull/504))

### Cambios

- Pueden mostrarse varios avisos a la vez, apilados en la parte superior de la ventana: un error de configuración ya no oculta el aviso de reinicio ni el de actualización. ([#499](https://github.com/marmotz/graphene-term/pull/499))
- El ajuste `window.startup` sustituye a `window.restore_session`; una configuración existente se actualiza al iniciar. ([#502](https://github.com/marmotz/graphene-term/pull/502))
- La paleta de comandos y la ventana emergente de fragmentos tienen márgenes más amplios, y los efectos visuales ya no deforman la ventana de fragmentos. ([#504](https://github.com/marmotz/graphene-term/pull/504))

### Correcciones

- Corrige algunas etiquetas de grupos de Ajustes en inglés (Reino Unido). ([#503](https://github.com/marmotz/graphene-term/pull/503))
- Los archivos de configuración que son enlaces simbólicos, por ejemplo a un repositorio de dotfiles, siguen siendo enlaces cuando Graphene los guarda, y se recargan cuando cambia su destino. ([#505](https://github.com/marmotz/graphene-term/pull/505))

</details>

## 0.7.0 - 2026-12-11

### Novedades

- Snippets: guarde sus comandos, organícelos en los ajustes e insértelos con `Ctrl+Shift+S` o la paleta de comandos, rellenando de paso sus parámetros `{{name}}`.
- Efectos visuales: el aspecto de una antigua pantalla CRT, un cursor que se desliza o se atenúa, o sus propios shaders WGSL.
- Tras una actualización, un **Registro de versiones** en el panel de ayuda enumera los cambios; vuelva a abrirlo cuando quiera o desactívelo en los ajustes.
- Reinicie Graphene sin detener sus programas, con `graphene --restart` o desde la paleta de comandos.

### Cambios

- Los ajustes se leen mejor, con iconos, recuadros y explicaciones más cortas; los atajos de teclado están ahora en la sección **Teclado**.

### Correcciones

- Tras un reinicio o al recuperar una ventana separada, el contenido de la terminal vuelve tal como estaba, incluidas las barras de progreso y lo que se redibuja en el mismo sitio.
- En el prompt, `Ctrl+A` selecciona solo su comando, copiar un comando de varias líneas en fish ya no añade espacios, y la pestaña de ajustes recuerda dónde estaba.

<details>
<summary>Todos los cambios</summary>

### Novedades

- Tras una actualización, el panel de ayuda se abre en un **Registro de versiones** que lista lo que cambió desde la última versión que ejecutó: primero las novedades, los cambios incompatibles en una franja destacada, cada grupo con su propio icono, y un enlace a todo el historial. La página también está en el menú de páginas del panel de ayuda. ([#477](https://github.com/marmotz/graphene-term/pull/477))
- Nuevo ajuste **Mostrar las novedades tras una actualización** (`updates.whats_new`, activado por defecto): desactívelo para que Graphene deje de abrir la lista de cambios al iniciar por primera vez una versión más reciente. No usa la red, incluso con la búsqueda de actualizaciones desactivada. ([#477](https://github.com/marmotz/graphene-term/pull/477))
- Vuelva a abrir en cualquier momento el registro de versiones completo: la acción **Registro de versiones** de la paleta de comandos (sin atajo por defecto), el menú de páginas del panel de ayuda o un botón bajo los ajustes de **Actualizaciones**. ([#477](https://github.com/marmotz/graphene-term/pull/477))
- Reinicie Graphene a petición sin detener sus programas: ejecute `graphene --restart` desde cualquier terminal, o la nueva acción «Restart Graphene» de la paleta de comandos. Las ventanas conectadas se vuelven a abrir con sus pestañas, paneles y programas en ejecución. ([#477](https://github.com/marmotz/graphene-term/pull/477))
- Cree y edite sus snippets en la nueva sección Snippets de la pestaña de ajustes: añada carpetas de snippets, cree carpetas, archivos y snippets, y rellene un formulario con el comando, sus parámetros y sus detalles. ([#478](https://github.com/marmotz/graphene-term/pull/478))
- Inserte comandos guardados, los snippets, desde la paleta de comandos: Ctrl+Shift+S lista los snippets del directorio actual, e Intro coloca uno en el prompt. ([#478](https://github.com/marmotz/graphene-term/pull/478))
- Los snippets con parámetros {{nombre}} abren una ventana emergente antes de insertarse: rellene cada valor (que empieza con su valor por defecto) en el propio comando y pulse Intro. ([#478](https://github.com/marmotz/graphene-term/pull/478))
- Elija los efectos de cursor y de ventana en los ajustes, en una nueva sección Efectos ([#490](https://github.com/marmotz/graphene-term/pull/490))
- Dé a la ventana el aspecto de una antigua pantalla CRT, o aplíquele su propio shader WGSL: ajuste window en la sección [effects]. ([#490](https://github.com/marmotz/graphene-term/pull/490))
- Dos efectos del cursor, desactivados por defecto (cursor en la sección [effects]): glide lo desliza hasta su nuevo sitio y fade suaviza su parpadeo. ([#490](https://github.com/marmotz/graphene-term/pull/490))
- Escriba su propio efecto de cursor como shader WGSL: indique su ruta en la sección [effects] y se recarga al guardarlo. ([#490](https://github.com/marmotz/graphene-term/pull/490))
- La paleta de comandos tiene una entrada «Insertar un snippet» que abre la lista de sus snippets. ([#498](https://github.com/marmotz/graphene-term/pull/498))

### Cambios

- En los ajustes, cada sección de la lista tiene un icono y la lista destaca sobre su propio fondo. ([#494](https://github.com/marmotz/graphene-term/pull/494))
- El efecto del cursor se elige también en la sección Cursor de los ajustes, y el efecto de ventana y su zona en la sección Ventana. ([#494](https://github.com/marmotz/graphene-term/pull/494))
- Los atajos de teclado ahora forman parte de la sección **Teclado** de los ajustes, bajo los ajustes del teclado. ([#494](https://github.com/marmotz/graphene-term/pull/494))
- Los ajustes de cada sección se agrupan en recuadros, con título en Ventana, Notificaciones y Quick terminal, y explicaciones más cortas. ([#494](https://github.com/marmotz/graphene-term/pull/494))
- La sección Snippets de la pestaña de ajustes muestra categorías en lugar de archivos: elija una ubicación, busque, ordene los snippets en categorías y subcategorías, muévalos y pliegue los campos opcionales en Opciones avanzadas. ([#496](https://github.com/marmotz/graphene-term/pull/496))
- Los parámetros de un snippet se rellenan ahora en el propio comando, en una única ventana emergente que muestra los valores en color, el parámetro activo y su ayuda. ([#498](https://github.com/marmotz/graphene-term/pull/498))
- La ventana emergente de snippets recibe los efectos visuales del terminal: el efecto de ventana la cubre y el efecto de cursor sigue su cursor de texto. ([#498](https://github.com/marmotz/graphene-term/pull/498))

### Correcciones

- Tras un reinicio (actualización, fallo) o al recuperar una ventana desacoplada, el contenido del terminal vuelve tal como estaba, incluido lo que los programas redibujan en el mismo lugar (barras de progreso, cuadros de descarga). ([#477](https://github.com/marmotz/graphene-term/pull/477))
- La pestaña de ajustes conserva su posición: al volver, se muestran la misma sección, el desplazamiento, el filtro de los atajos, los grupos desplegados y las carpetas de snippets plegadas. ([#493](https://github.com/marmotz/graphene-term/pull/493))
- Ctrl+A en el prompt ahora selecciona solo el comando escrito, sin el texto del prompt delante. ([#495](https://github.com/marmotz/graphene-term/pull/495))
- En fish, copiar un comando de varias líneas ya no incluye los espacios que fish dibuja delante de sus líneas siguientes. ([#495](https://github.com/marmotz/graphene-term/pull/495))

</details>

## 0.6.1 - 2026-12-07

### Seguridad

- Un programa que comparte su cuenta de usuario ya no puede bloquear Graphene con un mensaje JSON manipulado en el socket de multiplexación (serde_json 1.0.157, avisos RUSTSEC-2026-0649 y RUSTSEC-2026-0650).

### Correcciones

- La comprobación de actualizaciones se reanuda en el siguiente arranque después de que el reloj del sistema estuviera mal.

<details>
<summary>Todos los cambios</summary>

### Correcciones

- Tras un reloj del sistema erróneo, Graphene vuelve a buscar actualizaciones en el siguiente inicio, en lugar de quedarse en silencio hasta que pase la fecha registrada. ([#456](https://github.com/marmotz/graphene-term/pull/456))
- Seguridad: un programa que comparte la cuenta de usuario ya no puede hacer fallar Graphene con un mensaje JSON manipulado en el socket de multiplexación, que eludía el límite de anidamiento del analizador hasta desbordar la pila. El analizador JSON pasa a serde_json 1.0.157, lo que cierra los avisos RUSTSEC-2026-0649 y RUSTSEC-2026-0650. ([#458](https://github.com/marmotz/graphene-term/pull/458))

</details>

## 0.6.0 - 2026-12-06

### Novedades

- Ayuda dentro de Graphene: la guía de usuario con búsqueda (`Ctrl+Shift+F1`), una chuleta de sus atajos (`Ctrl+Shift+?`), una página de bienvenida, consejos ocasionales y la descripción de cada ajuste.
- La guía de usuario ya está disponible en español, alemán e italiano, traducida por IA y aún sin revisar.
- Los usuarios de Arch Linux pueden instalar Graphene desde el AUR (`graphene-term-bin`).

### Cambios

- Tras una actualización, un aviso propone reiniciar, y todas las ventanas y la terminal rápida vuelven en la versión nueva con sus pestañas y programas en marcha.
- El archivo de Linux de una versión se llama ahora `graphene-v<version>-x86_64-linux-gnu.tar.gz`, sin `unknown`.

### Correcciones

- En Linux, después de que una actualización sustituya el ejecutable en marcha, las ventanas nuevas y la terminal rápida vuelven a abrirse; abrir una ventana ya no se lleva las pestañas de la terminal rápida ni deja una ventana vacía.
- La pestaña de ajustes muestra el puntero correcto, y en ella funcionan los botones de los avisos y `Ctrl+Shift+Q`. Los textos de la interfaz ya no pierden las letras unidas por la fuente, como la i de «fi».

<details>
<summary>Todos los cambios</summary>

### Novedades

- Cierre el terminal rápido con `graphene --quick-quit`, o con **Quit the quick terminal** en su paleta de comandos y su menú contextual. Pide confirmación cuando aún se ejecuta un programa. ([#337](https://github.com/marmotz/graphene-term/pull/337))
- Reinicie Graphene desde la ventana cuando haya una versión más reciente instalada: un aviso lo ofrece en cada ventana y en el terminal rápido, y las pestañas vuelven en la nueva versión con sus programas aún en ejecución. ([#337](https://github.com/marmotz/graphene-term/pull/337))
- Los usuarios de Arch Linux pueden instalar Graphene desde el AUR con `paru -S graphene-term-bin` (o `yay`), y recibir las nuevas versiones con las actualizaciones del sistema. ([#450](https://github.com/marmotz/graphene-term/pull/450))
- La lista de atajos de los ajustes está agrupada por categoría (pestañas, paneles, portapapeles, bloques, desplazamiento y búsqueda, fuente, aplicación): cada grupo se pliega o se despliega desde su encabezado, que muestra su recuento, "Desplegar todo" y "Plegar todo" están junto al filtro, y un filtro despliega los grupos donde encuentra acciones. ([#452](https://github.com/marmotz/graphene-term/pull/452))
- En el primer inicio, el panel de ayuda se abre en una breve página de bienvenida con las funciones clave y sus atajos. Vuelva a abrirla con Página de bienvenida en la paleta de comandos, o desactívela con la nueva sección Ayuda de los ajustes (help.tips). ([#454](https://github.com/marmotz/graphene-term/pull/454))
- Cada ajuste de la pestaña de ajustes indica ahora qué hace y su valor por defecto, con un enlace Más información que abre el panel de ayuda en ese ajuste. ([#454](https://github.com/marmotz/graphene-term/pull/454))
- De vez en cuando, un breve consejo aparece abajo a la derecha de la ventana cuando una función se vuelve útil, por ejemplo tras su primera división, un comando largo o un desplazamiento largo hacia arriba: qué hace, sus atajos y un enlace a su ayuda. Cada consejo se muestra una sola vez; desactívelos con help.tips = false. ([#454](https://github.com/marmotz/graphene-term/pull/454))
- Pulse Ctrl+Mayús+? para abrir en el panel de ayuda una hoja de referencia de todos los atajos de teclado, con sus propios cambios, agrupados y filtrables, y un botón Editar que abre los ajustes de atajos. ([#454](https://github.com/marmotz/graphene-term/pull/454))
- Lea la guía del usuario sin salir de Graphene: Ctrl+Mayús+F1, o Ayuda en la paleta de comandos, la abre en un panel redimensionable a la derecha de la ventana, en la última página leída. ([#454](https://github.com/marmotz/graphene-term/pull/454))
- Busque en el panel de ayuda: el campo bajo sus botones encuentra un texto en todas las páginas de la guía, sin importar mayúsculas ni acentos, y abre la sección elegida con las coincidencias resaltadas. ([#454](https://github.com/marmotz/graphene-term/pull/454))
- La paleta de comandos indica ahora qué hace la acción seleccionada bajo su nombre, y F1 abre su sección de la guía del usuario en el panel de ayuda. ([#454](https://github.com/marmotz/graphene-term/pull/454))
- El panel de ayuda es más fácil de leer, con encabezados, código, tablas y enlaces más claros, y un botón en su cabecera lo alterna entre un tema claro y uno oscuro. ([#454](https://github.com/marmotz/graphene-term/pull/454))
- La guía del usuario está ahora disponible en español, alemán e italiano, en el panel de ayuda y en línea, traducida por IA y aún sin revisar. ([#454](https://github.com/marmotz/graphene-term/pull/454))

### Cambios

- Tras una actualización, cada ventana abierta y el terminal rápido vuelven en la nueva versión con sus pestañas y programas en ejecución, en cuanto uno de ellos se reinicia o se abre una ventana de la nueva versión. Ya no pierden sus paneles. ([#337](https://github.com/marmotz/graphene-term/pull/337))
- El archivo Linux de una versión se llama ahora `graphene-v<version>-x86_64-linux-gnu.tar.gz`, sin `unknown`. ([#453](https://github.com/marmotz/graphene-term/pull/453))

### Correcciones

- En Linux, un Graphene que se estaba ejecutando cuando una actualización reemplazó su ejecutable puede volver a abrir ventanas nuevas e iniciar el terminal rápido. ([#337](https://github.com/marmotz/graphene-term/pull/337))
- Abrir una ventana ya no se lleva las pestañas de un terminal rápido en ejecución, y una ventana mantenida en segundo plano que ya se había recuperado ya no abre una ventana vacía en su lugar. ([#337](https://github.com/marmotz/graphene-term/pull/337))
- Sobre la pestaña de ajustes, el puntero adopta de inmediato la forma de lo que hay debajo (flecha, mano, cursor de texto en un campo), en lugar de mantener el cursor de texto del terminal oculto detrás hasta que la ventana pierde el foco. ([#452](https://github.com/marmotz/graphene-term/pull/452))
- La pestaña de ajustes muestra el puntero en flecha sobre sus títulos y etiquetas, en lugar del cursor de texto; su texto aún se puede seleccionar. ([#452](https://github.com/marmotz/graphene-term/pull/452))
- Ctrl+Mayús+Q (Salir) funciona ahora mientras se muestra la pestaña de ajustes. ([#451](https://github.com/marmotz/graphene-term/pull/451))
- Los textos de la interfaz ya no pierden letras unidas por la fuente, como la i de "fi" en el título de una pestaña o en un menú. ([#454](https://github.com/marmotz/graphene-term/pull/454))
- Los botones del aviso funcionan mientras se muestra la pestaña de ajustes. ([#454](https://github.com/marmotz/graphene-term/pull/454))

</details>

## 0.5.1 - 2026-12-04

### Cambios

- Cuando Graphene rechaza su carpeta de ejecución, el aviso indica la carpeta y el motivo, y un aviso demasiado largo para la ventana mantiene sus botones accesibles.

### Correcciones

- Gestión de archivos más estricta: se rechaza una carpeta de sockets y scripts que sea un enlace simbólico o pertenezca a otro usuario, una demasiado abierta se cierra a los demás usuarios y los errores de imágenes de Kitty ya no describen archivos locales.
- Las notificaciones de escritorio tienen un límite de frecuencia, para que un programa en bucle ya no inunde el escritorio; el límite se cambia en los ajustes.
- Un pegado grande ya no frena las demás ventanas, y recuperar una ventana con una salida larga ya no retiene la memoria de la transferencia.

<details>
<summary>Todos los cambios</summary>

### Cambios

- Cuando Graphene rechaza su carpeta de ejecución (un enlace simbólico, algo que no es una carpeta o una carpeta de otro usuario), el aviso de las ventanas que ejecutan ellas mismas sus programas nombra la carpeta y el motivo. Un aviso demasiado largo para la ventana se corta ahora con puntos suspensivos, para que sus botones sigan accesibles. ([#323](https://github.com/marmotz/graphene-term/pull/323))

### Correcciones

- Imágenes Kitty: cuando el archivo o la memoria compartida de una imagen no se puede usar, los programas reciben siempre el mismo error, como exige el protocolo, por lo que ya no describe archivos locales. Se rechaza una ruta reemplazada por un enlace simbólico mientras se carga la imagen. ([#319](https://github.com/marmotz/graphene-term/pull/319))
- La carpeta de los sockets y de los scripts de integración del shell se rechaza ahora cuando es un enlace simbólico o pertenece a otro usuario, y una carpeta suya demasiado abierta se cierra a los demás usuarios en lugar de desactivar la integración del shell. ([#323](https://github.com/marmotz/graphene-term/pull/323))
- Una ventana que envía mucho de golpe, como un pegado grande, ya no retiene a las demás ventanas ni a sus programas. ([#324](https://github.com/marmotz/graphene-term/pull/324))
- Recuperar una ventana separada con una salida larga ya no deja a Graphene reteniendo la memoria usada para transferirla. ([#324](https://github.com/marmotz/graphene-term/pull/324))
- Límite de las notificaciones enviadas al escritorio: un programa que entra en bucle de notificaciones o de campana ya no lo inunda. Cada panel puede enviar 5 notificaciones seguidas, luego una por segundo, y la última nunca se pierde mientras el panel siga abierto y sin ver. El contador del icono de la ventana y las solicitudes de atención siguen el mismo límite. Cámbielo en la sección Notificaciones de la pestaña de ajustes, o con `burst_count` y `per_second` en `[notifications.rate_limit]`; `per_second = 0` lo desactiva. ([#325](https://github.com/marmotz/graphene-term/pull/325))
- Los fallos que no dejaban rastro se escriben ahora en el registro: un cambio de tema rechazado o un terminal que no se puede despertar como advertencias, y los secundarios (una carpeta de temas ilegible, un archivo temporal que no se puede eliminar, el servidor en segundo plano que no responde) en el nivel debug. ([#329](https://github.com/marmotz/graphene-term/pull/329))
- Cuando un programa no puede escribir en el portapapeles (OSC 52), o cuando el portapapeles no se puede leer para un pegado, Graphene escribe ahora una advertencia en su registro en lugar de fallar en silencio. ([#329](https://github.com/marmotz/graphene-term/pull/329))
- Una versión compilada desde el código fuente ya no comparte su proceso en segundo plano con una versión instalada: sus programas siguen ejecutándose al cerrar su ventana, en lugar de que el aviso diga que se detendrán. ([#330](https://github.com/marmotz/graphene-term/pull/330))

</details>

## 0.5.0 - 2026-11-28

### Novedades

- Ventanas separadas: un servidor de multiplexación permite recuperarlas más tarde.
- Teclado y entrada: el protocolo de teclado kitty, modifyOtherKeys y compatibilidad con métodos de entrada (IME).
- La interfaz está disponible en español, alemán e italiano, con variantes y formatos regionales.
- Busque en el historial de un panel, ajuste el tamaño de letra de cada panel y mantenga la ventana abierta tras un programa con `-E`.
- La terminal rápida se puede activar o desactivar y se restaura con la sesión; un botón «+» añade un atajo en los ajustes.

### Correcciones

- La navegación entre bloques puede seleccionar el bloque actual, y la terminal rápida ya no se bloquea tras cambiar su tamaño en los ajustes.

<details>
<summary>Todos los cambios</summary>

### Novedades

- **mux:** servidor de multiplexación, ventanas separadas y reconexión ([#286](https://github.com/marmotz/graphene-term/pull/286))
- **keyboard:** protocolo de teclado kitty y modifyOtherKeys ([#285](https://github.com/marmotz/graphene-term/pull/285))
- **input:** compatibilidad con métodos de entrada (IME) ([#284](https://github.com/marmotz/graphene-term/pull/284))
- **i18n:** archivos Fluent, variantes regionales y formatos, español, alemán e italiano ([#283](https://github.com/marmotz/graphene-term/pull/283))
- **quick-terminal:** añade un interruptor para activar el terminal rápido ([#282](https://github.com/marmotz/graphene-term/pull/282))
- **search:** búsqueda en el historial del panel ([#278](https://github.com/marmotz/graphene-term/pull/278))
- **settings:** botón "+" en línea para añadir un atajo ([#274](https://github.com/marmotz/graphene-term/pull/274))
- **cli:** mantiene la ventana abierta tras el programa con -E ([#272](https://github.com/marmotz/graphene-term/pull/272))
- **pane-font-size:** tamaño de fuente por panel ([#271](https://github.com/marmotz/graphene-term/pull/271))
- **quick-terminal:** restaura el terminal rápido con la sesión ([#270](https://github.com/marmotz/graphene-term/pull/270))

### Cambios

- **input:** enlaza la búsqueda en el historial desde la sección de métodos de entrada ([#287](https://github.com/marmotz/graphene-term/pull/287))
- **agents:** exigir actualizar la documentación y los README con cada cambio ([3246bcd](https://github.com/marmotz/graphene-term/commit/3246bcdad6d477e96fcfdfb16980de2c7a68abdc))

### Correcciones

- **blocks:** la navegación entre bloques selecciona el bloque actual ([#281](https://github.com/marmotz/graphene-term/pull/281))
- **quick-terminal:** deja de fallar tras un cambio de tamaño en los ajustes ([#269](https://github.com/marmotz/graphene-term/pull/269))

</details>

## 0.4.0 - 2026-11-26

### Novedades

- Restaure la sesión al arrancar e inicie la terminal rápida con la sesión.
- Los ajustes se muestran en una pestaña de la ventana, y los bloques de comandos son tarjetas translúcidas.

### Correcciones

- `--help` muestra la ayuda y los argumentos desconocidos se rechazan; la terminal rápida a toda altura queda junto a los paneles del escritorio, y su pantalla se elige en una lista.

<details>
<summary>Todos los cambios</summary>

### Novedades

- **blocks:** tarjetas de bloque translúcidas ([#253](https://github.com/marmotz/graphene-term/pull/253))
- **quick-terminal-autostart:** inicia el terminal rápido con la sesión ([#254](https://github.com/marmotz/graphene-term/pull/254))
- **session-restore:** restaura la sesión al iniciar ([#241](https://github.com/marmotz/graphene-term/pull/241))
- **settings:** muestra los ajustes en una pestaña de la ventana ([#264](https://github.com/marmotz/graphene-term/pull/264))

### Correcciones

- **cli:** muestra la ayuda con --help y rechaza los argumentos desconocidos ([#265](https://github.com/marmotz/graphene-term/pull/265))
- **quick-terminal:** mantiene el terminal rápido de altura completa junto a los paneles del escritorio ([#262](https://github.com/marmotz/graphene-term/pull/262))
- **settings:** elige la pantalla del terminal rápido en una lista ([#242](https://github.com/marmotz/graphene-term/pull/242))

</details>

## 0.3.0 - 2026-11-22

### Novedades

- Terminal rápida desplegable.
- Notificaciones de escritorio, contadores de novedades sin ver e indicador de progreso (OSC 9;4).
- Ligaduras y funciones OpenType de la fuente, y búsqueda en la lista de atajos.

<details>
<summary>Todos los cambios</summary>

### Novedades

- **quick-terminal:** terminal rápido desplegable ([#240](https://github.com/marmotz/graphene-term/pull/240))
- **progress:** indicador de progreso OSC 9;4 ([#239](https://github.com/marmotz/graphene-term/pull/239))
- **font:** ligaduras y funciones OpenType ([#238](https://github.com/marmotz/graphene-term/pull/238))
- **notifications:** notificaciones de escritorio y contadores de no vistos ([#237](https://github.com/marmotz/graphene-term/pull/237))
- **settings:** busca en la lista de atajos por nombre o por atajo ([#235](https://github.com/marmotz/graphene-term/pull/235))

</details>

## 0.2.1 - 2026-11-21

### Cambios

- Representación y arranque más rápidos.

<details>
<summary>Todos los cambios</summary>

### Cambios

- renderizado e inicio más rápidos, división de los módulos grandes ([#168](https://github.com/marmotz/graphene-term/pull/168))

</details>

## 0.2.0 - 2026-11-20

### Novedades

- Editor de temas personalizados.
- Difunda lo que escribe a varios paneles (`Ctrl+Shift+B`) y guarde sus atajos en un archivo `keybindings.toml` propio.

<details>
<summary>Todos los cambios</summary>

### Novedades

- editor de temas personalizado ([#167](https://github.com/marmotz/graphene-term/pull/167))
- difusión a los paneles (Ctrl+Mayús+B) ([#158](https://github.com/marmotz/graphene-term/pull/158))
- archivo keybindings.toml dedicado ([#157](https://github.com/marmotz/graphene-term/pull/157))

### Cambios

- documentación pública y comparación de terminales ([#151](https://github.com/marmotz/graphene-term/pull/151))

### Correcciones

- **update:** deja de avisar a las compilaciones de desarrollo de su propia versión publicada ([bb8bdaa](https://github.com/marmotz/graphene-term/commit/bb8bdaa7fb61ebc45f67923af69358876255a211))

</details>

## 0.1.3 - 2026-11-18

### Novedades

- Reorganice los paneles con el ratón.

<details>
<summary>Todos los cambios</summary>

### Novedades

- reorganizar los paneles con el ratón ([#138](https://github.com/marmotz/graphene-term/pull/138))

</details>

## 0.1.2 - 2026-11-18

### Correcciones

- Las líneas de comando abandonadas o vacías tienen su propio bloque, y los paneles del borde se redimensionan desde el separador opuesto.
- Mejor empaquetado de la aplicación y arranque del shell en macOS.

<details>
<summary>Todos los cambios</summary>

### Novedades

- chevron de plegado animado dentro de la tarjeta ([#131](https://github.com/marmotz/graphene-term/pull/131))

### Cambios

- las pruebas de inyección del shell son independientes de la plataforma ([#123](https://github.com/marmotz/graphene-term/pull/123))

### Correcciones

- las líneas de comando abandonadas y vacías tienen su propio bloque ([#132](https://github.com/marmotz/graphene-term/pull/132))
- redimensiona los paneles de borde desde el divisor opuesto ([#122](https://github.com/marmotz/graphene-term/pull/122))
- **macos:** mejora el empaquetado de la aplicación y el inicio del shell ([706d569](https://github.com/marmotz/graphene-term/commit/706d569da57474b3c09c9ffcd303d39c450c6a1e))

</details>

## 0.1.1 - 2026-11-16

### Correcciones

- Corregidos los paquetes de Linux publicados: se compilan en Ubuntu 24.04, y el paquete de Arch acepta sumas de comprobación con rutas.

<details>
<summary>Todos los cambios</summary>

### Correcciones

- **release:** compila los paquetes de Linux en ubuntu-24.04 ([#121](https://github.com/marmotz/graphene-term/pull/121))
- **arch:** acepta sumas de verificación de versión con rutas ([#120](https://github.com/marmotz/graphene-term/pull/120))

</details>

## 0.1.0 - 2026-11-15

### Novedades

- Primera versión: un emulador de terminal que usa la GPU, con pestañas, paneles divididos, paleta de comandos y menús contextuales.
- Bloques de comandos y un editor de entrada enriquecido en el prompt.
- Imágenes en línea, enlaces en los que se puede hacer clic, envío del ratón a los programas y selección con el ratón con copiar y pegar.
- Una ventana de ajustes con recarga en caliente y apariencia del sistema, un aviso de actualización y versiones para macOS.

<details>
<summary>Todos los cambios</summary>

### Novedades

- **release:** añade compilaciones para macOS y notas de versión por categorías ([1eadb44](https://github.com/marmotz/graphene-term/commit/1eadb44782498233919d775dac61af8d2f1966e9))
- añade menús contextuales para paneles y pestañas ([#111](https://github.com/marmotz/graphene-term/pull/111))
- **settings:** cierra la ventana de ajustes con Escape ([#110](https://github.com/marmotz/graphene-term/pull/110))
- **palette:** lista solo los comandos que permite el contexto actual ([#108](https://github.com/marmotz/graphene-term/pull/108))
- **settings:** añade una ventana de ajustes editable ([#106](https://github.com/marmotz/graphene-term/pull/106))
- ajustes de configuración, recarga en caliente y apariencia del sistema ([#91](https://github.com/marmotz/graphene-term/pull/91))
- imágenes en línea y enlaces clicables ([#84](https://github.com/marmotz/graphene-term/pull/84))
- pestañas, paneles divididos y paleta de comandos ([#83](https://github.com/marmotz/graphene-term/pull/83))
- editor de entrada enriquecido en el prompt ([#82](https://github.com/marmotz/graphene-term/pull/82))
- **blocks:** bloques de comandos, un terminal por bloque ([#81](https://github.com/marmotz/graphene-term/pull/81))
- informe de eventos del ratón ([#61](https://github.com/marmotz/graphene-term/pull/61))
- aviso de notificación de actualización ([#60](https://github.com/marmotz/graphene-term/pull/60))
- **selection:** borra la selección solo cuando su texto cambia de verdad ([4f78a86](https://github.com/marmotz/graphene-term/commit/4f78a8638043f0c839bd13cac6559a01733e46b9))
- **selection:** desplazamiento automático al arrastrar más allá de los bordes de la cuadrícula ([2797e76](https://github.com/marmotz/graphene-term/commit/2797e76c84b9121f81f99909db54f62f75cc3b67))
- **selection:** añade la selección con el ratón, la copia y el pegado de la selección primaria ([c8b4b83](https://github.com/marmotz/graphene-term/commit/c8b4b8397b0a2bd7d3275bdf37e1c0b76a9cdee2))
- **selection:** resalta las celdas seleccionadas en el fotograma ([56bed15](https://github.com/marmotz/graphene-term/commit/56bed1553f8df1037ae2a52c12825575af56dc5c))
- **selection:** añade ayudas de selección y la geometría de píxel a celda ([99296e1](https://github.com/marmotz/graphene-term/commit/99296e10106250b6ac5143e2d115c018b2aeae1a))
- emulador de terminal GPU inicial ([20b0585](https://github.com/marmotz/graphene-term/commit/20b0585f3ad1c4b6ca0bd9ab25827d9654a43d94))

</details>
