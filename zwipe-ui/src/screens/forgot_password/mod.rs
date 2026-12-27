//! Forgot password: an email field with Send reset link under it, then Back to log in and Create account. The reset itself happens on the website, from the emailed link.
//!
//! The client keeps a [`State`] while the screen is up and hands every keystroke in as [`Action::EditEmail`]. The address is judged once Send reset link is pressed, by [`account::reset_send_error`], and from then on as it changes: only text that can't be an address is turned down, so an account whose address was accepted under older rules still gets its link. One that passes is sent as typed and the server judges it. One request is out at a time: Send reset link, or Enter in the field, does nothing until it answers. A success hands the email to Login with [`Effect::Prefill`] and turns the form into Check your email ([`State::sent_line`]), whose Back to log in goes to Login in place of this screen. The text input and its focus stay in the client.

#[cfg(test)]
mod tests;

use crate::account;
use crate::check_email::SentLine;
use crate::generation::{Generation, Ticket};

/// The screen's title.
pub const TITLE: &str = "Forgot password";

/// The email field's label and placeholder.
pub const EMAIL: &str = "Email";

/// The button back to Login.
pub const BACK: &str = "Back to log in";

/// The submit button.
pub const SEND: &str = "Send reset link";

/// The button to Register.
pub const CREATE_ACCOUNT: &str = "Create account";

/// Where an action sends the user. The client maps each to its own route.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Destination {
    /// Back where the user came from, Login, from Back to log in.
    Previous,
    /// Login in place of this screen, from Back to log in once a request went in.
    Login,
    /// Register, from Create account.
    Register,
}

/// What a user does on Forgot password, and each reply the client hands back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    /// Sets the email to what is typed.
    EditEmail(String),
    /// Presses Send reset link. The email is judged from then on; the request goes out when it passes.
    Submit,
    /// The request holding `ticket` went in.
    Sent {
        /// The ticket from the [`Effect::RequestReset`] this answers.
        ticket: Ticket,
    },
    /// The request holding `ticket` failed. The client has already logged it.
    Failed {
        /// The ticket from the [`Effect::RequestReset`] this answers.
        ticket: Ticket,
        /// Why, as the user reads it, shown under the email until it changes.
        message: String,
    },
    /// Presses Back to log in, under the form or under Check your email.
    Back,
    /// Presses Create account.
    CreateProfile,
}

/// What an action asks the client to do, in the order it should do it.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Effect {
    /// Asks for a reset link and answers with [`Action::Sent`] or [`Action::Failed`] carrying this ticket.
    RequestReset {
        /// The ticket to hand back.
        ticket: Ticket,
        /// The email as typed.
        email: String,
    },
    /// Hands this email to Login to fill in.
    Prefill(String),
    /// Goes to this screen.
    Navigate(Destination),
}

/// Forgot password for one visit: the field empty, nothing judged, nothing out.
///
/// Every request takes a fresh [`Ticket`] from one [`Generation`] and keeps the address it sent, so its reply finds it and an unknown or repeated ticket changes nothing.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct State {
    email: String,
    /// Whether Send reset link was pressed, after which the email shows its line even empty.
    attempted: bool,
    /// The request out and the address it sent, until its reply.
    out: Option<(Ticket, String)>,
    /// The address a request that went in sent, after which Check your email shows.
    sent: Option<String>,
    tickets: Generation,
    /// Why the last request failed, until the email changes or another request goes out.
    failure: Option<String>,
}

impl State {
    /// The screen as it first draws: the field empty, nothing out.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Applies `action` and returns what the client must do, in order.
    ///
    /// Send reset link does nothing once a request went in, as the form is gone.
    #[must_use = "the client performs the effects"]
    pub fn update(&mut self, action: Action) -> Vec<Effect> {
        match action {
            Action::EditEmail(value) => {
                if value != self.email {
                    self.failure = None;
                }
                self.email = value;
                Vec::new()
            }
            Action::Submit => self.submit(),
            Action::Sent { ticket } => {
                let Some(email) = self.settle(ticket) else {
                    return Vec::new();
                };
                self.sent = Some(email.clone());
                vec![Effect::Prefill(email)]
            }
            Action::Failed { ticket, message } => {
                if self.settle(ticket).is_some() {
                    self.failure = Some(message);
                }
                Vec::new()
            }
            Action::Back if self.sent.is_some() => vec![Effect::Navigate(Destination::Login)],
            Action::Back => vec![Effect::Navigate(Destination::Previous)],
            Action::CreateProfile => vec![Effect::Navigate(Destination::Register)],
        }
    }

    /// The line under the email: once a send was tried, what keeps it from being an address, as it
    /// changes; before that only that it is blank, and nothing while the field is empty.
    #[must_use]
    pub fn error(&self) -> Option<String> {
        if self.attempted {
            return account::reset_send_error(&self.email);
        }
        if self.email.is_empty() {
            return None;
        }
        account::reset_email_error(&self.email)
    }

    /// Why the last request failed, shown under the email until it changes or another request
    /// goes out. It never holds Send reset link, so a retry is one press.
    #[must_use]
    pub fn failure(&self) -> Option<&str> {
        self.failure.as_deref()
    }

    /// Whether the email's error line is showing, which holds Send reset link.
    #[must_use]
    pub fn submit_held(&self) -> bool {
        self.error().is_some()
    }

    /// Whether the email holds text, which Send reset link waits for.
    #[must_use]
    pub fn is_filled(&self) -> bool {
        !self.email.is_empty()
    }

    /// Whether a request is out, which holds Send reset link and Enter.
    #[must_use]
    pub fn is_loading(&self) -> bool {
        self.out.is_some()
    }

    /// Check your email's line once a request went in, which takes the form's place; `None`
    /// while the form shows.
    #[must_use]
    pub fn sent_line(&self) -> Option<SentLine> {
        self.sent.as_deref().map(SentLine::reset)
    }

    fn submit(&mut self) -> Vec<Effect> {
        if self.sent.is_some() || self.out.is_some() {
            return Vec::new();
        }
        self.attempted = true;
        if self.error().is_some() {
            return Vec::new();
        }
        let ticket = self.tickets.next_ticket();
        self.failure = None;
        self.out = Some((ticket, self.email.clone()));
        vec![Effect::RequestReset {
            ticket,
            email: self.email.clone(),
        }]
    }

    /// Ends the request holding `ticket`, and returns the address it sent if it was the one out.
    fn settle(&mut self, ticket: Ticket) -> Option<String> {
        if self.out.as_ref().is_none_or(|(out, _)| *out != ticket) {
            return None;
        }
        self.out.take().map(|(_, email)| email)
    }
}
