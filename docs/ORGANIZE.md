# Organizar: mapear un disco, agrupar repositorios repetidos y consolidarlos
<!-- rev:011 (RFC 3339) 2026-11-14T10:32:53Z -->

Especificación de la capacidad **Organizar** de Sounding. Estado: **especificada** (2026-11-01); el slice 1 (identidad en el índice y `sounding duplicates`), el 2 (`sounding plan`,
`organize::plan`) y el 3 (`sounding apply`, `organize::apply`) están construidos desde 2026-11-12; falta la ventana (slice 4). Dos decisiones del operador (2026-11-12) enmiendan el texto original: ninguna
carpeta con guion bajo en el destino (R-1, R-2, R-11) y un solo archivo SQLite para todos los metadatos (R-12, R-19, R-20). El plan
por slices está en [`plans/2026-11-01-organize.md`](plans/2026-11-01-organize.md); la decisión que permite escribir en el
árbol destino es [`adr/0002-organize-writes-only-its-own-destination-tree.md`](adr/0002-organize-writes-only-its-own-destination-tree.md).

## 1. Qué hace para la persona

La persona tiene un disco con cientos de repositorios git, muchos clonados dos o tres veces para hacer una modificación
leve, y quiere terminar con **una carpeta por organización y un repositorio por proyecto**, sin perder ningún commit ni
ningún cambio sin confirmar que quedó en alguna copia.

Sounding:

1. **Mapea** el disco (o las carpetas ya añadidas) y lee de cada repositorio su `origin`, su HEAD, sus ramas, sus
   stashes y si tiene cambios sin confirmar.
2. **Agrupa** los repositorios que son el mismo proyecto y dice, de cada copia, qué tiene que las otras no tienen.
3. **Propone** un árbol `<destino>/<org>/<repo>` y, por grupo, cuál copia es la canónica y qué ramas aportará cada otra
   copia.
4. **Aplica** el plan si la persona lo pide: crea el árbol, trae a cada repositorio consolidado las ramas de todas sus
   copias (`copia/<ruta>/<rama>`), convierte en commit los cambios sin confirmar de cada copia, y registra en el índice de
   Sounding el informe con lo que ya es seguro borrar (R-19). **Nunca borra, nunca hace push, nunca escribe en las copias.**
5. La persona fusiona las ramas `copia/*` con sus herramientas y borra las copias a mano.

Medido en `B:\` el 2026-11-01 (`B:\git-inventory-2026-11-01.md`, generado por `B:\.scripts\00-A_scan_git_repos.go` y
`01-A_report_duplicates.go`): 721 repositorios, 109 organizaciones, 60 proyectos con más de un clone, 149 sin `origin`,
353 con cambios sin confirmar. La causa mayor son tres copias del mismo portátil antiguo (`B:\projects\laptop\`,
`B:\projects\others\Shared Drive_2\laptop\`, `B:\projects\projects\`).

## 2. Vocabulario

| Término | Significado |
|---|---|
| **Repositorio** | Una carpeta con `.git` (directorio o archivo) que el índice conoce. |
| **Proyecto** | El conjunto de repositorios que son el mismo trabajo. Clave: `origin` normalizado; sin `origin`, el id del primer commit de la historia (commit raíz). |
| **Copia** | Cada repositorio de un proyecto. |
| **Canónica** | La copia que se convierte en el repositorio consolidado. |
| **Aporte** | Lo que una copia tiene y la canónica no: commits propios por rama, stashes, cambios sin confirmar. |
| **Anidado** | Repositorio cuyo root está dentro del árbol de trabajo de otro repositorio indexado (submódulo, dependencia vendorizada, worktree enlazado). |
| **Destino** | La carpeta que la persona elige para el árbol consolidado. Única zona de escritura (ADR-0002). |

## 3. Reglas

### 3.1 Identidad de proyecto

- R-1 `origin` normalizado: minúsculas en host y owner, sin `.git` final, sin barra final, sin credenciales; `ssh://git@host/`,
  `git@host:` y `https://host/` se consideran iguales (`crates/domain/src/origin.rs`, `normalize_origin`). Todo host se
  trata como GitHub: la org es el owner (primer segmento de la ruta) y el repo el último, sea `github.com` u otro host
  (`codeberg.org`, un Gitea local `127.0.0.1:3000`, …). La clave del proyecto conserva el host (`github:inovacc/omni`,
  `codeberg.org:owner/repo`), así que dos hosts nunca se fusionan. La clave va en minúsculas, también el nombre del repo
  (el destino es Windows y no distingue mayúsculas); la carpeta del repo conserva la grafía de la canónica. Un `origin`
  sin host y owner (una ruta local) no da clave y se trata como sin `origin`. No existe carpeta `_otros`.
- R-2 Sin `origin`: la clave es el commit raíz (el commit sin padres alcanzable desde HEAD; con varios, el más antiguo).
  Un repositorio sin `origin` cuyo commit raíz es el de un proyecto CON `origin` entra a ese proyecto como una copia más
  (no es un caso de fork, R-4). Si su commit raíz coincide con el de proyectos de `origin` distinto, no se elige uno y se
  informa como *sin clasificar*. Los que no coinciden con ningún proyecto con `origin` se agrupan entre sí por commit
  raíz (clave `root:<commit>`). Si la historia está truncada por el límite de scan (`commits_truncated`,
  `crates/index/src/lib.rs:33`) o es un clon superficial, el repositorio no se agrupa y se informa como *sin clasificar*.
- R-3 Un repositorio anidado nunca entra en un grupo ni en el plan. Se lista aparte como anidado, con su padre.
  Anidado es el que el padre rastrea: un submódulo o una copia cuyos archivos están en el índice del padre. Uno dentro
  de la carpeta de otro que el padre no rastrea es un proyecto propio (2026-11-14: `B:\platform` es un repositorio y
  guarda 1552 clones `<org>\<repo>` que no rastrea). Si el padre no se puede leer, queda anidado. El escaneo busca
  también dentro de cada repositorio que encuentra, sin límite de profundidad por omisión.
- R-4 Dos repositorios con `origin` distinto pero el mismo commit raíz se informan como *posible fork* y no se agrupan. Solo cuenta para dos `origin` distintos: un
  repositorio sin `origin` con ese commit raíz no es un fork, se une al proyecto (R-2).

### 3.2 Aporte de cada copia

- R-5 Por cada rama local de la copia: los commits alcanzables desde ella que no son alcanzables desde ninguna rama de
  la canónica. Se calcula con los commits indexados (`commits.oid`, `commits.parents`); si alguna de las dos historias
  está truncada, el aporte se marca *desconocido* y la copia no se considera redundante. Con la historia
  truncada, el conteo es un mínimo («al menos N commits propios») y, sin ninguno probado, desconocido. El índice guarda los
  commits alcanzables desde HEAD: un commit que solo una rama no-HEAD de la canónica alcanza no se reconoce, así que el
  conteo puede sobrar pero nunca faltar, y *redundante* solo se dice cuando cada rama de la copia está dentro de la canónica.
- R-6 Cambios sin confirmar: lo que hoy devuelve `sounding status` (`crates/cli/src/lib.rs:216`), incluidos los
  archivos no rastreados y excluido lo ignorado. Cuenta y lista de rutas, más una **huella** (`dirty_hash`, R-20): el
  hash de las rutas relativas ordenadas con la clase de cambio y el hash de contenido de cada archivo, igual en dos
  copias exactamente cuando tienen los mismos cambios, en cualquier máquina y bajo cualquier raíz; nula si el árbol
  está limpio o no se pudo leer.
- R-7 Stashes: cada entrada de `refs/stash` con su mensaje y el id de su commit; dos stashes son el mismo cuando el id
  coincide.
- R-8 Una copia es **redundante** cuando su aporte es cero en todo: ninguna rama con commits propios, y su HEAD es
  alcanzable desde alguna rama de la canónica. Los cambios sin confirmar y los stashes cuentan como aporte solo si la
  canónica (o una copia ya contada) no los tiene idénticos: cambios sin confirmar son idénticos cuando tienen el mismo
  HEAD y la misma huella (R-6); un stash, cuando tiene el mismo id. Una copia con cambios sin confirmar y sin huella,
  frente a una canónica que también los tiene, es *desconocida*, nunca *redundante*.

### 3.3 Elección de la canónica

- R-9 La canónica es la copia cuyas ramas alcanzan al mayor número de commits del grupo; en empate, la que tiene el
  HEAD más reciente por fecha de committer; en nuevo empate, la ruta más corta.
- R-10 La persona puede fijar otra canónica en el plan antes de aplicar.

### 3.4 Árbol destino

- R-11 `<destino>/<org>/<repo>`, con `org` el owner de `origin` y `repo` su nombre (R-1: también para otro host). Sin
  `origin` (tras agrupar por commit raíz, R-2): `<destino>/<propietario>/<nombre-de-carpeta>`, con `<propietario>` la cuenta
  de la persona, que entra por una opción del plan: el operador eligió su cuenta `cuenta-propia` para estos (2026-11-12) y el
  código no la fija. El índice los registra como sin remoto (`origin` nulo). El destino no tiene carpetas con guion bajo.
  Colisión de nombre: sufijo `-2`, `-3`.
- R-12 El destino se rechaza si está dentro de un repositorio indexado o si una fuente está dentro de él. **Enmienda
  (2026-11-12):** un destino que ya contiene repositorios (p. ej. `D:\repos`, importado antes por scripts) se acepta aunque no
  esté registrado: R-23 impide sobrescribir nada y cada carpeta existente se compara con la fuente (§3.8). El destino se
  registra en el índice al aplicar (R-20).
- R-13 El repositorio consolidado nace como clone local de la canónica con **todas** sus ramas locales (no solo HEAD),
  sus tags, y `origin` igual al `origin` de la canónica. No se configura ningún upstream de push.

### 3.5 Ramas de las copias

- R-14 Cada rama local `<rama>` de una copia no canónica entra como `copia/<slug>/<rama>`, donde `<slug>` es la ruta
  de la copia relativa a la raíz del disco, en minúsculas, separadores y espacios a `-`, sin caracteres fuera de
  `[a-z0-9._-]`, máximo 60 caracteres (p. ej. `B:\projects\laptop\projects\omni` → `projects-laptop-projects-omni`).
  **Decidido (2026-11-12, el operador no eligió `1`, `2`, `3`): el slug.** Conserva de dónde salió cada rama y acaba en
  el nombre de la carpeta de la copia. En un destino ya existente, una rama de la canónica que falta entra con su
  propio nombre; si el nombre lo ocupa otra historia, como `copia/<slug-de-la-canónica>/<rama>`.
- R-15 Cada stash entra como `copia/<slug>/stash-<n>` apuntando al commit del stash.
- R-16 Si la copia tiene cambios sin confirmar, se construye un commit `wip: cambios sin confirmar en <ruta>` cuyo
  árbol es el árbol de trabajo de la copia (archivos rastreados modificados y no rastreados no ignorados), con padre el
  HEAD de la copia, autor y committer `Sounding Organizar <organizar@sounding.local>`, fecha de aplicación. Entra como
  `copia/<slug>/wip`. El árbol de trabajo de la copia se lee; nunca se escribe ni se le hace `git add`.
- R-17 Las ramas de la canónica conservan su nombre. Un `copia/<slug>/<rama>` cuyo target ya es alcanzable desde una
  rama de la canónica se crea igualmente (es barato y deja constancia), marcado *redundante* en el informe.
- R-18 Idempotencia: una ref ya existente con el mismo target se omite; con target distinto, no se toca y se informa.

### 3.6 Informe de aplicación

- R-19 El informe de aplicación es una tabla del índice de Sounding (`%LOCALAPPDATA%\Sounding\index.sqlite`), no un
  archivo del destino: el diario de cada corrida con fecha, raíces de scan, por proyecto la canónica y cada copia con sus
  ramas importadas y su aporte, la lista **"ya representadas en el destino, seguras de borrar"** (las copias redundantes
  y las que aportaron todo sin aporte *desconocido*), los anidados dejados en su sitio, los posibles forks, los sin
  clasificar y los errores. Su código es del slice 3.
- R-20 El destino queda registrado en el índice como propio de Sounding (tabla del índice: versión del formato, fecha,
  raíces y, por repositorio consolidado, la canónica y el hash del árbol de trabajo de cada copia cuyo wip se construyó,
  para R-18 y para rehacer el wip solo si cambió). No se escribe en el destino ningún archivo marcador ni informe: un
  solo archivo SQLite guarda todos los metadatos (operador, 2026-11-12). Su código es del slice 3.

### 3.8 Clases de origen y acciones del plan (2026-11-12)

`organize::plan` da a cada proyecto una acción (`crear`, `añadir ramas`, `ya está`, `recuperable`, `omitir`, `conflicto`), una
clase y un motivo. Medidas en `F:` el 2026-11-12:

| Clase | Qué es | Acción |
|---|---|---|
| `normal` | historia, con o sin `origin` | `crear` si el destino no existe: espejo de la canónica (todas sus ramas y etiquetas, HEAD, `origin` sin credenciales) más, de cada copia que aporta (no redundante), sus ramas con commits propios, sus stashes como `copia/<slug>/stash-<n>` y sus cambios sin confirmar como `copia/<slug>/wip` (R-14 a R-16). Los cambios sin confirmar de la canónica no se traen: la canónica nunca figura como segura de borrar |
| `sin_historia` | un `.git` sin objetos o vacío, o un repositorio sin commits, con archivos en el árbol | `crear` bajo `<propietario>/<carpeta>` (o `<org>/<repo>` si hay `origin`): un solo commit inicial en `main` con el árbol de trabajo menos `.git` y la tabla `SKIPPED_DIRS` |
| `recuperable` | `.git` con objetos y sin HEAD, refs ni config (`partial_recoverable`) | con al menos un commit, `recuperable` aplicable: destino `<propietario>/<carpeta>` (propietario sin `origin`, R-11); `apply` copia **todos** los objetos de la fuente al destino (también los commits de historia incompleta) y crea una rama `recuperado/<12 caracteres del commit>` por cada punta cuya historia completa (padres, árboles y blobs) está presente; HEAD sigue a la punta completa más nueva. Una punta con historia incompleta no tiene rama y el plan la nombra (`historia incompleta: falta <oid>`). Sin ningún commit, no se aplica y el plan da el motivo. `broken_refs` sigue sin recuperarse |
| `nada` | sin historia y sin archivos | `omitir` |
| `gitfile_roto`, `worktree_enlazado`, `desconocido` | gitfile hacia un gitdir ausente (worktrees de agentes), worktree enlazado, estado no clasificado | `omitir`, con el motivo |

Destino existente (R-23): si la carpeta de destino existe, nunca se sobrescribe. Se abre y se compara: de cada rama de las
fuentes, si su commit ya es alcanzable desde una rama local del destino no se hace nada; si no, se añade como rama. Sin
ramas que añadir, `ya está`; con ramas, `añadir ramas`; si no se puede leer, `conflicto`. Sin `origin`, una carpeta
existente del mismo nombre solo es el mismo proyecto si contiene su commit raíz; si no, el destino lleva `-2`, `-3`. Un
repositorio sin commit raíz conocido (historia truncada) no se agrupa y es su propio proyecto (`ruta:<raíz>`).

Destino reftable (2026-11-12): un destino cuyas refs están en `extensions.refstorage = reftable` no lo abre libgit2. `plan` lo detecta de forma explícita (libgit2 falla y el crate `github` lo abre como reftable; cualquier otro fallo sigue siendo `conflicto` con el mensaje de libgit2) y lo lee con el crate: las ramas y los nombres de ref con su `RefStore`, `has_commit` con su `odb` y `represented` con su `commit_reach` (`in_merge_bases`). La lógica del plan es la misma que con libgit2 (`DestRepo` con dos lectores). `apply` (`añadir ramas`) copia al almacén de objetos del destino, con el crate, los objetos alcanzables desde la punta de cada rama que el destino no tiene (se detiene en lo que ya tiene), crea cada `refs/heads/copia/...` con `Repository::create_ref` (solo crear: si ya existe en el mismo commit cuenta como "ya estaba", en otro commit no se toca) y la lee de vuelta. Límites: el crate no escribe reflog (no hay registro de la rama añadida en `git reflog`; el repositorio sigue siendo legible y `git fsck` limpio), no mueve ni borra refs, y el trabajo sin confirmar (`wip`) y las etiquetas no se traen a un destino reftable (el plan lo anota). Un `apply` suma una tabla al repositorio (`tables.list`); git la compacta en su siguiente escritura.

El apply escribe cada proyecto en pasos (`init`, `mirror`, `head`, `origin`, `refs:<fuente>`, `wip:<fuente>`, o `snapshot` y
`checkout`); cada paso se anota en la tabla `organize_journal` del índice antes (`started`) y después (`done` o `failed`),
verifica las refs que escribió contra las de la fuente, y una nueva corrida salta los pasos hechos cuyo resultado sigue en
el destino. Un fallo detiene solo ese proyecto. Una ref que existe con otro destino no se toca y se informa como conflicto.

### 3.9 Liberar una carpeta de origen (2026-11-14)

Operador, 2026-11-14: decidir si una carpeta de origen se puede borrar «tiene que ser una lógica del propio Sounding».
`organize::release(índice, plan, carpeta)` responde, sin borrar nada, si borrar la carpeta perdería algo:

- Cada repositorio bajo la carpeta (del plan, del índice y de las carpetas ilegibles) recibe un estado: `en el destino`
  (el plan lo da por `ya está`, o en `añadir ramas` ninguna ref a añadir sale de él), `falta` (`crear`, `conflicto`,
  `recuperable` con destino, o las refs suyas que el plan aún tiene que escribir, nombradas), `nada que guardar` (clase
  `nada`) o `desconocido` (ilegible, fuera del plan). Un worktree enlazado está `en el destino` si no tiene cambios sin
  confirmar (sus ramas viven en el repositorio principal) y `falta` si los tiene: Organizar no los trae.
- Un recorrido de la carpeta nombra las carpetas con `.git` que el índice no tiene y cuenta los archivos que están fuera de
  todo repositorio (con una muestra de rutas).
- De cada repositorio se nombran las entradas que git ignora (compilados, `.env`): no las guarda ningún repositorio, así
  que borrar la carpeta las pierde. No impiden el veredicto; se muestran para que la persona decida.

`releasable` es verdadero solo si todos los repositorios están `en el destino` o en `nada que guardar`, no hay carpetas con
`.git` fuera del índice, ni archivos fuera de repositorios, ni carpetas ilegibles. Borrar sigue siendo decisión de la
persona (R-23).

### 3.10 Unir copias en un repositorio existente (2026-11-14)

Operador, 2026-11-14: «trae todo aquí B:\platform\inovacc\lensr». Copias de un proyecto que la agrupación separa (otro
`origin`, otro commit raíz) se unen por decisión de la persona: `organize::join(índice, destino, fuentes)` hace un plan de un
solo ítem `añadir ramas` que trae de cada fuente sus ramas locales como `copia/<slug>/<rama>`, sus stashes y su trabajo sin
confirmar, con las mismas reglas que una copia de un proyecto (3.5); lo que el destino ya tiene no se trae, sus ramas no se
tocan y las etiquetas no se traen. Una fuente fuera del índice o un destino que no se abre rechazan el plan. `apply` lo
escribe como cualquier `añadir ramas`: solo en el destino. CLI: `sounding join <destino> <fuente>... [--apply] [--json]`.

### 3.7 Lo que nunca hace

- R-21 No escribe, no hace fetch dentro, no hace checkout, commit, stash ni borrado en ningún repositorio indexado.
- R-22 No hace push. No toca GitHub.
- R-23 No borra nada, ni siquiera en el destino: un destino existente se completa, no se limpia.

## 4. Superficies

| Superficie | Forma | Slice |
|---|---|---|
| Índice | columnas `origin`, `origin_key`, `root_commit`, `dirty_count`, `dirty_hash`, `stash_count`, `nested_in` en `repositories` y tabla `stashes` (migración nueva en `MIGRATIONS`, `crates/index/src/lib.rs`); `dirty_count` y `stash_count` son nulos hasta que un scan de esta versión los lee: nulo es desconocido, nunca cero | 1 |
| Índice | tablas del diario de aplicación y del destino registrado como propio (R-19, R-20) | 3 |
| CLI | `sounding duplicates [--json]`: grupos con copias, aporte y veredicto | 1 |
| CLI | `sounding organize --dest <carpeta> [--root <raíz>...] [--canonical <proyecto>=<ruta>] [--json]`: imprime el plan, no escribe | 2 |
| CLI | `sounding organize --dest <carpeta> --apply`: ejecuta el plan y escribe el informe | 3 |
| Ventana | pestaña **Organizar**: el plan como tabla por proyecto, selector de destino y de canónica, botón **Aplicar** con confirmación que repite lo que se va a escribir y lo que nunca se borra; progreso por repositorio | 4 |
| MCP | `list_duplicates` (solo lectura) y `organize_plan` (solo lectura) para agentes y Lumi; `organize_apply` **no** se expone a agentes | 4 |
| CLI | `sounding plan --dest <carpeta> [--json]` (solo lectura) y `sounding apply --dest <carpeta> [--only <org>/<repo>]` (escribe solo bajo el destino) | 2, 3 |
| Lumi | `organize_plan(dest)` (solo lectura) y `organize_apply(dest, only?)` (`Gated`: PIN activo y permiso de la persona), `crates/app/src/organize_tools.rs` | 2, 3 |
| Lumi | herramientas de solo lectura `add_folder(path, depth?)` (descubre e indexa con el código de `sounding scan`), `duplicates_report()` y `repository_states(path?)`; `crates/app/src/organize_tools.rs`. | 1 |
| Índice | columna `linked_worktree` y tabla `unreadable_repositories` (migración nueva): una carpeta con `.git` que no se pudo abrir se registra con su estado (`empty`, `partial_recoverable`: historia recuperable si hay objetos, `broken_refs`, `broken_gitfile`, `broken_lock`) en vez de descartarse; clasifica `git::diagnose` | 1 |
| CLI y Lumi | `sounding release <carpeta> --dest <destino> [--json]` y `organize_release(folder, dest)` (solo lectura): si la carpeta se puede liberar y qué la retiene (3.9) | 9 |
| CLI | `sounding states [ruta] [--json]`: repositorios del índice por estado (con origin, sin origin con commits, sin commits, worktree enlazado) y carpetas ilegibles por estado | 1 |
| Scan | `sounding scan <disco> --depth 0` significa sin límite de profundidad (hoy el tope es 3, `crates/cli/src/lib.rs:34`), saltando `$RECYCLE.BIN`, `System Volume Information`, `node_modules`, `target`, `.stversions`, `Trash` (tabla `SKIPPED_DIRS`, la única; un gitfile hacia un gitdir ausente no se salta: se registra como `broken_gitfile` y no se importa), y sin entrar en el árbol de un repositorio ya encontrado (`discover`, `crates/git/src/lib.rs:126`, ya lo hace) | 1 |

## 5. Formato JSON de `duplicates` y `organize` (contrato para la UI y los agentes)

```json
{
  "generated_at": "2026-11-01T04:20:02Z",
  "roots": ["B:\\projects"],
  "projects": [
    {
      "key": "github:inovacc/omni",
      "org": "inovacc",
      "repo": "omni",
      "destination": "B:\\repositorios\\inovacc\\omni",
      "canonical": "B:\\projects\\projects\\omni",
      "copies": [
        {
          "root": "B:\\projects\\laptop\\projects\\omni",
          "slug": "projects-laptop-projects-omni",
          "head": "579a07343c…",
          "branches": [{ "name": "main", "own_commits": 99, "target_ref": "copia/projects-laptop-projects-omni/main" }],
          "stashes": 1,
          "dirty": 1367,
          "verdict": "aporta",
          "reasons": ["99 commits propios en main", "1 stash", "1367 archivos sin confirmar"]
        }
      ]
    }
  ],
  "nested": [{ "root": "B:\\inovacc-core\\warden\\crates", "parent": "B:\\inovacc-core\\warden" }],
  "possible_forks": [],
  "unclassified": [{ "root": "…", "reason": "historia truncada" }]
}
```

`verdict` ∈ `redundante` | `aporta` | `desconocido`. En el slice 1 `duplicates` no tiene `roots`, `destination` ni
`target_ref`, y añade `canonical_head`, `canonical_dirty` y `canonical_stashes` al proyecto; `org` es `null` sin `origin`;
`stashes`, `dirty` y `own_commits` son `null` cuando no se pudieron leer o contar. En `organize --apply`, cada copia añade `imported: [refs]`,
`skipped: [refs]`, `conflicts: [refs]`.

## 6. Datos reales para probar (en esta máquina, 2026-11-01)

| Proyecto | Copias | Lo que debe salir |
|---|---|---|
| inovacc/omni | `B:\projects\projects\omni` (HEAD ff86e165, 2026-06-20, 39 ramas locales), `B:\projects\laptop\projects\omni` y `B:\projects\others\Shared Drive_2\laptop\projects\omni` (HEAD 579a0734, 99 ahead, 1367 sucios, 1 stash) | canónica `projects\projects` si contiene a 579a0734; si no, aporte de 99 commits propios en las dos copias laptop, que entre sí son idénticas |
| inovacc/togo | tres copias con el mismo HEAD 89632ae2, 237 ahead del remoto; sucios 1408, 1408 y 60 | ninguna rama con commits propios; las tres con wip; canónica la de 60 sucios por R-9 empate → ruta más corta |
| cuenta-propia/weaver | `projects\projects\weaver` (rama `chore/next-steps-2026-07-01-b`, 5 ramas locales) y `Shared Drive_2\laptop\projects\weaver` (main 308 ahead, 1289 sucios) | aporte real en ambas; nadie redundante |
| inovacc/tse-data | `B:\golang\tse-data` y `B:\golang\tse-data-parquet`, mismo HEAD, ramas distintas | mismo proyecto, dos ramas, ninguna redundante por sucios |
| inovacc/crates | 13 copias, 12 anidadas | solo `B:\rust\inovacc-crates` y `B:\inovacc\crates` entran al grupo; el resto en `nested` |
| sin origin | 149 | se agrupan por commit raíz (los que lo comparten con un proyecto con `origin` se unen a él, R-2); van a `<destino>/<propietario>/<carpeta>` (R-11) |

## 7. Fuera de alcance

- Fusionar las ramas `copia/*` en `main`: lo hace la persona.
- Borrar las copias: lo hace la persona con la lista del informe.
- Mover el árbol destino a otro disco, o publicar en GitHub.
- Repositorios bare, o con `.git` archivo cuyo `gitdir` apunta fuera del disco escaneado.

## 8. Dependencia de git (recuperación)

La lectura de una carpeta con solo `objects/` (listar objetos, puntas, primer objeto que falta, copiar objetos) está en el crate `github` (`src/git/partial.rs`, rama `feat/partial-objects`, fila P1 de su `PORT-TRACK.md`), no en Sounding: `crates/organize` lo usa con una dependencia de ruta (`Cargo.toml` raíz, `github`) a `B:\platform\inovacc-shared\github-integ` (rama `integ/sounding` del crate: `feat/partial-objects` más la lectura y la creación de refs reftable, filas 10 y 11 de su `PORT-TRACK.md`). Las refs y el checkout del destino usan el código de apply ya existente.
