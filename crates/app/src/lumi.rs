//! Lumi's model calls on the operator's platform (`ai.inovacc.dev`): the conversation through
//! the native Gemini route (`POST /v1/native/<route>/models/<route>:generateContent`, the
//! binding of Lumi's model protocol), which also carries a screen capture or an image riding
//! with a question; the knowledge documents through `POST /v1/chat/completions`. The credential is Sounding's own entry in the Windows Credential Manager
//! (service `Sounding`, user `ai.inovacc.dev`); it is read per call and never logged, shown or
//! returned. What leaves: the person's conversation and a summary of the chosen repository
//! (name, branch, HEAD, recent commit summaries and authors, the names and line counts of
//! uncommitted changes), never a file's content. Nothing here writes to a repository.

use std::path::Path;

use serde::{Deserialize, Serialize};

const BASE_URL: &str = "https://ai.inovacc.dev";
/// The platform's native Gemini route (and model) of the conversation and of dictation; it
/// takes images and audio as `inlineData`.
const NATIVE_ROUTE: &str = "kb-media";
const MAX_TOKENS: u32 = 1500;
const SERVICE: &str = "sounding";
/// The service the key was saved under before the rename. Deprecated: read until 2026-11-26.
const LEGACY_SERVICE: &str = "d-coder";
const USER: &str = "ai.inovacc.dev";
/// Most turns of the conversation sent with a question, and most characters of each.
const MAX_TURNS: usize = 12;
const MAX_TURN_CHARS: usize = 8000;
pub(crate) const RECENT_COMMITS: i64 = 30;
const CHANGED_FILES: usize = 100;

const SYSTEM: &str = "Eres Lumi, el asistente de Sounding, una aplicación de escritorio que lee \
repositorios git locales sin modificarlos. Respondes en español, de forma breve y concreta. Te \
basas en el resumen del repositorio que viene a continuación; si la respuesta no está en él, lo \
dices y sugieres dónde mirarlo en Sounding (Historial, Cambios, Archivos o la búsqueda). No \
inventas commits, archivos ni autores. No puedes cambiar nada en el repositorio.";

/// One turn of the conversation as the panel keeps it: `role` is `user` or `assistant`.
#[derive(Debug, Clone, Deserialize)]
pub(crate) struct Turn {
    pub(crate) role: String,
    pub(crate) content: String,
}

/// Lumi's answer and what the platform counted for it.
#[derive(Debug, Serialize)]
pub(crate) struct Answer {
    pub(crate) text: String,
    pub(crate) prompt_tokens: u64,
    pub(crate) completion_tokens: u64,
    /// The answer hit its token ceiling.
    pub(crate) cut_short: bool,
}

/// What the repository summary is built from, read by the caller from the index and git.
pub(crate) struct RepoContext<'a> {
    pub(crate) root: &'a str,
    pub(crate) head_ref: Option<&'a str>,
    pub(crate) head: Option<&'a str>,
    pub(crate) commits: i64,
    pub(crate) files: i64,
    pub(crate) recent: &'a [domain::CommitInfo],
    pub(crate) changes: Option<&'a domain::WorktreeDiff>,
    /// Minutes east of UTC of the person's clock: commit dates are given in their calendar.
    pub(crate) utc_offset_minutes: i64,
}

/// Whether Sounding has a platform credential saved.
pub(crate) fn configured() -> bool {
    credential().is_ok()
}

fn credential() -> Result<String, String> {
    let read = |service: &str| {
        keyring::Entry::new(service, USER)
            .map_err(|_| "No se pudo abrir el Administrador de credenciales.".to_owned())
            .map(|e| e.get_password())
    };
    let mut found = read(SERVICE)?;
    if matches!(found, Err(keyring::Error::NoEntry)) {
        found = read(LEGACY_SERVICE)?;
        if found.is_ok() {
            eprintln!(
                "lumi: the key is under the deprecated service {LEGACY_SERVICE}; save it under {SERVICE} before 2026-11-26"
            );
        }
    }
    match found {
        Ok(v) if !v.trim().is_empty() => Ok(v.trim().to_owned()),
        Ok(_) | Err(keyring::Error::NoEntry) => {
            Err("Lumi no tiene clave de IA guardada en este equipo.".to_owned())
        }
        Err(_) => Err("No se pudo leer la clave de IA.".to_owned()),
    }
}

/// The repository summary sent as context, in plain text.
pub(crate) fn summary(ctx: &RepoContext<'_>) -> String {
    let name = Path::new(ctx.root)
        .file_name()
        .map_or_else(|| ctx.root.to_owned(), |n| n.to_string_lossy().into_owned());
    let mut s = format!(
        "Repositorio: {name}\nRama: {}\nHEAD: {}\nCommits en el índice: {}\nArchivos en HEAD: {}\n",
        ctx.head_ref.unwrap_or("(HEAD separado)"),
        ctx.head
            .map_or("(sin commits)", |h| h.get(..10).unwrap_or(h)),
        ctx.commits,
        ctx.files,
    );
    if !ctx.recent.is_empty() {
        s.push_str("\nÚltimos commits (más reciente primero; id, fecha local, autor, resumen):\n");
        for c in ctx.recent {
            s.push_str(&format!(
                "- {} {} {}: {}\n",
                c.id.get(..10).unwrap_or(&c.id),
                day(c.author_time + ctx.utc_offset_minutes * 60),
                c.author_name,
                c.summary
            ));
        }
    }
    match ctx.changes {
        Some(w) if w.files.is_empty() => s.push_str("\nCambios sin confirmar: ninguno.\n"),
        Some(w) => {
            s.push_str(&format!(
                "\nCambios sin confirmar ({} archivos{}):\n",
                w.files.len(),
                if w.files_truncated {
                    ", lista recortada"
                } else {
                    ""
                }
            ));
            for f in w.files.iter().take(CHANGED_FILES) {
                if f.binary {
                    s.push_str(&format!("- {} (binario)\n", f.path));
                } else {
                    s.push_str(&format!("- {} +{} -{}\n", f.path, f.additions, f.deletions));
                }
            }
        }
        None => s.push_str("\nCambios sin confirmar: no se pudieron leer.\n"),
    }
    s
}

/// `YYYY-MM-DD` of a Unix time in the calendar `utc_offset_minutes` east of UTC.
pub(crate) fn local_day(secs: i64, utc_offset_minutes: i64) -> String {
    day(secs + utc_offset_minutes * 60)
}

/// `YYYY-MM-DD` of a Unix time, UTC (civil-from-days, Howard Hinnant's algorithm).
fn day(secs: i64) -> String {
    let z = secs.div_euclid(86_400) + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
}

/// A fresh operation id (`sounding-` and 16 hexadecimal digits): the platform replays a repeat
/// of the same id instead of charging it twice.
fn operation_id() -> String {
    use std::hash::{BuildHasher, Hasher};
    let mut h = std::collections::hash_map::RandomState::new().build_hasher();
    h.write_u128(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos()),
    );
    format!("sounding-{:016x}", h.finish())
}

#[derive(Serialize)]
pub(crate) struct Message<'a> {
    pub(crate) role: &'a str,
    pub(crate) content: &'a str,
}

#[derive(Deserialize)]
struct Completion {
    choices: Vec<Choice>,
    #[serde(default)]
    usage: Option<Usage>,
}

#[derive(Deserialize)]
struct Choice {
    message: Reply,
    #[serde(default)]
    finish_reason: Option<String>,
}

#[derive(Deserialize)]
struct Reply {
    #[serde(default)]
    content: Option<String>,
}

#[derive(Deserialize)]
struct Usage {
    prompt_tokens: u64,
    completion_tokens: u64,
}

/// One image riding with the person's next message (a screen capture or a dropped or pasted
/// file): `data` is base64. It is sent with that message's request only and never stored.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub(crate) struct Image {
    pub(crate) mime_type: String,
    pub(crate) data: String,
}

/// The largest image accepted, decoded.
pub(crate) const MAX_IMAGE_BYTES: usize = 8 * 1024 * 1024;

/// Checks that `image` is one PNG or JPEG, its base64 valid and its size within the cap.
///
/// # Errors
///
/// Another type, base64 that does not decode, bytes that are not what the type says, or too
/// large.
pub(crate) fn check_image(image: &Image) -> Result<(), String> {
    use base64::Engine as _;
    let magic: &[u8] = match image.mime_type.as_str() {
        "image/png" => b"\x89PNG",
        "image/jpeg" => b"\xFF\xD8\xFF",
        _ => return Err("Lumi solo acepta imágenes PNG o JPEG.".to_owned()),
    };
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(image.data.as_bytes())
        .map_err(|_| "La imagen no se pudo leer.".to_owned())?;
    if bytes.len() > MAX_IMAGE_BYTES {
        return Err(format!(
            "La imagen pesa más de {} MiB.",
            MAX_IMAGE_BYTES / (1024 * 1024)
        ));
    }
    if !bytes.starts_with(magic) {
        return Err("La imagen no es lo que dice su tipo.".to_owned());
    }
    Ok(())
}

/// Asks the platform with `turns` (the last one the person's question) over `context`, with
/// `image` riding on that question.
///
/// # Errors
///
/// No credential, an empty question, an invalid image, or the platform refused or did not
/// answer; the text names no credential.
pub(crate) fn ask(turns: &[Turn], context: &str, image: Option<&Image>) -> Result<Answer, String> {
    let last = turns.last().ok_or("No hay pregunta.")?;
    if last.role != "user" || last.content.trim().is_empty() {
        return Err("No hay pregunta.".to_owned());
    }
    if let Some(i) = image {
        check_image(i)?;
    }
    let start = turns.len().saturating_sub(MAX_TURNS);
    let kept: Vec<&Turn> = turns[start..]
        .iter()
        .filter(|t| t.role == "user" || t.role == "assistant")
        .collect();
    let contents: Vec<serde_json::Value> = kept
        .iter()
        .enumerate()
        .map(|(n, t)| {
            let text: String = t.content.chars().take(MAX_TURN_CHARS).collect();
            let mut parts = Vec::new();
            if n + 1 == kept.len()
                && let Some(i) = image
            {
                parts.push(serde_json::json!({ "inlineData": { "mimeType": i.mime_type, "data": i.data } }));
            }
            parts.push(serde_json::json!({ "text": text }));
            let role = if t.role == "user" { "user" } else { "model" };
            serde_json::json!({ "role": role, "parts": parts })
        })
        .collect();
    let body = serde_json::json!({
        "systemInstruction": { "parts": [{ "text": format!("{SYSTEM}\n\n{context}") }] },
        "contents": contents,
        "generationConfig": { "maxOutputTokens": MAX_TOKENS },
    });
    generate(&body)
}

/// A recorded question to transcribe: `data` is base64. It lives only in this request.
#[derive(Debug, Deserialize)]
pub(crate) struct Audio {
    pub(crate) mime_type: String,
    pub(crate) data: String,
}

/// The largest recording accepted, decoded: a minute of Opus is well under it.
const MAX_AUDIO_BYTES: usize = 10 * 1024 * 1024;

/// The words spoken in `audio`, verbatim, for the question box (Lumi's transcription request:
/// the audio inline and an instruction to transcribe it, no tools, temperature 0). An empty
/// string when nothing intelligible was said.
///
/// # Errors
///
/// Not audio, base64 that does not decode, too large, no credential, or the platform refused.
pub(crate) fn transcribe(audio: &Audio) -> Result<String, String> {
    use base64::Engine as _;
    let mime = audio.mime_type.split(';').next().unwrap_or("");
    if !matches!(
        mime,
        "audio/webm" | "audio/ogg" | "audio/wav" | "audio/mp4" | "audio/mpeg"
    ) {
        return Err("Ese formato de audio no se puede transcribir.".to_owned());
    }
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(audio.data.as_bytes())
        .map_err(|_| "La grabación no se pudo leer.".to_owned())?;
    if bytes.is_empty() {
        return Err("No se grabó nada.".to_owned());
    }
    if bytes.len() > MAX_AUDIO_BYTES {
        return Err("La grabación es demasiado larga.".to_owned());
    }
    let body = serde_json::json!({
        "contents": [{
            "role": "user",
            "parts": [
                { "inlineData": { "mimeType": mime, "data": audio.data } },
                { "text": "Transcribe verbatim what is spoken in this audio, in the language actually \
                    spoken (most likely Spanish). Return ONLY the words spoken, exactly as said: no \
                    commentary, no translation, no preface, no quotation marks you add yourself. If \
                    nothing intelligible was said, return an empty string." },
            ],
        }],
        "generationConfig": { "temperature": 0 },
    });
    Ok(generate(&body)?.text.trim().to_owned())
}

/// One `generateContent` request on the platform's native route ([`NATIVE_ROUTE`]), the
/// binding Lumi's model protocol names.
///
/// # Errors
///
/// No credential, or the platform refused or did not answer; the text names no credential.
pub(crate) fn generate(body: &serde_json::Value) -> Result<Answer, String> {
    let v = post(
        &format!("/v1/native/{NATIVE_ROUTE}/models/{NATIVE_ROUTE}:generateContent"),
        body,
    )?;
    let candidate = &v["candidates"][0];
    if candidate.is_null() {
        return Err("La plataforma respondió sin texto.".to_owned());
    }
    let text: String = candidate["content"]["parts"]
        .as_array()
        .map(|p| p.iter().filter_map(|x| x["text"].as_str()).collect())
        .unwrap_or_default();
    Ok(Answer {
        text,
        prompt_tokens: v["usageMetadata"]["promptTokenCount"].as_u64().unwrap_or(0),
        completion_tokens: v["usageMetadata"]["candidatesTokenCount"]
            .as_u64()
            .unwrap_or(0),
        cut_short: candidate["finishReason"].as_str() == Some("MAX_TOKENS"),
    })
}

/// One chat completion of `messages` on `model`, at most `max_tokens` of answer.
///
/// # Errors
///
/// No credential, or the platform refused or did not answer; the text names no credential.
pub(crate) fn complete(
    messages: &[Message<'_>],
    model: &str,
    max_tokens: u32,
) -> Result<Answer, String> {
    let body =
        serde_json::json!({ "model": model, "messages": messages, "max_tokens": max_tokens });
    let completion: Completion = serde_json::from_value(post("/v1/chat/completions", &body)?)
        .map_err(|_| "La respuesta de la plataforma no se pudo leer.".to_owned())?;
    let choice = completion
        .choices
        .into_iter()
        .next()
        .ok_or("La plataforma respondió sin texto.")?;
    let (prompt_tokens, completion_tokens) = completion
        .usage
        .map_or((0, 0), |u| (u.prompt_tokens, u.completion_tokens));
    Ok(Answer {
        text: choice.message.content.unwrap_or_default(),
        prompt_tokens,
        completion_tokens,
        cut_short: choice.finish_reason.as_deref() == Some("length"),
    })
}

/// POSTs `body` to `path` on the platform with the credential and a fresh operation id.
fn post(path: &str, body: &serde_json::Value) -> Result<serde_json::Value, String> {
    let key = credential()?;
    let client = reqwest::blocking::Client::builder()
        .timeout(std::time::Duration::from_secs(180))
        .build()
        .map_err(|_| "No se pudo preparar la conexión.".to_owned())?;
    let response = client
        .post(format!("{BASE_URL}{path}"))
        .bearer_auth(key)
        .header("X-Operation-Id", operation_id())
        .json(body)
        .send()
        .map_err(|e| {
            if e.is_timeout() {
                "La plataforma de IA tardó demasiado en responder.".to_owned()
            } else {
                "No se pudo conectar con la plataforma de IA (ai.inovacc.dev).".to_owned()
            }
        })?;
    let status = response.status();
    if !status.is_success() {
        return Err(match status.as_u16() {
            401 => "La plataforma rechazó la clave de IA.".to_owned(),
            403 => "La clave de IA no tiene permiso para esta función de la plataforma (403)."
                .to_owned(),
            402 | 429 => {
                "La plataforma limitó las peticiones (cuota o ritmo); prueba más tarde.".to_owned()
            }
            413 => "La petición es demasiado grande para la plataforma.".to_owned(),
            code => format!("La plataforma de IA respondió con un error ({code})."),
        });
    }
    response
        .json()
        .map_err(|_| "La respuesta de la plataforma no se pudo leer.".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn day_is_the_utc_calendar_date() {
        assert_eq!(day(0), "1970-01-01");
        assert_eq!(day(1_761_436_800), "2025-10-26");
        assert_eq!(day(951_782_400), "2000-02-29");
    }

    #[test]
    fn summary_names_the_repository_not_its_path_and_lists_changes() {
        let w = domain::WorktreeDiff {
            head: None,
            files: Vec::new(),
            files_truncated: false,
        };
        let ctx = RepoContext {
            root: "C:/work/secret-folder/demo",
            head_ref: Some("main"),
            head: Some("0123456789abcdef"),
            commits: 2,
            files: 5,
            recent: &[],
            changes: Some(&w),
            utc_offset_minutes: 0,
        };
        let s = summary(&ctx);
        assert!(s.starts_with("Repositorio: demo\n"), "{s}");
        assert!(!s.contains("secret-folder"), "{s}");
        assert!(s.contains("HEAD: 0123456789\n"), "{s}");
        assert!(s.contains("Cambios sin confirmar: ninguno."), "{s}");
    }
}
