# Sounding: lista de lo que falta
<!-- rev:017 (RFC 3339) 2027-01-01T01:20:00Z -->

Dónde está el trabajo (2026-12-31): las 81 líneas sin empezar se compararon con el código de `main` (`9153f4f`): 2 estaban hechas (C-28 y C-36), 10 solo esperan una ejecución o una medida (C-29, C-30, C-32 a C-35, C-37 a C-39 y C-105) y las demás faltan enteras o en parte. el notario de sesiones (C-155) está instalado (PR #185, #186 y #191) y gobierna dos sesiones, `legein` y `sounding`. Las demás sesiones de la máquina tienen el aviso y entregan su plan (cinco ya lo hicieron); encenderlo en todas es del operador (`sounding notary on --all` y `/reload-plugins` en cada pestaña). `sounding doctor` (C-17) está instalado. Los comandos de Organizar, las lecturas de un repositorio y `worktrees remove` tienen su nombre nuevo (C-50, PR #188, #190, #192 y #193). Una ola solo de documentos se entrega al notario sin prueba de compilación (PR #193). El shim de `gh` está en el `sounding` instalado y no está puesto (C-128). Después: los avisos de opciones que no hacen nada (filas R-1 a R-11 de la lista de nombres).

## Request

El operador, 2026-12-30: una bitácora con lo hecho y lo que falta, que se revise en cada paso, para no parar entre uno
y otro. Su meta vigente, del 2026-12-31: «implementa el notario y pruebalo»; antes, «termina todos lo bugs».

## Rules

Una línea se tacha solo cuando está hecha, con su evidencia en la misma línea y en el mismo commit que actualiza su
registro. Una línea del operador se tacha solo con su palabra. Un resultado de máquina es un hecho, no un veredicto.
Esta lista cita los registros ([`BUGS.md`](BUGS.md), [`BACKLOG.md`](BACKLOG.md)); el detalle de cada fila está allí.

## Done line

- Ninguna línea abierta cuyo dueño sea `agent`.
- `task check` con salida 0 en la punta de `main`, en un turno de Quilate.
- El `sounding` instalado compilado desde esa punta.

## Assumptions

- 2026-12-31: la clase de cada fila sale de leer los dos registros enteros contra `bafcec9` (dos lectores, sin ejecutar
  nada). Cada línea se vuelve a comprobar en el código al tomarla.
- 2026-12-31: una línea marcada «varias entregas» se parte en `C-NN.1`, `C-NN.2` al tomarla, no antes.
- 2026-12-31: los errores van antes que el trabajo futuro, porque esa es la meta vigente.

## Roto hoy

- [x] ~~**C-01 · `BUGS BUG-217`** (agent) Una carpeta de trabajo terminada que otro programa retiene no debe impedir abrir trabajo nuevo — done-signal: con la carpeta retenida, `sounding feature <n> --check` responde `sí`~~ — done 2026-12-31: `0c7398a`, PR #179; en un repositorio de prueba con la carpeta retenida, `--check` responde `sí` (el programa anterior, `no`) (self-verified (same-model); `task check` salida 0)
- [x] ~~**C-02 · `BUGS BUG-79`** (agent) `--harness` sin terminal: abrir una pestaña o decir que no se abrió nada — done-signal: lanzado desde un agente, termina sin el error de claude~~ — done 2026-12-31: `0c7398a`, PR #179; sin terminal y sin claude en el PATH, salida 0 y dice que no se abrió ninguna sesión; la pestaña real no se ha ejecutado (C-129) (self-verified (same-model); `task check` salida 0)
- [~] **C-03 · `BUGS BUG-178`** (agent) Entrega por squash: encontrar el fallo del push y comparar con la otra base — done-signal: una entrega por squash termina con salida 0 — since 2026-12-31T09:16:45Z: el código pedido ya está en main (`cb23cd6`); falta una entrega por squash en GitHub, la misma de C-32
- [~] **C-04 · `BUGS BUG-5`** (agent) Decir qué hacer cuando la carpeta es de otra cuenta de Windows — done-signal: `apply` imprime la instrucción y no el error de libgit2 — since 2026-12-31T08:17:39Z: escrito y con pruebas (PR #179); falta ejecutarlo sobre una carpeta de otra cuenta, en una máquina virtual de Planchet
- [~] **C-05 · `BUGS REL-1`** (agent) La ventana explica que el índice es de una versión más nueva — done-signal: un diálogo con un índice de esquema mayor — since 2026-12-31T09:16:45Z: escrito y con prueba del texto (PR #180); falta ver el diálogo en pantalla

## Errores

- [~] **C-06 · `BUGS BUG-110`** (agent) Aplicar rechaza un plan distinto del que se mostró — done-signal: prueba con el índice cambiado entre mostrar y aplicar — since 2026-12-31T09:16:45Z: escrito y con pruebas (PR #180); falta verlo en la ventana con el índice cambiado
- [~] **C-07 · `BUGS BUG-147`** (agent) `repo move` conserva la conversación de claude de la carpeta — done-signal: la sesión movida se abre continuando la suya — since 2026-12-31T09:16:45Z: escrito y con pruebas; en seco anuncia que la conversación iría con la carpeta (PR #180); falta un traslado real
- [x] ~~**C-08 · `BUGS BUG-196`** (agent) El índice de palabras lee repositorios reftable — done-signal: un escaneo de uno indexa sus palabras~~ — done 2026-12-31: `0c16c68`, PR #180; en un repositorio reftable de prueba `ask` encuentra la palabra en `a.txt:2` (el programa anterior, en ningún proyecto) (self-verified (same-model); `task check` salida 0)
- [x] ~~**C-09 · `BUGS BUG-47`** (agent) Releer la punta de la rama justo antes de que `--finish` borre — done-signal: prueba con un commit hecho después de listar~~ — done 2026-12-31: `d64f217`, PR #181; la prueba hace un commit después de listar y la carpeta, la rama y el commit se quedan (self-verified (same-model); `task check` salida 0)
- [x] ~~**C-10 · `BUGS BUG-143`** (agent) Nombrar la ruta sucia o el submódulo ilegible — done-signal: la línea de lo que se deja lleva la ruta~~ — done 2026-12-31: `d64f217`, PR #181; en una entrega de prueba la línea dice `a.txt (y 1 más)` (self-verified (same-model); `task check` salida 0; sin una entrega real con la base sucia)
- [x] ~~**C-11 · `BUGS BUG-153`** (agent) `keep` juzga el checkout suelto de un submódulo — done-signal: `keep` da un destino y no un rechazo~~ — done 2026-12-31: `625f9d7`, PR #182; `keep` da «se va» para `almanac\shared\betterleaks`, sobre una copia del índice, y git encuentra su commit en `inovacc-shared\sieve` (self-verified (same-model); `task check` salida 0)
- [~] **C-12 · `BUGS BUG-179`** (agent) Limpieza del índice: carpeta inaccesible, alcance y búsqueda sin límite — done-signal: una carpeta inaccesible conserva su fila — since 2026-12-31T10:10:44Z: la carpeta sin permisos conserva su fila, visto con una de prueba (PR #181); falta la búsqueda sin límite (f)
- [x] ~~**C-13 · `BUGS BUG-194`** (agent) `apply` trae commits que solo tiene una etiqueta — done-signal: el commit etiquetado está en el destino~~ — done 2026-12-31: `625f9d7`, PR #182; en un repositorio de prueba, `apply` deja el commit de la etiqueta en el destino y el plan siguiente no pide nada (self-verified (same-model); `task check` salida 0)
- [x] ~~**C-14 · `BUGS BUG-195`** (agent) Traer el trabajo posterior de un repositorio sin commits — done-signal: el segundo `apply` añade una rama `wip`~~ — done 2026-12-31: `625f9d7`, PR #182; en una carpeta de prueba, el segundo `apply` añade una rama `wip` con los dos archivos y `main` no cambia (self-verified (same-model); `task check` salida 0)
- [~] **C-15 · `BUGS BUG-54`** (agent) Distinguir un claude que espera de uno muerto — done-signal: `sessions open` dice vivo pero sin registrar — since 2026-12-31T10:10:44Z: escrito y con pruebas (PR #181); falta abrir una pestaña de claude que espere (C-129)
- [~] **C-16 · `BUGS BUG-44`** (agent) `feature --harness` guarda la sesión que abre — done-signal: aparece en `sounding sessions list` — since 2026-12-31T14:09:56Z: el código está en el PR #182 con su prueba; falta un `feature --harness` real, que abre una pestaña en su cuenta (C-129)
- [x] ~~**C-154 · `BUGS BUG-219`** (agent) Al terminar un worktree, quitar la sesión guardada para él — done-signal: tras `feature --done`, `sounding sessions list` ya no la muestra~~ — done 2026-12-31: `e7d297a`, PR #194; con el programa instalado, la sesión guardada para un worktree salió de la lista al terminarlo con `feature --done` y las otras 32 siguen (self-verified (same-model); `task check` salida 0); sin ejecutar con `janitor`, `--deliver` ni `land --apply`
- [~] **C-155 · `BACKLOG B-100`** (agent) El notario de sesiones, olas 1 a 6 — done-signal: en `legein`, un cambio sin plan se niega, el plan corregido lo deja pasar, y `sounding notary next` dice el siguiente paso con el programa instalado — since 2026-12-31T16:10:00Z: instalado (PR #185, #186, #191). Visto en la sesión `sounding`: un cambio sin plan, negado; un plan incompleto, rechazado; con el plan aceptado, el mismo cambio pasa; fuera de las carpetas, negado desde Write, Bash y PowerShell; `notary next` contestó. En `legein`: sus cambios con plan pasan, y uno en una carpeta que su plan no tenía se negó; corrigió el plan, se aceptó y siguió
- [x] ~~**C-156 · `BUGS BUG-224`** (agent) `organize map` dice por dónde va mientras recorre un disco — done-signal: sobre `B:\`, una línea de avance antes de los 5 segundos~~ — done 2026-12-31: PR #196; sobre `B:\` la primera línea sale en 0 s y el mapa termina en 8 min 45 s, donde antes no había terminado a los 37 min (self-verified (same-model))
- [x] ~~**C-17 · `BUGS BUG-105`** (agent) `sounding doctor` en la terminal — done-signal: el comando responde~~ — done 2026-12-31: PR #187; on this machine `sounding doctor` answered in 2.3 s, 0 failures and 1 warning (Codex's plugin at 0.1.0), and with no index, git or gh it named each (self-verified (same-model))
- [x] ~~**C-18 · `BUGS BUG-107`** (agent) Un mensaje por causa al comprobar la clave de Lumi — done-signal: el fallo de auditoría tiene el suyo~~ — done: `9a64f85` ya estaba en `main`; el fallo de registro tiene su mensaje (`ui/src/LumiChat.tsx:379`); no visto en la ventana (self-verified (same-model))
- [x] ~~**C-19 · `BUGS BUG-140`** (agent) `ask`: mejores aciertos por nombre, menos ruido y tiempo — done-signal: el archivo propio del repositorio sale entre los mostrados~~ — done 2026-12-31: `e4527e2`, PR #184; desde `inovacc/sounding`, `ask "Taskfile.yml"` enseña primero su propio archivo, de 1421 (self-verified (same-model)); el tiempo y los aciertos ajenos siguen abiertos en BUG-140
- [ ] **C-20 · `BUGS BUG-174`** (agent) Pruebas directas de cinco funciones de remoto y worktree — done-signal: cada una falla al romper su función
- [ ] **C-21 · `BUGS BUG-175`** (agent) Velocidad de `duplicates`, commits antiguos, reftable y bloqueo de Lumi (varias entregas) — done-signal: una prueba o una medida por parte
- [ ] **C-22 · `BUGS BUG-104`** (agent) Escape cierra Configuración — done-signal: visto en la ventana
- [ ] **C-23 · `BUGS BUG-102`** (agent) Notas largas no rompen la pantalla de inicio — done-signal: captura con notas largas
- [ ] **C-24 · `BUGS BUG-106`** (agent) Los textos de la cabecera de Lumi no se pisan — done-signal: captura de la ventana
- [ ] **C-25 · `BUGS BUG-186`** (agent) La ventana ofrece el plugin una sola vez (punto 5.4 de la ola) — done-signal: aviso visto y el «no» recordado
- [ ] **C-26 · `BUGS BUG-1, BUG-113`** (agent) La ventana muestra cuántos proyectos lleva el plan — done-signal: contador visto y plan cronometrado
- [ ] **C-27 · `BUGS REL-6`** (agent) Una segunda copia abierta conserva las vistas — done-signal: vistas visibles en la segunda copia, o fila en ISSUES
- [x] ~~**C-28 · `BUGS BUG-16`** (agent) Un comando que dice qué contiene una carpeta y cuánto pesa — done-signal: lista carpetas que no son repositorios~~ — done: `sounding organize map <carpeta>` ya estaba en `main` (`crates/cli/src/lib.rs:256`); ejecutado 2026-12-31 con el programa instalado sobre una carpeta de `B:` que no es un repositorio: 5 entradas con su tipo y su tamaño, 2.5 GB, 2 s (self-verified (same-model)); sobre un disco entero calla mientras recorre (BUG-224)
- [ ] **C-29 · `BUGS BUG-13`** (agent) Medir el tiempo del plan sobre el índice completo — done-signal: tiempo y comando en la fila — espera: el plan completo lee los repositorios de `D:`, disco que no se usa por orden del operador (2026-12-26)
- [x] ~~**C-30 · `BUGS BUG-20`** (agent) Medir en qué gasta el tiempo `repo list` — done-signal: tiempos por parte en la fila~~ — done 2026-12-31: medido, los tiempos están en la fila; la primera vez 17.5 s y después 3 s, donde eran 129 s (self-verified (same-model))
- [ ] **C-31 · `BUGS BUG-23`** (agent) Medir `intake` y quitar el segundo recorrido — done-signal: tiempos antes y después — espera: la medida es sobre `D:\repos`, disco que no se usa por orden del operador (2026-12-26)

## Falta solo ejecutarlo

- [ ] **C-32 · `BUGS BUG-139, BUG-172`** (agent) Entrega y fusión en un repositorio de GitHub que solo admite squash — done-signal: fusionada, con carpeta y rama terminadas
- [ ] **C-33 · `BUGS BUG-103`** (agent) `org add` de una organización grande — done-signal: salida 0 y repositorios clonados
- [ ] **C-34 · `BUGS BUG-126`** (agent) `janitor --remote --apply` en GitHub real — done-signal: el registro de la ejecución
- [ ] **C-35 · `BUGS BUG-49`** (agent) `worktrees --all --finish` real — done-signal: una línea por carpeta
- [x] ~~**C-36 · `BUGS BUG-167`** (agent) Un cambio que es solo de fin de línea — done-signal: cuenta cero archivos sin confirmar~~ — done: `crates/project/src/worktree.rs:761`, con la prueba `a_file_modified_only_in_its_line_endings_is_not_uncommitted_work`, que cuenta cero (self-verified (same-model)); el estado no se ha visto en un repositorio real
- [ ] **C-37 · `BUGS BUG-42`** (agent) `codex resume --last` en una carpeta sin sesión — done-signal: resultado escrito en la fila
- [ ] **C-38 · `BUGS BUG-6, BUG-15, BUG-182`** (agent) Tres recorridos de la ventana: Lumi tras mover un repositorio, añadir carpeta, sin disco fijo — done-signal: lo visto en cada uno
- [ ] **C-39 · `BACKLOG B-86`** (agent) La pregunta de la estimación en una terminal — done-signal: pregunta vista y respuesta guardada
- [!] **C-40 · `BUGS BUG-38, BUG-39, BUG-41, BUG-52, BUG-55, BUG-137, BUG-183`** (agent) Pestañas de claude abiertas por `sessions open` — done-signal: cada caso visto en una pestaña real — blocked by C-129
- [!] **C-41 · `BUGS BUG-19`** (agent) Aplicar sobre `_sin-origin` — done-signal: sin «cannot lock ref» — blocked by el disco `D:`, que no se usa en esta máquina

## Esperan a otro

- [!] **C-42 · `BUGS BUG-96`** (agent) Un escaneo que se cuelga en una ruta — done-signal: termina o nombra la ruta — blocked by una llamada de aviso en `inovacc-shared/github`
- [!] **C-43 · `BUGS BUG-97`** (agent) El caso de los JAR en `keep` — done-signal: la copia queda juzgada — blocked by C-140
- [o] **C-44 · `BUGS BUG-123`** (agent) Una prueba que falló una vez — done-signal: el mensaje del fallo — observe until que se repita en una ejecución de Quilate
- [!] **C-45 · `BUGS BUG-124`** (agent) Valores `jira_issue` mal formados — done-signal: llegan limpios — blocked by la sesión `casement`
- [!] **C-46 · `BUGS BUG-133`** (agent) Una llamada fallida de `specs` — done-signal: su salida en la fila — blocked by la sesión `specs`
- [!] **C-47 · `BUGS BUG-218`** (agent) La primera ejecución tardó 78 s en una máquina limpia — done-signal: causa con su medida — blocked by la sesión `planchet`
- [!] **C-48 · `BACKLOG B-21`** (agent) Plugin de Codex visible en su lista — done-signal: `codex plugin list` lo muestra — blocked by los catálogos de almanac y amber
- [o] **C-49 · `BACKLOG B-99`** (agent) Quitar las formas antiguas de los comandos — done-signal: ya no existen — observe until 2027-01-24 y sin nadie que las llame

## Trabajo futuro: ramas, entregas y GitHub

- [ ] **C-50 · `BACKLOG B-97`** (agent) Los cambios de nombre de comandos pendientes (varias entregas) — done-signal: `APPLY.md` sin `pending` — hechos: el grupo `organize` (PR #188), las lecturas de `repo` (PR #190); `worktrees remove` (PR #192 y #193); queda la fila D-1, el texto del plugin sobre `--sync-main`, escrito en el PR #194 y sin publicar hasta la próxima versión
- [ ] **C-51 · `BACKLOG B-98`** (agent) `--json` en las lecturas que no lo tienen — done-signal: cada una imprime JSON
- [ ] **C-52 · `BACKLOG B-59`** (agent) `--done` pone al día la base y limpia — done-signal: tras `--done`, la base es igual a origin
- [ ] **C-53 · `BACKLOG B-68`** (agent) Tarea que devuelve la versión anterior — done-signal: vuelve `sounding.prev.exe`
- [ ] **C-54 · `BACKLOG B-69`** (agent) `sounding --version` con su commit — done-signal: imprime los dos
- [ ] **C-55 · `BACKLOG B-32`** (agent) Mostrar y borrar la carpeta de compilación de un trabajo — done-signal: `--done` la elimina
- [ ] **C-56 · `BACKLOG B-54`** (agent) `--done --keep-ignored` — done-signal: archivos copiados y carpeta terminada
- [ ] **C-57 · `BACKLOG B-72`** (agent) Aviso de nombre de secreto y `--discard <ruta>` — done-signal: una ruta borrada y anotada
- [ ] **C-58 · `BACKLOG B-67`** (agent) Un trabajo de documentos no trae submódulos — done-signal: ninguno clonado
- [ ] **C-59 · `BACKLOG B-31`** (agent) `feature --json` con base, estado y submódulos — done-signal: el JSON los lleva
- [ ] **C-60 · `BACKLOG B-30`** (agent) `feature --suggest` — done-signal: imprime el siguiente trabajo
- [ ] **C-61 · `BACKLOG B-71`** (agent) `--describe` y `--title` en feature y deliver — done-signal: el PR cambia
- [ ] **C-62 · `BACKLOG B-76`** (agent) `feature` sube el primer commit y abre el borrador — done-signal: la segunda llamada usa el mismo
- [ ] **C-63 · `BACKLOG B-58`** (agent) Describir, marcar listo y ver las comprobaciones sin `gh` — done-signal: las tres desde Sounding
- [ ] **C-64 · `BACKLOG B-79`** (agent) `pr ready` — done-signal: el borrador pasa a listo
- [ ] **C-65 · `BACKLOG B-77`** (agent) `pr view` — done-signal: nombra la comprobación que falla
- [ ] **C-66 · `BACKLOG B-78`** (agent) `pr list` — done-signal: `--head` filtra
- [ ] **C-67 · `BACKLOG B-80`** (agent) `pr list --all` con totales — done-signal: dos organizaciones juntas
- [ ] **C-68 · `BACKLOG B-41`** (agent) `deliver --pr` con sus permisos — done-signal: el rechazo dice qué falta
- [ ] **C-69 · `BACKLOG B-63`** (agent) Entregar como un solo commit cuando la historia no se puede subir — done-signal: dice qué queda local
- [ ] **C-70 · `BACKLOG B-65`** (agent) Adoptar una rama hecha a mano (varias entregas) — done-signal: funciona fuera de la carpeta base
- [ ] **C-71 · `BACKLOG B-61`** (agent) Reconocer commits idénticos archivo por archivo — done-signal: la rama sale como duplicada
- [ ] **C-72 · `BACKLOG B-70`** (agent) `--apply` por clase, con vista previa — done-signal: `--merged` no toca los PR
- [ ] **C-73 · `BACKLOG B-55`** (agent) Cerrar un PR y limitar la limpieza a ramas nombradas — done-signal: solo toca las nombradas
- [ ] **C-74 · `BACKLOG B-51`** (agent) Clases «mismo cambio» y «reemplazada», e informe diario (varias entregas) — done-signal: una rama fusionada por squash sale como contenida
- [ ] **C-75 · `BACKLOG B-56`** (agent) PR apilados (varias entregas) — done-signal: la pila de `specs` se responde con un comando
- [ ] **C-76 · `BACKLOG B-50`** (agent) `sounding base` y su rescate — done-signal: tres clases y solo la tercera subida
- [ ] **C-77 · `BACKLOG B-39`** (agent) Edades, límites y carpetas huérfanas (varias entregas) — done-signal: `worktrees --all` muestra las edades
- [ ] **C-78 · `BACKLOG B-85`** (agent) El vigilante del ciclo de las ramas (varias entregas) — done-signal: `monitor` lista lo atrasado por edad
- [!] **C-79 · `BACKLOG B-40`** (agent) Columna `cierre` con las sesiones — done-signal: un veredicto por carpeta — blocked by C-77
- [ ] **C-80 · `BACKLOG B-29`** (agent) Todo el estado de un repositorio en una llamada — done-signal: la rama fusionada sale como contenida
- [ ] **C-81 · `BACKLOG B-38`** (agent) Cada repositorio de la carpeta base contra su remoto — done-signal: las cinco condiciones leídas del disco
- [ ] **C-82 · `BACKLOG B-37`** (agent) Reparar carpetas, comprobar versiones y registro de recuperación (varias entregas) — done-signal: los casos de aceptación del documento
- [ ] **C-83 · `BACKLOG B-46, B-66`** (agent) Publicar una versión con un comando (varias entregas) — done-signal: etiqueta en el remoto y ejecución nombrada
- [ ] **C-84 · `BACKLOG B-74`** (agent) Comprobar dependencias antes de publicar (varias entregas) — done-signal: un aviso conocido lo impide
- [ ] **C-85 · `BACKLOG B-60, B-81, B-84`** (agent) Ver y descargar versiones publicadas (varias entregas) — done-signal: un tamaño distinto no deja archivo
- [ ] **C-86 · `BACKLOG B-26`** (agent) `repo commit`, `push` y `new` (varias entregas) — done-signal: los tres en la ayuda
- [ ] **C-87 · `BACKLOG B-62`** (agent) `repo publish` privado con revisión de secretos — done-signal: un repositorio de prueba recibe origin
- [ ] **C-88 · `BACKLOG B-73`** (agent) `repo rename-base` — done-signal: el ensayo lista los pasos
- [ ] **C-89 · `BACKLOG B-96`** (agent) `repo rename` — done-signal: una sola fila con el nombre nuevo
- [ ] **C-90 · `BACKLOG B-82`** (agent) `repo show` y `repo fetch` — done-signal: rechaza una entrada con `..`
- [ ] **C-91 · `BACKLOG B-83`** (agent) `repo info`, y no entregar a un repositorio archivado — done-signal: rechazado antes de subir
- [ ] **C-92 · `BACKLOG B-42`** (agent) Mover las carpetas ignoradas de una copia — done-signal: dos movidas y el conflicto la conserva
- [ ] **C-93 · `BACKLOG B-19`** (agent) Llevar las escrituras de git a `inovacc-shared/github` (varias entregas) — done-signal: `crates/project` llama a la biblioteca

## Trabajo futuro: Quilate dentro de Sounding

- [~] **C-157 · `BACKLOG B-105`** (agent) Los turnos de compilación, dentro de Sounding — done-signal: con el programa instalado, `sounding build list` da la misma cola que `quilate build list` y una tarea real corre con `sounding build run` y queda en el historial — since 2027-01-01T01:04:00Z: escrito (PR #197, en borrador) y parado por orden del operador el 2026-12-31; falta repetir `task check`, traer a `turns` el PR #119 de Quilate antes de instalar (dos programas con reglas de orden distintas pueden esperarse uno al otro) y decidir si se parte de las versiones de su `Cargo.lock`
- [ ] **C-158 · `BACKLOG B-105`** (agent) Quilate usa la misma biblioteca — done-signal: el Quilate instalado da un turno real y su repositorio ya no tiene los archivos que pasaron
- [ ] **C-159 · `BACKLOG B-105`** (agent) Verificar un repositorio desde Sounding — done-signal: `sounding verify` sobre un repositorio real da lo mismo que `quilate verify`

## Trabajo futuro: índice, ventana y Lumi

- [ ] **C-94 · `BACKLOG B-6`** (agent) Quitar las lecturas del nombre antiguo, con fecha vencida — done-signal: `git grep d-coder crates` vacío
- [ ] **C-95 · `BACKLOG B-91`** (agent) Siete documentos sin confirmar y la segunda comprobación de `/doctor` — done-signal: archivos en git y comprobación visible
- [ ] **C-96 · `BACKLOG B-89`** (agent) Tarea `ui:selfcheck` — done-signal: sale en `task --list`
- [ ] **C-97 · `BACKLOG B-34`** (agent) Comparar el texto del plugin con la ayuda — done-signal: una opción cambiada lo hace fallar
- [ ] **C-98 · `BACKLOG B-33`** (agent) `projects --repo` — done-signal: JSON con estructura y tecnologías
- [ ] **C-99 · `BACKLOG B-22`** (agent) `new` compara también funciones y plugins — done-signal: el ensayo de la búsqueda de empleo nombra Hubblr
- [ ] **C-100 · `BACKLOG B-23`** (agent) `new --stack tauri` con el generador oficial — done-signal: crea el proyecto
- [ ] **C-101 · `BACKLOG B-53`** (agent) Mantener escaneada toda la carpeta base — done-signal: `repos` y `projects` cuentan lo mismo
- [ ] **C-102 · `BACKLOG B-52`** (agent) Las palabras se llenan también desde la ventana (varias entregas) — done-signal: cero pendientes tras escanear
- [ ] **C-103 · `BACKLOG B-36`** (agent) `ask` cita el commit y abre el lugar (varias entregas) — done-signal: respuesta con commit y línea
- [ ] **C-104 · `BACKLOG B-64`** (agent) Buscar proyectos por lo que dicen que hacen — done-signal: una descripción encuentra el proyecto
- [ ] **C-105 · `BACKLOG B-44`** (agent) La app mantiene al día el programa de terminal — done-signal: una terminal nueva da la versión instalada
- [ ] **C-106 · `BACKLOG B-87`** (agent) Novedades después de actualizar — done-signal: se abre una vez y Escape cierra
- [ ] **C-107 · `BACKLOG B-45`** (agent) Mostrar la clave pública de actualización — done-signal: la clave verifica una respuesta
- [ ] **C-108 · `BACKLOG B-3`** (agent) La petición de un agente dice su motivo y su proveedor — done-signal: visibles en la tarjeta y en el registro
- [ ] **C-109 · `BACKLOG B-2`** (agent) Emparejar por seis dígitos con PIN (varias entregas) — done-signal: un agente nuevo queda emparejado
- [ ] **C-110 · `BACKLOG B-4`** (agent) Conversaciones en el índice (varias entregas) — done-signal: se leen de vuelta
- [ ] **C-111 · `BACKLOG B-13`** (agent) `/stop` y `/debug` — done-signal: los dos actúan
- [ ] **C-112 · `BACKLOG B-20`** (agent) Lumi usa projects, new, feature, worktrees y janitor (varias entregas) — done-signal: están en su lista de herramientas
- [ ] **C-113 · `BACKLOG B-25`** (agent) Lumi propone los pasos de un traslado (varias entregas) — done-signal: propone sobre un repositorio recibido
- [ ] **C-114 · `BACKLOG B-49`** (agent) `/links invite` (varias entregas) — done-signal: Casement invitado sale emparejado
- [ ] **C-115 · `BACKLOG B-1`** (agent) Dependencias entre repositorios e impacto (varias entregas) — done-signal: una simulación las nombra
- [ ] **C-116 · `BACKLOG B-15`** (agent) Actualizar y comparar por organización (varias entregas) — done-signal: adelantado y atrasado por rama
- [ ] **C-117 · `BACKLOG B-16`** (agent) Pestaña de conflictos (varias entregas) — done-signal: una copia resuelta en una rama nueva
- [ ] **C-118 · `BACKLOG B-17`** (agent) Avisos de seguridad y dependencias atrasadas (varias entregas) — done-signal: un repositorio muestra las tres listas
- [ ] **C-119 · `BACKLOG B-18`** (agent) Revisión de ramas y `normalizado/main` (varias entregas) — done-signal: `main` se mueve al aceptar
- [ ] **C-120 · `BACKLOG B-47`** (agent) Relaciones sacadas de los registros (varias entregas) — done-signal: relaciones leídas del texto
- [ ] **C-121 · `BACKLOG B-48`** (agent) `evidence check <KEY>` (varias entregas) — done-signal: hallazgos con archivo y línea

## Operator

- [ ] **C-128 · `BACKLOG B-57`** (operator → agent) Aceptar la ventana de administrador que activa el shim de `gh`; el de `git` espera a `inovacc-shared/github` — done-signal: llamadas en `passthrough.jsonl`
- [ ] **C-129 · `BUGS BUG-38`** (operator → agent) Permitir que las pruebas abran pestañas de claude en su cuenta — done-signal: su palabra
- [ ] **C-130 · `BUGS BUG-10`** (operator → agent) Importar o no los archivos de un repositorio sin historia como un commit — done-signal: su respuesta en la fila
- [ ] **C-131 · `BUGS BUG-48`** (operator → agent) Si se pueden borrar `tmp/` y `.scripts/` al terminar una carpeta — done-signal: su respuesta
- [ ] **C-132 · `BUGS BUG-50, BUG-66`** (operator → agent) El número máximo de carpetas abiertas (hoy 3) — done-signal: el número
- [ ] **C-133 · `BUGS BUG-51`** (operator → agent) Usar `github` como submódulo fijado — done-signal: compila desde el submódulo
- [ ] **C-134 · `BUGS BUG-57`** (operator → agent) Qué hace `sounding` escrito sin nada más — done-signal: su respuesta
- [ ] **C-135 · `BUGS BUG-63`** (operator → agent) Un hook de git en todos los repositorios — done-signal: su respuesta
- [ ] **C-136 · `BUGS BUG-68`** (operator → agent) Una marca «en uso» en la lista de carpetas — done-signal: su respuesta
- [ ] **C-137 · `BUGS BUG-92`** (operator → agent) Qué se hace con los commits del monorepo archivado — done-signal: su respuesta
- [ ] **C-138 · `BUGS BUG-93, BUG-94`** (operator → agent) Mover repositorios de `_sin-origin` y `_origen`, y renombrar o borrar ramas `copia/` anidadas — done-signal: su respuesta
- [ ] **C-139 · `BUGS BUG-99`** (operator → agent) Si `keep` exige que todo esté en el remoto — done-signal: su respuesta
- [ ] **C-140 · `BUGS BUG-171`** (operator → agent) Si una carpeta reconstruible se juzga entera — done-signal: su respuesta
- [ ] **C-141 · `BUGS BUG-100`** (operator → agent) Reescribir ramas `copia/*` que llevan binarios — done-signal: las ramas suben
- [ ] **C-142 · `BUGS BUG-141`** (operator → agent) Confirmar los archivos de `specs` y devolver su `main` al remoto — done-signal: `main` igual a origin
- [ ] **C-143 · `BUGS BUG-188`** (operator → agent) Si Sounding trae la historia que falta — done-signal: su respuesta
- [ ] **C-144 · `BACKLOG B-5`** (operator → agent) Pagar o liberar un modo de Figma — done-signal: existe el modo Sounding
- [ ] **C-145 · `BACKLOG B-8`** (operator → agent) Preguntas Q-14.1 a Q-14.5 de Lumi — done-signal: respuestas en la especificación
- [ ] **C-146 · `BACKLOG B-9`** (operator → agent) El valor de `SOUNDING_ORGANIZATION_ID` — done-signal: búsqueda sobre un repositorio real
- [ ] **C-147 · `BACKLOG B-12`** (operator → agent) Incluir CodeGraph y Graphify en el instalador — done-signal: las vistas abren en la versión instalada
- [ ] **C-148 · `BACKLOG B-24, B-43`** (operator → agent) Trabajar en `D:` para vaciar las carpetas antiguas y mover el área de trabajo — done-signal: las carpetas antiguas ya no están
- [ ] **C-149 · `BACKLOG B-35`** (operator → agent) Revisar la evidencia de la ola 0 de inteligencia de código — done-signal: su palabra
- [ ] **C-150 · `BACKLOG B-88`** (operator → agent) Si se quiere todavía `prompt new` (PR #70) — done-signal: su palabra
- [ ] **C-151 · `BACKLOG B-92`** (operator → agent) Qué se quiere del trabajo de espejos (PR #76) — done-signal: su palabra
- [ ] **C-152 · `BACKLOG B-93, B-94`** (operator → agent) Su visto bueno a las dos propuestas de respuesta sobre proyectos — done-signal: su palabra
- [ ] **C-153 · `BACKLOG B-95`** (operator → agent) El diseño del informe de actividad — done-signal: su palabra

## Out of complete

- Las limitaciones aceptadas de [`ISSUES.md`](ISSUES.md), I-1 a I-19.
- Otros sistemas operativos: aplazados, Windows primero.
- `BUGS.md` tiene 228 filas y ninguna se cierra sin la palabra del operador. De ellas, 143 dicen un cambio hecho y no
  nombran nada pendiente, y 6 más (BUG-11, BUG-198, REL-2 a REL-5) las cumple el código o el documento según la lectura
  del 2026-12-31.
- `BACKLOG.md` tiene 103 filas; 7 están construidas sin trabajo pendiente (B-10, B-11, B-14, B-27, B-28, B-75, B-90). La
  forma de nombrar las ramas que B-14 dejaba abierta es, en el código, `copia/<copia>/<rama>`.
