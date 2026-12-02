# Quadratic cost of the mux frame decoder on many buffered frames : conception technique

Voir [overview.md](overview.md) pour les décisions produit.

## État actuel

- **Décodeur** (`src/mux/protocol.rs:320-357`) : `FrameDecoder { buf: Vec<u8> }`.
  `next_frame` copie le contenu de la trame puis appelle
  `self.buf.drain(..HEADER_LEN + len)` (ligne 349), qui déplace tout le reste. La
  capacité de `buf` ne diminue jamais. `pending()` ne sert qu'aux tests.
- **Fenêtre** (`src/mux/client.rs:778-824`, `run`) : une lecture de `READ_CHUNK` (64 Kio)
  au plus, puis décodage jusqu'à `Ok(None)`. Déjà borné.
- **Serveur** (`src/mux/server/mod.rs:607-649`, `read_client`) : boucle sur `read`
  jusqu'à `WouldBlock`, puis décode tout. Le commentaire de `READ_CHUNK` (lignes 52-54)
  promet pourtant « Bytes read from one PTY or client per turn of the loop, so that none
  starves the others ». `read_pane` (ligne 961) respecte cette règle, `read_client` non.
- **Boucle `poll`** (`run`, ligne 437) : `poll` signale un descripteur tant qu'il reste
  des données à lire. Une lecture partielle est donc reprise au tour suivant.

## Conception

### 1. `FrameDecoder` : curseur de lecture

```rust
/// Capacity the buffer keeps between two batches of frames. The reads are of 64 KiB and
/// the frames of a pane's output hardly larger, so only a rare big frame goes past it.
const RETAINED_CAPACITY: usize = 256 * 1024;

pub struct FrameDecoder {
    buf: Vec<u8>,
    /// Start of the bytes of `buf` not yet returned in a frame.
    start: usize,
}
```

- `push` : inchangé (`extend_from_slice`).
- `next_frame` : lit l'en-tête et le contenu dans `&self.buf[self.start..]`. Une trame
  complète avance `start` de `HEADER_LEN + len`, sans toucher à `buf`.
- Les deux retours `Ok(None)` (en-tête incomplet, contenu incomplet) appellent d'abord
  `compact()`.
- `TooLong` est toujours renvoyé dès l'en-tête, avant d'attendre le contenu.
- `pending()` renvoie `self.buf.len() - self.start`.

```rust
/// Forgets the bytes already returned, and the memory a big frame took.
fn compact(&mut self) {
    if self.start > 0 {
        self.buf.drain(..self.start);
        self.start = 0;
    }
    if self.buf.capacity() > RETAINED_CAPACITY && self.buf.len() <= RETAINED_CAPACITY {
        self.buf.shrink_to(RETAINED_CAPACITY);
    }
}
```

**Pourquoi c'est linéaire** : les deux appelants décodent jusqu'à `Ok(None)` avant de
relire. Le compactage a donc lieu une fois par lot et ne déplace que le début de la trame
incomplète. `start` vaut ensuite 0 et ne bouge plus avant que cette trame soit complète :
chaque octet est déplacé au plus une fois.

**Pourquoi compacter sur `Ok(None)` et pas dans `push`** : après le rejeu d'un gros
journal, une fenêtre inactive ne reçoit plus rien. Avec un compactage dans `push`, elle
garderait la mémoire jusqu'au prochain message.

**Pourquoi 256 Kio** : en régime courant, le tampon contient au plus une trame `Output`
incomplète (64 Kio et ses en-têtes) et une lecture (64 Kio), soit un peu plus de 128 Kio.
Le seuil laisse un facteur deux pour la croissance de `Vec`, donc pas de cycle
réduction/réallocation sur la sortie ordinaire.

### 2. Serveur : une lecture par client et par tour

La lecture passe dans une méthode de `Client`, testable sans `Server` (dont `new` installe
les signaux et l'icône) :

```rust
impl Client {
    /// Reads once what the window sent, at most `buf.len()` bytes: `poll` reports what
    /// is left on the next turn.
    fn read(&mut self, buf: &mut [u8]) {
        match self.stream.read(buf) {
            Ok(0) => self.closed = true,
            Ok(read) => self.decoder.push(&buf[..read]),
            Err(error)
                if matches!(
                    error.kind(),
                    io::ErrorKind::WouldBlock | io::ErrorKind::Interrupted
                ) => {}
            Err(error) => {
                log::debug!("client gone: {error}");
                self.closed = true;
            }
        }
    }
}
```

`read_client` appelle `client.read(&mut buf)` une fois avec `READ_CHUNK`, puis garde sa
boucle de décodage et son `flush` final. Le commentaire de `READ_CHUNK` devient vrai.

Après chaque tour, le décodeur ne contient plus qu'une trame incomplète : sa taille est
bornée par `HEADER_LEN + MAX_PAYLOAD_LEN`.

### 3. Serveur : ne pas perdre la fin d'une connexion

Borner la lecture seul introduirait une régression. `Client::flush` (lignes 270-291) pose
`closed = true` à la première erreur d'écriture, et `drop_closed_clients` (ligne 1070)
retire le client à la fin du tour. Aujourd'hui tout ce que la fenêtre a envoyé a été lu
avant, car `read_client` épuise le socket. Avec une lecture par tour, il peut en rester.

Cas concret : `src/app/application.rs:673` envoie `CloseWindow`, puis la destruction de
`Connection` coupe le socket (`src/mux/client.rs:722-726`). Si plus de 64 Kio précèdent
`CloseWindow` et que le serveur a de la sortie à écrire, l'écriture échoue, `CloseWindow`
n'est jamais lu, et la fenêtre fermée reste **détachée** avec ses programmes en vie.

Vérifié sur Linux avec une paire de sockets Unix : après la fermeture du pair, l'écriture
échoue (`EPIPE`), mais les 150 000 octets déjà envoyés restent lisibles. La fin
(`0` ou `ECONNRESET`) n'arrive qu'ensuite.

Conception : l'erreur d'écriture ferme la sortie, la lecture décide de la fin.

- Nouveau champ `output_closed: bool` dans `Client` (`false` dans `accept`).
- `flush` : sur `BrokenPipe` ou `ConnectionReset`, pose `output_closed = true` et vide
  `out`. Les autres erreurs et `Ok(0)` gardent `closed = true`.
- `send` : ne met rien en file quand `output_closed`.
- `poll_set` : inchangé. `out` étant vide, seul `POLLIN` est demandé.
- `closed` est ensuite posé par `Client::read`, une fois le socket épuisé.

Pendant ces quelques tours, la fenêtre reste attachée dans le registre. La sortie de ses
panneaux va toujours au journal (`read_pane`), donc rien n'est perdu pour un
rattachement.

## Alternatives écartées

| Alternative | Raison |
|---|---|
| `VecDeque<u8>` dans le décodeur | Retirer le début est peu coûteux, mais l'en-tête et le contenu peuvent être coupés en deux tranches, et la mémoire reste à rendre à la main. |
| `bytes::BytesMut` | Une dépendance directe de plus pour un curseur de quelques lignes. |
| Décoder entre chaque `read`, en gardant la boucle jusqu'à `WouldBlock` | Borne le tampon, mais une fenêtre qui écrit sans arrêt bloque encore les autres. |
| Épuiser le socket dans `drop_closed_clients` | Réintroduit une lecture sans limite et un deuxième chemin de traitement des messages. |

## Conséquences vérifiées

- **Protocole** : aucun octet ne change. `HANDOFF_FORMAT` non plus : le décodeur ne fait
  pas partie de l'état transmis (`write_state`, ligne 850).
- **Passage à un nouveau binaire** (`Upgrade`) : les données non lues des autres
  connexions sont déjà perdues à l'`exec`. Avec la lecture bornée, il peut en rester
  un peu plus dans le socket à ce moment-là. Les messages qui précèdent `Upgrade` sur
  la même connexion sont toujours traités avant lui.
- **Gros messages** (`Patch` d'une image) : lus en plusieurs tours de 64 Kio, les autres
  descripteurs étant servis entre deux.
- **Fenêtre** : `src/mux/client.rs` ne change pas.
- **Pas couvert** : la file d'entrée d'un panneau dont le programme ne lit pas
  (`Pane::input`) reste sans limite, comme décidé dans le hors périmètre.

## Tests

Dans `src/mux/protocol.rs` (les tests existants du décodeur restent inchangés) :

1. **Garde-fou** : pousser un lot de trames ; après chaque `Some`, `buf.len()` n'a pas
   changé et `start` a avancé de la taille de la trame. Après `None`, `buf` est vide et
   `start` vaut 0. Le test échoue si un `drain` par trame revient.
2. **Trame coupée en fin de lot** : après `None`, `pending()` vaut la taille du morceau,
   `start` vaut 0, et la suite poussée rend la trame intacte.
3. **Mémoire rendue** : après une trame de 1 Mio suivie d'un début de trame, puis `None`,
   la capacité est repassée sous 1 Mio et le début de trame est intact.
4. **Pas de réallocation en régime courant** : sur plusieurs lots de 64 Kio, la capacité
   ne change plus après le premier.

Dans `src/mux/server/mod.rs`, sur un `Client` construit avec `UnixStream::pair()` :

5. **Lecture bornée** : le pair écrit 4 Kio, `read` avec un tampon de 1 Kio n'en prend que
   1 Kio (petites tailles, pour tenir dans le tampon de socket de macOS).
6. **Fin de connexion** : le pair écrit plusieurs Kio puis se ferme ; `send` et `flush`
   ne posent pas `closed` ; les `read` suivants rendent toutes les trames, puis `closed`
   passe à `true`. La file de sortie reste vide.

Les tests d'intégration `tests/mux_server.rs` et `tests/mux_client.rs` doivent passer sans
modification, notamment `closing_the_window_stops_its_programs_and_then_the_server` et
`a_client_that_disappears_without_detaching_leaves_its_window_detached`.

## Documentation

`docs/dev/architecture.md` :

- section « Multiplexing protocol » (lignes 1095-1098) : le décodeur avance un curseur,
  compacte une fois par lot et rend la mémoire d'une grosse trame ;
- section « Multiplexing server », puce « One thread » : au plus 64 Kio lus par client et
  par panneau à chaque tour, et une écriture qui échoue laisse lire ce que la fenêtre
  avait envoyé avant de se fermer.

Aucun changement visible par l'utilisateur : `docs/en`, `docs/fr`, les README et
`config.default.toml` ne sont pas concernés.

## Découpage en tâches d'implémentation

1. [#304](https://github.com/marmotz/graphene-term/issues/304) : `FrameDecoder` à curseur, compactage une fois par lot, mémoire rendue
   (section 1).
2. [#305](https://github.com/marmotz/graphene-term/issues/305) : lecture du serveur bornée par tour, et fin de connexion décidée par la
   lecture (sections 2 et 3, à livrer ensemble).

Les deux tâches sont indépendantes.
