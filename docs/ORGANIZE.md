# Organizar: mapear un disco, agrupar repositorios repetidos y consolidarlos
<!-- rev:002 (RFC 3339) 2026-11-07T19:14:09Z -->

Especificación de la capacidad **Organizar** de Sounding. Estado: **especificada, no construida** (2026-11-01;
ampliada el 2026-11-07 con comprimidos, copias sin git, binarios de release, el nombre de las ramas por tipo de copia y
el registro de retiro, secciones 3.8 a 3.10 y 8). El plan por slices está en
[`plans/2026-11-01-organize.md`](plans/2026-11-01-organize.md) (slices 1-4) y en la sección 8 de este documento
(slice 5). Donde el plan del 2026-11-01 nombra refs `copia/<slug>/…`, rigen los nombres de R-14 a R-17 de esta
versión (`import/`, `stash/`, `wip/`), y un ref de una copia ya contenida no se crea. La decisión que permite escribir
en el árbol destino es
[`adr/0002-organize-writes-only-its-own-destination-tree.md`](adr/0002-organize-writes-only-its-own-destination-tree.md).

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
   copias (`import/<origen>/<rama>`, `stash/…`, `wip/…`, `archive/…`, `snapshot/…`, sección 3.5), convierte en commit
   los cambios sin confirmar de cada copia, y escribe un informe con lo que ya es seguro borrar. **Nunca borra, nunca
   hace push, nunca escribe en las copias.** Una copia que no aporta nada no crea rama: queda anotada en el registro.
5. La persona fusiona las ramas importadas con sus herramientas y, al final, borra las copias a mano con la lista del
   registro (sección 3.10). Nada se borra antes de ese paso.

Los comprimidos (`7z`, `zip`, `tar`, `rar`), los git bundles y las carpetas de proyecto sin `.git` son copias como las
demás (sección 3.8): un `weaver 06302026.7z` con un `.git` dentro acaba como rama del mismo `dyammarcano/weaver`.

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

- R-1 `origin` normalizado: minúsculas en host y owner, sin `.git` final, sin barra final, `ssh://git@host/`, `git@host:`
  y `https://host/` se consideran iguales. Solo se normaliza el host `github.com` con owner y nombre
  (`crates/git/src/lib.rs:174`, `github_repository`, ya parsea las dos formas); otro host conserva su URL normalizada
  completa como clave y la org `_otros/<host>`.
- R-2 Sin `origin`: la clave es el commit raíz (el commit sin padres alcanzable desde HEAD). Si la historia está
  truncada por el límite de scan (`commits_truncated`, `crates/index/src/lib.rs:33`), el repositorio no se agrupa y se
  informa como *sin clasificar*.
- R-3 Un repositorio anidado nunca entra en un grupo ni en el plan. Se lista aparte como anidado, con su padre.
- R-4 Dos repositorios con `origin` distinto pero el mismo commit raíz se informan como *posible fork* y no se agrupan.

### 3.2 Aporte de cada copia

- R-5 Por cada rama local de la copia: los commits alcanzables desde ella que no son alcanzables desde ninguna rama de
  la canónica. Se calcula con los commits indexados (`commits.oid`, `commits.parents`); si alguna de las dos historias
  está truncada, el aporte se marca *desconocido* y la copia no se considera redundante.
- R-6 Cambios sin confirmar: lo que hoy devuelve `sounding status` (`crates/cli/src/lib.rs:216`), incluidos los
  archivos no rastreados y excluido lo ignorado. Cuenta y lista de rutas.
- R-7 Stashes: cada entrada de `refs/stash` con su mensaje.
- R-8 Una copia es **redundante** cuando su aporte es cero en todo: ninguna rama con commits propios, sin stash, sin
  cambios sin confirmar, y su HEAD es alcanzable desde alguna rama de la canónica.

### 3.3 Elección de la canónica

- R-9 La canónica es la copia cuyas ramas alcanzan al mayor número de commits del grupo; en empate, la que tiene el
  HEAD más reciente por fecha de committer; en nuevo empate, la ruta más corta.
- R-10 La persona puede fijar otra canónica en el plan antes de aplicar.

### 3.4 Árbol destino

- R-11 `<destino>/<org>/<repo>`, con `org` el owner de `origin` y `repo` su nombre. Sin `origin`: `<destino>/_sin-origin/<nombre-de-carpeta>`;
  colisión de nombre: sufijo `-2`, `-3`.
- R-12 El destino se rechaza si está dentro de un repositorio indexado, o si contiene un repositorio sin el marcador
  `.sounding-organize.json` de Sounding (ADR-0002 regla 3).
- R-13 El repositorio consolidado nace como clone local de la canónica con **todas** sus ramas locales (no solo HEAD),
  sus tags, y `origin` igual al `origin` de la canónica. No se configura ningún upstream de push.

### 3.5 Ramas de las copias

- R-14 Cada rama local `<rama>` de una copia no canónica entra como `import/<origen>/<rama>`, donde `<origen>` es la
  ruta de la copia relativa a la raíz de scan, en minúsculas, separadores y espacios a `-`, sin caracteres fuera de
  `[a-z0-9._-]`, máximo 60 caracteres (p. ej. `B:\projects\acer\projects\omni` → `projects-acer-projects-omni`).
  *Decidido por el operador el 2026-11-07* (aprobó la ilustración
  [Consolidación de weaver](https://claude.ai/artifact/KYJ9Twyo7MD67jzcUSc6bW)): un prefijo por tipo de copia
  (`import/`, `stash/`, `wip/`, `archive/`, `snapshot/`) y el origen en el nombre; el `copia/<slug>/…` y la numeración
  `1`, `2`, `3` del 2026-11-01 quedan descartados. En la ventana, la persona puede acortar un `<origen>` antes de
  aplicar (en la corrida a mano del 2026-11-07 se usaron `b-projects` y `drive-acer`).
- R-15 Cada stash entra como `stash/<origen>/<n>` apuntando al commit del stash, también los de la canónica.
- R-16 Si una copia tiene cambios sin confirmar, se construye un commit `wip: cambios sin confirmar en <ruta>` cuyo
  árbol es el árbol de trabajo de la copia (archivos rastreados modificados y no rastreados no ignorados), con padre el
  HEAD de la copia, autor y committer `Sounding Organizar <organizar@sounding.local>`, fecha de aplicación. Entra como
  `wip/<origen>`, también para la canónica. El árbol de trabajo de la copia se lee; nunca se escribe ni se le hace
  `git add`: el índice temporal y los objetos viven en el destino.
  - R-16a En una copia **no canónica**, los archivos rastreados que faltan del árbol de trabajo no entran en el wip:
    son, en lo medido, archivos que una copia por Google Drive perdió (en `B:\projects\others\My Drive_2\` 1.284 de los
    1.289 cambios de `weaver` son borrados). Se cuentan en el registro. En la canónica sí entran, como borrados.
  - R-16b Un wip cuyo árbol, quitados los regenerables (R-26), es igual al árbol de su HEAD no se crea.
- R-17 Las ramas de la canónica conservan su nombre. Un ref de copia cuyo target ya es alcanzable desde una rama del
  repositorio consolidado **no se crea**: el registro (R-31) anota la fuente como *contenida en `<rama>`* con el
  commit. *Cambio del 2026-11-07*: antes se creaba igualmente, marcado redundante.
- R-18 Idempotencia: una ref ya existente con el mismo target se omite; con target distinto, no se toca y se informa.

### 3.6 Informe de aplicación

- R-19 `<destino>/ORGANIZE-REPORT.md` (registro puntual, sin rev tag) con: fecha, raíces de scan, por proyecto la
  canónica y cada copia con sus ramas importadas y su aporte, la lista **"ya representadas en el destino, seguras de
  borrar"** (las copias redundantes y las que aportaron todo sin aporte *desconocido*), la lista de anidados dejados en
  su sitio, los posibles forks, los sin clasificar y los errores.
- R-20 `<destino>/.sounding-organize.json`: marcador con versión del formato, fecha, raíces y, por repositorio
  consolidado, la canónica y el hash del árbol de trabajo de cada copia cuyo wip se construyó (para R-18 y para
  rehacer el wip solo si cambió).

### 3.7 Lo que nunca hace

- R-21 No escribe, no hace fetch dentro, no hace checkout, commit, stash ni borrado en ningún repositorio indexado.
- R-22 No hace push. No toca GitHub.
- R-23 No borra nada, ni siquiera en el destino: un destino existente se completa, no se limpia. Única excepción: el
  área de trabajo `<destino>/_staging/` que la propia Organizar crea al extraer un comprimido (R-25), que se vacía
  cuando los refs de ese comprimido quedaron escritos y comprobados; el comprimido original sigue intacto.

### 3.8 Comprimidos, bundles y copias sin git

- R-24 **Qué se busca.** Bajo las raíces de scan, los archivos `.7z`, `.zip`, `.tar`, `.tgz`, `.tar.gz`, `.tar.xz`,
  `.tar.zst` y `.rar` de 1 MiB o más, y los git bundles (`.bundle`). No se baja a `node_modules`, `target`, `.git` ni
  a los demás regenerables de R-26. Un comprimido dentro de otro se lista en el informe y no se abre (v1).
- R-25 **Cómo se mira dentro.** Se lee solo el índice del comprimido (sin extraer) y se buscan raíces de proyecto: una
  carpeta con `.git/`, o con un manifiesto (`go.mod`, `Cargo.toml`, `package.json`, `pyproject.toml`, `setup.py`,
  `pom.xml`, `build.gradle(.kts)`, `CMakeLists.txt`, `composer.json`). Se queda la raíz más externa, como en el disco.
  De cada raíz git se leen del comprimido, sin extraer el resto, `.git/config` (para `origin`) y `.git/HEAD`. Para
  importar, se extrae **solo esa raíz**, sin los regenerables, a `<destino>/_staging/<id>/` y se trata como una copia
  git más; los refs entran como `archive/<origen>/<rama>`, donde `<origen>` es el nombre del comprimido con la regla de
  R-14 (p. ej. `weaver 06302026.7z` → `weaver-06302026`), y su wip como `wip/<origen>`.
- R-25a **Memoria.** Un comprimido a la vez; el índice se recorre en streaming y solo se retienen las raíces candidatas,
  nunca la lista completa de entradas. Medido el 2026-11-07: listar `B:\projects\D.7z` (66 GB, 1,7 millones de
  entradas) con `7z l` y otros dos comprimidos en paralelo llevó la máquina de 13,6 a 3,8 GiB libres e interrumpió
  una compilación de otra sesión. La extracción a `_staging` pasa por el turno de compilación de la máquina cuando el
  comprimido pasa de 1 GB.
- R-25b **Bundles.** Un git bundle es una copia git: sus heads (`git bundle list-heads`) entran como
  `import/<origen>/<rama>` si el repositorio consolidado no los contiene.
- R-26 **Regenerables.** Nunca entran en un wip, un snapshot ni un `_staging`: `node_modules`, `target`, `.venv`,
  `venv`, `__pycache__`, `.next`, `.gradle`, `.turbo`, `.cache`, `.pytest_cache`, `.mypy_cache`, `.ruff_cache`,
  `.parcel-cache`, `.nuxt`, `.svelte-kit`, `.gocache`, `.gotmp`, y lo que el `.gitignore` del proyecto ignora. Se
  cuentan en el registro con su tamaño.
- R-27 **Carpeta o comprimido sin `.git`.** Una raíz con manifiesto y sin `.git` se convierte en un commit cuyo árbol
  son sus archivos (sin regenerables), fecha = la modificación más reciente de esos archivos, autor Sounding Organizar,
  mensaje `snapshot de <ruta>`. Identidad del proyecto, por orden: el `origin` de un repositorio con el mismo nombre de
  carpeta cuyo árbol de algún commit es idéntico al snapshot (entonces es *contenida*, no crea rama); si no, el mismo
  nombre de carpeta que un repositorio del grupo, y entra como `snapshot/<origen>` sin padre (rama huérfana); si no,
  un proyecto nuevo en `<destino>/_sin-origin/<nombre>`. Buscar el commit más parecido como padre queda para después
  (sección 8).
- R-28 **Binarios de release.** Un comprimido sin raíz de proyecto cuyo nombre contiene el nombre de un repositorio
  del grupo y una versión o un commit (`weaver-windows-amd64-v1.5.4-dev.41.g530a79d2.zip`) no crea rama: se **copia**
  a `<destino>/_archives/<org>/<repo>/` con su hash comprobado, y si el nombre trae `g<hex>` y ese commit existe, se
  crea el tag `v<versión>` sobre él cuando no existe ya. Un comprimido sin raíz de proyecto y sin repositorio asociado
  (ISOs, instaladores, takeouts) se lista como *no es proyecto* y no se toca.
- R-29 **Comprimido que repite una carpeta.** Cuando las entradas de un comprimido coinciden en ruta y tamaño con una
  carpeta del disco (p. ej. `B:\projects\others\My Drive_2.zip` y la carpeta `My Drive_2` a su lado), el informe lo
  dice con el porcentaje de coincidencia y las rutas que solo están en el comprimido; esas son las únicas que se
  extraen e importan.

### 3.9 Proyectos sin remoto y de terceros

- R-30 La org de un repositorio sin `origin` se toma, si existe, del segmento de su ruta que coincide con una org
  conocida del scan (p. ej. `…\stone-payments\X` → `stone-payments`); si no, `_sin-origin` (R-11). **Decisión abierta
  para el operador (D-2):** separar los clones de organizaciones ajenas en `<destino>/upstream/<org>/<repo>` para que la
  raíz del destino muestre solo las organizaciones propias y de trabajo. El 2026-11-07 se contaron 83 organizaciones
  en `B:\projects`, de ellas unas 75 de terceros con 1 a 3 clones cada una. Mientras no se decida, R-11 sin cambios.

### 3.10 Registro y retiro

- R-31 **Registro.** `<destino>/_ledger/consolidation.csv`, una fila por fuente (carpeta, comprimido, bundle, binario),
  con columnas `date, repo, source, kind, result, refs, evidence`. `kind` ∈ `git-canonical`, `git-copy`, `worktree`,
  `archive`, `bundle`, `snapshot`, `release-binary`, `not-project`; `result` ∈ `imported`, `contained`, `copied`,
  `not-project`, `error`. `evidence` dice cómo se comprobó: refs comparados uno a uno, commit contenido en qué rama,
  hash de archivo igual, borrados de Drive no importados, regenerables omitidos. Se añade, nunca se reescribe.
- R-32 **Lista de retiro.** El informe (R-19) lista como *segura de retirar* una fuente solo si su fila es `imported`,
  `contained` o `copied` con la comprobación hecha, y ninguna fila suya es `error`. Una carpeta que contiene una fuente
  no retirable no es retirable.
- R-33 **Retiro.** Sounding no borra fuentes (ADR-0002 regla 4): la persona borra con la lista, al final, cuando
  revisó el destino. La ventana puede abrir el Explorador en cada ruta; no ofrece un botón de borrado.

## 4. Superficies

| Superficie | Forma | Slice |
|---|---|---|
| Índice | columnas `origin`, `origin_key`, `root_commit`, `dirty_count`, `stash_count`, `nested_in` en `repositories` (migración nueva en `MIGRATIONS`, `crates/index/src/lib.rs:26`) | 1 |
| CLI | `sounding duplicates [--json]`: grupos con copias, aporte y veredicto | 1 |
| CLI | `sounding organize --dest <carpeta> [--root <raíz>...] [--canonical <proyecto>=<ruta>] [--json]`: imprime el plan, no escribe | 2 |
| CLI | `sounding organize --dest <carpeta> --apply`: ejecuta el plan y escribe el informe | 3 |
| Ventana | pestaña **Organizar**: el plan como tabla por proyecto, selector de destino y de canónica, botón **Aplicar** con confirmación que repite lo que se va a escribir y lo que nunca se borra; progreso por repositorio | 4 |
| MCP | `list_duplicates` (solo lectura) y `organize_plan` (solo lectura) para agentes y Lumi; `organize_apply` **no** se expone a agentes | 4 |
| Índice | tablas `archives` (ruta, tamaño, tipo, mtime, error) y `archive_roots` (archivo, ruta interna, nombre, git, origin, HEAD, archivos, bytes) | 5 |
| CLI | `sounding archives [--json]`: comprimidos y bundles con sus raíces de proyecto, sin extraer | 5 |
| CLI | `sounding organize` incluye en el plan los `archive/`, `snapshot/`, binarios de release y *no es proyecto*; `--apply` escribe `_staging`, `_archives` y `_ledger` | 5 |
| Scan | `sounding scan <disco> --depth 0` significa sin límite de profundidad (hoy el tope es 3, `crates/cli/src/lib.rs:34`), saltando `$RECYCLE.BIN`, `System Volume Information`, `node_modules`, `target`, y sin entrar en el árbol de un repositorio ya encontrado (`discover`, `crates/git/src/lib.rs:126`, ya lo hace) | 1 |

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
          "branches": [{ "name": "main", "own_commits": 99, "target_ref": "import/projects-acer-projects-omni/main" }],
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

`verdict` ∈ `redundante` | `aporta` | `desconocido`. En `organize --apply`, cada copia añade `imported: [refs]`,
`skipped: [refs]`, `conflicts: [refs]`. Desde el 2026-11-07 cada copia lleva también `kind` (los valores de R-31) y,
para un comprimido, `archive` (ruta del comprimido) y `inner_root` (ruta dentro de él).

## 6. Datos reales para probar (en esta máquina, 2026-11-01)

| Proyecto | Copias | Lo que debe salir |
|---|---|---|
| inovacc/omni | `B:\projects\projects\omni` (HEAD ff86e165, 2026-06-20, 39 ramas locales), `B:\projects\acer\projects\omni` y `B:\projects\others\My Drive_2\acer\projects\omni` (HEAD 579a0734, 99 ahead, 1367 sucios, 1 stash) | canónica `projects\projects` si contiene a 579a0734; si no, aporte de 99 commits propios en las dos copias acer, que entre sí son idénticas |
| inovacc/togo | tres copias con el mismo HEAD 89632ae2, 237 ahead del remoto; sucios 1408, 1408 y 60 | ninguna rama con commits propios; las tres con wip; canónica la de 60 sucios por R-9 empate → ruta más corta |
| dyammarcano/weaver | `projects\projects\weaver` (rama `chore/next-steps-2026-07-01-b`, 6 ramas, 1 stash, 26 cambios), `My Drive_2\acer\projects\weaver` (main `4585fb0180`, 1 stash, 1.289 cambios), `projects\projects\weaver 06302026.7z` (`.git` dentro, `main`), `downloads\weaver-windows-amd64-v1.5.4-dev.41.g530a79d2.zip` | **Resultado de referencia**, hecho a mano el 2026-11-07 con `B:\.scripts\03-B_consolidate_weaver.ps1` en `V:\dyammarcano\weaver`: las 6 ramas y 13 tags de la canónica con el mismo target (19 refs comparados, 0 diferencias), `stash/b-projects/0` = `4263c02fa0`, `wip/b-projects` = `8d5e71fa9d` con 26 archivos; la copia de Drive *contenida* (su main en `chore/next-steps-2026-07-01-b`, su stash igual al de la canónica, 1.284 borrados de Drive no importados, `.idea`, `bin`, `dev\null\*.test.exe`, `web-app\dist` y `node_modules` omitidos); el zip copiado a `V:\_archives\dyammarcano\weaver\` con sha256 igual y tag `v1.5.4-dev.41` → `530a79d2`. El 7z, pendiente del turno de la máquina. Sounding debe producir los mismos refs |
| comprimidos de `B:\projects` (2026-11-07) | `D.7z` (66 GB, 1,7 M entradas; copia antigua de `B:\projects` desde D:), `others\My Drive_2.zip` (24 GB), `acer\projects\*.zip` y `projects\projects\*.zip` (los mismos nombres: `lensr.zip`, `unravel.zip`, `lensr_old.zip`, `offlinebay.zip`…) | `D.7z`: de sus carpetas de primer nivel solo `jni_gateway` (16 GB, casi todo `target`), `herald`, `data_backup` y `ai-job-search-BACKUP-20260806-185037.bundle` no existen ya en `B:\projects` (`herald` vive en `B:\monorepo\apps\herald`); `My Drive_2.zip` repite la carpeta extraída a su lado (R-29); los zips de `acer\projects` y `projects\projects` se agrupan por su contenido |
| inovacc/tse-data | `B:\golang\tse-data` y `B:\golang\tse-data-parquet`, mismo HEAD, ramas distintas | mismo proyecto, dos ramas, ninguna redundante por sucios. *2026-11-07:* las dos rutas ya no existen; el proyecto está en `B:\platform\inovacc\tse-data` (el índice de almanac aún las lista) |
| inovacc/crates | 13 copias, 12 anidadas | solo `B:\rust\inovacc-crates` y `B:\inovacc\crates` entran al grupo; el resto en `nested` |
| sin origin | 149 | van a `_sin-origin/`, agrupados solo por commit raíz |

## 7. Fuera de alcance

- Fusionar las ramas importadas (`import/*`, `wip/*`, `stash/*`, `archive/*`, `snapshot/*`) en `main`: lo hace la persona.
- Borrar las copias: lo hace la persona con la lista del informe.
- Mover el árbol destino a otro disco, o publicar en GitHub.
- Repositorios bare, o con `.git` archivo cuyo `gitdir` apunta fuera del disco escaneado.
- Abrir comprimidos dentro de comprimidos; buscar el commit más parecido como padre de un snapshot (R-27).

## 8. Slice 5: comprimidos, bundles, snapshots y binarios (2026-11-07)

Va después de los slices 1-4 del plan, con las mismas reglas de trabajo (plan, sección 0). Necesita `--apply` del
slice 3.

**Señal de hecho.** `sounding archives --root B:\projects\projects` lista `weaver 06302026.7z` con una raíz git
`weaver`, `origin` `https://github.com/dyammarcano/weaver.git` y HEAD `main`, sin extraer nada y sin pasar de 1 GiB de
memoria propia. Después, `sounding organize --dest <prueba> --root B:\projects\projects --root "B:\projects\others\My Drive_2\acer\projects" --root B:\projects\downloads --apply`
produce en `<prueba>\dyammarcano\weaver` los mismos refs que `V:\dyammarcano\weaver` (sección 6) más el
`archive/weaver-06302026/main` que corresponda (o la fila *contenida* si su `main` ya está), y
`<prueba>\_ledger\consolidation.csv` con una fila por cada una de las cuatro fuentes. Las fuentes en B: siguen con los
mismos bytes bajo `.git` y el mismo `status --porcelain` que antes (test de integridad del slice 3, ampliado a los
comprimidos: su hash no cambia).

**Piezas.**

| Pieza | Qué |
|---|---|
| `crates/organize/src/archive.rs` (nuevo) | listar en streaming (R-25, R-25a), raíces de proyecto, leer `.git/config` y `HEAD` de dentro, extraer una raíz sin regenerables a `_staging` |
| `crates/organize/src/snapshot.rs` (nuevo) | árbol de una carpeta sin `.git` con los objetos escritos en el destino (R-27), comparación con los árboles de los commits del grupo |
| `crates/organize/src/ledger.rs` (nuevo) | el CSV de R-31 y la lista de retiro de R-32 |
| `crates/index` | migración con `archives` y `archive_roots` (sección 4) |
| `crates/cli` | `archives`, y los tipos nuevos en `organize` |

**Tests.** Fixtures generados en `tempdir`: un zip y un 7z sólido con un repo git dentro (con una rama que el
canónico no tiene) y un `node_modules` que no debe extraerse; un zip con un proyecto sin `.git` idéntico a un commit
del grupo (→ *contenida*) y otro distinto (→ `snapshot/…`); un `.bundle`; un zip de binario con `g<hex>` en el
nombre (→ copia con hash y tag). Cada test se ve fallar antes de la implementación.

**Decisiones abiertas para el operador.**

- **D-2** `upstream/<org>/<repo>` para organizaciones ajenas (R-30).
- **D-3 Lector de comprimidos.** (a) Crates de crates.io en Rust puro (`zip`, `tar`, `sevenz-rust2`), sin RAR en v1
  (los `.rar` se listan como *no leído*); o (b) el 7-Zip estático que almanac ya compila (`apps/almanac/crates/archive/sevenzip`,
  ADR-0009 de almanac), que lee también RAR. La opción (b) haría de Sounding el segundo consumidor y pasa por la
  promoción a raíz con su ADR (AGENTS.md del monorepo, "Promotion to root is gated"); un producto no importa piezas
  internas de otro. Recomendación: (a) para v1, porque no espera una promoción y en `B:\projects` no hay ningún
  `.rar` (medido el 2026-11-07, fuera de `node_modules`, `target` y `.git`: 30 `.7z` con 80,9 GB, 261 `.zip` con
  35,2 GB, 41 `.tar`, 159 `.gz`, 1.083 `.tgz` de menos de 1 MiB en total y 2 `.bundle`); (b) cuando haga falta RAR.
