//! The accounts the setup signs in to, each checked with its service before anything is kept:
//! RetroAchievements, whose password is swapped for the token the site hands back and never
//! written, and ScreenScraper, whose account Cart Labels uses. The setup's page and the
//! handheld's own SCREENSCRAPER step both check through [`Checks`].

use crate::json::Json;
use crate::label_sync::{self, escape, Account, Curl, Http};

/// Where RetroAchievements signs a player in.
const CHEEVOS_LOGIN: &str = "https://retroachievements.org/dorequest.php";

/// Asks each service whether it takes an account.
pub trait Checks: Send + Sync {
    /// RetroAchievements' answer to `user` and `password`: the name as the site spells it and
    /// the token it hands back, or why it refused.
    fn cheevos(&self, user: &str, password: &str) -> Result<(String, String), String>;

    /// ScreenScraper's answer to `account`: nothing, or why it refused.
    fn scraper(&self, account: &Account) -> Result<(), String>;

    /// This build can sign in to ScreenScraper: it was built with the program's key.
    fn has_scraper(&self) -> bool;
}

/// The services themselves, over the network through curl.
pub struct LiveChecks;

impl Checks for LiveChecks {
    fn cheevos(&self, user: &str, password: &str) -> Result<(String, String), String> {
        check_cheevos(&mut Curl, user, password)
    }

    fn scraper(&self, account: &Account) -> Result<(), String> {
        let Some(key) = label_sync::dev_key() else {
            return Err("This build has no ScreenScraper key".into());
        };
        label_sync::check_account(&mut Curl, key, account).map_err(|f| f.why().to_string())
    }

    fn has_scraper(&self) -> bool {
        label_sync::dev_key().is_some()
    }
}

/// Signs `user` in to RetroAchievements with `password`, as its emulators do: the name and the
/// token on success, else what the site said.
pub fn check_cheevos(
    http: &mut dyn Http,
    user: &str,
    password: &str,
) -> Result<(String, String), String> {
    let form = format!("r=login2&u={}&p={}", escape(user), escape(password));
    let Some((status, body)) = http.post(CHEEVOS_LOGIN, &form) else {
        return Err("RetroAchievements could not be reached".into());
    };
    read_cheevos(status, &body)
}

/// RetroAchievements' answer to a sign-in.
pub fn read_cheevos(status: u16, body: &[u8]) -> Result<(String, String), String> {
    let text = String::from_utf8_lossy(body);
    let json = Json::parse(&text);
    let field = |key: &str| {
        json.as_ref()
            .and_then(|j| j.get(key)?.text().map(str::to_string))
            .filter(|t| !t.is_empty())
    };
    if let (Some(name), Some(token)) = (field("User"), field("Token")) {
        return Ok((name, token));
    }
    Err(match (field("Error"), status) {
        (Some(why), _) => why,
        (None, 401 | 403) => "RetroAchievements refused that user name or password".into(),
        (None, _) => "RetroAchievements gave an answer it should not".into(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Site(u16, &'static str, Vec<(String, String)>);

    impl Http for Site {
        fn get(&mut self, _: &str) -> Option<(u16, Vec<u8>)> {
            None
        }

        fn post(&mut self, url: &str, form: &str) -> Option<(u16, Vec<u8>)> {
            self.2.push((url.to_string(), form.to_string()));
            Some((self.0, self.1.as_bytes().to_vec()))
        }
    }

    #[test]
    fn a_sign_in_the_site_takes_gives_the_name_and_token() {
        let mut site = Site(
            200,
            r#"{"Success":true,"User":"Matan","Token":"abc123","Score":5}"#,
            Vec::new(),
        );
        assert_eq!(
            check_cheevos(&mut site, "matan", "p&ss word"),
            Ok(("Matan".into(), "abc123".into()))
        );
        assert_eq!(site.2[0].0, CHEEVOS_LOGIN);
        assert_eq!(site.2[0].1, "r=login2&u=matan&p=p%26ss%20word");
    }

    #[test]
    fn a_refusal_says_why() {
        let refused = read_cheevos(
            401,
            br#"{"Success":false,"Error":"Invalid User/Password combination.","Status":401}"#,
        );
        assert_eq!(refused, Err("Invalid User/Password combination.".into()));
        assert!(read_cheevos(403, b"").unwrap_err().contains("refused"));
        assert!(read_cheevos(500, b"<html>").is_err());
    }
}
