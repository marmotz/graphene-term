[English](../en/command-blocks.md) · [Français](../fr/command-blocks.md) · [Deutsch](../de/command-blocks.md) · [Italiano](../it/command-blocks.md)

# Bloques de comando

Con zsh, bash o fish, Graphene agrupa cada comando y su salida en un **bloque**: una
tarjeta con una barra de color que indica si el comando tuvo éxito, y que puede
seleccionar, copiar y plegar.

Los atajos de la aplicación que cita esta página son los de Linux. En macOS usan `Cmd`: consulta [Atajos de macOS](keybindings.md#atajos-de-macos).

- [Integración con el shell](#integración-con-el-shell)
- [Shells escritos en un shell integrado](#shells-escritos-en-un-shell-integrado)
- [Shells sin la integración](#shells-sin-la-integración)
- [Sesiones SSH](#sesiones-ssh)
- [Bloques](#bloques)
- [Línea de cabecera](#línea-de-cabecera)
- [Seleccionar un bloque](#seleccionar-un-bloque)
- [Copiar un comando o su salida](#copiar-un-comando-o-su-salida)
- [Plegado](#plegado)
- [Marcadores](#marcadores)
- [Desplazamiento](#desplazamiento)
- [Buscar en el historial](#buscar-en-el-historial)

## Integración con el shell

Los bloques necesitan saber dónde empieza y termina cada comando. Graphene lo obtiene de
un pequeño script de integración que carga en su shell al iniciarlo.

- **Shells compatibles**: zsh, bash y fish, leídos de la variable de entorno `SHELL`.
- **Nada que instalar**: sus dotfiles (`.zshrc`, `.bashrc`, `config.fish`...) no se
  modifican, y se cargan como de costumbre. Los temas de prompt como powerlevel10k
  siguen funcionando.
- **El shell que inicia Graphene** está integrado, y también los hosts a los que
  accede con `ssh` desde él (consulte [Sesiones SSH](#sesiones-ssh)), los
  [shells que escribe en él](#shells-escritos-en-un-shell-integrado) y los que
  [abre con `sudo`](#shells-abiertos-con-sudo),
  [`su`](#shells-abiertos-con-su) o [en un contenedor](#shells-abiertos-en-un-contenedor).
  Otro shell iniciado dentro de él (como `kubectl exec`) tiene bloques cuando envía las
  marcas estándar (consulte
  [Shells dentro de un shell integrado](#shells-dentro-de-un-shell-integrado)).
- **macOS**: el shell se inicia como shell de inicio de sesión, como en Terminal.app.
  El Bash del sistema (3.2) tiene bloques pero no el [editor de entrada](input-editor.md);
  zsh, el shell por defecto de macOS, tiene soporte completo.
- Los demás shells (nushell, xonsh...) funcionan con normalidad. Tienen bloques cuando
  envían las marcas estándar (consulte [Shells sin la integración](#shells-sin-la-integración)).

Para iniciar el shell sin la integración, defina `GRAPHENE_SHELL_INTEGRATION=0` en el
entorno de Graphene:

```bash
GRAPHENE_SHELL_INTEGRATION=0 graphene
```

## Shells escritos en un shell integrado

Escriba `bash`, `zsh` o `fish` en un shell integrado: el nuevo shell también está
integrado, sin nada que configurar. Sus comandos forman bloques completos, con su línea de
comando, estado, directorio, copia, reejecución, búsqueda en el historial y el
[editor de entrada](input-editor.md). Lo mismo ocurre en los shells que inicie desde ahí y
en un host al que acceda con `ssh`.

- **Qué se integra**: un shell que usted mismo usa, solo o con `-i`, `-l` o `--login`
  (también `-P` y `--private` para fish). Con cualquier otra cosa (un script, `-c`, otra
  opción), en una tubería o en un script, el comando se ejecuta tal como lo escribió.
- **El primer bloque** es el del comando que escribió (`bash`): termina cuando arranca el
  nuevo shell. Los bloques siguientes son los de ese shell, hasta que sale.
- **Su configuración tiene prioridad**: una función suya llamada `bash`, `zsh` o `fish` no
  se toca, y `command bash` inicia un shell normal. Un shell iniciado de otro modo (por su
  ruta, como `/bin/bash`, o con `exec`) es un shell normal.
- **Notificación**: ninguna avisa del final del shell que escribió.
- **Para desactivarlo**: desmarque **Integrar subshells** en la sección **Historial**
  de la [ventana de ajustes](configuration.md#ventana-de-ajustes), o ponga
  [`scrollback.subshell_integration`](configuration.md#scrollback) en `false`. Se aplica
  desde el comando siguiente, también en los shells ya abiertos.

Un archivo de inicio del nuevo shell que lo sustituya (`exec fish` al final de
`~/.bashrc`) lo deja sin bloques: escriba ahí `command bash`, o desactive el ajuste.

### Shells abiertos con sudo

Un shell abierto con `sudo` en un shell integrado también está integrado, sin nada que
configurar: `sudo -i` y, después, cada comando que escriba forma un bloque completo, igual
que un `bash` escrito ahí.

- **Qué se integra**: `sudo -i`, `sudo -s`, `sudo bash` (o `zsh`, `fish`), `sudo su` y
  `sudo su -`, también para otro usuario (`sudo -u usuario -i`, `sudo su - usuario`),
  cuando el shell que se abre es bash, zsh o fish. Cualquier otro uso de `sudo` (un
  comando, `-l`, `-v`, `-k`, `-e`, `-b`, otra opción, una tubería, un script) se ejecuta
  tal como lo escribió. `sudo su` necesita el `su` de
  util-linux, como `su` más abajo, y `sudo -u usuario su` no se integra.
- **Contraseña**: `sudo` la pide como siempre, una sola vez.
- **Se aplican sus reglas de sudoers**: a `sudo` se le pide ejecutar el mismo shell o `su`
  que escribió, con argumentos que inician la integración. Una regla que también fije esos
  argumentos (como `/bin/bash ""`) los rechaza: escriba ahí `command sudo`. Los registros
  de `sudo` muestran esa línea de comando más larga.
- **No queda nada**: los scripts se copian en carpetas de `/tmp`, que se eliminan cuando
  termina el shell. No se escribe nada en su carpeta personal ni en la del otro usuario.
- **Como shell de inicio de sesión**: `sudo -i` empieza en la carpeta personal del usuario
  y lee sus archivos de inicio de sesión. En bash, salga con `exit` o `Ctrl+D`: `logout` y
  `~/.bash_logout` no funcionan ahí, y se aplica el servicio PAM de `sudo` en lugar de
  `sudo-i`.
- **Su configuración tiene prioridad**: una función o un alias suyo llamado `sudo` se usa
  tal como lo escribió (`alias sudo='sudo '` conserva la integración), y `command sudo`
  abre un shell normal. El mismo ajuste lo desactiva.

### Shells abiertos con su

Un shell abierto con `su` en un shell integrado también está integrado, sin nada que
configurar: `su -` y, después, cada comando que escriba forma un bloque completo.

- **Qué se integra**: `su`, `su -` (o `su -l`, `su --login`), `su usuario` y
  `su - usuario`, cuando el shell de ese usuario es bash, zsh o fish. Todo lo demás
  (`-c`, `-s`, `-p`, otra opción, una tubería, un script) se ejecuta tal como lo escribió.
- **Solo Linux**: el `su` de util-linux, que incluyen la mayoría de las distribuciones.
  Con otro (macOS, BSD, BusyBox, shadow), `su` se ejecuta tal como lo escribió; consulte
  [shells dentro de un shell integrado](#shells-dentro-de-un-shell-integrado).
- **Contraseña**: `su` la pide como siempre, una sola vez.
- **No queda nada**: como con `sudo`, los scripts se copian en carpetas de `/tmp`, que se
  eliminan cuando termina el shell.
- **Archivos de inicio de sesión**: con `su -`, los archivos de inicio de sesión del
  usuario (como `/etc/profile` o `~/.bash_profile`) pueden leerse dos veces.
- **Su configuración tiene prioridad**: una función o un alias suyo llamado `su` se usa
  tal como lo escribió, y `command su` abre un shell normal. El mismo ajuste lo desactiva.

### Shells abiertos en un contenedor

Un shell abierto en un contenedor con `docker` o `podman` desde un shell integrado también
está integrado, sin nada que configurar: `docker exec -it mi-contenedor bash`, y cada
comando que escriba forma un bloque completo.

- **Qué se integra**: `exec -it`, `run -it` y `compose exec` (también escritos
  `container exec` y `container run`), con `docker` o `podman`, cuando nombra `bash`, `zsh`
  o `fish`, solo o por su ruta, con `-i`, `-l` o `--login` como mucho. Las opciones
  habituales (`-u`, `-w`, `-e`, `--name`, `-v`, `--rm`, `--context`, `-f`...) se conservan.
- **Qué se ejecuta tal como lo escribió**: otro comando u otro shell (`sh`), un script o
  `-c`, sin terminal (falta `-t`, `compose exec -T`), un contenedor separado (`-d`), una
  tubería, un script, una opción que Graphene no conoce, y `compose run`.
- **Imágenes con punto de entrada**: `run` solo se integra para una imagen que ya está en
  su equipo y no tiene `ENTRYPOINT`, y sin `--entrypoint` ni `--pull=always`: un punto de
  entrada recibiría los argumentos añadidos para la integración. `exec` en el contenedor en
  marcha está integrado.
- **En el contenedor**: sus bloques son los de otro equipo: muestran el nombre del
  contenedor o del servicio, y sus rutas no son pulsables.
- **Qué necesita el contenedor**: `sh`, `base64` y un `/tmp` en el que se pueda escribir,
  donde se guardan los scripts mientras el shell está en marcha. Si no, obtiene el shell
  simple.
- **Línea de comando del contenedor**: el motor ejecuta el shell que usted nombró, con
  argumentos que inician la integración. `docker ps` y `docker inspect` los muestran en un
  contenedor de `run`.
- **Su configuración tiene prioridad**: una función o un alias suyo llamado `docker` o
  `podman` se usa tal como lo escribió, igual que `sudo docker`. `command docker` abre un
  shell simple. El mismo ajuste desactiva la integración.

## Shells sin la integración

Muchos shells saben marcar dónde empieza y termina un comando con las secuencias estándar
OSC 133. En un shell que Graphene inicia sin su integración, Graphene separa los bloques
en esas marcas.

- **nushell**: nada que configurar, envía las marcas de forma predeterminada.
- **bash o zsh sin la integración**: envíe las marcas usted mismo, como se indica abajo.
- **Lo que tiene un bloque así**: la separación entre comandos, el estado y la duración,
  plegado, copia, [marcadores](#marcadores), exportación,
  [vista estructurada](#vista-estructurada), [filtrado](#filtrar-una-salida) y disparadores.
- **Lo que no tiene**: el [editor de entrada](input-editor.md), el
  [historial de bloques](#historial-de-bloques) ni la [repetición](#volver-a-ejecutar-un-comando).
  Copiar el comando toma la última línea de la cabecera del bloque.
- Solo se leen el inicio (`133;C`) y el final (`133;D`) de un comando, nunca las marcas del
  prompt, que los temas de prompt reescriben.
- En un shell con la integración, que separa sus propios bloques, las marcas que envía se
  ignoran. Se leen en los
  [shells iniciados dentro de él](#shells-dentro-de-un-shell-integrado).
- Las marcas no están autenticadas: un archivo que las contenga, mostrado en pantalla,
  también separa bloques.

Para bash 4.4 o posterior, en `~/.bashrc`:

```bash
PS0='\e]133;C\a'
PROMPT_COMMAND='printf "\033]133;D;%s\007" "$?"'
```

Para zsh, en `~/.zshrc`:

```zsh
preexec() { print -n '\e]133;C\a' }
precmd() { print -n "\e]133;D;$?\a" }
```

Para desactivarlo, desmarque **Bloques por las marcas estándar** en la sección **Historial** de la
[ventana de ajustes](configuration.md#ventana-de-ajustes), o ponga
[`scrollback.standard_marks`](configuration.md#scrollback) en `false`. Un bloque ya abierto
sigue terminando en su marca.

### Shells dentro de un shell integrado

Un shell iniciado por un comando de un shell integrado, como `kubectl exec`,
también se divide en bloques cuando envía las marcas. Esto funciona también dentro de una
[sesión SSH](#sesiones-ssh). Los
[shells que usted escribe](#shells-escritos-en-un-shell-integrado) y los
abiertos con [`sudo`](#shells-abiertos-con-sudo),
[`su`](#shells-abiertos-con-su) o [en un contenedor](#shells-abiertos-en-un-contenedor)
no necesitan nada de esto.

- **Desde su primer comando**: el bloque del comando externo (`su`) termina ahí, y
  los bloques siguientes son los del shell interno, hasta que termina el comando externo.
- **Lo que tienen los bloques internos**: lo mismo que en un
  [shell sin la integración](#shells-sin-la-integración).
- **Notificación**: la del comando externo avisa de su fin, con su estado y su duración
  total.
- **Antes de la primera separación**: con un prompt de varias líneas, sus primeras líneas
  quedan al final del bloque del comando externo, solo para el primer comando interno.
- Un comando que no mostró nada antes de la primera marca no se divide.

nushell y fish 4 envían las marcas de forma predeterminada. Un bash o un zsh necesita allí
las líneas indicadas arriba en su propio archivo de inicio, porque Graphene no lo modifica:

- después de `su`, en el `~/.bashrc` o el `~/.zshrc` del usuario al que cambie;
- en un contenedor al que se accede de otro modo, en el `~/.bashrc` del usuario de la imagen, añadidas en su
  `Dockerfile` o escritas en el prompt para una sola sesión:

  ```bash
  kubectl exec -it my-pod -- bash
  PS0='\e]133;C\a'
  PROMPT_COMMAND='printf "\033]133;D;%s\007" "$?"'
  ```


### Directorio actual

Graphene lee el directorio actual del shell que ha iniciado. Un shell ejecutado dentro
puede estar en otro lugar: indica su directorio con la secuencia estándar OSC 7,
`file://host/ruta`, que nushell envía de forma predeterminada (salvo en Windows). Ese
directorio se usa entonces en los títulos de los paneles y las pestañas, en las pestañas y
los paneles nuevos y en las rutas de los bloques.

- **Dónde se lee**: en un shell sin la integración, y en un
  [shell dentro de un shell integrado](#shells-dentro-de-un-shell-integrado), desde su
  primer corte hasta que termina.
- **Solo esta máquina**: el host debe estar vacío, ser `localhost` o el nombre de esta
  máquina, así que se ignora el directorio de un contenedor o de un host remoto.
- **Directorio en el que no puede entrar** (`/root` después de `sudo -i`): no se usa en los
  títulos ni en las pestañas nuevas, que conservan el directorio del shell que Graphene
  inició.
- Se desactiva junto con los bloques por las marcas estándar.

Para que un bash o un zsh indique su directorio, sustituya la línea que envía la marca de
fin:

```bash
PROMPT_COMMAND='printf "\033]133;D;%s\007\033]7;file://%s%s\007" "$?" "$HOSTNAME" "$PWD"'
```

```zsh
precmd() { print -n "\e]133;D;$?\a\e]7;file://$HOST$PWD\a" }
```

## Sesiones SSH

Escriba `ssh host` como siempre en un shell integrado: los comandos que ejecute en el
host forman bloques, con su estado, plegado, copia y búsqueda en el historial, y el
[editor de entrada](input-editor.md) funciona allí. No hay nada que instalar en el
host. Un `ssh` iniciado desde el host también conserva la integración.

- **En el host**: el shell de inicio de sesión debe ser zsh, bash o fish, y `base64`
  debe estar disponible. El shell se inicia como shell de inicio de sesión.
- **Etiqueta del host**: un bloque ejecutado en un host muestra `usuario@host` a la
  derecha de su [línea de cabecera](#línea-de-cabecera), o de su primera línea sin
  ella, salvo que el comando llegue hasta allí. Los títulos del
  panel y de la pestaña pasan a ser `usuario@host:directorio`, salvo que un programa
  ponga su propio título.
- **Sin bloques**: con otro shell (sh, ash, nushell...), sin `base64`, o cuando no se
  pueden escribir los scripts, un aviso en la esquina de los paneles indica **Bloques no
  disponibles en usuario@host** con el motivo, y la sesión continúa con normalidad. Un
  clic cierra el aviso.
- **Conexión cortada**: cuando la conexión se pierde en el prompt del host (`ssh` termina
  con el código 255), el bloque de ese prompt se marca como fallido y conserva el mensaje
  de `ssh`. Puede [volver a conectar](#reconectar) desde ahí.
- **`ssh` sin más**: `command ssh host` omite la integración en una conexión. Una
  función `ssh` propia tiene prioridad sobre la de Graphene. Una conexión con un comando
  remoto, sin terminal (`-T`, `-N`, `-W`, `-f`...), o configurada así en
  `~/.ssh/config` (`RemoteCommand`, `RequestTTY no`), no se modifica, igual que
  `graphene -e ssh host`.

Lo que se envía al host depende del modo, definido para todos los hosts o por host en la
[sección `[ssh]`](configuration.md#ssh) de la configuración:

| Modo | Valor | Efecto |
|---|---|---|
| En caché (por defecto) | `"cache"` | Los scripts se copian una vez en `~/.cache/graphene/shell-integration` del host y se reutilizan. Las versiones sin usar durante 30 días se eliminan. |
| Sin dejar rastro | `"ephemeral"` | Los scripts se envían en cada conexión a una carpeta temporal, eliminada al salir del shell. |
| Preguntar | `"ask"` | Se abre un diálogo en la primera conexión a un `usuario@host`. |
| Desactivado | `"off"` | Sin integración: un `ssh` sin más. |

El modo y las excepciones por host también se ajustan en la sección **SSH** de la [ventana de ajustes](configuration.md#ventana-de-ajustes).

El diálogo ofrece **Guardar en caché** (`Enter`), **Sin dejar rastro** y **Desactivar**,
y recuerda la elección en la configuración. `Escape` conecta sin integración y no
recuerda nada.

Cuando el `ssh` se ha iniciado desde un host, una línea bajo el título lo indica:
**Solicitado desde user@host**.

### Hosts en la paleta de comandos

La [paleta de comandos](tabs-and-panes.md#paleta-de-comandos) muestra los hosts de
`~/.ssh/config` como entradas **Conectar a**, en el grupo **Hosts SSH**; escriba `ssh`
para ver solo esos.

- Los nombres son los de las líneas `Host`, incluidos los de los archivos incluidos
  (`Include`). Los patrones (`*`, `?`, `!`) no se muestran. El archivo se lee cada vez
  que se abre la paleta y nunca se escribe.
- Un destino que no esté en la lista se puede escribir después de `ssh `, como
  `ssh user@servidor` o `ssh ssh://user@servidor:2222`: su entrada aparece la primera. Es
  una sola palabra, así que no se aceptan opciones.
- `Enter` o un clic abre el host en una pestaña nueva, con `Shift` en un panel a la
  derecha y con `Alt` (`Option` en macOS) en un panel debajo. El pie de la paleta
  recuerda estas teclas. En una pestaña de tmux, o cuando el panel es demasiado pequeño
  para dividirlo, se abre en su lugar una pestaña nueva.
- El panel ejecuta el shell del perfil predeterminado, sin el comando de ese perfil, y
  escribe en él `ssh host`: se aplica la integración descrita arriba, la línea queda en
  el historial del shell y el panel sigue abierto tras la desconexión.
- Las reglas del [cambio automático](profiles-and-layouts.md#cambio-automático) se aplican
  como con un `ssh` escrito: `host` coincide con el nombre de la lista y con su `HostName`,
  así que `host ~ "prod*"` puede dar a sus hosts de producción un aspecto propio.

### Reconectar

Cuando `ssh` falla o su conexión se corta (código de salida 255), el bloque recibe un botón
**Reconectar SSH** bajo su flecha de plegado. Vuelve a ejecutar la misma línea de comandos `ssh`,
tanto si la escribió como si abrió el host desde la paleta de comandos. No se reintenta nada solo.

- El botón solo está en el último bloque de este tipo, y desaparece en cuanto inicia otra conexión
  SSH.
- La misma acción está en la paleta de comandos, y puede asignarle un atajo con `ssh_reconnect`
  (consulte [Atajos](keybindings.md)).
- El comando solo se ejecuta en un indicador del shell en el que lo escribió: el local, o el host
  desde el que lanzó otro `ssh`. Como al [volver a ejecutar un comando](#volver-a-ejecutar-un-comando), lo que haya
  escrito se aparta, y un mensaje dice por qué cuando no se puede ejecutar nada.
- Un bloque demasiado bajo para el botón no lo tiene: use la paleta de comandos o su atajo.
- Un comando remoto que sale él mismo con el código 255, seguido de la salida del host, se toma por
  una conexión cortada.
- Una conexión que se hace sin la integración por sus opciones (un comando remoto, `-N`, `-T`...)
  no se propone.

## Bloques

Cada bloque es una tarjeta que contiene el prompt y el comando que escribió, y luego su
salida. La barra de su margen izquierdo muestra su estado:

| Color de la barra | Significado                          |
|-------------------|--------------------------------------|
| Amarillo          | El comando se está ejecutando        |
| Verde             | Terminó con éxito (código de salida 0) |
| Rojo              | Falló (cualquier otro código de salida) |

Mientras el puntero está en el margen izquierdo de un bloque, su barra se ensancha, también
en un bloque sin color de estado, el puntero se convierte en una mano y una ayuda emergente
indica qué hace un clic ahí (véase [Seleccionar un bloque](#seleccionar-un-bloque)).

Un comando fallido también se distingue sin los colores: su barra es discontinua. Un
interruptor bajo **Bloques fallidos**, en la sección **Bloques** de la
[ventana de ajustes](configuration.md#ventana-de-ajustes), desactiva los trazos, igual que la
[sección `[blocks]`](configuration.md#blocks) de la configuración.

Mientras el comando se ejecuta, el progreso que comunica (consulte
[Pestañas y paneles](tabs-and-panes.md#progreso)) también se dibuja en el borde
inferior de su tarjeta.

Los programas a pantalla completa (`vim`, `htop`, `less`...) funcionan como de
costumbre; su pantalla no se divide en bloques.

## Línea de cabecera

Encima del comando, cada bloque que ejecuta o ha ejecutado uno tiene una línea de
cabecera. Un prompt vacío y una línea abandonada con `Ctrl+C` no la tienen.

| Elemento         | Se muestra                                                       |
|------------------|------------------------------------------------------------------|
| Código de salida | Cuando el comando ha fallado, como `✗ 1`, a la izquierda         |
| Duración         | Cuando ha durado 1 s o más, como `42 s` o `2 min 13 s`; avanza mientras el comando se ejecuta |
| Hora de inicio   | Cuándo empezó el comando, tras la duración, como `14:32`, con la fecha si no fue hoy |

El galón de plegado, el icono y el nombre del [marcador](#marcadores) y el
[host](#sesiones-ssh) de un bloque remoto están a la derecha de esta línea. Cuando la
ventana es demasiado estrecha, primero se omite la hora de inicio, después la duración, y
queda el código de salida. Un bloque más alto que la ventana mantiene a la vista su línea
de cabecera y su comando mientras se desplaza su salida.

Mientras el puntero está sobre un bloque, también aparecen botones a la derecha de esta
línea, cada uno con su descripción emergente:

| Botón                             | Qué hace                                             |
|-----------------------------------|------------------------------------------------------|
| **Volver a ejecutar el bloque**   | [Vuelve a ejecutar el comando](#volver-a-ejecutar-un-comando) de este bloque; atenuado cuando no es posible, con el motivo en su ayuda emergente, y no aparece mientras el comando se ejecuta |
| **Copiar el comando del bloque**  | Copia el comando de este bloque                      |
| **Copiar la salida del bloque**   | Copia la salida de este bloque; no aparece mientras el comando se ejecuta, ni con un comando sin salida |
| **Menú del bloque** (`⋯`)         | Abre bajo el botón solo las acciones de este bloque; el clic derecho ofrece además las del panel |

A su derecha, una casilla [selecciona el bloque](#seleccionar-un-bloque).

Mientras un bloque está [vigilado](#volver-a-ejecutar-con-cada-cambio), su línea de cabecera
indica **Vigilando**, con un botón cuadrado a la derecha que detiene la vigilancia, visible con o
sin el puntero. La línea existe para este bloque aunque todos sus elementos estén desactivados.

Los botones de copia toman solo este bloque, sea cual sea la selección.

La hora de inicio la da el shell, así que sigue ahí cuando se recupera una ventana; en un
host remoto sigue el reloj de ese host. Sin ella (Bash anterior a 4.2), Graphene usa su
propio reloj, y un comando que sigue en ejecución en una ventana recuperada no muestra duración.

Cada elemento tiene un interruptor en la sección **Bloques** de la
[ventana de ajustes](configuration.md#ventana-de-ajustes), y en la
[sección `[blocks]`](configuration.md#blocks) de la configuración. Con todos
desactivados, la línea de cabecera desaparece, y el galón, el marcador y el host están
en la primera línea del comando.

## Comandos fallidos

Cuando uno de los errores más comunes detiene un comando, una o dos frases bajo su bloque
dicen qué ha pasado, sin el asistente y sin enviar nada a ninguna parte. Cuando un comando
ayuda a investigarlo, aparece debajo con dos botones: **Insertar** lo coloca en el prompt,
donde nada se ejecuta hasta que pulse `Intro`, y **Ejecutar** lo lanza enseguida; lo que
había escrito se aparta y vuelve en el siguiente prompt. **Ejecutar** no se ofrece cuando
el comando no cabe en el panel o contiene caracteres ocultos, ni cuando el shell no puede
apartar la línea escrita.

| Error                              | Comando sugerido                                           |
|------------------------------------|------------------------------------------------------------|
| Comando no encontrado              | Una búsqueda de paquete, con `apt`, `dnf`, `pacman`, `zypper` o `brew`, el que tenga |
| Permiso denegado                   | `chmod +x` para un script lanzado por su ruta, si no `ls -l` |
| Archivo o carpeta inexistente      | `ls -la` de la carpeta que debería contenerlo              |
| Puerto ya en uso                   | `ss` en Linux, `lsof` en macOS, para encontrar el programa que lo usa |
| Disco lleno                        | `df -h`                                                    |

La explicación solo aparece bajo el último comando fallido, y desaparece cuando se ha
ejecutado otro (una línea vacía o `Ctrl+C` la dejan). Se oculta mientras su bloque está
[plegado](#plegado) y bajo los programas a pantalla completa. Su texto no forma parte de
la salida: no se puede seleccionar, y las copias, las exportaciones y `graphene ctl` lo
omiten. Los botones solo se pueden pulsar en el prompt.

- Los errores se reconocen por el código de salida y por los mensajes del shell y del
  sistema en inglés, francés, español, alemán e italiano. Sin certeza, no se muestra nada.
- Tras un comando ejecutado en un [host remoto](#sesiones-ssh), no se ofrece búsqueda de
  paquete ni comando de puerto, al desconocerse ese sistema.
- Necesita la [integración con el shell](#integración-con-el-shell), como los propios bloques.
- `help.tips = false`, o **Consejos y explicaciones** en los ajustes, las
  desactiva (consulte [Configuración](configuration.md#help)).

## Seleccionar un bloque

| Hacer esto                                 | Con                                                               |
|--------------------------------------------|-------------------------------------------------------------------|
| Seleccionar un bloque                      | Clic en su encabezado o barra de estado                           |
| Seleccionar un rango de bloques            | `Shift` + clic en un encabezado o barra de estado                 |
| Añadir o quitar un bloque                  | `Ctrl` + clic (`Cmd` en macOS) en un encabezado o barra de estado |
| Añadir o quitar un bloque                  | Clic en su casilla; `Shift` + clic selecciona un rango            |
| Seleccionar el bloque anterior / siguiente | `Ctrl+Shift+PageUp` / `Ctrl+Shift+PageDown`                       |
| Añadir o quitar un bloque | **Seleccionar el bloque** / **Deseleccionar el bloque** en el submenú **Bloque** del menú del clic derecho |
| Seleccionar un rango de bloques | **Seleccionar hasta aquí** en el submenú **Bloque** |
| Seleccionar todos los bloques | **Seleccionar todos los bloques** en la paleta de comandos |
| Deseleccionar todo | **Deseleccionar todo** en el submenú **Bloque**, en el menú del clic derecho fuera de un bloque o en la paleta de comandos |

La línea de encabezado se puede pulsar fuera de su casilla, sus botones e iconos. Arrastrar desde ella
selecciona su texto, también con `Shift`, que amplía la selección de texto.

En la línea de encabezado del bloque bajo el puntero aparece una casilla, en su extremo
derecho, justo antes del chevrón de plegado. En cuanto hay un bloque seleccionado, todos los bloques muestran su casilla,
marcada en los seleccionados. Un clic en ella añade el bloque a la selección o lo quita, y
`Shift` + clic selecciona todos los bloques desde el último en el que se hizo clic hasta
este. Sin línea de encabezado, las casillas solo aparecen mientras hay bloques
seleccionados, al final de la primera línea de cada bloque, sobre sus tres últimas
columnas. El prompt y los programas a pantalla completa no tienen, y una ventana demasiado
estrecha para la casilla junto al código de salida la omite.

Mientras haya bloques seleccionados, una barra en la parte inferior del panel muestra
cuántos son, con tres botones. **Copiar** copia el texto de los bloques seleccionados,
**Exportar** abre la [ventana de exportación](#exportar-bloques) con ellos, y aparece atenuado
mientras ninguno tenga un comando terminado, y **Cancelar** deselecciona todo. La barra
flota sobre las últimas líneas sin moverlas, y un programa que use el ratón no recibe
ninguno de sus clics.

El bloque actual, el último del panel (el comando en ejecución o el prompt que espera
una entrada), también se puede seleccionar: `Ctrl+Shift+PageDown` va a él desde el
último bloque terminado, y lo selecciona directamente cuando no hay ningún bloque
seleccionado. En el bloque actual, `Ctrl+Shift+PageDown` no hace nada más. Mientras su
comando se ejecuta, se puede copiar su comando, pero su salida solo cuando el comando
ha terminado. En el prompt, no tiene nada que copiar.

`Shift` + clic selecciona todos los bloques desde el último en el que se hizo clic (sin
`Shift`) hasta este. `Ctrl` + clic (`Cmd` en macOS) añade un bloque a la selección, o lo quita. Un clic
simple vuelve a un solo bloque, igual que un atajo de navegación, que parte del último
bloque en el que se hizo clic.

El menú del clic derecho de un bloque, y el menú del botón de su línea de cabecera,
ofrecen lo mismo sin el teclado. Ambos empiezan por **Copiar el comando del bloque** y
**Copiar la salida del bloque** y **Copiar el bloque** (el comando y después su salida), en un bloque terminado, y agrupan el resto en submenús:
**Bloque** (volver a ejecutar, copiar, exportar, plegar, vista estructurada, filtro,
marcador y selección), **Datos** (las copias de una [vista
estructurada](#vista-estructurada)) y **Asistente**. **Seleccionar el bloque** lo añade a
la selección. **Seleccionar hasta aquí** selecciona desde el último bloque pulsado o
seleccionado desde el menú, y aparece atenuado mientras no haya ninguno. **Seleccionar
todos los bloques** toma los bloques terminados y el comando en ejecución. Estas dos
acciones no tienen atajo: puede asignarles uno como `select_all_blocks` y
`clear_block_selection` (véase [Atajos de teclado](keybindings.md)).

Los atajos de copia y plegado actúan sobre los bloques seleccionados. Sin bloque
seleccionado, actúan sobre el último bloque terminado. Con varios bloques, los textos
copiados se colocan uno tras otro, del más antiguo al más reciente, y el plegado los
pliega todos, o los despliega todos cuando no queda ninguno por plegar. Un clic derecho
en un bloque seleccionado aplica el menú a toda la selección; en otro bloque, solo a ese
bloque.

## Copiar un comando o su salida

| Copiar                                 | Con                                                 |
|----------------------------------------|-----------------------------------------------------|
| El comando del bloque                  | `Ctrl+Shift+Alt+C`, o **Copiar el comando del bloque** en el menú del clic derecho |
| La salida del bloque                   | `Ctrl+Shift+Alt+O`, o **Copiar la salida del bloque** en el menú del clic derecho |
| El comando y su salida                 | **Copiar el bloque** en el menú del clic derecho                                  |

Los [botones de la línea de cabecera](#línea-de-cabecera) también los copian, con el ratón.

El texto va al portapapeles, limpiado como cualquier copia (consulte
[Selección y portapapeles](selection-and-clipboard.md#qué-se-copia)).

Se puede preguntar al asistente por un bloque: vea [Desde un bloque](assistant.md#desde-un-bloque).

## Volver a ejecutar un comando

**Volver a ejecutar el bloque**, en el submenú **Bloque** del menú del clic derecho, la paleta de comandos o los
[botones de la línea de cabecera](#línea-de-cabecera), vuelve a ejecutar el comando de un bloque en el
indicador. No tiene atajo: puede asignar uno a `rerun_block` (consulte [Atajos](keybindings.md)).
Actúa sobre un solo bloque: con varios seleccionados, el más reciente; sin selección, el último bloque
terminado.

Lo que haya escrito en el indicador se aparta y vuelve en el siguiente, y el comando entra en el
historial del shell como si lo hubiera escrito.

No está disponible, y el menú y el botón dicen por qué, cuando:

- el shell no está esperando en su indicador, o no tiene una integración capaz de apartar lo escrito;
- el bloque no tiene comando: un indicador vacío o una línea abandonada con `Ctrl+C`;
- el indicador está en otro [host](#sesiones-ssh) distinto de aquel en el que se ejecutó el comando;
- el comando contiene caracteres ocultos o de control, o varias líneas que el shell ejecutaría una a
  una.

La paleta de comandos solo lo muestra cuando puede ejecutarse.

### En el directorio del bloque

Cuando el indicador ya no está en el directorio en el que se ejecutó el comando, un cuadro de diálogo
pregunta dónde ejecutarlo:

- **Directorio original** (`Enter`) lo ejecuta allí. No aparece ningún `cd`, ni en el terminal ni en
  el historial del shell, y el shell vuelve al directorio actual en el siguiente indicador, con su
  directorio anterior (`cd -`) y el código de salida del comando. Un `cd` hecho por el propio comando
  queda por tanto anulado.
- **Ejecutar aquí** lo ejecuta en el directorio actual.
- **Cancelar** (`Escape`) no ejecuta nada.

Si no se puede entrar en el directorio, por ejemplo porque se ha eliminado, no se ejecuta nada y un
mensaje lo indica.

Un shell iniciado antes de esta versión de Graphene, o con el pegado delimitado desactivado, no puede
ir a otro directorio para un solo comando: el cuadro solo ofrece entonces **Ejecutar aquí**. Con bash,
el indicador no se vuelve a dibujar tras el cambio de directorio, así que sigue mostrando el
directorio actual delante del comando; el bloque guarda el correcto. zsh no ejecuta sus hooks de
cambio de directorio (`chpwd`, y `direnv` con ellos) en este cambio.

## Volver a ejecutar con cada cambio

**Volver a ejecutar el bloque con cada cambio**, en el submenú **Bloque** del menú del clic derecho o la paleta de
comandos, vuelve a ejecutar el comando de un bloque cada vez que cambia un archivo, para mantener al
día el resultado de unas pruebas o de una compilación. No tiene atajo: puede asignar uno a
`watch_block`, y a `stop_watch` para detenerlo.

Un cuadro pide:

- el **directorio vigilado**, aquel en el que se ejecutó el comando salvo que escriba otro. Una ruta
  relativa parte de él, y `~` es su carpeta personal;
- lo que hay que **ignorar además**: patrones escritos como en un `.gitignore`, uno por línea, como
  `*.md` y luego `dist/`.

`Tab` pasa de un campo a otro y `Escape` cancela. `Enter` empieza desde el campo del directorio; en
los patrones añade una línea, y `Ctrl+Enter` (`Cmd+Enter` en macOS) empieza. El comando se ejecuta enseguida y
después con cada cambio, cuando los archivos llevan quietos una quinta parte de segundo. Los cambios
hechos mientras se ejecuta dan una sola ejecución más después. Cada ejecución tiene lugar en el
directorio del bloque, como con [**Directorio original**](#en-el-directorio-del-bloque), y es un
comando como cualquier otro: entra en el historial del shell.

Debajo del bloque de partida, que se conserva, las ejecuciones tienen un solo bloque: cada una
sustituye al bloque de la anterior en cuanto empieza, y sigue plegada si aquel lo estaba. Una
ejecución con un [marcador](#marcadores) se conserva. Las ejecuciones sustituidas no vuelven cuando
la ventana se separa y después se restaura, pero el [historial de bloques](#historial-de-bloques)
registra cada una de ellas cuando está activado.

Los archivos que excluyen los `.gitignore` se ignoran, igual que todo lo que hay en `.git`.

Un comando que escribe en un archivo vigilado, como un formateador o una compilación cuya salida no
se ignora, se ejecuta una y otra vez. Detenga la vigilancia y vuelva a empezarla con ese archivo en
**Ignorar además**.

La indicación **Vigilando** está en el bloque de la última ejecución. La vigilancia se detiene:

- con su botón, **Detener la vigilancia** al principio del menú del clic derecho, se pulse donde se pulse en el panel, o en la paleta de comandos;
- en cuanto escribe, pega, suelta un archivo o envía teclas en el panel;
- cuando se borra la pantalla (`clear`, `Ctrl+L`, o un comando vigilado que la borra él mismo);
- cuando el shell cambia de host, con `ssh` o al volver;
- cuando se cierra el panel, o se separa o restaura la ventana;
- cuando se elimina el directorio vigilado, o ya no se pueden vigilar los archivos; en Linux, un
  árbol grande puede alcanzar el límite del sistema de archivos vigilados
  (`fs.inotify.max_user_watches`).

Solo se pueden vigilar bloques locales, desde un indicador local. Una ejecución espera a que el shell
esté en su indicador.

La notificación de un comando largo (consulte [Notificaciones](configuration.md#notifications)) solo se envía, en
una ejecución vigilada, cuando pasa de un éxito a un fallo, o al revés.

## Exportar bloques

`Ctrl+Shift+Alt+S`, o **Exportar bloque…** en el submenú **Bloque** del menú del clic derecho (**Exportar N bloques…** con varios seleccionados), abre una ventana
que copia o guarda los bloques seleccionados, o el último terminado, en el orden del
terminal.
Cada bloque contiene su comando tras un `$` (nunca el prompt), toda su salida, nada más, salvo
lo que [oculta](#ocultar-secretos).
Un comando en ejecución no se exporta.
En una imagen, la barra de cada bloque conserva el color de su estado.

| Formato                                | Lo que va al portapapeles                           |
|----------------------------------------|-----------------------------------------------------|
| **Markdown**                           | El texto en bloques de código                       |
| **HTML**                               | Texto enriquecido con los colores del tema; un editor de texto recibe el texto plano |
| **Texto ANSI**                         | El texto con sus secuencias de color                |
| **Imagen PNG**                         | Una imagen de los bloques con los colores del tema  |

La ventana muestra una vista previa del formato elegido, y se abre con el último formato
copiado o guardado, Markdown la primera vez. **Copiar** la cierra. **Guardar…** pide un
archivo en el cuadro de diálogo del sistema, con el nombre propuesto `graphene-export.md`,
`.html`, `.ansi` o `.png`, escribe en él el formato mostrado y cierra la ventana; un
archivo que no se puede escribir se señala en la ventana. `Escape` o **Cerrar** deja el
portapapeles y sus archivos como estaban. Una imagen demasiado grande para la tarjeta
gráfica no se dibuja: exporte menos bloques o elija un formato de texto.

### Ocultar secretos

**Ocultar secretos**, marcada la primera vez, sustituye los tokens, las claves y las contraseñas
de los comandos y de su salida por `[secret 1]`, `[secret 2]`…, con el mismo número para el mismo
valor. Se aplica a la vista previa y a todos los formatos, la imagen incluida, y la ventana
recuerda su elección como el formato. El contenido de las imágenes mostradas en una salida no se
oculta. Las [reglas](configuration.md#secrets) que reconocen los secretos se pueden modificar y completar.

**Ocultar mi identidad**, desmarcada la primera vez y recordada del mismo modo, sustituye su
nombre de usuario por `[user]`, el nombre de la máquina por `[host]` y su carpeta personal por
`~`. En los bloques de un host remoto, también se ocultan su usuario, su máquina y su carpeta
personal; un bloque exportado desde el [historial](#historial-de-bloques) no tiene carpeta
personal remota, que no se registra. Los nombres se buscan como palabras completas, con las
mismas mayúsculas; `root` y los nombres de menos de tres caracteres se dejan tal cual.

La vista previa de los formatos de texto subraya lo que está oculto, y puede corregirlo:

| Para                                             | Haga esto                                         |
|--------------------------------------------------|---------------------------------------------------|
| Leer el valor original                           | Pase el puntero sobre una parte subrayada         |
| Mostrar el valor, entonces subrayado con guiones | Haga clic en ella                                 |
| Ocultarlo de nuevo                               | Haga clic en el valor subrayado con guiones       |
| Ocultar un pasaje                                | Selecciónelo y pulse **Ocultar selección**        |

Una corrección se aplica a todas las apariciones del valor, en todos los formatos, y solo a la
exportación en curso: la siguiente parte de nuevo de las dos casillas. La imagen no admite
correcciones: hágalas desde un formato de texto y elija después **Imagen PNG**.

La detección no lo encuentra todo: revise la vista previa antes de compartir. Copiar un comando o
su salida fuera de esta ventana no oculta nada.

## Comparar bloques

Para ver qué ha cambiado entre dos ejecuciones, por ejemplo dos ejecuciones de pruebas o dos
planes, seleccione los dos bloques (`Ctrl` + clic en sus líneas de cabecera, `Cmd` en macOS)
y elija **Comparar las salidas** en el submenú **Bloque** del menú del clic derecho, o en la
paleta de comandos. Solo dos comandos terminados del mismo panel se
pueden seleccionar juntos.

Un solo bloque terminado se compara de otras dos formas, desde los mismos sitios:

- **Comparar con la ejecución anterior** lo compara con la última ejecución anterior, en el
  mismo panel, del mismo comando, en la misma carpeta y en el mismo host. Cuando el panel no
  tiene ninguna, se busca en el [historial de bloques](#historial-de-bloques), si está
  activado, y un mensaje indica que tampoco hay ninguna allí. Sin el historial, aparece
  atenuada en el menú cuando el panel no tiene ejecución anterior; con un atajo, un mensaje
  lo indica.
- **Marcar para comparar** en un bloque y luego **Comparar con el bloque marcado** en otro
  compara los dos, incluso desde otro panel o pestaña de la ventana. Una ventana conserva una
  sola marca: marcar otro bloque la sustituye, y desaparece con su bloque (panel cerrado,
  bloque fuera del historial de desplazamiento o borrado desde la ventana del historial).

Las ejecuciones de sesiones pasadas también se marcan y comparan desde la
[ventana del historial](#ventana-del-historial).

Desde la paleta de comandos o un atajo, estas acciones actúan sobre el bloque seleccionado o,
si no, sobre el último terminado. Ninguna de ellas tiene atajo por defecto: asigne uno a
`compare_blocks`, `compare_previous`, `mark_for_compare` y `compare_with_marked` (consulte
[Atajos de teclado](keybindings.md)).

La comparación se abre en una pestaña propia, llamada `Diff:` y el comando del bloque más
reciente. El bloque más antiguo está a la izquierda de la cabecera y el más reciente a la
derecha, cada uno con su comando, carpeta, host, hora de inicio, código de salida y duración.
Debajo, una barra muestra las líneas añadidas (`+`) y quitadas (`−`) y contiene los botones,
y después viene la diferencia de las dos salidas:

- Una línea quitada empieza por `-` y una añadida por `+`; en una línea modificada, los
  caracteres cambiados se resaltan.
- Los tramos idénticos se pliegan, salvo tres líneas alrededor de cada diferencia: haga clic
  en «n líneas idénticas» para desplegar uno.
- Solo se comparan las salidas, sin sus colores ni sus espacios finales. Las líneas no se
  parten: desplácese hacia los lados, o use las flechas, `PageUp`, `PageDown`, `Home` y
  `End`.

La barra también ofrece:

| Botón | Qué hace |
|-----------------------------|-----------------------------------------------------------------|
| **Anterior** / **Siguiente** | Va a la diferencia anterior o siguiente, marcada a su izquierda, como `p` y `n`. El contador de al lado indica en cuál está |
| **Unificada** / **En paralelo** | Pone las líneas quitadas encima de las añadidas en una columna, o la salida anterior a la izquierda y la reciente a la derecha, desplazándose juntas hacia los lados. La elección se recuerda |
| **Intercambiar lados** | Pone cada salida en el lugar de la otra: lo añadido aparece como quitado |
| **Ignorar fechas, duraciones, identificadores** | Deja fuera de la comparación lo que cambia de una ejecución a otra. Desactivado al principio; la elección se recuerda |
| **Copiar el diff** | Copia toda la comparación como diff unificado, del lado izquierdo al derecho, cada uno designado por su orden y su hora de inicio. No hay nada que copiar cuando las salidas son idénticas |

Con **Ignorar fechas, duraciones, identificadores** marcado, las líneas se comparan sin:

- las fechas (`2027-01-31`, `31/01/2027`, formato syslog `Jan  3 08:09:10`) y las horas, con
  su fracción y su zona horaria;
- las duraciones, como `450ms`, `1.23s`, `2m 3s` o `4.5 seconds`;
- los identificadores: UUID, direcciones `0x…`, hashes de al menos siete caracteres
  hexadecimales que mezclan cifras y letras, e identificadores de proceso (`pid=123`, o tres
  cifras o más entre corchetes, como `sshd[1234]`).

Las líneas que solo difieren en esto se muestran como idénticas (la vista unificada muestra el
texto del lado reciente), y en una línea modificada no se resaltan. La detección está
integrada: no tiene ajustes, y un valor que no reconoce sigue siendo una diferencia.

El diff copiado contiene las líneas tal como se escribieron, con tres líneas idénticas
alrededor de cada diferencia, estén plegadas en pantalla o no. Con el ruido ignorado, solo
contiene las diferencias mostradas, así que `patch` no puede aplicarlo.

El [historial](#historial-de-bloques) oculta los secretos que reconoce antes de
escribirlos. Cuando un lado viene de él, se ocultan también en el otro, para que no cuenten
como diferencias, y la pestaña lo indica.

Comparar de nuevo los mismos dos bloques muestra su pestaña. Una comparación conserva una
copia de ambos bloques, así que cerrar su panel no la cambia. Ciérrela como cualquier
pestaña, con su `×`, un clic central o el atajo de cerrar pestaña; no se vuelve a abrir con
la ventana.

## Plegado

Un bloque plegado oculta su salida tras una sola línea "n líneas ocultas".

| Hacer esto                             | Con                                                 |
|----------------------------------------|-----------------------------------------------------|
| Plegar / desplegar un bloque           | Clic en el chevron de arriba a la derecha de su tarjeta, `Ctrl+Shift+Z`, o **Plegar el bloque** / **Desplegar el bloque** en el submenú **Bloque** |
| Desplegar un bloque plegado            | Clic en su línea "n líneas ocultas"                 |
| Plegar todos los bloques terminados, o desplegarlos todos | `Ctrl+Shift+Alt+Z`               |

Una salida más alta que la ventana se pliega automáticamente cuando su comando termina.
Despliéguela para leerla.

## Marcadores

Ponga un marcador a un bloque para encontrarlo en un historial largo y conservarlo cuando el historial está lleno.

| Para                                   | Con                                                 |
|----------------------------------------|-----------------------------------------------------|
| Marcar un bloque o quitar su marcador  | Clic en el icono de cinta a la izquierda del chevron, `Ctrl+Shift+M`, o **Marcar el bloque** / **Quitar el marcador** en el submenú **Bloque** |
| Seleccionar el bloque marcado anterior / siguiente | `Ctrl+Alt+PageUp` / `Ctrl+Alt+PageDown` |
| Listar los bloques marcados                        | `Ctrl+Alt+B`                            |
| Nombrar un marcador | **Nombrar el marcador** en el submenú **Bloque** o la paleta de comandos, o doble clic en el nombre |

La lista muestra los bloques marcados del panel, el más reciente primero: el nombre,
o el comando, con su estado. Escribe para filtrar por el nombre o el comando y pulsa
`Enter` para ir al bloque.

El icono aparece en la tarjeta bajo el puntero y permanece, relleno, en un bloque marcado. Sin bloque seleccionado, `Ctrl+Shift+M` actúa sobre el último bloque terminado. El comando en curso se marca con su icono o una vez seleccionado; su marcador permanece cuando termina. Un prompt vacío no tiene nada que marcar.

Sin bloque seleccionado, `Ctrl+Alt+PageUp` selecciona el bloque marcado más reciente. En el último bloque marcado en una dirección, el atajo no hace nada.

Los bloques marcados no cuentan en el historial: tienen su propio límite, igual a [`scrollback.lines`](configuration.md#scrollback), así que una salida grande no puede expulsarlos. Pasado ese límite, se descarta el bloque marcado más antiguo. Quitar un marcador no descarta nada en el momento. Los marcadores, sus nombres y sus bloques vuelven cuando se recupera una ventana (véase [Pestañas y paneles](tabs-and-panes.md)) y desaparecen con su panel. Un marcador puesto menos de un segundo antes de un fallo puede perderse, al igual que los bloques marcados más antiguos de un panel a partir de 32 MiB de salida (sobre todo imágenes) y una imagen enviada primero en un bloque eliminado.

Un marcador puede llevar un nombre, opcional: marcar nunca lo pide. El nombre se escribe en un cuadro como el de renombrar una pestaña y aparece arriba a la derecha de la tarjeta, junto al icono, también en un bloque plegado; se corta con `…` si falta sitio. Nombrar un bloque sin marcar lo marca. Un nombre vacío deja el marcador sin nombre, y quitar el marcador lo borra.

Un [disparador](triggers.md#marcadores) también puede marcar un bloque cuando la salida de su comando coincide con un patrón.

## Vista estructurada

Cuando la salida de un comando es JSON, JSON Lines, YAML, TOML, CSV, TSV o una
tabla alineada en columnas (`ps`, `docker ps`, `kubectl get`), su línea de comando muestra
una etiqueta con el formato. La vista sustituye la salida dentro del bloque y sigue los
colores del tema: un árbol para los documentos, con el primer nivel desplegado, una tabla
para las filas. El plegado, el desplazamiento, la selección y la búsqueda funcionan como
en el texto.

| Para | Con |
|---|---|
| Mostrar la vista estructurada | Haga clic en la etiqueta (`JSON`, `CSV`, `Tabla`...), `Ctrl+Shift+J` o **Mostrar como JSON** en el submenú **Bloque** |
| Volver al texto | Haga clic en la etiqueta **Texto**, `Ctrl+Shift+J` o **Mostrar el texto** en el submenú **Bloque** |
| Plegar o desplegar un nodo | Haga clic en su línea `▸` / `▾` |
| Ordenar una columna: ascendente, descendente, ninguno | Haga clic en su encabezado |
| Filtrar las filas o los nodos | Haga clic en la línea **Filtro:** al principio de la vista y escriba |

Sin bloque seleccionado, `Ctrl+Shift+J` actúa sobre el último bloque terminado. Cada
bloque se abre como texto. En una salida de más de 1 MiB la etiqueta lleva `⚠`: la vista
puede ser lenta.

### Mientras el comando se ejecuta

CSV, TSV, JSON Lines y las tablas alineadas se leen línea a línea: su etiqueta aparece en
cuanto se imprimen dos líneas completas, y una vista abierta sigue la salida, como máximo
cuatro veces por segundo. Los documentos JSON, YAML y TOML solo se ofrecen cuando el
comando termina. La vista sigue entonces abierta, con sus plegados, su orden y su filtro,
si la salida completa tiene el mismo formato; si no, se cierra. Haga clic en la etiqueta
del comando en curso, o seleccione su bloque para usar `Ctrl+Shift+J`.

Los números se ordenan por su valor, el texto sin distinguir mayúsculas, las celdas vacías
al final. El filtro no distingue mayúsculas: una tabla conserva las filas con una celda que
contiene el texto, un árbol los nodos cuya clave o valor lo contiene, bajo sus padres
desplegados. Mientras el filtro tiene el teclado, nada de lo que escriba va al shell;
`Esc`, `Intro` o un clic en otro sitio se lo devuelven. En el resto de la vista, un clic
selecciona texto como siempre. Cerrar la vista olvida los pliegues, el orden y el filtro.

Un clic derecho en la vista y después **Datos** copia lo que está bajo el puntero, o toda la salida:

| Entrada | En un árbol | En una tabla |
|---|---|---|
| Copiar el valor | El valor del nodo, en JSON compacto para un objeto o un array | La celda |
| Copiar la fila | - | El registro, tal como está escrito en la salida |
| Copiar el subárbol | El objeto o el array, en JSON indentado | - |
| Copiar la ruta | Su ruta en sintaxis `jq` (`.items[0].name`) | - |
| Copiar todo | La salida, tal como está escrita | La salida, tal como está escrita |
| Exportar los datos | JSON, YAML, TOML, CSV o Markdown, en el portapapeles | Igual |

Exportar los datos solo ofrece las conversiones posibles: TOML necesita un objeto en la
raíz y ningún `null`, CSV una tabla o una lista de objetos o listas sin anidar. Con un
orden o un filtro, las dos últimas entradas se duplican: **lo mostrado** (las filas
filtradas en el orden elegido, o los nodos filtrados, en el formato de la salida) y
**completo** (en el orden de la salida). Una salida de más de 1 MiB se convierte en segundo
plano y después llega al portapapeles.

## Filtrar una salida

Acote la salida de un comando sin volver a ejecutarlo con `| grep` o `| jq`: su línea de
comando muestra una etiqueta **Filtrar** cuando la salida tiene al menos dos líneas, o es JSON. El
filtro sustituye a la salida dentro del bloque, con una línea por paso y después las líneas
que superan todos, con sus colores. La salida en sí queda como estaba.

| Para | Haga esto |
|---|---|
| Abrir el filtro | Haga clic en la etiqueta **Filtrar**, `Ctrl+Shift+L`, o **Filtrar la salida** en el submenú **Bloque** |
| Volver al texto | Haga clic en la etiqueta **Texto**, `Ctrl+Shift+L`, o **Mostrar el texto** en el submenú **Bloque** |
| Añadir un paso de texto | `Intro`, o haga clic en **+ texto** |
| Añadir un paso jq, sobre JSON o JSON Lines | Haga clic en **+ jq** |
| Quitar un paso | Haga clic en su `×` |
| Conservar o excluir las líneas encontradas | Haga clic en **conservar** / **excluir** |
| Leer el patrón como una regex | Haga clic en `.*` |
| Distinguir mayúsculas | Haga clic en `Aa` |
| Mostrar líneas alrededor de cada resultado | Haga clic en **antes** o **después** y escriba un número |
| Ir al campo siguiente o anterior | `Tab`, `Shift+Tab` |
| Devolver el teclado al shell | `Escape`, o haga clic en otro sitio |
| Copiar las líneas mostradas | **Copiar el resultado** en el submenú **Bloque** del bloque |
| Copiar el comando de shell equivalente | **Copiar como comando** en el submenú **Bloque** del bloque |

Cada paso filtra lo que deja el anterior, como una cadena de `grep`. Un paso busca el texto
tal cual, sin distinguir mayúsculas, salvo que `.*` o `Aa` estén activados; un interruptor
activado aparece resaltado. **antes** y **después** son los `-B` y `-A` de `grep`: los
grupos de líneas que no se tocan se separan con `--`. Una línea que el terminal dividió
cuenta como una sola. Un paso con el patrón vacío se ignora, igual que uno con una regex
no válida, con el motivo en su línea. El contador bajo los pasos indica cuántas líneas
quedan.

El filtro de un comando en ejecución (`tail -f`, una compilación) sigue su salida: las
líneas que pasan aparecen a medida que se escriben, sin la línea que aún se está
escribiendo, y el filtro permanece cuando el comando termina. Un bloque en su final sigue
las líneas nuevas; desplazado hacia arriba, se queda donde está. Cambiar un paso vuelve al
final. No hay filtro mientras un programa a pantalla completa usa la pantalla alternativa
(`vim`, `less`), ni sin la [integración con el shell](#integración-con-el-shell), que
distingue los comandos.

Sin un bloque seleccionado, `Ctrl+Shift+L` actúa sobre el último bloque terminado, o sobre
el comando en ejecución cuando no hay ninguno. Mientras
un campo del filtro tiene el teclado, nada de lo que escriba va al shell. La selección y la
búsqueda trabajan sobre las líneas mostradas; copiar la salida del bloque, exportarlo y el
asistente siguen usando la salida completa. Los pasos duran tanto como el bloque, incluso
con el filtro cerrado, y nada de ellos se escribe en el disco. Un bloque muestra su filtro
o una [vista estructurada](#vista-estructurada), no ambos.

**Copiar como comando** da el comando del bloque seguido de un `grep` o un `jq` por paso, para volver a
ejecutarlo o ponerlo en un script: `make 2>&1 | grep -F -i error | grep -F -v -i warning`.
Un paso literal se escribe `grep -F`, una regex `grep -E`, un paso jq `jq '...'`. Varios comandos (`;`, `&&`,
`||`, `&`, varias líneas) se agrupan antes, con `{ ...; }`, o `begin; ...; end` cuando el
shell del panel es fish. La entrada aparece atenuada cuando no se conoce el comando.
Compruebe una regex antes de fiarse: el filtro no lee exactamente la sintaxis de `grep -E`
(`\d`, por ejemplo, es un dígito en el filtro pero no para `grep -E`).

### Los pasos jq

En una salida reconocida como JSON o JSON Lines, **+ jq** añade un paso que ejecuta un
programa [jq](https://jqlang.org/manual/), como `.items[] | select(.size > 10) | .name`.
No hace falta tener jq instalado. El paso lee lo que dejan los pasos anteriores, como una
secuencia de valores JSON, y escribe JSON indentado, sin los colores de la salida; los
pasos de texto posteriores filtran ese texto. Los programas se vuelven a ejecutar mientras
escribe: uno incompleto o no válido se ignora, con el motivo en su línea, igual que uno
que falla sin escribir nada.

Mientras el resultado sea JSON, la etiqueta de formato de la línea de comando (`JSON`,
`JSON lines`) lo abre en la [vista estructurada](#vista-estructurada); varios valores se
muestran como una lista. Haga clic de nuevo en la etiqueta, o pulse `Ctrl+Shift+J`, para
volver al filtro.

En un comando en ejecución, un paso jq espera mientras el JSON está incompleto: conserva
su último resultado y lo indica en su línea. **+ jq** solo se ofrece cuando la salida se
reconoce como JSON: para un único documento JSON, al terminar el comando.

Los programas los ejecuta [jaq](https://gedenkt.at/jaq/manual/), que se diferencia de jq
en algunos puntos:

- una definición no puede llamarse a sí misma (`def f: ... f ...;`): las funciones
  integradas `recurse`, `while`, `until` y `repeat` funcionan;
- `input`, `inputs`, `import` e `include` no están disponibles;
- algunas funciones y mensajes de error difieren, vea el manual de jaq.

Un paso escribe como máximo 10 000 valores, 20 000 líneas o 1 MiB, y entonces indica que
su salida se ha cortado; una entrada anidada en más de 256 niveles se rechaza. Un programa
que entra en bucle sin escribir nada (`repeat(empty)`) o construye un valor enorme
(`[range(1e12)]`) no se puede interrumpir: los pasos jq y los comandos en ejecución de la
ventana dejan de filtrarse hasta que termine, y puede consumir mucha memoria. Cierre la
ventana para detenerlo.

## Desplazamiento

Un bloque muestra como mucho la altura de una ventana; una salida más larga se desplaza
dentro de su tarjeta. Al llegar al principio o al final de esa salida, el desplazamiento
sigue en el historial.

| Hacer esto                                      | Con                                      |
|-------------------------------------------------|------------------------------------------|
| Desplazar el bloque bajo el puntero, o el historial | Rueda del ratón                      |
| Desplazar el bloque seleccionado, o el historial | `Shift+PageUp` / `Shift+PageDown`       |
| Inicio / final del historial                    | `Shift+Home` / `Shift+End` (no en el prompt) |

## Buscar en el historial

`Ctrl+Shift+F` abre una barra de búsqueda arriba a la derecha del panel activo. Busca en
todo el historial del panel mientras escribe, y resalta cada coincidencia; la
coincidencia actual destaca en otro color (dos [colores del tema](themes.md),
**Coincidencias de la búsqueda** y **Coincidencia actual de la búsqueda**).

Los [triggers](triggers.md#resaltado) resaltan permanentemente sus propios patrones en la
salida, sin abrir la búsqueda.

| Hacer esto                             | Con                                                 |
|----------------------------------------|-----------------------------------------------------|
| Abrir la barra de búsqueda, o devolverle el teclado | `Ctrl+Shift+F`, o **Buscar en el historial del panel** en la paleta de comandos |
| Ir a la coincidencia más antigua / más reciente | `Enter` / `Shift+Enter`, o los botones `↑` / `↓` |
| Cerrar la barra                        | `Escape`, o el botón `×`                            |
| Devolver el teclado al shell, con la barra abierta | Clic en el contenido del panel           |
| Devolver el teclado a la barra         | Clic en la barra, o `Ctrl+Shift+F`                  |

El campo de la barra se edita como los demás
[campos de texto](keybindings.md#campos-de-texto): mueva el cursor, seleccione parte del
texto, copie, corte y pegue.

**Coincidencia.** La búsqueda ignora las mayúsculas por defecto. Tres interruptores
junto al campo lo cambian:

| Interruptor | Cuando está activo                                         |
|-------------|------------------------------------------------------------|
| `Aa`        | Mayúsculas y minúsculas se distinguen                      |
| `.*`        | El texto es una expresión regular (se muestra `Expresión regular no válida` mientras no se pueda analizar) |
| `ab`        | Solo coinciden palabras completas                          |

Una coincidencia puede abarcar una línea que el terminal partió.

**Filtros.** Dos selectores conservan una parte del historial; haga clic en uno para
pasar a su valor siguiente:

| Selector | Valores                                                       |
|----------|---------------------------------------------------------------|
| Zona     | **Todo**, **Comandos** (el texto del comando, sin el prompt), **Salidas** |
| Estado   | **Todos**, **Éxitos**, **Fallos** (los bloques aún en ejecución quedan fuera de los dos últimos) |

Aparecen en gris sin [integración con el shell](#integración-con-el-shell): la búsqueda
abarca entonces todo el historial, que no está dividido en bloques.

**Contador.** La barra muestra la coincidencia actual y el número de coincidencias, por
ejemplo `2/7`. Las coincidencias se cuentan desde abajo: `1` es la más reciente. `Enter`
sube, hacia las coincidencias más antiguas, y vuelve a empezar tras la más antigua. Por
encima de 10.000 coincidencias el contador muestra `10000+`.

**Ir a una coincidencia.** Cuando la barra se abre, la coincidencia actual es la más
reciente por encima del final de la vista. Ir a una coincidencia desplaza el historial,
o la salida de su bloque, para mostrarla; un bloque plegado se despliega cuando una
coincidencia de su salida pasa a ser la actual. La salida añadida mientras la barra está
abierta se une a las coincidencias sin mover la vista. `Escape` deja la vista en la
última coincidencia mostrada.

**El campo.** `Left` / `Right`, `Home` / `End`, `Backspace`, `Delete` y
`Ctrl+Backspace` (borrar una palabra; `Alt+Backspace` en macOS) editan el texto; `Ctrl+Shift+V` pega, con los
saltos de línea convertidos en espacios. Mientras la barra tiene el teclado, nada de lo
que escriba va al shell, pero los demás atajos de Graphene siguen funcionando. Un panel
estrecho oculta primero los selectores, luego los interruptores.

**No se busca en:** la línea de comandos que está escribiendo, ni en la pantalla de un
programa a pantalla completa (`vim`, `less`, `htop`...). Mientras se ejecuta uno de esos
programas, `Ctrl+Shift+F` no hace nada, y una barra abierta se cierra.

Los atajos se pueden cambiar: consulte [Atajos de teclado](keybindings.md).

## Historial de bloques

Graphene puede conservar los comandos terminados y su salida después de cerrar su panel. El
historial está **desactivado de forma predeterminada**: no se escribe nada en el disco antes
de que lo active, con **Guardar el historial** en la sección **Historial de bloques** de la
[ventana de ajustes](configuration.md#ventana-de-ajustes), o con `enabled` en
[`[history]`](configuration.md#history).

De cada comando ejecutado y terminado se guardan: la línea de comandos, su prompt y toda su
salida con sus colores, su código de salida, cuándo empezó, cuánto duró y su directorio. La
salida es la que el bloque aún contiene cuando el comando termina, como mucho las líneas del
[scrollback](configuration.md#scrollback); las imágenes se omiten.

**Un comando que sigue en ejecución al cerrar su panel** también se guarda, como
**interrumpido**: su salida hasta ese momento, el tiempo transcurrido y ningún código de
salida, con el mismo ocultado y las mismas exclusiones. Esto afecta a los cierres que se
pueden [deshacer](tabs-and-panes.md#reabrir-pestañas-y-paneles-cerrados); cerrar la ventana o su último panel no guarda nada
más, como tampoco un comando que termina su shell (`exit`).

**Una pestaña o un panel reabierto** recupera su salida anterior desde el historial: consulte
[reabrir pestañas y paneles cerrados](tabs-and-panes.md#reabrir-pestañas-y-paneles-cerrados). Un comando que seguía
en ejecución aparece marcado como **interrumpido** en su bloque.

**Los secretos reconocidos se ocultan antes de escribir nada.** Las claves, tokens y
contraseñas que Graphene reconoce, en la línea de comandos, su prompt y la salida, se
guardan como `[secret 1]`, `[secret 2]`..., con el mismo número para el mismo valor dentro
de un bloque. Son los que [oculta el asistente](assistant.md#qué-se-envía).

**La detección no es exhaustiva**: un secreto escrito de una forma que Graphene no reconoce
se guarda tal cual.

No se guardan:

- las líneas de comandos vacías o abandonadas;
- los comandos de un host remoto, en una [sesión SSH](#sesiones-ssh), salvo que esté en la
  lista (el comando `ssh` escrito en su equipo sí se guarda);
- los comandos que excluya, véase más abajo;
- los comandos terminados cuando ninguna ventana estaba abierta, si el shell no da la hora de
  inicio (Bash anterior a 4.2);
- los comandos de un [panel o una pestaña privados](#paneles-y-pestañas-privados);
- los comandos de un shell sin [integración](#integración-con-el-shell).

**Los comandos terminados cuando ninguna ventana estaba abierta** (una ventana que sigue en
el [servidor multiplexor](tabs-and-panes.md#cierre-y-confirmación)) se guardan al recuperar
la ventana, con las mismas exclusiones, si empezaron después de la última activación del
historial y del último **Borrar todo**, y dentro del límite de antigüedad. Cada comando se
guarda una sola vez, por muchas veces que se recupere su ventana; un comando borrado no
vuelve, y los de un panel privado siguen fuera. Solo puede guardarse lo que Graphene aún
conserva de la salida del panel, y nada si ha perdido lo que la ventana había guardado sobre
el panel.

**Los hosts remotos se añaden uno a uno.** En **Hosts SSH registrados**, o en `hosts`, escriba
cada uno como `user@host`, exactamente como lo muestra la
[línea de cabecera](#línea-de-cabecera) de sus bloques (el usuario y el host que `ssh`
obtiene de su configuración, no un alias). Solo tienen host los bloques ejecutados en una
[sesión SSH](#sesiones-ssh) con la integración.

**Las exclusiones** dejan fuera algunos comandos:

- **Comandos excluidos** (`exclude_commands`): patrones comparados con toda la línea de
  comandos, donde `*` sustituye cualquier texto. `vault *` excluye `vault kv get api` pero no
  `sudo vault status`; `*--password*` excluye toda línea que contenga `--password`.
- **Carpetas excluidas** (`exclude_directories`): los comandos ejecutados en estas carpetas o
  sus subcarpetas. Escriba una ruta completa, o que empiece por `~/`; `~` es su carpeta
  personal en este equipo, así que para una carpeta de un host remoto escriba la ruta
  completa.

Sin la integración (`command ssh host`, un host con otro shell, **Desactivar** en el cuadro
de diálogo), todo lo que muestra una sesión `ssh` queda en un único bloque **local**, el del
comando `ssh`, que se guarda. Excluya `ssh *` para dejarlo fuera.

Las exclusiones y los hosts se aplican a los comandos terminados a partir de entonces: lo ya
guardado permanece.

La base de datos es `history/history.db` en la carpeta de estado de Graphene
(`~/.local/state/graphene/`, o `$XDG_STATE_HOME/graphene/`), legible solo por usted y
cifrada. Su clave se guarda en el llavero del sistema (GNOME Keyring, KWallet, KeePassXC,
el Llavero de macOS). Sin llavero, el historial no se puede activar: nunca se escribe nada
en claro.

La sección **Historial de bloques** de los ajustes indica si se está guardando, o por qué
no, y el tamaño que ocupa:

- **En pausa**: el llavero está bloqueado. Los últimos 100 comandos esperan en memoria y se
  escriben cuando se desbloquea (**Desbloquear**); al cerrar la ventana se pierden.
- **No disponible**: no hay llavero, o el llavero ya no tiene la clave del historial
  guardado. **Borrar todo** lo elimina entonces y empieza de nuevo.

Los bloques más antiguos se eliminan cuando superan los 90 días o el historial ocupa más de
500 MiB; ambos límites se pueden cambiar. **Borrar todo…** elimina todos los bloques
guardados, tras una confirmación. Desactivar el historial detiene el guardado y conserva lo
que hay.

### Ventana del historial

**Buscar en el historial de bloques** (`open_history`), en la
[paleta de comandos](tabs-and-panes.md#paleta-de-comandos), abre los bloques guardados sobre la
ventana; su [atajo](keybindings.md) es `Ctrl+Alt+F` (`Cmd+Alt+F` en macOS). La lista muestra primero los bloques
más recientes, cada uno con su comando, cuándo y dónde se ejecutó, cuánto duró, su código
de salida si falló e **interrumpido** si su panel se cerró mientras se ejecutaba. La vista previa de al lado muestra el bloque seleccionado: su prompt, su
comando y su salida, con los colores del tema. Una línea más larga que la vista previa continúa en la siguiente. Arrastre la esquina inferior derecha de la ventana para cambiar su tamaño, lo que ensancha la vista previa; un doble clic ahí le devuelve el tamaño inicial.

- La **búsqueda** encuentra un texto en los comandos y su salida, sin distinguir mayúsculas.
  Los secretos ocultados no se encuentran: no se guardan.
- **Solo fallidos** conserva los comandos que terminaron con un código distinto de cero.
- **Solo esta carpeta** conserva los ejecutados en la carpeta del panel desde el que se abrió
  la ventana.
- **Todos los hosts** permite limitarse a los comandos locales o a un host remoto, cuando hay
  bloques remotos guardados.
- **Cualquier fecha** permite limitarse a las últimas 24 horas o a los últimos 7, 30 o 90
  días.

`Arriba` y `Abajo` mueven la selección, `RePág` y `AvPág` diez bloques, `Intro` reinserta el
comando y `Esc` cierra la ventana. Los bloques más antiguos se cargan al llegar al final de
la lista.

Los botones bajo la lista actúan sobre el bloque seleccionado:

- **Reinsertar** pone su comando en el prompt del panel activo, sin ejecutarlo: lo que ya
  está escrito se conserva. El shell debe estar esperando en su prompt, con la
  [integración del shell](#integración-con-el-shell). Un comando de varias líneas necesita un
  shell con pegado entre corchetes (bracketed paste); sin él, sus saltos de línea lo
  ejecutarían, por lo que se rechaza. También se rechazan los comandos con caracteres ocultos
  o de control. La ventana explica por qué.
- **Copiar** pone el comando, su salida o ambos en el portapapeles, como texto sin formato.
- **Comparar** marca el bloque (**Marcar para comparar**), o lo
  [compara](#comparar-bloques) con el marcado, de un panel o del historial
  (**Comparar con el bloque marcado**), lo que cierra la ventana. El pie de la ventana indica
  cuándo el bloque seleccionado es el marcado. Un comando interrumpido no se puede comparar.
- **Exportar…** abre la [ventana de exportación](#exportar-bloques) con el bloque, dibujado
  con los colores del tema y el ancho del panel activo, para copiarlo o guardarlo como
  Markdown, HTML, texto ANSI o PNG.
- **Borrar** elimina este bloque, los bloques del periodo elegido en los filtros (solo los que
  también coinciden con la búsqueda y los demás filtros) o todo. Cada borrado pide
  confirmación y no se puede deshacer. Un bloque borrado no vuelve cuando se recupera su
  ventana.

**Los secretos ocultados siguen ocultos**: lo que se copia, reinserta o exporta contiene
`[secret 1]` en su lugar, ya que el valor nunca se guardó. Sustitúyalo antes de ejecutar el
comando.

Cuando no se puede leer ni guardar nada, la ventana explica por qué y ofrece la salida:
**Activar** cuando el historial está desactivado (los bloques guardados se siguen pudiendo
leer), **Desbloquear** cuando el llavero está bloqueado, **Reintentar** cuando no está
disponible, y **Borrar y empezar de nuevo** cuando el llavero ya no tiene la clave del
historial.

### Paneles y pestañas privados

Un panel privado no registra nada en el historial. **Panel privado**
(`toggle_pane_private`) activa o detiene este modo en el panel activo, y **Pestaña privada**
(`toggle_tab_private`) en todos los paneles de la pestaña: todos pasan a ser privados, o
ninguno si ya lo eran todos. Ambos están en la
[paleta de comandos](tabs-and-panes.md#paleta-de-comandos), con los [atajos](keybindings.md) `Ctrl+Alt+P` para el panel y `Ctrl+Shift+Alt+P` para la pestaña (`Cmd` en lugar de `Ctrl` en macOS). Un candado grande y tenue aparece detrás del texto de un panel privado, y otro pequeño en su barra de título y en la pestaña que lo contiene.

Un comando no se registra si su panel fue privado en algún momento de su ejecución, aunque
el modo se detuviera antes de que terminara. Un panel obtenido al dividir uno privado también
es privado; una pestaña o ventana nueva no. El modo se conserva al separar y volver a abrir
la ventana, al restaurar la última sesión y al reabrir una pestaña o un panel cerrados.

El modo privado solo afecta al historial de bloques: la pantalla, el desplazamiento, los
bloques del panel y el historial de su shell no cambian.
