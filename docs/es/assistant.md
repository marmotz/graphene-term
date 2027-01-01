[English](../en/assistant.md) · [Français](../fr/assistant.md) · [Deutsch](../de/assistant.md) · [Italiano](../it/assistant.md)

# Asistente

El asistente responde preguntas junto al terminal, con el modelo que elija. Es opcional y
está desactivado de forma predeterminada: mientras lo esté, no aparece nada suyo fuera de
los ajustes y nunca se envía nada.

Los atajos de la aplicación que cita esta página son los de Linux. En macOS usan `Cmd`: consulta [Atajos de macOS](keybindings.md#atajos-de-macos).

- [Activarlo](#activarlo)
- [El panel](#el-panel)
- [Desde un bloque](#desde-un-bloque)
- [Qué se envía](#qué-se-envía)
- [Respuestas y comandos](#respuestas-y-comandos)
- [Con el panel de ayuda](#con-el-panel-de-ayuda)

## Activarlo

El tercer paso de la [ventana de primeros pasos](getting-started.md#la-ventana-de-primeros-pasos)
ofrece el mismo formulario, y guardar allí un proveedor activa el asistente. Si no, abra los ajustes, sección
**Asistente de IA** (en *Automatización*), y:

1. Active **Activar el asistente**.
2. Pulse **Nuevo proveedor** y rellene su formulario: un comando que ya use (Claude Code,
   Codex), una API local como Ollama, o una API remota con su clave.
3. Pulse **Probar** y después **Guardar**. La prueba envía una frase fija, nada de su
   terminal.

Una clave de API se guarda en el llavero del sistema y no se vuelve a mostrar. Sin llavero,
póngala en una variable de entorno e indique su nombre en **Variable de la clave**. Con varios
proveedores, **Proveedor predeterminado** elige aquel con el que empieza una conversación.
**Eliminar** quita un proveedor y lo que el llavero guarda para él, tras una
confirmación.

Una API la recibe en la cabecera habitual de su formato; **Cabecera de la clave** elige la otra,
para un servicio que la espere.

En una API, **Cargar modelos**, junto a **Modelo**, pide al servidor sus modelos, con la clave
y las cabeceras escritas: elija uno en la lista, que un filtro reduce, o siga escribiendo el
nombre usted mismo. No se pide nada hasta que pulse el botón.

Un comando no tiene esa lista: deje **Modelo** vacío para su modelo predeterminado. Claude Code
acepta también un alias como `sonnet` u `opus`, o un nombre completo como `claude-sonnet-5-6`.

El **Modelo** de un proveedor es el que se le pide de forma predeterminada. **Modelos propuestos**
añade otros para elegir en el panel, sin volver a configurar el proveedor: pulse **Cargar modelos** en esa línea y márquelos,
o escriba sus nombres con **Añadir un modelo** (la única forma para un comando). Marque
**Acepta imágenes** en un modelo que sepa leerlas.

**Cabeceras HTTP** añade cabeceras a cada petición, para un servicio que las exija. Sus valores
se escriben en claro en el archivo de configuración.
`{session_id}` en un valor representa un identificador que se mantiene durante una conversación y
cambia en cada una.

Marque **Secreta** para una cabecera cuyo valor no debe leerse, como un token: su valor se
guarda en el llavero del sistema y no en el archivo, y no vuelve a mostrarse. Una cabecera
que autentica por sí sola (`authorization`, `x-api-key` o `api-key`) hace opcional la clave
de API.

Lo mismo se puede escribir en el archivo de configuración:

```toml
[ai]
enabled = true

[ai.providers.ollama]
type = "openai"
base_url = "http://localhost:11434/v1"
model = "<model>"
```

Cada clave se describe en [Configuración](configuration.md). Codex no está disponible en
macOS.

## El panel

`Ctrl+Shift+A` abre el panel a la derecha de la ventana, o lo cierra; la paleta de comandos
también muestra **Asistente**. Los paneles del terminal se estrechan para dejarle sitio.
Arrastre su borde izquierdo para cambiar su anchura.

- Cada panel del terminal tiene su conversación: el asistente muestra la del panel activo, y
  al cerrar el panel se pierde.
- La lista de arriba elige el proveedor, indicado como **local** o **remoto**.
- Cuando el proveedor tiene modelos propuestos, una segunda lista elige el modelo. La elección
  pertenece a la conversación; tras un cambio, la vista previa vuelve, con el historial, antes de
  un envío a un modelo remoto.
- Escriba una pregunta y pulse `Enter` para enviarla; `Shift+Enter` añade una línea.
- **Cancelar** detiene la respuesta que se está recibiendo.
- `Escape`, o un clic en un panel del terminal, devuelve el teclado al terminal.

## Desde un bloque

Con el asistente activado, puede preguntarle por lo que muestra el terminal:

- El menú contextual de un bloque o de una selección tiene un submenú **Asistente** con **Explicar con el
  asistente**, **Hacer una pregunta al asistente** y, en un comando fallido, **Corregir
  con el asistente**.
- Un comando fallido tiene un botón `?` a la derecha de su tarjeta, bajo el indicador de
  plegado: pide una corrección.
- La paleta de comandos muestra **Explicar con el asistente**, **Corregir con el
  asistente** y **Proponer un comando**. No tienen atajo por defecto: vea
  [Atajos de teclado](keybindings.md).

Sin selección, la paleta y los atajos toman el último comando. Una petición envía un
bloque o una selección, nunca los demás bloques. **Proponer un comando** solo envía su
descripción, el directorio, el shell y el sistema.

## Qué se envía

El borrador bajo la conversación es la vista previa: muestra exactamente lo que sale, y nada
sale hacia un proveedor remoto antes de **Enviar**. Un proveedor es local cuando su
dirección es este equipo, salvo los modelos remotos que sirve un Ollama local. Un comando
cuenta siempre como remoto, y el panel enumera lo que añade por sí mismo, como el correo de
su cuenta y la fecha.

Los secretos reconocidos (claves, tokens, contraseñas) se sustituyen por `[secret N]`.
Graphene busca las claves privadas, los tokens de GitHub, GitLab, AWS, Slack, Stripe, OpenAI,
Anthropic, Google, npm y Hugging Face, los JWT, las cabeceras `Authorization`, las
contraseñas de una URL o las que se pasan a `curl -u`, los valores asignados a un nombre como
`API_KEY` o `DB_PASS`, y el valor que sigue a una opción como `--password` o `--token`.
Son las reglas integradas: puede modificarlas y añadir las suyas en [`[secrets]`](configuration.md#secrets).

Puede enviar uno sin ocultar, solo para esa solicitud, si se reconoció por error. La
detección no encuentra todos los secretos: revise la vista previa.

Tras cambiar de proveedor, la vista previa muestra también los mensajes anteriores, que el
nuevo nunca recibió.

## Imágenes

Puede adjuntar capturas de pantalla u otras imágenes a una pregunta:

- Copie la imagen y péguela con `Ctrl+V` (o su atajo de pegado) cuando el panel tenga el
  teclado.
- O suelte un archivo PNG en la ventana cuando el panel tenga el teclado. Cuando lo tiene
  el terminal, se inserta en él la
  [ruta del archivo](selection-and-clipboard.md#soltar-archivos).

Cada imagen aparece como miniatura sobre la pregunta; `×` la quita. Una pregunta admite 4
imágenes como máximo y una conversación 16. Las imágenes de más de 2576 píxeles se reducen.

Un modelo solo recibe imágenes si **Acepta imágenes** está marcada para él en los ajustes.
Con otro modelo no se adjunta nada, y una conversación que contiene imágenes no puede
enviársele hasta que elija **Quitar las imágenes** o vuelva al anterior.

**Los secretos de las imágenes no se ocultan**: mírelas antes de enviar. Una pregunta con
imágenes nunca sale por sí sola, y la vista previa las muestra. Se vuelven a enviar con cada
pregunta siguiente de la conversación.

Graphene guarda las imágenes solo en memoria y las pierde con el panel. Codex solo lee
imágenes de archivos: se escriben en el directorio privado y vacío de la petición, legibles
solo por usted, y se borran al terminar.

## Respuestas y comandos

Las respuestas se muestran con formato: texto, listas y código. Las imágenes y el HTML
siguen siendo texto y no se descarga nada. La dirección de un enlace aparece bajo su párrafo
y solo se abre con un clic.

Cada comando propuesto tiene tres botones. Son acciones suyas: el asistente no ejecuta
nada.

- **Ejecutar** lo inserta en el prompt del panel activo, y solo en ese, y lo lanza, con
  su clic y sin confirmación. Lo que había escrito allí sin ejecutarlo se aparta y vuelve
  en el prompt siguiente.
- **Insertar** lo escribe en el cursor del prompt del panel activo, y solo en ese, incluso
  cuando la escritura se difunde. No se ejecuta: revíselo y pulse `Enter` usted mismo.
- **Copiar** lo pone en el portapapeles.

**Insertar** aparece atenuado, con el motivo al pasar el ratón, cuando el comando podría
ejecutarse solo: el shell no está esperando en su prompt (o no tiene
[integración del shell](command-blocks.md#integración-con-el-shell)), el comando contiene caracteres de control, o
tiene varias líneas que el shell no recibe como un pegado.

**Ejecutar** sigue las mismas reglas y además necesita un shell capaz de apartar lo
escrito: zsh, fish o bash 4.4 o posterior con el pegado entre corchetes, con una
[integración del shell](command-blocks.md#integración-con-el-shell) iniciada por esta versión de Graphene (abra un panel
nuevo después de actualizar). En un comando sin terminar (línea de continuación) o en la
búsqueda del shell, no se ejecuta nada y suena la campana.

Un comando con caracteres ocultos (controles bidireccionales, que reordenan el texto
mostrado, o caracteres invisibles) puede no ser el que usted lee: no se inserta ni se
ejecuta, esté como esté el shell. Cada uno de esos caracteres se muestra como `<U+202E>`,
con el motivo bajo el comando, y **Copiar** copia el comando tal como se muestra. Se admiten
los emoji y las escrituras que unen o varían sus caracteres. Se rechazan las banderas de
subdivisiones, como la de Escocia, y un carácter de unión al final de una palabra.

## Con el panel de ayuda

Con el [panel de ayuda](getting-started.md#el-panel-de-ayuda) abierto también, la ventana
muestra el terminal, el asistente y la ayuda. Si al terminal le quedaran menos de 60 columnas,
comparten una sola zona con una pestaña para cada uno; no se pierde nada al cambiar.
