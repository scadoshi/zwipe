//! Register: username, email, password and confirmation fields that check themselves as they are typed, with Back to log in and Create account under them.
//!
//! The client keeps a [`State`] while the screen is up and hands every keystroke in as an `Edit` action. Each check comes from [`crate::account`]. A field's line waits until the user has left the field holding something, or until a submit, and from then on follows every change; the password's line covers the confirmation. A registration that goes through hands its username to Login with [`Effect::Prefill`] and turns the form into Check your email ([`State::sent_line`]), whose Back to log in goes to Login in place of this screen, so Back does not return to the filled form. The text inputs, their focus, the password rules' `?` and the funnel events stay in the client.

#[cfg(test)]
mod tests;

use std::collections::BTreeSet;

use crate::account::{self, Password};
use crate::check_email::SentLine;
use crate::generation::{Generation, Ticket};
use crate::toast::Toast;
use crate::write_repeat::{self, FormAnswer, FormNote, FormRepeat};

/// The screen's title.
pub const TITLE: &str = "Create account";

/// The button back to Login.
pub const BACK: &str = "Back to log in";

/// The submit button's label.
pub const CREATE_ACCOUNT: &str = "Create account";

/// The submit button's label while a registration is out.
pub const CREATING: &str = "Creating…";

/// A field on the form.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Field {
    /// The username, sent as typed.
    Username,
    /// The email, checked and sent trimmed.
    Email,
    /// The password. Its line covers the confirmation too.
    Password,
    /// The password again. It has no line of its own.
    ConfirmPassword,
}

impl Field {
    /// Every field, top to bottom.
    pub const ALL: [Self; 4] = [
        Self::Username,
        Self::Email,
        Self::Password,
        Self::ConfirmPassword,
    ];

    /// The label above the field.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Username => "Username",
            Self::Email => "Email",
            Self::Password => "Password",
            Self::ConfirmPassword => "Confirm password",
        }
    }

    /// Whether the field hides what is typed.
    #[must_use]
    pub fn is_masked(self) -> bool {
        matches!(self, Self::Password | Self::ConfirmPassword)
    }
}

/// Where an action sends the user. The client maps each to its own route.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Destination {
    /// Back where the user came from, Login, from Back to log in.
    Previous,
    /// Login in place of this screen, from Back to log in once a registration went through.
    Login,
}

/// What a user does on Register, and each reply the client hands back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    /// Sets the username to what is typed.
    EditUsername(String),
    /// Sets the email to what is typed.
    EditEmail(String),
    /// Sets the password to what is typed.
    EditPassword(Password),
    /// Sets the confirmation to what is typed.
    EditConfirm(Password),
    /// Focus left a field. Its line shows from now on, while it holds text.
    Left(Field),
    /// Presses Create account. Every field is judged from then on; the registration goes out when all pass.
    Submit,
    /// The registration holding `ticket` went through.
    Registered {
        /// The ticket from the [`Effect::Register`] this answers.
        ticket: Ticket,
    },
    /// The registration holding `ticket` failed. The client has already logged it; the screen
    /// says why under the form ([`State::failure`]).
    Failed {
        /// The ticket from the [`Effect::Register`] this answers.
        ticket: Ticket,
        /// How it failed: [`FormAnswer::Network`] for a lost answer, [`FormAnswer::RepeatRefused`]
        /// for a taken username.
        answer: FormAnswer,
        /// The client's own words for the error, shown unless the failure follows a lost answer.
        message: String,
    },
    /// Presses Back to log in, under the form or under Check your email.
    Back,
}

/// What an action asks the client to do, in the order it should do it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Effect {
    /// Sends the registration and answers with [`Action::Registered`] or [`Action::Failed`] carrying this ticket.
    Register {
        /// The ticket to hand back.
        ticket: Ticket,
        /// The username as typed.
        username: String,
        /// The email, trimmed.
        email: String,
        /// The password as typed.
        password: Password,
    },
    /// Hands this username to Login to fill in.
    Prefill(String),
    /// Empties the password and confirmation fields, once the account went in: no password stays
    /// on screen or in the client behind Check your email.
    ClearPasswords,
    /// Goes to this screen.
    Navigate(Destination),
    /// Raises this toast.
    Toast(Toast),
}

/// What a registration sends: the username for Login, and the whole of it for telling its
/// repeat.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Registration {
    username: String,
    /// Trimmed, as sent.
    email: String,
    password: Password,
}

/// The registration out, with what it sent.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Sending {
    ticket: Ticket,
    sent: Registration,
}

/// Register for one visit: every field empty, nothing judged, nothing out.
///
/// Every registration takes a fresh [`Ticket`]; a reply lands only while its registration is the one out.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct State {
    username: String,
    email: String,
    password: Password,
    confirm: Password,
    /// Whether Create account was pressed.
    attempted: bool,
    /// The fields the user has left, whose lines show.
    left: BTreeSet<Field>,
    sending: Option<Sending>,
    tickets: Generation,
    /// Whether an earlier registration's answer was lost.
    repeat: FormRepeat<Registration>,
    /// Why the last registration failed, until a field changes or another one goes out.
    failure: Option<String>,
    /// The email a registration that went through sent, once the form gives way to Check your
    /// email. The server answers the same whether or not the email has an account, so the line
    /// says the same either way.
    registered: Option<String>,
}

impl State {
    /// The screen as it first draws: every field empty, nothing out.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Applies `action` and returns what the client must do, in order.
    ///
    /// Create account does nothing while a registration is out, as its button is held.
    #[must_use = "the client performs the effects"]
    pub fn update(&mut self, action: Action) -> Vec<Effect> {
        match action {
            Action::EditUsername(value) => {
                if value != self.username {
                    self.failure = None;
                }
                self.username = value;
                Vec::new()
            }
            Action::EditEmail(value) => {
                if value != self.email {
                    self.failure = None;
                }
                self.email = value;
                Vec::new()
            }
            Action::EditPassword(value) => {
                if value != self.password {
                    self.failure = None;
                }
                self.password = value;
                Vec::new()
            }
            Action::EditConfirm(value) => {
                if value != self.confirm {
                    self.failure = None;
                }
                self.confirm = value;
                Vec::new()
            }
            Action::Left(field) => {
                self.left.insert(field);
                Vec::new()
            }
            Action::Submit => self.submit(),
            Action::Registered { ticket } => {
                let Some(sent) = self.settle(ticket) else {
                    return Vec::new();
                };
                let username = sent.username.clone();
                self.registered = Some(sent.email.clone());
                self.password = Password::default();
                self.confirm = Password::default();
                let _ = self.repeat.settle(sent, FormAnswer::Done);
                vec![Effect::Prefill(username), Effect::ClearPasswords]
            }
            Action::Failed {
                ticket,
                answer,
                message,
            } => {
                let Some(sent) = self.settle(ticket) else {
                    return Vec::new();
                };
                // A lost answer may have made the account, so the line says what to do next.
                let text = match self.repeat.settle(sent, answer) {
                    Some(FormNote::Lost) => write_repeat::REGISTER_LOST.to_owned(),
                    Some(FormNote::Landed) => write_repeat::REGISTER_LANDED.to_owned(),
                    None => message,
                };
                self.failure = Some(text);
                Vec::new()
            }
            Action::Back if self.registered.is_some() => {
                vec![Effect::Navigate(Destination::Login)]
            }
            Action::Back => vec![Effect::Navigate(Destination::Previous)],
        }
    }

    /// The line under `field`, once focus has left it or a submit was tried, and from then on as it changes; an emptied field shows none until a submit. The password's line names a broken rule, and the confirmation's says the two differ.
    #[must_use]
    pub fn error(&self, field: Field) -> Option<String> {
        if self.attempted || self.left.contains(&field) {
            self.judged(field)
        } else {
            None
        }
    }

    /// What is wrong with `field` now, shown or not: nothing while it is empty before a submit.
    fn judged(&self, field: Field) -> Option<String> {
        if !self.attempted && !self.holds_text(field) {
            return None;
        }
        match field {
            Field::Username => account::username_error(&self.username),
            Field::Email => account::email_error(self.email.trim()),
            Field::Password => self
                .password_error()
                .filter(|line| line.as_str() != account::PASSWORDS_DIFFER),
            Field::ConfirmPassword => self
                .password_error()
                .filter(|line| line.as_str() == account::PASSWORDS_DIFFER),
        }
    }

    /// The password and its confirmation's one line, which [`Self::error`] draws under whichever
    /// field it is about.
    fn password_error(&self) -> Option<String> {
        account::password_error(self.password.read(), self.confirm.read(), self.attempted)
    }

    /// Whether any field holding text, or any after a submit, breaks a rule, which holds the submit button even before its line shows. The password's line names the first rule of zwipe-core's policy it breaks, so the button waits until the password meets them all.
    #[must_use]
    pub fn submit_held(&self) -> bool {
        Field::ALL.iter().any(|field| self.judged(*field).is_some())
    }

    /// Check your email's line once a registration went through, which takes the form's place;
    /// `None` while the form shows.
    #[must_use]
    pub fn sent_line(&self) -> Option<SentLine> {
        self.registered.as_deref().map(SentLine::verify)
    }

    /// Why the last registration failed, shown under the form beside the submit until a field
    /// changes or another registration goes out.
    #[must_use]
    pub fn failure(&self) -> Option<&str> {
        self.failure.as_deref()
    }

    /// Whether a registration is out. Both buttons are held meanwhile.
    #[must_use]
    pub fn is_loading(&self) -> bool {
        self.sending.is_some()
    }

    /// The submit button's label: [`CREATING`] while a registration is out, else [`CREATE_ACCOUNT`].
    #[must_use]
    pub fn submit_label(&self) -> &'static str {
        if self.is_loading() {
            CREATING
        } else {
            CREATE_ACCOUNT
        }
    }

    /// Whether all four fields hold text, which Create account waits for.
    #[must_use]
    pub fn is_filled(&self) -> bool {
        !self.username.is_empty()
            && !self.email.is_empty()
            && !self.password.is_empty()
            && !self.confirm.is_empty()
    }

    /// Whether `field` holds text now. The password and its confirmation count as one.
    fn holds_text(&self, field: Field) -> bool {
        match field {
            Field::Username => !self.username.is_empty(),
            Field::Email => !self.email.is_empty(),
            Field::Password => !self.password.read().is_empty() || !self.confirm.read().is_empty(),
            Field::ConfirmPassword => self.holds_text(Field::Password),
        }
    }

    fn submit(&mut self) -> Vec<Effect> {
        if self.is_loading() || self.registered.is_some() {
            return Vec::new();
        }
        self.attempted = true;
        if Field::ALL.iter().any(|field| self.judged(*field).is_some()) {
            return Vec::new();
        }
        let ticket = self.tickets.next_ticket();
        self.failure = None;
        let (username, email, password) = (
            self.username.clone(),
            self.email.trim().to_owned(),
            self.password.clone(),
        );
        self.sending = Some(Sending {
            ticket,
            sent: Registration {
                username: username.clone(),
                email: email.clone(),
                password: password.clone(),
            },
        });
        vec![Effect::Register {
            ticket,
            username,
            email,
            password,
        }]
    }

    /// Ends the registration holding `ticket`, and returns what it sent if it was the one out.
    fn settle(&mut self, ticket: Ticket) -> Option<Registration> {
        if self.sending.as_ref().is_none_or(|s| s.ticket != ticket) {
            return None;
        }
        self.sending.take().map(|s| s.sent)
    }
}
