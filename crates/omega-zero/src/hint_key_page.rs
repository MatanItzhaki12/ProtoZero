//! Settings › Gameplay › Game Hints' API key, pasted on a phone rather than typed on the
//! handheld: A on API Key, on the Wi-Fi, shows a QR code for a page the handheld serves with a
//! box for the key and one for the model. The page takes one save, then says so; the handheld
//! keeps what was saved in `Config/ai_keys.ini`, as a key typed there is kept.

use std::io;
use std::net::IpAddr;
use std::sync::mpsc::{channel, Receiver};

use crate::hint_ai::Provider;
use crate::hint_phone::{escaped, form_fields, PhonePage, Reply, Request, STYLE};

/// The longest key or model the page takes, as the handheld's keyboard does.
const FIELD_MAX: usize = omega_ui::LONG_TEXT;

/// What the phone saved: the key, and the model, empty for the service's default.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pasted {
    pub key: String,
    pub model: String,
}

/// The page while it is served; dropping it stops the server.
pub struct KeyPage {
    page: PhonePage,
    pub provider: Provider,
    saved: Receiver<Pasted>,
}

impl KeyPage {
    /// Serves the page for `provider`'s key at `ip`, its model box holding `model` (the
    /// default where none is set).
    pub fn open(ip: IpAddr, provider: Provider, model: &str) -> io::Result<KeyPage> {
        let (tx, saved) = channel();
        let model = match model {
            "" => provider.default_model().to_string(),
            m => m.to_string(),
        };
        let page = PhonePage::serve(ip, "omega-key-page", move || {
            let mut done = false;
            move |request: &Request| match (request.post, request.path.as_str()) {
                (_, "/" | "/save") if done => Reply::html(saved_page(provider)),
                (false, "/") => Reply::html(form(provider, &model, None)),
                (true, "/save") => match pasted(&request.body, provider) {
                    Ok(pasted) => {
                        done = tx.send(pasted).is_ok();
                        Reply::html(saved_page(provider))
                    }
                    Err(why) => Reply::html(form(provider, &model, Some(why))),
                },
                _ => Reply::missing(),
            }
        })?;
        Ok(KeyPage {
            page,
            provider,
            saved,
        })
    }

    /// The address the QR code holds.
    pub fn url(&self) -> &str {
        self.page.url()
    }

    /// What the phone saved, once it has.
    pub fn take(&self) -> Option<Pasted> {
        self.saved.try_recv().ok()
    }
}

/// The form's key and model, trimmed, or why they will not do. A model left as the default is
/// kept as none, so a later default is followed.
pub(crate) fn pasted(body: &[u8], provider: Provider) -> Result<Pasted, &'static str> {
    let fields = form_fields(body);
    let field = |name: &str| {
        fields
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, v)| v.trim().to_string())
            .unwrap_or_default()
    };
    let (key, model) = (field("key"), field("model"));
    let fits =
        |text: &str| text.chars().count() <= FIELD_MAX && !text.chars().any(char::is_control);
    if key.is_empty() {
        return Err("Paste the key first.");
    }
    if !fits(&key) || key.contains(' ') {
        return Err("That does not look like a key: paste it again.");
    }
    if !fits(&model) {
        return Err("That model name is too long.");
    }
    Ok(Pasted {
        key,
        model: match model {
            m if m == provider.default_model() => String::new(),
            m => m,
        },
    })
}

fn form(provider: Provider, model: &str, why: Option<&str>) -> String {
    let name = escaped(provider.name());
    let why = why.map_or(String::new(), |w| {
        format!("<p class=\"why\">{}</p>", escaped(w))
    });
    head(
        &format!("{name} API key"),
        &format!(
            "<h1>{name} API key</h1><p class=\"system\">For Game Hint on the handheld. Get one at \
             <a href=\"https://{at}\">{at}</a>.</p>{why}\
             <form method=\"post\" action=\"save\">\
             <label>Key<input name=\"key\" autocomplete=\"off\" autocapitalize=\"off\" \
             spellcheck=\"false\" autofocus></label>\
             <label>Model<input name=\"model\" value=\"{model}\" autocomplete=\"off\" \
             autocapitalize=\"off\" spellcheck=\"false\"></label>\
             <button>Save on the handheld</button></form>",
            at = escaped(provider.keys_at()),
            model = escaped(model),
        ),
    )
}

fn saved_page(provider: Provider) -> String {
    head(
        "Saved",
        &format!(
            "<h1>Saved</h1><p>The handheld has your {} key. You can close this page.</p>",
            escaped(provider.name())
        ),
    )
}

fn head(title: &str, body: &str) -> String {
    format!(
        "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\">\
         <meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">\
         <title>{}</title><style>{STYLE}{FORM_STYLE}</style></head><body>{body}</body></html>",
        escaped(title)
    )
}

const FORM_STYLE: &str = "a{color:#8ab4ff}label{display:block;margin:.8rem 0;color:#aaa}\
input{display:block;box-sizing:border-box;width:100%;margin-top:.3rem;padding:.6rem;font:inherit;\
background:#222;color:#eee;border:1px solid #444;border-radius:.4rem}button{width:100%;\
padding:.8rem;font:inherit;font-weight:bold;border:0;border-radius:.4rem;background:#3b6ef5;\
color:#fff}.why{color:#ff8a80}";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_form_and_the_saved_page_fit_a_phone() {
        use crate::hint_phone::tests::fits_a_phone;
        let model = "anthropic/claude-opus-5-5:a-model-name-longer-than-a-phone-is-wide";
        fits_a_phone(&form(
            Provider::OpenRouter,
            model,
            Some("Paste the key first"),
        ));
        fits_a_phone(&saved_page(Provider::OpenRouter));
    }

    #[test]
    fn a_pasted_key_is_trimmed_and_a_default_model_kept_as_none() {
        let got = pasted(
            b"key=+AIza-abc%2B1+&model=gemini-flash-latest",
            Provider::Gemini,
        );
        assert_eq!(
            got,
            Ok(Pasted {
                key: "AIza-abc+1".into(),
                model: String::new(),
            })
        );
        let other = pasted(b"key=sk&model=gemini-pro", Provider::Gemini).unwrap();
        assert_eq!(other.model, "gemini-pro");
    }

    #[test]
    fn an_empty_or_broken_key_is_refused() {
        assert!(pasted(b"key=&model=", Provider::Claude).is_err());
        assert!(pasted(b"key=two+words", Provider::Claude).is_err());
        assert!(pasted(b"key=a%0Ab", Provider::Claude).is_err());
    }
}
