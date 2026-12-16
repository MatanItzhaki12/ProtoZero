//! Ask AI, Game Hint's answer on the handheld itself: the hint's question and a screenshot sent
//! to an AI service with the player's own API key, and its answer shown in the menu.
//!
//! The services are the major ones, each in its own request shape: Gemini (whose API has a free
//! tier, a key from aistudio.google.com/apikey), Claude, and those that take OpenAI's chat
//! completions: ChatGPT, Grok, Mistral, DeepSeek and OpenRouter. Settings › Gameplay › Game Hints picks one,
//! and its key and model are kept in `Config/ai_keys.ini`, which can be typed on the keyboard or
//! written on a computer, as `gemini_key = ...` and `gemini_model = ...`.
//!
//! The request goes out through curl on a thread of its own, as every other request does, so
//! the menu stays live while it is asked; tests put a stand-in in its place.

use std::io::{Read, Write};
use std::path::Path;
use std::process::{Command, Stdio};

use omega_store::CONFIG_DIR;

use crate::json::{quote, Json};

/// Where the keys and the models picked are kept, under the card's `Config/`.
pub const KEYS_FILE: &str = "ai_keys.ini";

/// Where the last answer is kept, under the card's `Config/`: the game it was for on the first
/// line, the service's key on the second, the answer after.
pub const LAST_FILE: &str = "ai_hint_last.txt";

/// How long a request may take, in seconds: an answer with a picture can take a while.
const MAX_SECS: &str = "60";

/// The most an answer may run to, in tokens: a short hint, with room for a model that thinks
/// before it answers.
const MAX_TOKENS: u32 = 4096;

/// An AI service Ask AI can send to.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Provider {
    Gemini,
    Claude,
    ChatGpt,
    Grok,
    Mistral,
    DeepSeek,
    OpenRouter,
}

impl Provider {
    pub const ALL: [Provider; 7] = [
        Provider::Gemini,
        Provider::Claude,
        Provider::ChatGpt,
        Provider::Grok,
        Provider::Mistral,
        Provider::DeepSeek,
        Provider::OpenRouter,
    ];

    /// The name the state and the keys file keep it by.
    pub fn key(self) -> &'static str {
        match self {
            Provider::Gemini => "gemini",
            Provider::Claude => "claude",
            Provider::ChatGpt => "chatgpt",
            Provider::Grok => "grok",
            Provider::Mistral => "mistral",
            Provider::DeepSeek => "deepseek",
            Provider::OpenRouter => "openrouter",
        }
    }

    /// The service kept as `key`, if it is one.
    pub fn of(key: &str) -> Option<Provider> {
        Provider::ALL.into_iter().find(|p| p.key() == key)
    }

    /// Its name, as Settings prints it.
    pub fn word(self) -> &'static str {
        match self {
            Provider::Gemini => "GEMINI",
            Provider::Claude => "CLAUDE",
            Provider::ChatGpt => "CHATGPT",
            Provider::Grok => "GROK",
            Provider::Mistral => "MISTRAL",
            Provider::DeepSeek => "DEEPSEEK",
            Provider::OpenRouter => "OPENROUTER",
        }
    }

    /// Its name in a sentence.
    pub fn name(self) -> &'static str {
        match self {
            Provider::Gemini => "Gemini",
            Provider::Claude => "Claude",
            Provider::ChatGpt => "ChatGPT",
            Provider::Grok => "Grok",
            Provider::Mistral => "Mistral",
            Provider::DeepSeek => "DeepSeek",
            Provider::OpenRouter => "OpenRouter",
        }
    }

    /// Where its keys are made, for Settings' note.
    pub fn keys_at(self) -> &'static str {
        match self {
            Provider::Gemini => "aistudio.google.com/apikey",
            Provider::Claude => "platform.claude.com",
            Provider::ChatGpt => "platform.openai.com",
            Provider::Grok => "console.x.ai",
            Provider::Mistral => "console.mistral.ai",
            Provider::DeepSeek => "platform.deepseek.com",
            Provider::OpenRouter => "openrouter.ai/keys",
        }
    }

    /// The model asked unless Settings names another: a quick, cheap one that sees pictures.
    pub fn default_model(self) -> &'static str {
        match self {
            Provider::Gemini => "gemini-flash-latest",
            Provider::Claude => "claude-haiku-5-5",
            Provider::ChatGpt => "gpt-5-mini",
            Provider::Grok => "grok-4",
            Provider::Mistral => "mistral-small-latest",
            Provider::DeepSeek => "deepseek-chat",
            Provider::OpenRouter => "openrouter/auto",
        }
    }

    /// It is sent the screenshot: all but DeepSeek's chat, which reads text alone.
    pub fn sees_pictures(self) -> bool {
        self != Provider::DeepSeek
    }

    /// Where an OpenAI-shaped service takes chat completions.
    fn chat_url(self) -> &'static str {
        match self {
            Provider::ChatGpt => "https://api.openai.com/v1/chat/completions",
            Provider::Grok => "https://api.x.ai/v1/chat/completions",
            Provider::Mistral => "https://api.mistral.ai/v1/chat/completions",
            Provider::DeepSeek => "https://api.deepseek.com/chat/completions",
            Provider::OpenRouter => "https://openrouter.ai/api/v1/chat/completions",
            Provider::Gemini | Provider::Claude => "",
        }
    }
}

/// A service's key and the model picked for it, as the keys file has them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Keyed {
    pub key: String,
    /// Empty for the service's default.
    pub model: String,
}

fn keys_path() -> String {
    format!("{CONFIG_DIR}/{KEYS_FILE}")
}

/// `provider`'s key and model, from the keys file on the card at `root`.
pub fn keyed(root: &Path, provider: Provider) -> Keyed {
    let fields = omega_store::ini::read(root, &keys_path());
    let field = |what: &str| {
        fields
            .get(&format!("{}_{what}", provider.key()))
            .map(|v| v.trim().to_string())
            .unwrap_or_default()
    };
    Keyed {
        key: field("key"),
        model: field("model"),
    }
}

/// The last answer kept for `game`, and the service that gave it: none for another game.
pub fn last_answer(root: &Path, game: &str) -> Option<(Provider, String)> {
    let text = std::fs::read_to_string(root.join(CONFIG_DIR).join(LAST_FILE)).ok()?;
    let mut lines = text.splitn(3, '\n');
    let (for_game, provider, answer) = (lines.next()?, lines.next()?, lines.next()?);
    let provider = Provider::of(provider.trim())?;
    (for_game.trim() == game && !answer.trim().is_empty())
        .then(|| (provider, answer.trim().to_string()))
}

/// Keeps `answer` as the last for `game`, in place of the one before, whatever game it was for.
pub fn keep_last_answer(
    root: &Path,
    game: &str,
    provider: Provider,
    answer: &str,
) -> std::io::Result<()> {
    let dir = root.join(CONFIG_DIR);
    std::fs::create_dir_all(&dir)?;
    let text = format!("{}\n{}\n{}\n", game.trim(), provider.key(), answer.trim());
    omega_store::atomic_write(&dir.join(LAST_FILE), text.as_bytes())
}

/// Keeps `provider`'s key, or its model, in the keys file; empty takes it out.
pub fn keep(root: &Path, provider: Provider, what: &str, value: &str) -> std::io::Result<()> {
    let name = format!("{}_{what}", provider.key());
    match value.trim() {
        "" => omega_store::ini::remove(root, &keys_path(), &name),
        v => omega_store::ini::write(root, &keys_path(), &name, v),
    }
}

/// One question for a service.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ask {
    pub provider: Provider,
    pub key: String,
    pub model: String,
    pub question: String,
    /// The screen as a PNG, for a service that sees pictures.
    pub picture: Option<Vec<u8>>,
}

/// A request as curl sends it: where, its headers and its JSON body.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Request {
    pub url: String,
    pub headers: Vec<String>,
    pub body: String,
}

impl Ask {
    /// The model asked: the one picked, or the service's default.
    pub fn model(&self) -> &str {
        match self.model.trim() {
            "" => self.provider.default_model(),
            m => m,
        }
    }

    pub fn request(&self) -> Request {
        let model = self.model();
        let question = quote(&self.question);
        let picture = self
            .picture
            .as_deref()
            .filter(|_| self.provider.sees_pictures())
            .map(base64);
        match self.provider {
            Provider::Gemini => {
                let mut parts = vec![format!("{{\"text\":{question}}}")];
                if let Some(png) = picture {
                    parts.push(format!(
                        "{{\"inline_data\":{{\"mime_type\":\"image/png\",\"data\":\"{png}\"}}}}"
                    ));
                }
                Request {
                    url: format!(
                        "https://generativelanguage.googleapis.com/v1beta/models/{}:generateContent",
                        crate::hint::percent(model)
                    ),
                    headers: vec![
                        format!("x-goog-api-key: {}", self.key),
                        "content-type: application/json".to_string(),
                    ],
                    body: format!("{{\"contents\":[{{\"parts\":[{}]}}]}}", parts.join(",")),
                }
            }
            Provider::Claude => {
                let mut content = Vec::new();
                if let Some(png) = picture {
                    content.push(format!(
                        "{{\"type\":\"image\",\"source\":{{\"type\":\"base64\",\
                         \"media_type\":\"image/png\",\"data\":\"{png}\"}}}}"
                    ));
                }
                content.push(format!("{{\"type\":\"text\",\"text\":{question}}}"));
                Request {
                    url: "https://api.anthropic.com/v1/messages".to_string(),
                    headers: vec![
                        format!("x-api-key: {}", self.key),
                        "anthropic-version: 2023-06-01".to_string(),
                        "content-type: application/json".to_string(),
                    ],
                    body: format!(
                        "{{\"model\":{},\"max_tokens\":{MAX_TOKENS},\"messages\":[{{\"role\":\
                         \"user\",\"content\":[{}]}}]}}",
                        quote(model),
                        content.join(",")
                    ),
                }
            }
            _ => {
                let content = match picture {
                    Some(png) => format!(
                        "[{{\"type\":\"text\",\"text\":{question}}},{{\"type\":\"image_url\",\
                         \"image_url\":{{\"url\":\"data:image/png;base64,{png}\"}}}}]"
                    ),
                    None => question,
                };
                Request {
                    url: self.provider.chat_url().to_string(),
                    headers: vec![
                        format!("authorization: Bearer {}", self.key),
                        "content-type: application/json".to_string(),
                    ],
                    body: format!(
                        "{{\"model\":{},\"messages\":[{{\"role\":\"user\",\"content\":{content}}}]}}",
                        quote(model)
                    ),
                }
            }
        }
    }
}

/// The answer in a service's reply, or what went wrong in a few words.
pub fn answer_of(provider: Provider, reply: &str) -> Result<String, String> {
    let json = Json::parse(reply.trim()).ok_or_else(|| "No answer came back".to_string())?;
    if let Some(error) = json.get("error") {
        let said = error
            .get("message")
            .and_then(Json::text)
            .or_else(|| error.text())
            .unwrap_or("The service refused");
        return Err(said.to_string());
    }
    let texts: Vec<&str> = match provider {
        Provider::Gemini => json
            .get("candidates")
            .and_then(|c| c.list().first())
            .and_then(|c| c.get("content"))
            .and_then(|c| c.get("parts"))
            .map(|parts| {
                parts
                    .list()
                    .iter()
                    .filter_map(|p| p.get("text")?.text())
                    .collect()
            })
            .unwrap_or_default(),
        Provider::Claude => json
            .get("content")
            .map(|blocks| {
                blocks
                    .list()
                    .iter()
                    .filter(|b| b.get("type").and_then(Json::text) == Some("text"))
                    .filter_map(|b| b.get("text")?.text())
                    .collect()
            })
            .unwrap_or_default(),
        _ => json
            .get("choices")
            .and_then(|c| c.list().first())
            .and_then(|c| c.get("message"))
            .and_then(|m| m.get("content"))
            .and_then(Json::text)
            .into_iter()
            .collect(),
    };
    let answer = plain(&texts.concat());
    match answer.is_empty() {
        true => Err("The service gave no answer".to_string()),
        false => Ok(answer),
    }
}

/// An answer as the menu's font prints it: Markdown's marks taken off, and its lines kept as
/// paragraphs.
fn plain(text: &str) -> String {
    text.lines()
        .map(|line| {
            let line = line.trim();
            let line = line.trim_start_matches('#').trim_start();
            let line = match line.strip_prefix("* ").or_else(|| line.strip_prefix("- ")) {
                Some(rest) => format!("- {rest}"),
                None => line.to_string(),
            };
            line.replace("**", "").replace('`', "")
        })
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

/// `bytes` in base64, as a JSON body carries a picture.
pub fn base64(bytes: &[u8]) -> String {
    const ABC: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let n = chunk
            .iter()
            .enumerate()
            .fold(0u32, |n, (i, b)| n | u32::from(*b) << (16 - 8 * i));
        for i in 0..4 {
            match i <= chunk.len() {
                true => out.push(ABC[(n >> (18 - 6 * i) & 63) as usize] as char),
                false => out.push('='),
            }
        }
    }
    out
}

/// Asks `ask` of its service through curl, the body handed over on curl's input so the picture
/// is not on its command line.
pub fn ask_with_curl(ask: &Ask) -> Result<String, String> {
    let request = ask.request();
    let mut command = Command::new("curl");
    command.args(["-sS", "--max-time", MAX_SECS, "-X", "POST"]);
    for header in &request.headers {
        command.args(["-H", header]);
    }
    command
        .args(["--data-binary", "@-", &request.url])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = command
        .spawn()
        .map_err(|e| format!("curl would not start: {e}"))?;
    if let Some(mut input) = child.stdin.take() {
        // a failed write shows as curl's own error below
        let _ = input.write_all(request.body.as_bytes());
    }
    let mut reply = String::new();
    if let Some(mut out) = child.stdout.take() {
        let _ = out.read_to_string(&mut reply);
    }
    let mut said = String::new();
    if let Some(mut err) = child.stderr.take() {
        let _ = err.read_to_string(&mut said);
    }
    let status = child.wait().map_err(|e| e.to_string())?;
    if !status.success() && reply.trim().is_empty() {
        crate::log!("ai hint: curl: {}", said.trim());
        return Err(match status.code() {
            Some(6 | 7) => "No connection to the service".to_string(),
            Some(28) => "The service took too long".to_string(),
            _ => "The request failed".to_string(),
        });
    }
    answer_of(ask.provider, &reply)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ask(provider: Provider, picture: bool) -> Ask {
        Ask {
            provider,
            key: "KEY".into(),
            model: String::new(),
            question: "Where \"now\"?".into(),
            picture: picture.then(|| vec![1, 2, 3]),
        }
    }

    #[test]
    fn base64_pads_as_it_should() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
        assert_eq!(base64(b"foobar"), "Zm9vYmFy");
    }

    #[test]
    fn every_request_is_json_with_the_question_and_the_picture() {
        for provider in Provider::ALL {
            let r = ask(provider, true).request();
            let body = Json::parse(&r.body).unwrap_or_else(|| panic!("{provider:?}: {}", r.body));
            assert!(r.body.contains("Where \\\"now\\\"?"), "{provider:?}");
            assert_eq!(
                r.body.contains("AQID"),
                provider.sees_pictures(),
                "{provider:?}: the picture"
            );
            assert!(r.headers.iter().any(|h| h.contains("KEY")), "{provider:?}");
            assert!(r.url.starts_with("https://"), "{provider:?}");
            assert!(body.get("contents").is_some() || r.body.contains(provider.default_model()));
        }
        let gemini = ask(Provider::Gemini, false).request();
        assert_eq!(
            gemini.url,
            "https://generativelanguage.googleapis.com/v1beta/models/gemini-flash-latest:generateContent"
        );
    }

    #[test]
    fn a_model_picked_is_the_one_asked() {
        let mut a = ask(Provider::Claude, false);
        a.model = " claude-sonnet-5-5 ".into();
        assert!(a.request().body.contains("\"model\":\"claude-sonnet-5-5\""));
    }

    #[test]
    fn each_service_answer_is_read() {
        let gemini = r#"{"candidates":[{"content":{"parts":[{"text":"Go **north**."}]}}]}"#;
        assert_eq!(answer_of(Provider::Gemini, gemini), Ok("Go north.".into()));
        let claude = r#"{"content":[{"type":"thinking","thinking":""},{"type":"text","text":"Head to Mauville."}],"stop_reason":"end_turn"}"#;
        assert_eq!(
            answer_of(Provider::Claude, claude),
            Ok("Head to Mauville.".into())
        );
        let openai = r###"{"choices":[{"message":{"content":"## Hint\n* Surf east"}}]}"###;
        assert_eq!(
            answer_of(Provider::Grok, openai),
            Ok("Hint\n- Surf east".into())
        );
        let refused = r#"{"error":{"message":"API key not valid."}}"#;
        assert_eq!(
            answer_of(Provider::Gemini, refused),
            Err("API key not valid.".into())
        );
        assert!(answer_of(Provider::ChatGpt, "<html>").is_err());
    }

    #[test]
    fn keys_are_kept_on_the_card_and_taken_out_when_cleared() {
        let d = tempfile::tempdir().unwrap();
        keep(d.path(), Provider::Gemini, "key", " AIza-test ").unwrap();
        keep(d.path(), Provider::Gemini, "model", "gemini-pro-latest").unwrap();
        let k = keyed(d.path(), Provider::Gemini);
        assert_eq!(k.key, "AIza-test");
        assert_eq!(k.model, "gemini-pro-latest");
        assert_eq!(keyed(d.path(), Provider::Claude), Keyed::default());
        keep(d.path(), Provider::Gemini, "key", "").unwrap();
        assert_eq!(keyed(d.path(), Provider::Gemini).key, "");
    }
}
