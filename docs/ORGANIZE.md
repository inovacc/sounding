# Organizar: mapear un disco, agrupar repositorios repetidos y consolidarlos
<!-- rev:004 (RFC 3339) 2026-11-12T06:38:58Z -->

Especificación de la capacidad **Organizar** de Sounding. Estado: **especificada** (2026-11-01); el slice 1 (identidad en el índice y `sounding duplicates`) se construye desde
2026-11-12 y el resto no está construido. Dos decisiones del operador (2026-11-12) enmiendan el texto original: ninguna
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
353 con cambios sin confirmar. La causa mayor son tres copias del mismo portátil antiguo (`B:\projects\acer\`,
`B:\projects\others\My Drive_2\acer\`, `B:\projects\projects\`).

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
  de la persona, que entra por una opción del plan: el operador eligió su cuenta `dyammarcano` para estos (2026-11-12) y el
  código no la fija. El índice los registra como sin remoto (`origin` nulo). El destino no tiene carpetas con guion bajo.
  Colisión de nombre: sufijo `-2`, `-3`.
- R-12 El destino se rechaza si está dentro de un repositorio indexado, o si contiene un repositorio y no está registrado
  como destino propio de Sounding en el índice (R-20, ADR-0002 regla 3).
- R-13 El repositorio consolidado nace como clone local de la canónica con **todas** sus ramas locales (no solo HEAD),
  sus tags, y `origin` igual al `origin` de la canónica. No se configura ningún upstream de push.

### 3.5 Ramas de las copias

- R-14 Cada rama local `<rama>` de una copia no canónica entra como `copia/<slug>/<rama>`, donde `<slug>` es la ruta
  de la copia relativa a la raíz de scan, en minúsculas, separadores y espacios a `-`, sin caracteres fuera de
  `[a-z0-9._-]`, máximo 60 caracteres (p. ej. `B:\projects\acer\projects\omni` → `projects-acer-projects-omni`).
  **Decisión abierta para el operador:** la alternativa dicha en voz alta el 2026-11-01 fue `1`, `2`, `3`; el slug
  conserva de dónde salió cada rama, el número no. El plan usa el slug mientras no se decida lo contrario.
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
| Lumi | herramientas de solo lectura `add_folder(path, depth?)` (descubre e indexa con el código de `sounding scan`), `duplicates_report()` y `repository_states(path?)`; `crates/app/src/organize_tools.rs`. No existe ninguna herramienta del plan ni de la aplicación (cortes 2 y 3) | 1 |
| Índice | columna `linked_worktree` y tabla `unreadable_repositories` (migración nueva): una carpeta con `.git` que no se pudo abrir se registra con su estado (`empty`, `partial_recoverable`: historia recuperable si hay objetos, `broken_refs`, `broken_gitfile`, `broken_lock`) en vez de descartarse; clasifica `git::diagnose` | 1 |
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
          "root": "B:\\projects\\acer\\projects\\omni",
          "slug": "projects-acer-projects-omni",
          "head": "579a07343c…",
          "branches": [{ "name": "main", "own_commits": 99, "target_ref": "copia/projects-acer-projects-omni/main" }],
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
| inovacc/omni | `B:\projects\projects\omni` (HEAD ff86e165, 2026-06-20, 39 ramas locales), `B:\projects\acer\projects\omni` y `B:\projects\others\My Drive_2\acer\projects\omni` (HEAD 579a0734, 99 ahead, 1367 sucios, 1 stash) | canónica `projects\projects` si contiene a 579a0734; si no, aporte de 99 commits propios en las dos copias acer, que entre sí son idénticas |
| inovacc/togo | tres copias con el mismo HEAD 89632ae2, 237 ahead del remoto; sucios 1408, 1408 y 60 | ninguna rama con commits propios; las tres con wip; canónica la de 60 sucios por R-9 empate → ruta más corta |
| dyammarcano/weaver | `projects\projects\weaver` (rama `chore/next-steps-2026-07-01-b`, 5 ramas locales) y `My Drive_2\acer\projects\weaver` (main 308 ahead, 1289 sucios) | aporte real en ambas; nadie redundante |
| inovacc/tse-data | `B:\golang\tse-data` y `B:\golang\tse-data-parquet`, mismo HEAD, ramas distintas | mismo proyecto, dos ramas, ninguna redundante por sucios |
| inovacc/crates | 13 copias, 12 anidadas | solo `B:\rust\inovacc-crates` y `B:\inovacc\crates` entran al grupo; el resto en `nested` |
| sin origin | 149 | se agrupan por commit raíz (los que lo comparten con un proyecto con `origin` se unen a él, R-2); van a `<destino>/<propietario>/<carpeta>` (R-11) |

## 7. Fuera de alcance

- Fusionar las ramas `copia/*` en `main`: lo hace la persona.
- Borrar las copias: lo hace la persona con la lista del informe.
- Mover el árbol destino a otro disco, o publicar en GitHub.
- Repositorios bare, o con `.git` archivo cuyo `gitdir` apunta fuera del disco escaneado.
