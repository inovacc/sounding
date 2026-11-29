//! `sounding prompt new`: the person describes a product in a terminal UI; while they type, Lumi suggests what is
//! missing (in the background, after a pause), and on F5 Lumi proposes the product: the answers `sounding new` asks
//! for, a folder structure and the first slices. Enter saves the proposal as `prompt-new/<unix time>.md` next to the
//! index and prints the exact `sounding new` command; nothing is created on disk or on GitHub by this command.
//!
//! What leaves: the description as typed (and, for the proposal, the suggestions shown), to the operator's platform,
//! each request under an upload row (`audit::send`, data kind `product_brief`).

use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use ratatui::crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};
use ratatui::layout::{Constraint, Layout};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Text};
use ratatui::widgets::{Block, Paragraph, Wrap};
use serde::Deserialize;
use serde_json::Value;

use crate::lumi;

const SUGGEST_MODEL: &str = "anthropic/medium";
const PROPOSE_MODEL: &str = "anthropic/max";
const SUGGEST_TOKENS: u32 = 600;
const PROPOSE_TOKENS: u32 = 4000;
const KINDS: &[&str] = &["product_brief"];
/// How long the person stops typing before the text is sent for suggestions.
const PAUSE: Duration = Duration::from_millis(1500);
/// Shorter descriptions are not worth a request.
const MIN_CHARS: usize = 20;
const MAX_SUGGESTIONS: usize = 4;
/// The values `sounding new` accepts.
const STACKS: &[&str] = &[
    "rust", "go", "tauri", "node", "python", "java", "dotnet", "other",
];
const PRODUCT_KINDS: &[&str] = &["cli", "library", "service", "desktop"];

const SUGGEST_SYSTEM: &str = "Eres Lumi, dentro de Sounding. La persona está describiendo un producto de software \
que quiere crear. Lee su descripción tal como va y responde SOLO con un arreglo JSON de 1 a 4 cadenas en español, \
cada una una pregunta o una observación breve (máximo 20 palabras) sobre lo que falta para poder definir el producto: \
quién lo usa, qué problema resuelve, qué entra y qué no, los datos, la plataforma, las restricciones. No repitas lo \
que la descripción ya dice, no inventes requisitos y no propongas todavía el producto.";

const PROPOSE_SYSTEM: &str = "Eres Lumi, dentro de Sounding. A partir de la descripción de la persona (y de las \
sugerencias que ya vio), propone el producto. Responde SOLO con un objeto JSON con estas claves: \
\"name\" (kebab-case, corto), \"about\" (qué hace, una frase), \"why\" (por qué se quiere, una frase), \
\"users\" (quién lo usa), \"stack\" (uno de: rust, go, tauri, node, python, java, dotnet, other), \
\"kind\" (uno de: cli, library, service, desktop), \"notes\" (arreglo de cadenas: decisiones y supuestos), \
\"structure\" (árbol de carpetas y archivos principales, como texto con una ruta por línea), \
\"slices\" (arreglo de 3 a 6 cadenas: los primeros cortes entregables, en orden, cada uno con lo que muestra que funciona). \
Todo en español salvo los nombres de archivos. No inventes lo que la descripción no permite deducir: dilo en notes como supuesto.";

/// Lumi's product proposal, as parsed and normalised.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct Proposal {
    pub(crate) name: String,
    pub(crate) about: String,
    pub(crate) why: String,
    pub(crate) users: String,
    pub(crate) stack: String,
    /// Empty when Lumi gave none of the kinds `sounding new` accepts.
    pub(crate) kind: String,
    pub(crate) notes: Vec<String>,
    pub(crate) structure: String,
    pub(crate) slices: Vec<String>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct RawProposal {
    name: String,
    about: String,
    why: String,
    users: String,
    stack: String,
    kind: String,
    notes: Vec<String>,
    structure: Value,
    slices: Vec<String>,
}

/// The suggestions in Lumi's answer: the JSON array of strings from its first `[` to its last `]`, empty strings
/// dropped, at most [`MAX_SUGGESTIONS`]; empty when there is no such array.
pub(crate) fn parse_suggestions(text: &str) -> Vec<String> {
    let (Some(a), Some(b)) = (text.find('['), text.rfind(']')) else {
        return Vec::new();
    };
    text.get(a..=b)
        .and_then(|s| serde_json::from_str::<Vec<Value>>(s).ok())
        .unwrap_or_default()
        .into_iter()
        .filter_map(|v| v.as_str().map(|s| s.trim().to_owned()))
        .filter(|s| !s.is_empty())
        .take(MAX_SUGGESTIONS)
        .collect()
}

/// A crate-style name: lower-case ASCII letters, digits and single dashes; empty when nothing usable remains.
fn kebab(raw: &str) -> String {
    let mut out = String::new();
    for c in raw.trim().chars().flat_map(char::to_lowercase) {
        if c.is_ascii_alphanumeric() {
            out.push(c);
        } else if !out.is_empty() && !out.ends_with('-') {
            out.push('-');
        }
    }
    while out.ends_with('-') {
        out.pop();
    }
    out
}

/// The proposal in Lumi's answer: the JSON object from its first `{` to its last `}`; `None` when there is none or
/// it has no usable name. A stack outside [`STACKS`] becomes `other`; a kind outside [`PRODUCT_KINDS`] is dropped.
pub(crate) fn parse_proposal(text: &str) -> Option<Proposal> {
    let (a, b) = (text.find('{')?, text.rfind('}')?);
    let raw: RawProposal = serde_json::from_str(text.get(a..=b)?).ok()?;
    let name = kebab(&raw.name);
    if name.is_empty() {
        return None;
    }
    let stack = raw.stack.trim().to_lowercase();
    let kind = raw.kind.trim().to_lowercase();
    let structure = match raw.structure {
        Value::String(s) => s,
        Value::Array(lines) => lines
            .iter()
            .filter_map(Value::as_str)
            .collect::<Vec<_>>()
            .join("\n"),
        _ => String::new(),
    };
    let clean = |v: Vec<String>| -> Vec<String> {
        v.into_iter()
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty())
            .collect()
    };
    Some(Proposal {
        name,
        about: raw.about.trim().to_owned(),
        why: raw.why.trim().to_owned(),
        users: raw.users.trim().to_owned(),
        stack: if STACKS.contains(&stack.as_str()) {
            stack
        } else {
            "other".to_owned()
        },
        kind: if PRODUCT_KINDS.contains(&kind.as_str()) {
            kind
        } else {
            String::new()
        },
        notes: clean(raw.notes),
        structure: structure.trim_end().to_owned(),
        slices: clean(raw.slices),
    })
}

/// A PowerShell single-quoted literal: quotes doubled.
fn quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "''"))
}

/// The `sounding new` command that creates the proposed product, for PowerShell.
pub(crate) fn new_command(p: &Proposal) -> String {
    let mut cmd = format!("sounding new {}", quote(&p.name));
    for (flag, value) in [
        ("--about", &p.about),
        ("--why", &p.why),
        ("--users", &p.users),
        ("--stack", &p.stack),
        ("--kind", &p.kind),
    ] {
        if !value.is_empty() {
            cmd.push_str(&format!(" {flag} {}", quote(value)));
        }
    }
    for note in &p.notes {
        cmd.push_str(&format!(" --note {}", quote(note)));
    }
    cmd
}

/// The proposal as the Markdown file that is saved.
pub(crate) fn proposal_markdown(description: &str, suggestions: &[String], p: &Proposal) -> String {
    let list = |items: &[String], numbered: bool| -> String {
        items
            .iter()
            .enumerate()
            .map(|(i, s)| {
                if numbered {
                    format!("{}. {s}\n", i + 1)
                } else {
                    format!("- {s}\n")
                }
            })
            .collect()
    };
    let field = |s: &str| if s.is_empty() { "—" } else { s }.to_owned();
    format!(
        "# {name}\n\n**Qué hace:** {about}\n\n**Por qué:** {why}\n\n**Quién lo usa:** {users}\n\n\
         **Stack:** {stack} · **Tipo:** {kind}\n\n## Estructura\n\n```text\n{structure}\n```\n\n\
         ## Primeros slices\n\n{slices}\n## Notas y supuestos\n\n{notes}\n## Crear\n\n```powershell\n{cmd}\n```\n\n\
         ## Descripción original\n\n{description}\n\n## Sugerencias de Lumi vistas\n\n{suggestions}",
        name = p.name,
        about = field(&p.about),
        why = field(&p.why),
        users = field(&p.users),
        stack = p.stack,
        kind = field(&p.kind),
        structure = p.structure,
        slices = list(&p.slices, true),
        notes = list(&p.notes, false),
        cmd = new_command(p),
        description = description.trim(),
        suggestions = list(suggestions, false),
    )
}

/// When the text is sent for suggestions: after [`PAUSE`] without typing, at least [`MIN_CHARS`] characters, a text
/// different from the last one sent, and no request in flight.
#[derive(Debug)]
pub(crate) struct Pacer {
    last_edit: Instant,
    sent: String,
    in_flight: bool,
}

impl Pacer {
    pub(crate) fn new(now: Instant) -> Self {
        Self {
            last_edit: now,
            sent: String::new(),
            in_flight: false,
        }
    }

    pub(crate) fn edited(&mut self, now: Instant) {
        self.last_edit = now;
    }

    pub(crate) fn due(&self, now: Instant, text: &str) -> bool {
        !self.in_flight
            && text.trim().chars().count() >= MIN_CHARS
            && text != self.sent
            && now.duration_since(self.last_edit) >= PAUSE
    }

    pub(crate) fn sending(&mut self, text: &str) {
        self.sent = text.to_owned();
        self.in_flight = true;
    }

    pub(crate) fn answered(&mut self) {
        self.in_flight = false;
    }
}

enum Request {
    Suggest(String),
    Propose(String, Vec<String>),
}

enum Reply {
    Suggestions(Result<Vec<String>, String>),
    Proposal(Result<Proposal, String>),
}

fn ask(system: &str, user: &str, model: &str, tokens: u32) -> Result<String, String> {
    lumi::complete(
        &[
            lumi::Message {
                role: "system",
                content: system,
            },
            lumi::Message {
                role: "user",
                content: user,
            },
        ],
        model,
        tokens,
        KINDS,
    )
    .map(|a| a.text)
}

/// The background worker: one request at a time, answers sent back on `tx`; ends when `rx` closes.
fn worker(rx: mpsc::Receiver<Request>, tx: mpsc::Sender<Reply>) {
    for request in rx {
        let reply = match request {
            Request::Suggest(text) => Reply::Suggestions(
                ask(SUGGEST_SYSTEM, &text, SUGGEST_MODEL, SUGGEST_TOKENS)
                    .map(|t| parse_suggestions(&t)),
            ),
            Request::Propose(text, suggestions) => {
                let user = format!(
                    "Descripción:\n{text}\n\nSugerencias que la persona ya vio:\n{}",
                    suggestions.join("\n")
                );
                Reply::Proposal(
                    ask(PROPOSE_SYSTEM, &user, PROPOSE_MODEL, PROPOSE_TOKENS).and_then(|t| {
                        parse_proposal(&t)
                            .ok_or_else(|| "Lumi no devolvió una propuesta legible.".to_owned())
                    }),
                )
            }
        };
        if tx.send(reply).is_err() {
            return;
        }
    }
}

#[derive(PartialEq, Eq)]
enum Mode {
    Writing,
    Proposing,
    Review,
}

struct Ui {
    text: String,
    suggestions: Vec<String>,
    status: String,
    proposal: Option<Proposal>,
    mode: Mode,
}

fn draw(frame: &mut ratatui::Frame<'_>, ui: &Ui) {
    let [main, footer] =
        Layout::vertical([Constraint::Min(3), Constraint::Length(1)]).areas(frame.area());
    let keys = match ui.mode {
        Mode::Writing => "Escribe lo que quieres · F5 proponer producto · Esc salir",
        Mode::Proposing => "Lumi está preparando la propuesta… · Esc salir",
        Mode::Review => "Enter guardar propuesta · Esc volver a escribir",
    };
    frame.render_widget(
        Paragraph::new(format!("{keys}   {}", ui.status))
            .style(Style::default().add_modifier(Modifier::DIM)),
        footer,
    );
    if ui.mode == Mode::Review
        && let Some(p) = &ui.proposal
    {
        let body = proposal_markdown(&ui.text, &ui.suggestions, p);
        frame.render_widget(
            Paragraph::new(body)
                .wrap(Wrap { trim: false })
                .block(Block::bordered().title(" Propuesta de Lumi ")),
            main,
        );
        return;
    }
    let [left, right] =
        Layout::horizontal([Constraint::Percentage(60), Constraint::Percentage(40)]).areas(main);
    frame.render_widget(
        Paragraph::new(format!("{}▏", ui.text))
            .wrap(Wrap { trim: false })
            .block(Block::bordered().title(" ¿Qué quieres construir? ")),
        left,
    );
    let lines: Vec<Line<'_>> = if ui.suggestions.is_empty() {
        vec![
            Line::from("Las sugerencias aparecen cuando haces una pausa.")
                .style(Style::default().add_modifier(Modifier::DIM)),
        ]
    } else {
        ui.suggestions
            .iter()
            .flat_map(|s| [Line::from(format!("• {s}")), Line::from("")])
            .collect()
    };
    frame.render_widget(
        Paragraph::new(Text::from(lines))
            .wrap(Wrap { trim: false })
            .block(Block::bordered().title(" Lumi sugiere ")),
        right,
    );
}

/// The interactive loop; returns the proposal and its saved path when the person saved one.
fn interact(dir: &Path) -> Result<Option<(PathBuf, Proposal)>, String> {
    let (to_worker, worker_rx) = mpsc::channel();
    let (worker_tx, from_worker) = mpsc::channel();
    std::thread::spawn(move || worker(worker_rx, worker_tx));

    let mut terminal = ratatui::init();
    let mut ui = Ui {
        text: String::new(),
        suggestions: Vec::new(),
        status: String::new(),
        proposal: None,
        mode: Mode::Writing,
    };
    let mut pacer = Pacer::new(Instant::now());
    let result = loop {
        if let Err(e) = terminal.draw(|f| draw(f, &ui)) {
            break Err(e.to_string());
        }
        while let Ok(reply) = from_worker.try_recv() {
            match reply {
                Reply::Suggestions(r) => {
                    pacer.answered();
                    match r {
                        Ok(s) if !s.is_empty() => {
                            ui.suggestions = s;
                            ui.status.clear();
                        }
                        Ok(_) => ui.status = "Lumi no dio sugerencias legibles.".to_owned(),
                        Err(e) => ui.status = e,
                    }
                }
                Reply::Proposal(r) => match r {
                    Ok(p) => {
                        ui.proposal = Some(p);
                        ui.mode = Mode::Review;
                        ui.status.clear();
                    }
                    Err(e) => {
                        ui.mode = Mode::Writing;
                        ui.status = e;
                    }
                },
            }
        }
        if ui.mode == Mode::Writing && pacer.due(Instant::now(), &ui.text) {
            pacer.sending(&ui.text);
            ui.status = "Lumi está leyendo…".to_owned();
            let _ = to_worker.send(Request::Suggest(ui.text.clone()));
        }
        match event::poll(Duration::from_millis(100)) {
            Ok(false) => continue,
            Ok(true) => {}
            Err(e) => break Err(e.to_string()),
        }
        let key = match event::read() {
            Ok(Event::Key(k)) if k.kind == KeyEventKind::Press => k,
            Ok(_) => continue,
            Err(e) => break Err(e.to_string()),
        };
        let ctrl_c =
            key.code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL);
        match (&ui.mode, key.code) {
            (_, _) if ctrl_c => break Ok(None),
            (Mode::Review, KeyCode::Esc) => ui.mode = Mode::Writing,
            (Mode::Review, KeyCode::Enter) => {
                let Some(p) = ui.proposal.clone() else {
                    continue;
                };
                break save(dir, &ui.text, &ui.suggestions, &p).map(|path| Some((path, p)));
            }
            (Mode::Review, _) => {}
            (_, KeyCode::Esc) => break Ok(None),
            (Mode::Proposing, _) => {}
            (Mode::Writing, KeyCode::F(5)) => {
                if ui.text.trim().chars().count() < MIN_CHARS {
                    ui.status = "Describe un poco más antes de pedir la propuesta.".to_owned();
                } else {
                    ui.mode = Mode::Proposing;
                    let _ =
                        to_worker.send(Request::Propose(ui.text.clone(), ui.suggestions.clone()));
                }
            }
            (Mode::Writing, KeyCode::Enter) => {
                ui.text.push('\n');
                pacer.edited(Instant::now());
            }
            (Mode::Writing, KeyCode::Backspace) => {
                ui.text.pop();
                pacer.edited(Instant::now());
            }
            (Mode::Writing, KeyCode::Char(c)) if !key.modifiers.contains(KeyModifiers::CONTROL) => {
                ui.text.push(c);
                pacer.edited(Instant::now());
            }
            _ => {}
        }
    };
    ratatui::restore();
    result
}

fn save(
    dir: &Path,
    description: &str,
    suggestions: &[String],
    p: &Proposal,
) -> Result<PathBuf, String> {
    let folder = dir.join("prompt-new");
    std::fs::create_dir_all(&folder)
        .map_err(|e| format!("no se pudo crear {}: {e}", folder.display()))?;
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let file = folder.join(format!("{secs}-{}.md", p.name));
    std::fs::write(&file, proposal_markdown(description, suggestions, p))
        .map_err(|e| format!("no se pudo escribir {}: {e}", file.display()))?;
    Ok(file)
}

/// `sounding prompt new`. Returns the process exit code.
pub(crate) fn run(_args: &[std::ffi::OsString]) -> i32 {
    let path = std::env::var_os("SOUNDING_DB").map_or_else(index::default_path, PathBuf::from);
    crate::audit::init(&path);
    if !lumi::configured() {
        eprintln!(
            "Lumi no tiene la clave de la plataforma: guárdala desde el panel de Lumi en la ventana de Sounding."
        );
        return 1;
    }
    let Some(dir) = path.parent() else {
        eprintln!("el índice {} no tiene carpeta", path.display());
        return 1;
    };
    match interact(dir) {
        Ok(Some((file, p))) => {
            println!("Propuesta guardada en {}", file.display());
            println!("Para crearla:\n  {}", new_command(&p));
            0
        }
        Ok(None) => 0,
        Err(e) => {
            eprintln!("{e}");
            1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn suggestions_come_from_the_array_in_the_answer() {
        let t = "Claro:\n[\"¿Quién lo usa?\", \"  \", \"¿Qué datos guarda?\"]\nfin";
        assert_eq!(
            parse_suggestions(t),
            vec!["¿Quién lo usa?", "¿Qué datos guarda?"]
        );
    }

    #[test]
    fn suggestions_are_capped_and_garbage_is_empty() {
        assert_eq!(
            parse_suggestions("[\"a\",\"b\",\"c\",\"d\",\"e\"]").len(),
            MAX_SUGGESTIONS
        );
        assert!(parse_suggestions("no hay arreglo").is_empty());
        assert!(parse_suggestions("[no es json]").is_empty());
        assert!(parse_suggestions("").is_empty());
        assert!(parse_suggestions("[1, 2]").is_empty());
    }

    #[test]
    fn a_proposal_is_normalised() {
        let t = r#"Aquí va: {"name":"Mi Gestor de Gastos!","about":" Registra gastos ","stack":"Rust",
            "kind":"desktop","notes":["supone Windows",""],"structure":["src/","src/main.rs"],
            "slices":["ver la lista vacía"]} gracias"#;
        let p = parse_proposal(t).unwrap();
        assert_eq!(p.name, "mi-gestor-de-gastos");
        assert_eq!(p.about, "Registra gastos");
        assert_eq!(p.stack, "rust");
        assert_eq!(p.kind, "desktop");
        assert_eq!(p.notes, vec!["supone Windows"]);
        assert_eq!(p.structure, "src/\nsrc/main.rs");
        assert_eq!(p.slices, vec!["ver la lista vacía"]);
    }

    #[test]
    fn unknown_stack_and_kind_and_missing_name() {
        let p = parse_proposal(r#"{"name":"x","stack":"cobol","kind":"mobile"}"#).unwrap();
        assert_eq!((p.stack.as_str(), p.kind.as_str()), ("other", ""));
        assert!(parse_proposal(r#"{"name":"!!!"}"#).is_none());
        assert!(parse_proposal(r#"{"about":"sin nombre"}"#).is_none());
        assert!(parse_proposal("nada").is_none());
        assert!(parse_proposal("{").is_none());
    }

    #[test]
    fn kebab_edges() {
        assert_eq!(kebab("  --Hola  Mundo--  "), "hola-mundo");
        assert_eq!(kebab("ÁÉ"), "");
        assert_eq!(kebab("a"), "a");
        assert_eq!(kebab(""), "");
    }

    #[test]
    fn the_command_quotes_for_powershell_and_skips_empty_fields() {
        let p = Proposal {
            name: "gastos".into(),
            about: "it's simple".into(),
            stack: "rust".into(),
            notes: vec!["n1".into()],
            ..Proposal::default()
        };
        assert_eq!(
            new_command(&p),
            "sounding new 'gastos' --about 'it''s simple' --stack 'rust' --note 'n1'"
        );
    }

    #[test]
    fn the_markdown_carries_every_section_and_the_command() {
        let p = parse_proposal(r#"{"name":"g","slices":["uno","dos"],"notes":["n"]}"#).unwrap();
        let md = proposal_markdown("quiero algo", &["¿quién?".into()], &p);
        for part in [
            "# g",
            "## Estructura",
            "1. uno\n2. dos",
            "- n",
            "sounding new 'g'",
            "quiero algo",
            "- ¿quién?",
        ] {
            assert!(md.contains(part), "falta {part:?} en\n{md}");
        }
    }

    #[test]
    fn the_pacer_waits_for_a_pause_a_new_text_and_no_request_in_flight() {
        let t0 = Instant::now();
        let text = "una aplicación para registrar gastos";
        let mut p = Pacer::new(t0);
        assert!(!p.due(t0, text), "sin pausa todavía");
        assert!(
            !p.due(t0 + PAUSE - Duration::from_millis(1), text),
            "un milisegundo antes de la pausa"
        );
        assert!(p.due(t0 + PAUSE, text), "justo en la pausa");
        assert!(!p.due(t0 + PAUSE, "corto"), "texto demasiado corto");
        assert!(
            !p.due(t0 + PAUSE, &"a".repeat(MIN_CHARS - 1)),
            "uno menos que el mínimo"
        );
        assert!(
            p.due(t0 + PAUSE, &"a".repeat(MIN_CHARS)),
            "exactamente el mínimo"
        );
        p.sending(text);
        assert!(
            !p.due(t0 + PAUSE * 2, "otro texto distinto y largo"),
            "hay una petición en curso"
        );
        p.answered();
        assert!(!p.due(t0 + PAUSE * 2, text), "el mismo texto ya se envió");
        p.edited(t0 + PAUSE * 2);
        assert!(
            !p.due(t0 + PAUSE * 2, "otro texto distinto y largo"),
            "acaba de escribir"
        );
        assert!(p.due(t0 + PAUSE * 3, "otro texto distinto y largo"));
    }
}
