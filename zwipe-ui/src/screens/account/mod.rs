//! Account: the user's username, email and password with a sheet to change each, the email's verification with its resend cooldown, a pending email change to resend or cancel, logging out, and deleting the account behind its countdown.
//!
//! The client keeps a [`State`] while the screen is up and sends [`Action::Load`] with the session's user when it opens. Every check and label comes from [`crate::account`] and the two waits from [`crate::timing`]. The client keeps the clock: each [`Effect::Wait`] asks it to wait one [`TICK`] and send [`Action::Tick`] back, so the model counts whole seconds and never reads the time. The sheets' and dialogs' visibility, the password typed into Delete account, and the version string stay in the client.

mod form;
#[cfg(test)]
mod tests;

use std::time::Duration;

use chrono::{DateTime, Utc};
use zwipe_core::domain::user::hints::OneTimeHint;
use zwipe_core::domain::user::{User, Username};

use self::form::Form;
pub use self::form::{Field, SAVE, SAVING, Sheet, Typed};
pub use crate::account::Password;
use crate::account::PasswordChange;
use crate::generation::{Generation, Ticket};
use crate::toast::{Toast, ToastKind};
use crate::write_repeat::{self, FormAnswer, FormNote, FormRepeat};
use crate::{account, timing};

/// The screen's title.
pub const TITLE: &str = "Account";

/// The Username row's pencil, which opens its sheet: its `aria-label` and tooltip.
pub const CHANGE_USERNAME: &str = "Change username";

/// The Email row's pencil, which opens its sheet: its `aria-label` and tooltip.
pub const CHANGE_EMAIL: &str = "Change email";

/// The Password row's pencil, which opens its sheet: its `aria-label` and tooltip.
pub const CHANGE_PASSWORD: &str = "Change password";

/// The Email row's badge once the address is verified.
pub const VERIFIED: &str = "Verified";

/// The Email row's badge until the address is verified.
pub const UNVERIFIED: &str = "Unverified";

/// The Password row's value.
pub const PASSWORD_MASK: &str = "•••••••";

/// The button that asks to log out, the Account list's last row.
pub const LOG_OUT: &str = "Log out";

/// The Log out dialog's title.
pub const LOG_OUT_TITLE: &str = "Log out?";

/// The title of the panel at the foot of the screen that holds Delete account.
pub const DANGER_ZONE: &str = "Danger zone";

/// The Delete account row's button.
pub const DELETE: &str = "Delete";

/// The button that closes a dialog without acting.
pub const CANCEL: &str = "Cancel";

/// The Delete account dialog's password placeholder.
pub const DELETE_PASSWORD: &str = "Password";

/// The Delete account dialog's button label while the delete is out.
pub const DELETING: &str = "Deleting…";

/// The toast once a verification email went out.
pub const VERIFICATION_SENT: &str = "Verification email sent";

/// The toast when the server says a verification email went out too recently.
pub const RESEND_LIMITED: &str = "Wait a moment and try again";

/// The toast when a check finds the email verified.
pub const EMAIL_VERIFIED: &str = "Email verified";

/// The toast when a check finds the email still unverified.
pub const NOT_VERIFIED: &str = "Not verified yet. Check your inbox";

/// The toast once the password changed.
pub const PASSWORD_CHANGED: &str = "Password changed";

/// The accessible name of the Pending row's refresh button, which checks whether the change went through.
pub const CHECK_PENDING: &str = "Check the new email";

/// The Pending row's button that asks to drop the change.
pub const CANCEL_CHANGE: &str = "Cancel";

/// The toast once a pending email change is dropped.
pub const CHANGE_CANCELLED: &str = "Email change cancelled";

/// The accessible name of the Verification row's refresh button.
pub const CHECK_VERIFICATION: &str = "Check verification";

/// The toast after a pending email change's link expired unused: the address stays as it was. `[[pencil]]` is the Email row's pencil, which the toast stack draws.
pub const CHANGE_LINK_EXPIRED: &str = "That link expired. [[pencil]] sends a new one";

/// The toast after a fresh link for a pending email change went out to `address`.
#[must_use]
pub fn change_link_sent(address: &str) -> String {
    format!("Check {address} for a new link")
}

/// The toast after the Pending row's refresh, which waited on `waited_for`, found `user`: the change went through, it still waits, or its link expired unused. The first two carry over to the next screen; the expired link's line is about the Email row and leaves with the screen.
#[must_use]
pub fn pending_check_toast(waited_for: &str, user: &User) -> Toast {
    if let Some(pending) = user.pending_email.as_ref() {
        Toast::normal(
            ToastKind::Info,
            format!("Not confirmed yet. Check {pending}"),
        )
        .carried()
    } else if user.email.as_ref() == waited_for {
        Toast::normal(ToastKind::Success, format!("Email changed to {waited_for}")).carried()
    } else {
        Toast::normal(ToastKind::Info, CHANGE_LINK_EXPIRED)
    }
}
/// The Change password sheet's button beside Save that emails the account a reset link, for a
/// user who no longer knows the current password.
pub const EMAIL_RESET_LINK: &str = "Email me a reset link";
/// The toast once the reset link went out, before the address it went to.
pub const RESET_LINK_SENT: &str = "Reset link sent to";

/// How long the client waits between [`Effect::Wait`] and the [`Action::Tick`] it sends back.
pub const TICK: Duration = Duration::from_secs(1);

/// Where an action sends the user. The client maps each to its own route.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Destination {
    /// Wherever the user came from, from Back.
    Previous,
}

/// A row on the screen, top to bottom.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Row {
    /// The username with its pencil.
    Username,
    /// The address, its badge and its pencil.
    Email,
    /// The address waiting on its confirmation link, with the note from [`State::pending`] under it.
    Pending,
    /// Resend and the check, while the email is unverified.
    Verification,
    /// The masked password with its pencil.
    Password,
}

impl Row {
    /// The row's label.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Username => "Username",
            Self::Email => "Email",
            Self::Pending => "Pending",
            Self::Verification => "Verification",
            Self::Password => "Password",
        }
    }
}

/// An action in the Danger zone panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MoreItem {
    /// Opens the Delete account dialog.
    DeleteAccount,
}

impl MoreItem {
    /// Every item, top to bottom.
    pub const ALL: [Self; 1] = [Self::DeleteAccount];

    /// The item's button text.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::DeleteAccount => "Delete account",
        }
    }
}

/// A dialog the screen opens.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Dialog {
    /// Confirms a password change, from Change password's Save.
    ConfirmPassword,
    /// The password and the countdown before the account is deleted.
    DeleteAccount,
    /// Confirms dropping the pending email change, from the Pending row's Cancel.
    CancelChange,
}

impl Dialog {
    /// The dialog's title.
    #[must_use]
    pub fn title(self) -> &'static str {
        match self {
            Self::ConfirmPassword => "Change password?",
            Self::DeleteAccount => "Delete account?",
            Self::CancelChange => "Cancel email change?",
        }
    }

    /// The dialog's line.
    #[must_use]
    pub fn body(self) -> &'static str {
        match self {
            Self::ConfirmPassword => "This logs you out on all other devices.",
            Self::DeleteAccount => {
                "This deletes your account, all decks and all card data. This can't be undone."
            }
            Self::CancelChange => "The link we sent stops working.",
        }
    }

    /// The button that goes ahead, after [`CANCEL`]. Delete account's counts down: see [`State::delete_label`].
    #[must_use]
    pub fn confirm(self) -> &'static str {
        match self {
            Self::ConfirmPassword => "Change password",
            Self::DeleteAccount => "Delete",
            Self::CancelChange => "Cancel change",
        }
    }
}

/// The error after a new username fails to save.
pub const USERNAME_FAILED: &str = "Couldn't change your username";

/// The error after a new email fails to save.
pub const EMAIL_FAILED: &str = "Couldn't change your email";

/// The error after a new password fails to save.
pub const PASSWORD_FAILED: &str = "Couldn't change your password";

/// The error after the account fails to delete.
pub const DELETE_FAILED: &str = "Couldn't delete your account";

/// The pending email row's contents.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Pending {
    /// The address waiting on its confirmation link.
    pub email: String,
    /// How long the link lasts, when the server said.
    pub note: Option<String>,
}

/// What a user does on Account, and each reply the client hands back.
#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    /// Opens the screen with the session's user, offering the hint and fetching the user again so the verification is current. `None` draws nothing and fetches nothing.
    Load(Option<Box<User>>),
    /// The user arrived for the fetch holding `ticket`. The client has already stored them in its session.
    UserLoaded {
        /// The ticket from the [`Effect::FetchUser`] or [`Effect::CheckVerification`] this answers.
        ticket: Ticket,
        /// The user as the server has them now.
        user: Box<User>,
    },
    /// The request holding `ticket` failed. The client has already reported it and raised any error toast.
    Failed {
        /// The ticket from the effect this answers.
        ticket: Ticket,
    },
    /// One [`TICK`] passed for the wait holding `ticket`.
    Tick {
        /// The ticket from the [`Effect::Wait`] this answers.
        ticket: Ticket,
    },
    /// Sends the verification email again, unless one is out or the cooldown runs.
    Resend,
    /// The verification email holding `ticket` went out.
    Resent {
        /// The ticket from the [`Effect::ResendVerification`] this answers.
        ticket: Ticket,
    },
    /// The server refused the resend holding `ticket` because one went out too recently. The cooldown keeps running.
    ResendLimited {
        /// The ticket from the [`Effect::ResendVerification`] this answers.
        ticket: Ticket,
    },
    /// Asks the server whether the email is verified yet, unless a check is out.
    CheckVerification,
    /// Mails a fresh link for the pending email change, unless one is out or its cooldown runs. Answered with [`Action::Resent`], [`Action::ResendLimited`] or [`Action::Failed`], as the verification email is.
    ResendChange,
    /// Asks the server whether the pending email change went through, unless a check of it is out. Answered with [`Action::UserLoaded`] or [`Action::Failed`].
    CheckPending,
    /// Asks to drop the pending email change, while one waits.
    CancelChange,
    /// Drops the pending email change, from [`Dialog::CancelChange`], unless a cancel is out.
    ConfirmCancelChange,
    /// The cancel holding `ticket` went through. The client has already cleared the change from its session's user.
    ChangeCancelled {
        /// The ticket from the [`Effect::CancelEmailChange`] this answers.
        ticket: Ticket,
    },
    /// Opens a change sheet with every field empty.
    OpenSheet(Sheet),
    /// Sets a field on a sheet to what is typed.
    Edit {
        /// The sheet the field is on.
        sheet: Sheet,
        /// The field.
        field: Field,
        /// The field's whole text.
        value: Typed,
    },
    /// Presses a sheet's Save. Every field is judged; Change username and Change email send when all pass, and Change password asks [`Dialog::ConfirmPassword`] first.
    Save(Sheet),
    /// Confirms the password change, from [`Dialog::ConfirmPassword`].
    ConfirmPassword,
    /// Presses the Change password sheet's Forgot password: asks for a reset link to the account's email, unless one is out.
    ForgotPassword,
    /// The reset link holding `ticket` went out.
    ResetLinkSent {
        /// The ticket from the [`Effect::RequestPasswordReset`] this answers.
        ticket: Ticket,
    },
    /// The username change holding `ticket` went through.
    UsernameChanged {
        /// The ticket from the [`Effect::ChangeUsername`] this answers.
        ticket: Ticket,
        /// The new username, as the server sent it back. The client has already stored it in its session.
        username: Username,
    },
    /// The email change holding `ticket` went through: the new address waits on its link.
    EmailChanged {
        /// The ticket from the [`Effect::ChangeEmail`] this answers.
        ticket: Ticket,
        /// The user as the server sent them back. The client has already stored them in its session.
        user: Box<User>,
    },
    /// The password change holding `ticket` went through.
    PasswordChanged {
        /// The ticket from the [`Effect::ChangePassword`] this answers.
        ticket: Ticket,
    },
    /// The password change holding `ticket` failed. The client has already logged it; the screen
    /// raises the error toast.
    PasswordFailed {
        /// The ticket from the [`Effect::ChangePassword`] this answers.
        ticket: Ticket,
        /// How it failed: [`FormAnswer::Network`] for a lost answer,
        /// [`FormAnswer::RepeatRefused`] for a current password that doesn't match.
        answer: FormAnswer,
        /// The client's own words for the error, shown unless the failure follows a lost answer.
        message: String,
    },
    /// Goes back to where the user came from.
    Back,
    /// Presses a Danger zone action.
    More(MoreItem),
    /// The Delete account dialog closed without deleting. Its countdown stops.
    CancelDelete,
    /// Deletes the account with the password as typed, once the countdown is done and no delete is out.
    Delete {
        /// The password as typed.
        password: Password,
    },
    /// The delete holding `ticket` went through.
    Deleted {
        /// The ticket from the [`Effect::DeleteAccount`] this answers.
        ticket: Ticket,
    },
}

/// What an action asks the client to do, in the order it should do it.
#[derive(Debug, Clone, PartialEq)]
pub enum Effect {
    /// Opens this one-time hint if the user hasn't seen it, and records it as seen.
    OfferHint(OneTimeHint),
    /// Fetches the user, stores them in the session, and answers with [`Action::UserLoaded`] carrying this ticket. A failure only logs.
    FetchUser(Ticket),
    /// Fetches the user, stores them in the session, and answers with [`Action::UserLoaded`] or [`Action::Failed`] carrying this ticket. The verification check and the Pending row's check both send it.
    CheckVerification(Ticket),
    /// Sends the verification email and answers with [`Action::Resent`], [`Action::ResendLimited`] when the server says too many, or [`Action::Failed`].
    ResendVerification(Ticket),
    /// Mails a fresh link for the pending email change and answers as [`Effect::ResendVerification`] does.
    ResendEmailChange(Ticket),
    /// Drops the pending email change, clears it from the session's user, and answers with [`Action::ChangeCancelled`] or [`Action::Failed`], or, when the server holds no such change, with [`Action::UserLoaded`] and the user fetched after.
    CancelEmailChange(Ticket),
    /// Waits one [`TICK`], then answers with [`Action::Tick`] carrying this ticket. A wait nobody needs any more is answered and ignored, so the client never cancels one.
    Wait(Ticket),
    /// Opens this sheet. Its fields are already empty in the model.
    OpenSheet(Sheet),
    /// Closes this sheet.
    CloseSheet(Sheet),
    /// Changes the username, stores the new one in the session, and answers with [`Action::UsernameChanged`] or [`Action::Failed`].
    ChangeUsername {
        /// The ticket to hand back.
        ticket: Ticket,
        /// The username as typed.
        username: String,
        /// The password as typed.
        password: Password,
    },
    /// Changes the email, stores the returned user in the session, and answers with [`Action::EmailChanged`] or [`Action::Failed`].
    ChangeEmail {
        /// The ticket to hand back.
        ticket: Ticket,
        /// The address as typed.
        email: String,
        /// The password as typed.
        password: Password,
    },
    /// Changes the password and answers with [`Action::PasswordChanged`] or [`Action::Failed`].
    ChangePassword {
        /// The ticket to hand back.
        ticket: Ticket,
        /// The current password as typed.
        current: Password,
        /// The new password as typed.
        new: Password,
    },
    /// Asks for a password reset link to this email and answers with [`Action::ResetLinkSent`] or [`Action::Failed`].
    RequestPasswordReset {
        /// The ticket to hand back.
        ticket: Ticket,
        /// The account's email.
        email: String,
    },
    /// Deletes the account and answers with [`Action::Deleted`] or [`Action::Failed`].
    DeleteAccount {
        /// The ticket to hand back.
        ticket: Ticket,
        /// The password as typed.
        password: Password,
    },
    /// Opens this dialog.
    OpenDialog(Dialog),
    /// Logs out: the client ends the session, and its sign-in gate takes over.
    LogOut,
    /// Goes to this screen.
    Navigate(Destination),
    /// Raises this toast.
    Toast(Toast),
}

/// A request out, waiting for its reply.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Request {
    /// The user fetch on opening.
    Refresh,
    /// The verification check.
    Check,
    /// The verification email.
    Resend,
    /// A fresh link for the pending change to this address.
    ResendChange(String),
    /// The check of the pending change to this address.
    PendingCheck(String),
    /// The pending change's cancel.
    CancelChange,
    /// A username change.
    Username,
    /// An email change to this address as typed.
    Email(String),
    /// A password change, with what it sent: the current password and the new one.
    Password(PasswordChange),
    /// The reset link to this email.
    Reset(String),
    /// The delete.
    Delete,
}

impl Request {
    /// The sheet whose Save sent the request, if one did.
    fn sheet(&self) -> Option<Sheet> {
        match self {
            Self::Username => Some(Sheet::Username),
            Self::Email(_) => Some(Sheet::Email),
            Self::Password(_) => Some(Sheet::Password),
            Self::Refresh
            | Self::Check
            | Self::Resend
            | Self::ResendChange(_)
            | Self::PendingCheck(_)
            | Self::CancelChange
            | Self::Reset(_)
            | Self::Delete => None,
        }
    }

    /// The sheet the request's success closes: the one that sent it, and Change password for the reset link.
    fn closes(&self) -> Option<Sheet> {
        if matches!(self, Self::Reset(_)) {
            Some(Sheet::Password)
        } else {
            self.sheet()
        }
    }
}

/// A count of whole seconds running down, one [`Action::Tick`] at a time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct Countdown {
    remaining: u64,
    /// The wait answering for this count. `None` until the count starts.
    wait: Option<Ticket>,
}

impl Countdown {
    /// A count from `from` whose waits start later.
    fn held(from: Duration) -> Self {
        Self {
            remaining: from.as_secs(),
            wait: None,
        }
    }

    /// Takes one second off if `ticket` is this count's wait, and returns the next wait while seconds are left. A wait from an earlier count changes nothing.
    fn tick(&mut self, ticket: Ticket) -> Option<Effect> {
        if self.wait != Some(ticket) {
            return None;
        }
        self.remaining = self.remaining.saturating_sub(1);
        if self.remaining == 0 {
            self.wait = None;
            return None;
        }
        Some(Effect::Wait(ticket))
    }
}

/// How the server answered a resend.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Sent {
    /// The email went out.
    Out,
    /// One went out too recently; nothing was sent.
    Limited,
}

/// Whether the visit has offered the one-time hint yet.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
enum HintOffer {
    #[default]
    Waiting,
    Offered,
}

/// The three sheets' forms, each independent of the others.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
struct Forms {
    username: Form,
    email: Form,
    password: Form,
}

impl Forms {
    fn get(&self, sheet: Sheet) -> &Form {
        match sheet {
            Sheet::Username => &self.username,
            Sheet::Email => &self.email,
            Sheet::Password => &self.password,
        }
    }

    fn get_mut(&mut self, sheet: Sheet) -> &mut Form {
        match sheet {
            Sheet::Username => &mut self.username,
            Sheet::Email => &mut self.email,
            Sheet::Password => &mut self.password,
        }
    }
}

/// Account for one visit. Starts with no user; send [`Action::Load`] with the session's.
///
/// Every request and wait takes a fresh [`Ticket`] from one [`Generation`], so a ticket names exactly one of them. A reply lands only while its request is on the waiting list, and [`Action::Load`] clears the list.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct State {
    user: Option<User>,
    waiting: Vec<(Ticket, Request)>,
    /// The waiting requests whose sheet was opened again after they went out, so their success leaves it open.
    outlived: Vec<Ticket>,
    /// The resend cooldown, while it runs.
    cooldown: Option<Countdown>,
    /// The pending change's resend cooldown, while it runs. The server holds the two sends to separate budgets.
    change_cooldown: Option<Countdown>,
    /// The Delete account dialog's countdown, while the dialog is open.
    delete: Option<Countdown>,
    forms: Forms,
    hint: HintOffer,
    tickets: Generation,
    /// Whether an earlier password change's answer was lost.
    password_repeat: FormRepeat<PasswordChange>,
}

impl State {
    /// The screen as it first draws: no user, nothing out.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Applies `action` and returns what the client must do, in order.
    ///
    /// The hint is offered once per visit, on the first [`Action::Load`]. The resend cooldown starts as Resend is pressed, so a second press can't race the first, and runs down from the reply; a failed send clears it.
    #[must_use = "the client performs the effects"]
    pub fn update(&mut self, action: Action) -> Vec<Effect> {
        match action {
            Action::Load(user) => self.load(user.map(|u| *u)),
            Action::UserLoaded { ticket, user } => self.user_loaded(ticket, *user),
            Action::Failed { ticket } => {
                self.failed(ticket);
                Vec::new()
            }
            Action::Tick { ticket } => self.tick(ticket),
            Action::Resend => self.resend(),
            Action::Resent { ticket } => self.resent(ticket, Sent::Out),
            Action::ResendLimited { ticket } => self.resent(ticket, Sent::Limited),
            Action::ResendChange => self.resend_change(),
            Action::CheckPending => self.check_pending(),
            Action::CancelChange => self.cancel_change(),
            Action::ConfirmCancelChange => self.confirm_cancel_change(),
            Action::ChangeCancelled { ticket } => self.change_cancelled(ticket),
            Action::CheckVerification => {
                if self.is_checking() {
                    return Vec::new();
                }
                let ticket = self.send(Request::Check);
                vec![Effect::CheckVerification(ticket)]
            }
            Action::OpenSheet(sheet) => {
                self.outlive(sheet);
                *self.forms.get_mut(sheet) = Form::default();
                vec![Effect::OpenSheet(sheet)]
            }
            Action::Edit {
                sheet,
                field,
                value,
            } => {
                if sheet.fields().contains(&field) {
                    self.forms.get_mut(sheet).edit(field, value.into_string());
                }
                Vec::new()
            }
            Action::Save(sheet) => self.save(sheet),
            Action::ForgotPassword => self.forgot_password(),
            Action::ResetLinkSent { ticket } => self.reset_link_sent(ticket),
            Action::ConfirmPassword => self.change_password(),
            Action::UsernameChanged { ticket, username } => {
                if self.take(ticket, |r| *r == Request::Username).is_none() {
                    return Vec::new();
                }
                if let Some(user) = self.user.as_mut() {
                    user.username = username;
                }
                // The Username row shows the new name, which says it.
                self.finish(ticket, Sheet::Username).into_iter().collect()
            }
            Action::EmailChanged { ticket, user } => {
                let Some(Request::Email(typed)) =
                    self.take(ticket, |r| matches!(r, Request::Email(_)))
                else {
                    return Vec::new();
                };
                self.user = Some(*user);
                let toast = Toast::normal(
                    ToastKind::Success,
                    format!("Check {typed} for a link to confirm the change"),
                )
                .carried();
                self.changed(ticket, Sheet::Email, toast)
            }
            Action::PasswordChanged { ticket } => self.password_changed(ticket),
            Action::PasswordFailed {
                ticket,
                answer,
                message,
            } => self.password_failed(ticket, answer, message),
            Action::Back => vec![Effect::Navigate(Destination::Previous)],
            Action::More(MoreItem::DeleteAccount) => self.open_delete(),
            Action::CancelDelete => {
                self.delete = None;
                Vec::new()
            }
            Action::Delete { password } => {
                if !self.can_delete() {
                    return Vec::new();
                }
                let ticket = self.send(Request::Delete);
                vec![Effect::DeleteAccount { ticket, password }]
            }
            Action::Deleted { ticket } => {
                if self.take(ticket, |r| *r == Request::Delete).is_none() {
                    return Vec::new();
                }
                self.delete = None;
                vec![Effect::LogOut]
            }
        }
    }

    fn load(&mut self, user: Option<User>) -> Vec<Effect> {
        self.waiting.clear();
        self.outlived.clear();
        self.cooldown = None;
        self.change_cooldown = None;
        self.delete = None;
        let mut effects = Vec::new();
        if self.hint == HintOffer::Waiting {
            self.hint = HintOffer::Offered;
            effects.push(Effect::OfferHint(OneTimeHint::Profile));
        }
        let signed_in = user.is_some();
        self.user = user;
        if signed_in {
            let ticket = self.send(Request::Refresh);
            effects.push(Effect::FetchUser(ticket));
        }
        effects
    }

    fn user_loaded(&mut self, ticket: Ticket, user: User) -> Vec<Effect> {
        let wanted = |r: &Request| {
            matches!(
                r,
                Request::Refresh
                    | Request::Check
                    | Request::PendingCheck(_)
                    | Request::CancelChange
            )
        };
        match self.take(ticket, wanted) {
            // The change was over before the cancel got there, so the fresh user says how it ended.
            Some(Request::CancelChange) => {
                let toast = self
                    .pending_address()
                    .map(|address| pending_check_toast(&address, &user));
                self.user = Some(user);
                self.change_cooldown = None;
                toast.map(Effect::Toast).into_iter().collect()
            }
            Some(Request::PendingCheck(address)) => {
                let toast = pending_check_toast(&address, &user);
                self.user = Some(user);
                vec![Effect::Toast(toast)]
            }
            Some(Request::Refresh) => {
                self.user = Some(user);
                Vec::new()
            }
            Some(Request::Check) => {
                let toast = if user.email_verified_at.is_some() {
                    Toast::normal(ToastKind::Success, EMAIL_VERIFIED)
                } else {
                    Toast::normal(ToastKind::Info, NOT_VERIFIED).carried()
                };
                self.user = Some(user);
                vec![Effect::Toast(toast)]
            }
            _ => Vec::new(),
        }
    }

    fn password_changed(&mut self, ticket: Ticket) -> Vec<Effect> {
        let Some(Request::Password(sent)) =
            self.take(ticket, |r| matches!(r, Request::Password(_)))
        else {
            return Vec::new();
        };
        let _ = self.password_repeat.settle(sent, FormAnswer::Done);
        let toast = Toast::quick(ToastKind::Success, PASSWORD_CHANGED);
        self.changed(ticket, Sheet::Password, toast)
    }

    /// A lost answer may have changed the password, so the line says the new one may work.
    fn password_failed(
        &mut self,
        ticket: Ticket,
        answer: FormAnswer,
        message: String,
    ) -> Vec<Effect> {
        let Some(Request::Password(sent)) =
            self.take(ticket, |r| matches!(r, Request::Password(_)))
        else {
            return Vec::new();
        };
        let text = match self.password_repeat.settle(sent, answer) {
            Some(FormNote::Lost | FormNote::Landed) => {
                write_repeat::PASSWORD_UNCONFIRMED.to_owned()
            }
            None => message,
        };
        vec![Effect::Toast(
            Toast::normal(ToastKind::Error, text).carried(),
        )]
    }

    fn failed(&mut self, ticket: Ticket) {
        match self.take(ticket, |_| true) {
            Some(Request::Resend) => self.cooldown = None,
            Some(Request::ResendChange(_)) => self.change_cooldown = None,
            _ => {}
        }
    }

    fn tick(&mut self, ticket: Ticket) -> Vec<Effect> {
        let mut effects = Vec::new();
        if let Some(count) = self.cooldown.as_mut() {
            effects.extend(count.tick(ticket));
            if count.remaining == 0 {
                self.cooldown = None;
            }
        }
        if let Some(count) = self.change_cooldown.as_mut() {
            effects.extend(count.tick(ticket));
            if count.remaining == 0 {
                self.change_cooldown = None;
            }
        }
        if let Some(count) = self.delete.as_mut() {
            effects.extend(count.tick(ticket));
        }
        effects
    }

    fn resend(&mut self) -> Vec<Effect> {
        if !self.can_resend() {
            return Vec::new();
        }
        self.cooldown = Some(Countdown::held(timing::RESEND_COOLDOWN));
        let ticket = self.send(Request::Resend);
        vec![Effect::ResendVerification(ticket)]
    }

    fn resend_change(&mut self) -> Vec<Effect> {
        if !self.can_resend_change() {
            return Vec::new();
        }
        let Some(address) = self.pending_address() else {
            return Vec::new();
        };
        self.change_cooldown = Some(Countdown::held(timing::RESEND_COOLDOWN));
        let ticket = self.send(Request::ResendChange(address));
        vec![Effect::ResendEmailChange(ticket)]
    }

    fn check_pending(&mut self) -> Vec<Effect> {
        if self.is_checking_pending() {
            return Vec::new();
        }
        let Some(address) = self.pending_address() else {
            return Vec::new();
        };
        let ticket = self.send(Request::PendingCheck(address));
        vec![Effect::CheckVerification(ticket)]
    }

    /// Asks before dropping the pending change, while one waits.
    fn cancel_change(&self) -> Vec<Effect> {
        if self.pending_address().is_none() {
            return Vec::new();
        }
        vec![Effect::OpenDialog(Dialog::CancelChange)]
    }

    /// Sends the cancel, unless nothing waits or a cancel is out.
    fn confirm_cancel_change(&mut self) -> Vec<Effect> {
        if self.pending_address().is_none() || self.is_cancelling_change() {
            return Vec::new();
        }
        let ticket = self.send(Request::CancelChange);
        vec![Effect::CancelEmailChange(ticket)]
    }

    /// Clears the pending change once its cancel went through, with its resend cooldown.
    fn change_cancelled(&mut self, ticket: Ticket) -> Vec<Effect> {
        if self.take(ticket, |r| *r == Request::CancelChange).is_none() {
            return Vec::new();
        }
        if let Some(user) = self.user.as_mut() {
            user.pending_email = None;
            user.pending_email_expires_at = None;
        }
        self.change_cooldown = None;
        vec![Effect::Toast(Toast::normal(
            ToastKind::Success,
            CHANGE_CANCELLED,
        ))]
    }

    /// The address waiting on its link, if one is.
    fn pending_address(&self) -> Option<String> {
        self.user
            .as_ref()
            .and_then(|u| u.pending_email.as_ref())
            .map(ToString::to_string)
    }

    /// Lands a resend's reply, the verification email's or the pending change's, with its toast, and starts that send's cooldown running.
    fn resent(&mut self, ticket: Ticket, sent: Sent) -> Vec<Effect> {
        let wanted = |r: &Request| matches!(r, Request::Resend | Request::ResendChange(_));
        let (text, cooldown) = match self.take(ticket, wanted) {
            Some(Request::Resend) => (VERIFICATION_SENT.to_owned(), &mut self.cooldown),
            Some(Request::ResendChange(address)) => {
                (change_link_sent(&address), &mut self.change_cooldown)
            }
            _ => return Vec::new(),
        };
        let toast = match sent {
            Sent::Out => Toast::normal(ToastKind::Success, text),
            Sent::Limited => Toast::normal(ToastKind::Info, RESEND_LIMITED),
        }
        .carried();
        let wait = self.tickets.next_ticket();
        let count = cooldown.get_or_insert_with(|| Countdown::held(timing::RESEND_COOLDOWN));
        count.wait = Some(wait);
        vec![Effect::Toast(toast), Effect::Wait(wait)]
    }

    fn save(&mut self, sheet: Sheet) -> Vec<Effect> {
        if self.is_saving(sheet) {
            return Vec::new();
        }
        let form = self.forms.get_mut(sheet);
        form.attempt();
        if !form.passes(sheet, self.user.as_ref()) {
            return Vec::new();
        }
        let password = Password::new(form.value(Field::Password));
        match sheet {
            Sheet::Username => {
                let username = form.value(Field::NewUsername).to_owned();
                let ticket = self.send(Request::Username);
                vec![Effect::ChangeUsername {
                    ticket,
                    username,
                    password,
                }]
            }
            Sheet::Email => {
                let email = form.value(Field::NewEmail).to_owned();
                let ticket = self.send(Request::Email(email.clone()));
                vec![Effect::ChangeEmail {
                    ticket,
                    email,
                    password,
                }]
            }
            Sheet::Password => vec![Effect::OpenDialog(Dialog::ConfirmPassword)],
        }
    }

    fn change_password(&mut self) -> Vec<Effect> {
        if self.is_saving(Sheet::Password) {
            return Vec::new();
        }
        let form = self.forms.get_mut(Sheet::Password);
        form.attempt();
        if !form.passes(Sheet::Password, self.user.as_ref()) {
            return Vec::new();
        }
        let current = Password::new(form.value(Field::CurrentPassword));
        let new = Password::new(form.value(Field::NewPassword));
        let ticket = self.send(Request::Password(PasswordChange {
            current: current.clone(),
            new: new.clone(),
        }));
        vec![Effect::ChangePassword {
            ticket,
            current,
            new,
        }]
    }

    /// Asks for a reset link to the account's email, unless one is already out or no user is loaded.
    fn forgot_password(&mut self) -> Vec<Effect> {
        let Some(user) = self.user.as_ref() else {
            return Vec::new();
        };
        if self.is_sending_reset() {
            return Vec::new();
        }
        let email = user.email.to_string();
        let ticket = self.send(Request::Reset(email.clone()));
        vec![Effect::RequestPasswordReset { ticket, email }]
    }

    /// Says where the link went and closes the sheet, since the next step is the inbox.
    fn reset_link_sent(&mut self, ticket: Ticket) -> Vec<Effect> {
        let Some(Request::Reset(email)) = self.take(ticket, |r| matches!(r, Request::Reset(_)))
        else {
            return Vec::new();
        };
        let toast =
            Toast::normal(ToastKind::Success, format!("{RESET_LINK_SENT} {email}")).carried();
        self.changed(ticket, Sheet::Password, toast)
    }

    /// Says the request holding `ticket` went through, and finishes `sheet`.
    fn changed(&mut self, ticket: Ticket, sheet: Sheet, toast: Toast) -> Vec<Effect> {
        let mut effects = vec![Effect::Toast(toast)];
        effects.extend(self.finish(ticket, sheet));
        effects
    }

    /// Empties and closes `sheet` after the request holding `ticket` went through, unless the sheet was opened again since.
    fn finish(&mut self, ticket: Ticket, sheet: Sheet) -> Option<Effect> {
        if self.outlived.contains(&ticket) {
            return None;
        }
        *self.forms.get_mut(sheet) = Form::default();
        Some(Effect::CloseSheet(sheet))
    }

    /// Marks the waiting requests that would close `sheet` as outlived, and drops the marks of requests already answered.
    fn outlive(&mut self, sheet: Sheet) {
        let outlived = self
            .waiting
            .iter()
            .filter(|(ticket, request)| {
                request.closes() == Some(sheet) || self.outlived.contains(ticket)
            })
            .map(|(ticket, _)| *ticket)
            .collect();
        self.outlived = outlived;
    }

    fn open_delete(&mut self) -> Vec<Effect> {
        let wait = self.tickets.next_ticket();
        let mut count = Countdown::held(timing::DELETE_COUNTDOWN);
        count.wait = Some(wait);
        self.delete = Some(count);
        vec![
            Effect::OpenDialog(Dialog::DeleteAccount),
            Effect::Wait(wait),
        ]
    }

    /// Puts `request` on the waiting list under a fresh ticket.
    fn send(&mut self, request: Request) -> Ticket {
        let ticket = self.tickets.next_ticket();
        self.waiting.push((ticket, request));
        ticket
    }

    /// Takes the request holding `ticket` off the waiting list when it is there and `wanted` accepts it, so a reply of the wrong kind leaves it waiting.
    fn take(&mut self, ticket: Ticket, wanted: impl Fn(&Request) -> bool) -> Option<Request> {
        let at = self
            .waiting
            .iter()
            .position(|(t, request)| *t == ticket && wanted(request))?;
        Some(self.waiting.remove(at).1)
    }

    fn is_waiting(&self, matches: impl Fn(&Request) -> bool) -> bool {
        self.waiting.iter().any(|(_, request)| matches(request))
    }

    /// The signed-in user, once [`Action::Load`] named one. The screen draws nothing without.
    #[must_use]
    pub fn user(&self) -> Option<&User> {
        self.user.as_ref()
    }

    /// Whether the user's email is verified. False with no user.
    #[must_use]
    pub fn is_verified(&self) -> bool {
        self.user
            .as_ref()
            .is_some_and(|u| u.email_verified_at.is_some())
    }

    /// The Pending row as of `now`, while an address waits on its link. The note is [`account::pending_note`], left out when the server sent no expiry.
    #[must_use]
    pub fn pending(&self, now: DateTime<Utc>) -> Option<Pending> {
        let user = self.user.as_ref()?;
        let email = user.pending_email.as_ref()?;
        Some(Pending {
            email: email.to_string(),
            note: user
                .pending_email_expires_at
                .map(|at| account::pending_note(at, now)),
        })
    }

    /// Whether a verification email is on its way.
    #[must_use]
    pub fn is_sending(&self) -> bool {
        self.is_waiting(|r| *r == Request::Resend)
    }

    /// Seconds left before Resend can be pressed again; 0 once it can.
    #[must_use]
    pub fn cooldown_secs(&self) -> u64 {
        self.cooldown.map_or(0, |count| count.remaining)
    }

    /// Whether Resend takes a press: nothing on its way and no cooldown.
    #[must_use]
    pub fn can_resend(&self) -> bool {
        !self.is_sending() && self.cooldown_secs() == 0
    }

    /// The Resend button's label, [`account::resend_label`].
    #[must_use]
    pub fn resend_label(&self) -> String {
        account::resend_label(self.is_sending(), self.cooldown_secs())
    }

    /// Whether a fresh link for the pending change is on its way.
    #[must_use]
    pub fn is_sending_change(&self) -> bool {
        self.is_waiting(|r| matches!(r, Request::ResendChange(_)))
    }

    /// Whether the Pending row's Resend takes a press: nothing on its way and no cooldown.
    #[must_use]
    pub fn can_resend_change(&self) -> bool {
        !self.is_sending_change() && self.change_cooldown.map_or(0, |c| c.remaining) == 0
    }

    /// The Pending row's Resend label, [`account::resend_label`] for the pending change's send.
    #[must_use]
    pub fn resend_change_label(&self) -> String {
        account::resend_label(
            self.is_sending_change(),
            self.change_cooldown.map_or(0, |c| c.remaining),
        )
    }

    /// Whether the Pending row's check is out. Its button is off meanwhile.
    #[must_use]
    pub fn is_checking_pending(&self) -> bool {
        self.is_waiting(|r| matches!(r, Request::PendingCheck(_)))
    }

    /// Whether the pending change's cancel is out. The dialog's confirm is busy meanwhile.
    #[must_use]
    pub fn is_cancelling_change(&self) -> bool {
        self.is_waiting(|r| *r == Request::CancelChange)
    }

    /// Whether the verification check is out. Its button is off meanwhile.
    #[must_use]
    pub fn is_checking(&self) -> bool {
        self.is_waiting(|r| *r == Request::Check)
    }

    /// What `field` on `sheet` holds.
    #[must_use]
    pub fn value(&self, sheet: Sheet, field: Field) -> &str {
        self.forms.get(sheet).value(field)
    }

    /// The line under `field` on `sheet`, if any: shown once the field has held something or Save was pressed.
    #[must_use]
    pub fn error(&self, sheet: Sheet, field: Field) -> Option<String> {
        self.forms
            .get(sheet)
            .error(sheet, field, self.user.as_ref())
    }

    /// Whether a line that holds Save ([`Field::holds_save`]) is showing on `sheet`.
    #[must_use]
    pub fn submit_held(&self, sheet: Sheet) -> bool {
        sheet
            .fields()
            .iter()
            .any(|&field| field.holds_save() && self.error(sheet, field).is_some())
    }

    /// Whether every field on `sheet` holds text, which Save waits for.
    #[must_use]
    pub fn is_filled(&self, sheet: Sheet) -> bool {
        let form = self.forms.get(sheet);
        sheet.is_filled(|field| form.value(field))
    }

    /// Whether `sheet`'s change is out. Its Back and Save are off meanwhile.
    #[must_use]
    pub fn is_saving(&self, sheet: Sheet) -> bool {
        self.is_waiting(|r| r.sheet() == Some(sheet))
    }

    /// Whether the reset link's request is out. Its button is off meanwhile.
    #[must_use]
    pub fn is_sending_reset(&self) -> bool {
        self.is_waiting(|r| matches!(r, Request::Reset(_)))
    }

    /// `sheet`'s Save label: [`SAVING`] while its change is out, else [`SAVE`].
    #[must_use]
    pub fn save_label(&self, sheet: Sheet) -> &'static str {
        if self.is_saving(sheet) { SAVING } else { SAVE }
    }

    /// Seconds left on the Delete account dialog's countdown; 0 once it is done or the dialog is closed.
    #[must_use]
    pub fn delete_secs(&self) -> u64 {
        self.delete.map_or(0, |count| count.remaining)
    }

    /// The Delete button's label, [`account::delete_label`]. A client whose button shows its own busy label puts [`DELETING`] there while [`Self::is_deleting`].
    #[must_use]
    pub fn delete_label(&self) -> String {
        account::delete_label(self.delete_secs())
    }

    /// Whether the delete is out.
    #[must_use]
    pub fn is_deleting(&self) -> bool {
        self.is_waiting(|r| *r == Request::Delete)
    }

    /// Whether Delete takes a press: the dialog is open, its countdown is done, and no delete is out.
    #[must_use]
    pub fn can_delete(&self) -> bool {
        self.delete.is_some() && self.delete_secs() == 0 && !self.is_deleting()
    }
}
