//! What friends tell each other, as the JSON sealed inside their events: letters from one
//! handheld to another (a friend request, its answer, a new presence key, a goodbye, an invite)
//! and the presence each handheld publishes for all its friends at once.

use serde_json::{json, Map, Value};

use crate::identity::{hex, unhex};

/// A game, as a friend's list shows it and as another handheld looks for it on its shelf.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Game {
    /// Its name, as the shelf shows it.
    pub title: String,
    /// The system it is for, as omega-zero names systems in its files: `gba`, `snes`, `psp`.
    pub system: String,
}

/// A room a friend is hosting, and how to get into it: the name it is listed under in the
/// lobby and its password.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Room {
    pub nick: String,
    pub password: String,
}

/// What a handheld tells its friends about itself.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Presence {
    pub name: String,
    /// False once it has gone to sleep or powered off, or stopped showing itself online.
    pub online: bool,
    /// The game being played, unless its player keeps that to themselves.
    pub game: Option<Game>,
    /// The room being hosted, which friends may join.
    pub room: Option<Room>,
}

/// An invite to play: the game, and the room it is hosted in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Invite {
    pub game: Game,
    pub room: Room,
}

/// A letter from one handheld to another.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Letter {
    /// Asks to be friends, saying who asks and handing over the key their presence is sealed
    /// with.
    Request {
        name: String,
        key: [u8; 32],
    },
    /// Says yes to a request, handing over the answerer's presence key.
    Accept {
        name: String,
        key: [u8; 32],
    },
    /// A presence key made anew, after a friend was removed.
    Key {
        key: [u8; 32],
    },
    /// No longer friends.
    Remove,
    Invite(Invite),
}

impl Game {
    fn to_json(&self) -> Value {
        json!({ "title": self.title, "system": self.system })
    }

    fn from_json(value: &Value) -> Option<Game> {
        Some(Game {
            title: text(value, "title")?,
            system: text(value, "system")?,
        })
    }
}

impl Room {
    /// A password for a room hosted for friends: ten letters and digits, with none that reads
    /// as another, from the system's random numbers.
    pub fn new_password() -> String {
        const DIGITS: &[u8] = b"23456789abcdefghjkmnpqrstuvwxyz";
        crate::identity::random::<10>()
            .iter()
            .map(|b| DIGITS[usize::from(*b) % DIGITS.len()] as char)
            .collect()
    }

    fn to_json(&self) -> Value {
        json!({ "nick": self.nick, "password": self.password })
    }

    fn from_json(value: &Value) -> Option<Room> {
        Some(Room {
            nick: text(value, "nick")?,
            password: text(value, "password")?,
        })
    }
}

impl Presence {
    pub fn to_json(&self) -> String {
        let mut out = Map::new();
        out.insert("name".into(), self.name.clone().into());
        out.insert("online".into(), self.online.into());
        if let Some(game) = &self.game {
            out.insert("game".into(), game.to_json());
        }
        if let Some(room) = &self.room {
            out.insert("room".into(), room.to_json());
        }
        Value::Object(out).to_string()
    }

    pub fn from_json(text: &str) -> Option<Presence> {
        let value: Value = serde_json::from_str(text).ok()?;
        Some(Presence {
            name: self::text(&value, "name")?,
            online: value.get("online")?.as_bool()?,
            game: value.get("game").and_then(Game::from_json),
            room: value.get("room").and_then(Room::from_json),
        })
    }
}

impl Letter {
    pub fn to_json(&self) -> String {
        match self {
            Letter::Request { name, key } => {
                json!({ "type": "request", "name": name, "key": hex(key) })
            }
            Letter::Accept { name, key } => {
                json!({ "type": "accept", "name": name, "key": hex(key) })
            }
            Letter::Key { key } => json!({ "type": "key", "key": hex(key) }),
            Letter::Remove => json!({ "type": "remove" }),
            Letter::Invite(invite) => json!({
                "type": "invite",
                "game": invite.game.to_json(),
                "room": invite.room.to_json(),
            }),
        }
        .to_string()
    }

    pub fn from_json(text: &str) -> Option<Letter> {
        let value: Value = serde_json::from_str(text).ok()?;
        let key = || -> Option<[u8; 32]> { unhex(value.get("key")?.as_str()?)?.try_into().ok() };
        Some(match value.get("type")?.as_str()? {
            "request" => Letter::Request {
                name: self::text(&value, "name")?,
                key: key()?,
            },
            "accept" => Letter::Accept {
                name: self::text(&value, "name")?,
                key: key()?,
            },
            "key" => Letter::Key { key: key()? },
            "remove" => Letter::Remove,
            "invite" => Letter::Invite(Invite {
                game: Game::from_json(value.get("game")?)?,
                room: Room::from_json(value.get("room")?)?,
            }),
            _ => return None,
        })
    }
}

/// A name or a word as another handheld sent it: printable, trimmed, and no longer than 31
/// bytes, as omega-zero keeps its own name.
pub fn clean_name(name: &str) -> String {
    let kept: String = name.chars().filter(|c| !c.is_control()).collect();
    let mut kept = kept.trim().to_string();
    while kept.len() > 31 {
        kept.pop();
    }
    kept.trim_end().to_string()
}

fn text(value: &Value, key: &str) -> Option<String> {
    Some(clean_name_long(value.get(key)?.as_str()?))
}

/// A game's title or a password: printable and trimmed, no longer than 127 bytes.
fn clean_name_long(text: &str) -> String {
    let kept: String = text.chars().filter(|c| !c.is_control()).collect();
    let mut kept = kept.trim().to_string();
    while kept.len() > 127 {
        kept.pop();
    }
    kept
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_letter_reads_back_as_written() {
        let game = Game {
            title: "Pokémon Emerald".into(),
            system: "gba".into(),
        };
        let room = Room {
            nick: "Dana".into(),
            password: "k3y".into(),
        };
        for letter in [
            Letter::Request {
                name: "Dana".into(),
                key: [7; 32],
            },
            Letter::Accept {
                name: "Sam".into(),
                key: [9; 32],
            },
            Letter::Key { key: [1; 32] },
            Letter::Remove,
            Letter::Invite(Invite { game, room }),
        ] {
            assert_eq!(Letter::from_json(&letter.to_json()), Some(letter));
        }
        assert_eq!(Letter::from_json(r#"{"type":"poke"}"#), None);
    }

    #[test]
    fn presence_reads_back_with_or_without_a_game() {
        let mut presence = Presence {
            name: "Dana".into(),
            online: true,
            game: None,
            room: None,
        };
        assert_eq!(
            Presence::from_json(&presence.to_json()).as_ref(),
            Some(&presence)
        );
        presence.game = Some(Game {
            title: "Tetris".into(),
            system: "gb".into(),
        });
        presence.room = Some(Room {
            nick: "Dana".into(),
            password: "pw".into(),
        });
        assert_eq!(Presence::from_json(&presence.to_json()), Some(presence));
    }

    #[test]
    fn a_name_from_another_handheld_is_kept_printable_and_short() {
        assert_eq!(clean_name("  Da\u{7}na \n"), "Dana");
        assert_eq!(clean_name(&"x".repeat(40)).len(), 31);
    }
}
