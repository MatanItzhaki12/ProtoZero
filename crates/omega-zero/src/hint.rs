//! Game Hint, in the in-game menu: a hint for wherever the player is, worked out by an AI from
//! a screenshot of the game, and, where RetroAchievements runs, the game's rich presence: its
//! set's status line, read from the game's memory as it runs, as "Route 110 | 3 badges". Both
//! come from the game as it is now, never from the account's unlocks, so a game picked up from
//! any save is asked about as it stands.
//!
//! There are two ways to ask. Ask on Phone serves a page from the handheld on the Wi-Fi, which
//! a QR code opens: the screenshot, the question, and the chat apps to paste them into
//! (hint_phone.rs). Ask AI sends both to an AI service with the player's own key (hint_ai.rs).

use std::fmt::Write as _;

/// The game in play, which the question names.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Hint {
    /// The game's name: the cart file's without its tags.
    pub game: String,
    /// Its system, in full: "Game Boy Advance".
    pub system: String,
    /// Where the save stands, as RetroAchievements' rich presence for the game reads it from the
    /// game's memory as it runs: "Route 110 | 3 badges". None where the game has none, or
    /// RetroAchievements is off.
    pub progress: Option<String>,
}

impl Hint {
    /// The question for an AI: the game, and a short hint asked for from where the screenshot
    /// shows the player is. `picture` says a screenshot comes with it.
    pub fn question(&self, picture: bool) -> String {
        let mut q = format!("I'm playing {} on the {}.", self.game, self.system);
        if let Some(progress) = &self.progress {
            let _ = write!(
                q,
                " The game's status, read from its memory just now, is: \"{progress}\". It \
                 tells how far into the story I am."
            );
        }
        if picture {
            q.push_str(
                " A screenshot of my screen is attached: work out from it where I am in the game \
                 and what I'm doing.",
            );
        }
        q.push_str(
            " Where should I go and what should I do next? Give a short hint, under 80 words, \
             without spoiling the story.",
        );
        q
    }
}

/// The chat apps Ask on Phone's page opens.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Chat {
    ChatGpt,
    Claude,
    /// Gemini's link takes no question: the page copies it to paste.
    Gemini,
    Perplexity,
    Grok,
    Copilot,
}

impl Chat {
    pub const ALL: [Chat; 6] = [
        Chat::ChatGpt,
        Chat::Claude,
        Chat::Gemini,
        Chat::Perplexity,
        Chat::Grok,
        Chat::Copilot,
    ];

    /// Its name in a sentence.
    pub fn name(self) -> &'static str {
        match self {
            Chat::ChatGpt => "ChatGPT",
            Chat::Claude => "Claude",
            Chat::Gemini => "Gemini",
            Chat::Perplexity => "Perplexity",
            Chat::Grok => "Grok",
            Chat::Copilot => "Copilot",
        }
    }

    /// The link that opens the chat, with `question` typed in where its link takes one. A
    /// phone with the chat's app opens the app, which may leave the question out (Claude's
    /// does), so the page copies it to paste as well.
    pub fn link(self, question: &str) -> String {
        let at = match self {
            Chat::ChatGpt => "https://chatgpt.com/?q=",
            Chat::Claude => "https://claude.ai/new?q=",
            Chat::Gemini => return "https://gemini.google.com/app".to_string(),
            Chat::Perplexity => "https://www.perplexity.ai/search?q=",
            Chat::Grok => "https://grok.com/?q=",
            Chat::Copilot => "https://copilot.microsoft.com/?q=",
        };
        format!("{at}{}", percent(question))
    }
}

/// `text` encoded for a link's query, as a form encodes it: a space as a plus, which keeps the
/// QR code small, and all else but the unreserved characters percent-encoded.
pub fn percent(text: &str) -> String {
    let mut out = String::with_capacity(text.len() * 3);
    for b in text.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                out.push(b as char);
            }
            b' ' => out.push('+'),
            b => {
                let _ = write!(out, "%{b:02X}");
            }
        }
    }
    out
}

/// The most modules across a QR code a page's address makes: version 4's, which holds 78
/// characters, past the longest address there is, an IPv6 one with a port.
pub const QR_MAX: u32 = 33;

/// How many art pixels a QR code's module takes each way: two, so a phone reads it off the
/// screen from a hand's width away.
const QR_PX: u32 = 2;
/// The light border round the code, in modules, which a reader needs to find it.
const QR_QUIET: u32 = 3;
/// The room a panel leaves above and below the code.
pub const QR_GAP: u32 = 4;

/// A QR code's modules, row by row from the top left: `true` is dark.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Qr {
    pub size: u32,
    pub dark: Vec<bool>,
}

impl Qr {
    /// `text` as a QR code, at the lowest error correction, which keeps the code smallest for a
    /// screen read up close; none for text too long for any.
    pub fn of(text: &str) -> Option<Qr> {
        use qrcodegen::{QrCode, QrCodeEcc};
        let code = QrCode::encode_text(text, QrCodeEcc::Low).ok()?;
        let size = code.size();
        let dark = (0..size)
            .flat_map(|y| (0..size).map(move |x| (x, y)))
            .map(|(x, y)| code.get_module(x, y))
            .collect();
        Some(Qr {
            size: size as u32,
            dark,
        })
    }

    pub fn at(&self, x: u32, y: u32) -> bool {
        self.dark
            .get((y * self.size + x) as usize)
            .copied()
            .unwrap_or(false)
    }

    /// How wide and tall the code is drawn, its border and all, in art pixels.
    pub fn side(&self) -> u32 {
        (self.size + 2 * QR_QUIET) * QR_PX
    }

    /// The code drawn on `face` from `(x, y)`: black on white whatever the palette, as a phone
    /// reads best.
    pub fn draw(&self, face: &mut omega_ui::UndoFace, x: u32, y: u32) {
        let side = self.side() as i32;
        let (x, y) = (x as i32, y as i32);
        omega_ui::kit::pixel::fill(face, [x, y, side, side], [255, 255, 255]);
        let at = (QR_QUIET * QR_PX) as i32;
        for my in 0..self.size {
            for mx in 0..self.size {
                if self.at(mx, my) {
                    let px = [
                        x + at + (mx * QR_PX) as i32,
                        y + at + (my * QR_PX) as i32,
                        QR_PX as i32,
                        QR_PX as i32,
                    ];
                    omega_ui::kit::pixel::fill(face, px, [0, 0, 0]);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn emerald() -> Hint {
        Hint {
            game: "Pokemon Emerald".into(),
            system: "Game Boy Advance".into(),
            progress: None,
        }
    }

    #[test]
    fn the_question_names_the_game_and_asks_from_the_screenshot() {
        assert_eq!(
            emerald().question(true),
            "I'm playing Pokemon Emerald on the Game Boy Advance. A screenshot of my screen is \
             attached: work out from it where I am in the game and what I'm doing. Where should \
             I go and what should I do next? Give a short hint, under 80 words, without spoiling \
             the story."
        );
        assert!(!emerald().question(false).contains("screenshot"));
    }

    #[test]
    fn the_games_status_tells_the_ai_how_far_the_story_has_come() {
        let hint = Hint {
            progress: Some("Route 110 | 3 badges".into()),
            ..emerald()
        };
        assert!(hint.question(true).starts_with(
            "I'm playing Pokemon Emerald on the Game Boy Advance. The game's status, read from \
             its memory just now, is: \"Route 110 | 3 badges\". It tells how far into the story \
             I am. A screenshot"
        ));
    }

    #[test]
    fn a_chat_link_carries_the_question_percent_encoded_where_it_takes_one() {
        assert_eq!(
            Chat::Claude.link("Where to? A&B"),
            "https://claude.ai/new?q=Where+to%3F+A%26B"
        );
        assert_eq!(
            Chat::Gemini.link("Where to?"),
            "https://gemini.google.com/app"
        );
    }

    #[test]
    fn a_page_address_makes_a_qr_code_a_phone_can_read() {
        let qr = Qr::of("http://[fe80::ffff:ffff:ffff:ffff%wlan0]:65535/abcde/").expect("a QR");
        assert!(qr.size <= QR_MAX, "{} modules", qr.size);
        assert_eq!(qr.dark.len() as u32, qr.size * qr.size);
        // a finder pattern's dark corner
        assert!(qr.at(0, 0));
    }
}
