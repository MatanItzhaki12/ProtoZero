//! A yes-or-no question before Settings does what cannot be taken back: Saves putting a backup
//! back or deleting, FROM BACKUP putting the NAS's save in place of the handheld's, signing out
//! of RetroAchievements, forgetting a Wi-Fi network or a Bluetooth device, and taking a game off
//! RECENTS on the shelf. The question stands in a panel over the screen (question.rs), the bar's
//! actions turn to B NO and A YES, and it takes every press until it is answered. Over a panel of
//! Settings, the panel's note says what answering yes means.

use super::*;

/// What a question asks about, and so what A YES does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ask {
    /// SAVE: a backup by its place, put back as the save, or deleted.
    RestoreBackup(u16),
    DeleteBackup(u16),
    /// STATES: a state by its place, deleted, or made the one the game resumes from.
    DeleteState(u16),
    ResumeFrom(u16),
    /// SAVE: the save itself, deleted; GAME: every state of the game, deleted.
    DeleteSave,
    DeleteAllStates,
    /// FROM BACKUP: the NAS's copy of a save, by its place, put on the handheld.
    CopyFromNas(u16),
    /// ACHIEVEMENTS' Account: signed out, the account forgotten.
    SignOut,
    /// Network: a saved network forgotten, by its id.
    ForgetNetwork(u32),
    /// Bluetooth: a paired device forgotten, by its address.
    ForgetDevice(String),
    /// RECENTS: the game picked taken off it.
    RemoveRecent,
}

impl Ask {
    /// The title over the question's panel: the screen it is asked on.
    pub fn title(&self) -> &'static str {
        match self {
            Ask::RestoreBackup(_)
            | Ask::DeleteBackup(_)
            | Ask::DeleteState(_)
            | Ask::ResumeFrom(_)
            | Ask::DeleteSave
            | Ask::DeleteAllStates => "SAVES",
            Ask::CopyFromNas(_) => "FROM BACKUP",
            Ask::SignOut => "ACHIEVEMENTS",
            Ask::ForgetNetwork(_) => "WI-FI",
            Ask::ForgetDevice(_) => "BLUETOOTH",
            Ask::RemoveRecent => "RECENTS",
        }
    }

    /// The question, in the panel.
    pub fn question(&self) -> &'static str {
        match self {
            Ask::RestoreBackup(_) => "Restore this backup?",
            Ask::DeleteBackup(_) => "Delete this backup?",
            Ask::DeleteState(_) => "Delete this state?",
            Ask::ResumeFrom(_) => "Resume from this state?",
            Ask::DeleteSave => "Delete this save?",
            Ask::DeleteAllStates => "Delete every state?",
            Ask::CopyFromNas(_) => "Copy this save from the NAS?",
            Ask::SignOut => "Sign out of RetroAchievements?",
            Ask::ForgetNetwork(_) => "Forget this network?",
            Ask::ForgetDevice(_) => "Forget this device?",
            Ask::RemoveRecent => "Remove from Recents?",
        }
    }

    /// What answering yes means, in the note under a panel's rows while it is asked.
    pub fn detail(&self) -> &'static str {
        match self {
            Ask::RestoreBackup(_) => "The save now is kept as a backup first",
            Ask::DeleteBackup(_) => "This copy cannot be brought back",
            Ask::DeleteState(_) => "This state cannot be brought back",
            Ask::ResumeFrom(_) => "The game picks up here when it goes in",
            Ask::DeleteSave => "The game starts over; a backup is kept first",
            Ask::DeleteAllStates => "Its resume point and saved states all go",
            Ask::CopyFromNas(_) => "The handheld's own is kept aside first",
            Ask::SignOut => "Unlocks stop until you sign in again",
            Ask::ForgetNetwork(_) => "Its password has to be typed again",
            Ask::ForgetDevice(_) => "It has to be paired again",
            Ask::RemoveRecent => "The game stays on its own shelf",
        }
    }
}

impl App {
    /// The question up, while one is.
    pub fn asking(&self) -> Option<&Ask> {
        self.asking.as_ref()
    }

    /// Puts `ask` up, over the screen it is asked on.
    pub(crate) fn ask(&mut self, ask: Ask) {
        self.asking = Some(ask);
    }

    pub fn set_ask_panel(&mut self, panel: Lone) {
        self.ask_panel = Some(panel);
    }

    /// A press while a question is up: A does what it asks, B or MENU lets it go, and the rest
    /// wait.
    pub(crate) fn ask_input(&mut self, action: Action) {
        match action {
            Action::GbaDown(Btn::A) => {
                if let Some(ask) = self.asking.take() {
                    self.act_on(ask);
                }
            }
            Action::GbaDown(Btn::B) | Action::QuickMenu => self.asking = None,
            _ => {}
        }
    }

    /// What a question answered yes asked for.
    fn act_on(&mut self, ask: Ask) {
        let now = self.now();
        match ask {
            Ask::CopyFromNas(i) => self.copy_from_nas(i),
            Ask::SignOut => self.sign_out_achievements(),
            Ask::ForgetNetwork(id) => self.wifi.forget(id),
            Ask::ForgetDevice(mac) => self.bluetooth.forget(&mac, now),
            Ask::RemoveRecent => self.remove_recent(now),
            ask => self.saves_act(ask),
        }
    }

    /// The question over the screen, while it is up, the screen darkened behind it.
    pub(crate) fn draw_ask(&self, out: &mut Vec<Draw>) {
        if let (Some(_), Some(panel)) = (&self.asking, &self.ask_panel) {
            crate::screens::question::dim_behind(out);
            panel.draw(out);
        }
    }
}
