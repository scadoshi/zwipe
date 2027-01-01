//! zerver-admin: account changes made from the server only, never from the app, and a preview of
//! the nightly printing removal.
//!
//! Every command names an account by its exact username, its id or its exact email, and goes
//! through zerver's own services, as the app's requests do. Each one that runs writes an
//! `admin_action_log` row. It reads its settings from the environment or a `.env` in the working
//! directory: `DATABASE_URL` for every command, and `RESEND_API_KEY` and `RESEND_EMAIL_FROM` for
//! the ones that send mail (`rename` without `--no-notice`, `resend-verification`,
//! `change-email`, and `feedback-ask` and `verify-again` with `--confirm`). `WEB_BASE_URL` and `SUPPORT_EMAIL_ADDRESS` are optional, as in zerver.
//! `zerver-admin --help` lists the commands and `zerver-admin <command> --help` their options.
//!
//! - `show <account>` prints the account at a glance and changes nothing.
//! - `rename <account> <new> [--no-notice] [--reply-to <address>]` renames the account the way a
//!   user's own change does (the username rules, a name no other account holds in any case, the
//!   `username_changed` audit row) but without the password or the reserved-name check, which is
//!   how Scotty claims a reserved name. It then mails the account, from the support address, that
//!   its old name is now reserved, with replies going to the server's support address or
//!   `--reply-to`, unless `--no-notice`.
//! - `lock <account> [--reason <text>]` refuses the account's sign-in and session refresh until
//!   `unlock <account>`.
//! - `sign-out-all <account>` revokes every refresh token the account holds.
//! - `resend-verification <account>` sends a fresh verification email, as the app's resend does.
//! - `delete <account>` deletes the account and everything it owns, as the user's own delete does.
//! - `change-email <account> <new-email> [--reply-to <address>]` switches the address at once,
//!   mails the new one a verification link and tells the old one.
//! - `removed-printings` downloads Scryfall's `default_cards` bulk file and prints what zervice's
//!   printing removal would do with it: each printing it would remove, where its deck references
//!   would move, and each deck-held card it would keep. It changes nothing.
//! - `feedback-ask --campaign <name> --min-swipes <n> [--confirm]` lists the accounts Scotty's
//!   feedback email would go to: at least `n` lifetime swipes, verified, not locked, not opted
//!   out, and not already sent the campaign, each with its top percent by swipes among every
//!   account. With `--confirm` it sends them one at a time, from
//!   Scotty, with replies going to the support address (`SUPPORT_EMAIL_ADDRESS`, or zerver's
//!   default) and a link signed with `EMAIL_UNSUBSCRIBE_SECRET`, required then. Each account's
//!   row is claimed before its email goes, so a rerun never sends twice, and each send writes an
//!   `admin_action_log` row.
//! - `verify-again --campaign <name> --since <instant> --until <instant> [--confirm]` lists the
//!   accounts a new verification link would go to: not verified, not locked, not already sent the
//!   campaign, and signed up or sent a verification link at or after `--since`
//!   (`2026-12-18T21:40:00-08:00`) and before `--until`. An account whose send failed is listed
//!   again whatever its link's date.
//!   It is account email, so an account that opted out of Scotty's emails gets it too. It also
//!   prints, and does nothing about, how many email changes and password reset links made since
//!   `--since` were not used. With `--confirm` it sends them one at a time, from Scotty, with replies
//!   going to the support address. Each link replaces the account's last one and is good for 7
//!   days. An account verified, locked or deleted after the list is skipped, a rerun never sends
//!   twice, and each send writes the rows `resend-verification` writes. It stops at the first email
//!   that may or may not have gone, and names that account.
//! - `access grant <account> <feature> [--daily <n>] [--expires <date>] [--note <text>]` gives the
//!   account a feature the server hands out account by account (`workshop`). `--daily` is the fresh
//!   runs a day the grant carries; without it the account gets the server's free number.
//!   `--expires` is the last UTC day it is good for. An account that already holds the feature
//!   is told so and nothing changes: revoke first to change a grant's terms.
//! - `access revoke <account> <feature>` takes the feature back. The grant's row stays, marked
//!   revoked.
//! - `access list [--feature <feature>] [--user <account>]` prints every grant, newest first,
//!   revoked and run out ones included, and changes nothing.
//!
//! A command that takes something away asks for the account's username to be typed back before
//! it acts; `--yes` skips that and `--dry-run` says what it would do and changes nothing. An error
//! prints as one `error:` line with its causes and exits non-zero.

use std::collections::HashSet;
use std::io::{self, BufRead, Write};
use std::num::NonZeroU32;
use std::process::ExitCode;
use std::sync::Arc;

use anyhow::{Context, bail};
use chrono::{DateTime, Days, Duration, NaiveDate, NaiveTime, Utc};
use clap::{Args, Parser, Subcommand};
use zwipe::config::{AdminConfig, AdminMail};
use zwipe::domain::access::models::{
    Feature, Grant, GrantFilter, GrantOutcome, HeldGrant, NewGrant, Source, UnknownFeatureError,
};
use zwipe::domain::auth::models::access_token::JwtSecret;
use zwipe::domain::auth::models::account_ref::AccountRef;
use zwipe::domain::auth::ports::AuthService;
use zwipe::domain::card::models::printing_removal::RemovalMode;
use zwipe::domain::card::ports::CardService;
use zwipe::domain::email::models::{SendEmail, SendEmailError};
use zwipe::domain::email::ports::{EmailSender, SendEmailFuture};
use zwipe::domain::outreach::models::campaign::{Campaign, InvalidCampaign, Recipient};
use zwipe::domain::outreach::models::feedback_ask::{self, UnsubscribeUrls};
use zwipe::domain::outreach::models::unsubscribe::{UnsubscribeLink, UnsubscribeSecret};
use zwipe::domain::outreach::models::verify_again;
use zwipe::domain::outreach::services::SendOutcome;
use zwipe::domain::user::models::account_summary::AccountSummary;
use zwipe::domain::{access, auth, card, metrics, outreach, user};
use zwipe::inbound::admin::{
    self, NoticeOutcome, RenameNotice, VerifyAgainOutcome, VerifyAgainSkip,
};
use zwipe::inbound::external::scryfall::bulk::{self, BulkEndpoint, BulkSource, Scryfall};
use zwipe::outbound::resend::Resend;
use zwipe::outbound::sqlx::postgres::{Jit, Postgres};
use zwipe::wiring::{Access, Auth, Cards, Metrics, Outreach, Users};
use zwipe_core::domain::Email;
use zwipe_core::domain::site::SUPPORT_EMAIL;
use zwipe_core::domain::user::User;
use zwipe_core::domain::user::username::{InvalidUsername, Username};
use zwipe_core::http::paths::UNSUBSCRIBE_ROUTE;

/// Account changes made from the server only.
#[derive(Debug, Parser)]
#[command(name = "zerver-admin")]
struct Cli {
    /// What to do.
    #[command(subcommand)]
    command: Command,
}

/// One admin command.
#[derive(Debug, Subcommand)]
enum Command {
    /// Print an account at a glance; changes nothing
    Show(AccountArgs),
    /// Rename an account without its password or the reserved-name check, and mail it a notice
    Rename(RenameArgs),
    /// Refuse an account's sign-in and session refresh until it is unlocked
    Lock(LockArgs),
    /// Clear an account's lock
    Unlock(AccountArgs),
    /// Revoke every refresh token an account holds
    SignOutAll(DestructiveArgs),
    /// Send an account a fresh verification email
    ResendVerification(AccountArgs),
    /// Delete an account and everything it owns
    Delete(DestructiveArgs),
    /// Switch an account's email at once, verify the new one and tell the old one
    ChangeEmail(ChangeEmailArgs),
    /// Print what the nightly printing removal would do with today's bulk file; changes nothing
    RemovedPrintings,
    /// List the accounts Scotty's feedback email would go to, and with --confirm send it
    FeedbackAsk(FeedbackAskArgs),
    /// List the unverified accounts a new verification link would go to, and with --confirm send it
    VerifyAgain(VerifyAgainArgs),
    /// Give, take back or list the features handed out account by account
    #[command(subcommand)]
    Access(AccessCommand),
}

/// One `access` command.
#[derive(Debug, Subcommand)]
enum AccessCommand {
    /// Give an account a feature
    Grant(GrantArgs),
    /// Take a feature back from an account
    Revoke(RevokeArgs),
    /// Print every grant, newest first; changes nothing
    List(ListArgs),
}

/// What `access grant` asks for.
#[derive(Debug, Args)]
struct GrantArgs {
    /// The account: its exact username, its id or its exact email
    account: AccountRef,
    /// The feature: workshop
    #[arg(value_parser = parse_feature)]
    feature: Feature,
    /// Fresh runs a day the grant carries [default: the server's free number]
    #[arg(long, value_name = "N")]
    daily: Option<NonZeroU32>,
    /// The last UTC day the grant is good for: 2027-01-31 [default: no end]
    #[arg(long, value_name = "DATE")]
    expires: Option<NaiveDate>,
    /// A note kept with the grant and shown by `access list`
    #[arg(long, value_name = "TEXT")]
    note: Option<String>,
}

/// What `access revoke` asks for.
#[derive(Debug, Args)]
struct RevokeArgs {
    /// The account: its exact username, its id or its exact email
    account: AccountRef,
    /// The feature: workshop
    #[arg(value_parser = parse_feature)]
    feature: Feature,
    /// How it confirms.
    #[command(flatten)]
    confirm: ConfirmArgs,
}

/// What `access list` asks for.
#[derive(Debug, Args)]
struct ListArgs {
    /// Only this feature's grants
    #[arg(long, value_name = "FEATURE", value_parser = parse_feature)]
    feature: Option<Feature>,
    /// Only this account's grants: its exact username, its id or its exact email
    #[arg(long, value_name = "ACCOUNT")]
    user: Option<AccountRef>,
}

/// Reads a feature's name.
fn parse_feature(raw: &str) -> Result<Feature, UnknownFeatureError> {
    raw.parse()
}

/// The instant a grant good through `day` runs out: the start of the next UTC day.
///
/// # Errors
///
/// A `day` that has already ended at `now`, or one past the calendar's end.
fn expires_at(day: NaiveDate, now: DateTime<Utc>) -> anyhow::Result<DateTime<Utc>> {
    let end = day
        .checked_add_days(Days::new(1))
        .with_context(|| format!("{day} is too far off"))?
        .and_time(NaiveTime::MIN)
        .and_utc();
    if end <= now {
        bail!("--expires {day} has already passed; nothing changed");
    }
    Ok(end)
}

/// A grant's terms: its runs a day and when it ends.
fn terms(grant: &Grant) -> String {
    let runs = grant.daily_runs.map_or_else(
        || "the free runs a day".to_owned(),
        |runs| format!("{runs} runs a day"),
    );
    let until = grant
        .expires_at
        .map_or_else(|| "no end".to_owned(), |at| format!("until {at}"));
    format!("{runs}, {until}")
}

/// One grant's line in `access list`.
fn grant_line(held: &HeldGrant, now: DateTime<Utc>) -> String {
    let grant = &held.grant;
    let source = grant.source.map_or("unknown", Source::as_str);
    let mut parts = vec![
        held.username.to_string(),
        grant
            .feature
            .map_or_else(|| grant.feature_name.clone(), |feature| feature.to_string()),
        grant.standing(now).as_str().to_owned(),
        terms(grant),
        format!("by {source}"),
        format!("granted {}", grant.granted_at),
    ];
    if let Some(at) = grant.revoked_at {
        parts.push(format!("revoked {at}"));
    }
    if let Some(note) = &grant.note {
        parts.push(format!("({note})"));
    }
    parts.join("  ")
}

/// What `feedback-ask` asks for.
#[derive(Debug, Args)]
struct FeedbackAskArgs {
    /// The campaign's name, which keeps it from reaching an account twice: lowercase letters,
    /// digits and hyphens
    #[arg(long, value_parser = parse_campaign)]
    campaign: Campaign,
    /// The fewest lifetime swipes an account needs
    #[arg(long, value_name = "N")]
    min_swipes: u64,
    /// Send the emails; without it, only list who would get one
    #[arg(long)]
    confirm: bool,
}

/// What `verify-again` asks for.
#[derive(Debug, Args)]
struct VerifyAgainArgs {
    /// The campaign's name, which keeps it from reaching an account twice: lowercase letters,
    /// digits and hyphens
    #[arg(long, value_parser = parse_campaign)]
    campaign: Campaign,
    /// Reach accounts that signed up or were sent a verification link at or after this instant,
    /// with its offset: 2026-12-18T21:40:00-08:00
    #[arg(long, value_name = "INSTANT")]
    since: DateTime<Utc>,
    /// Leave out sign-ups and links from this instant on, when links worked again; it must be
    /// after --since
    #[arg(long, value_name = "INSTANT")]
    until: DateTime<Utc>,
    /// Send the emails; without it, only list who would get one
    #[arg(long)]
    confirm: bool,
}

/// Reads a campaign name.
fn parse_campaign(raw: &str) -> Result<Campaign, InvalidCampaign> {
    raw.parse()
}

/// Time between two campaign emails, inside Resend's default limit of two requests a second.
const CAMPAIGN_SEND_GAP: std::time::Duration = std::time::Duration::from_millis(600);

/// A command that names one account.
#[derive(Debug, Args)]
struct AccountArgs {
    /// The account: its exact username, its id or its exact email
    account: AccountRef,
}

/// A command that takes something away from one account.
#[derive(Debug, Args)]
struct DestructiveArgs {
    /// The account: its exact username, its id or its exact email
    account: AccountRef,
    /// How it confirms.
    #[command(flatten)]
    confirm: ConfirmArgs,
}

/// How a command that takes something away confirms.
#[derive(Debug, Clone, Copy, Args)]
struct ConfirmArgs {
    /// Act without typing the username back
    #[arg(long)]
    yes: bool,
    /// Say what would change, and change nothing
    #[arg(long)]
    dry_run: bool,
}

/// What `rename` asks for.
#[derive(Debug, Args)]
struct RenameArgs {
    /// The account: its exact username, its id or its exact email
    account: AccountRef,
    /// Its new username
    #[arg(value_parser = parse_username)]
    new_username: Username,
    /// Send no notice email
    #[arg(long)]
    no_notice: bool,
    /// Where replies to the notice go
    #[arg(long, value_name = "ADDRESS", help = reply_to_help())]
    reply_to: Option<Email>,
}

/// What `lock` asks for.
#[derive(Debug, Args)]
struct LockArgs {
    /// The account: its exact username, its id or its exact email
    account: AccountRef,
    /// Why, kept with the lock and shown by `show`
    #[arg(long, value_name = "TEXT")]
    reason: Option<String>,
    /// How it confirms.
    #[command(flatten)]
    confirm: ConfirmArgs,
}

/// What `change-email` asks for.
#[derive(Debug, Args)]
struct ChangeEmailArgs {
    /// The account: its exact username, its id or its exact email
    account: AccountRef,
    /// Its new email
    new_email: Email,
    /// Where replies to the old address's notice go
    #[arg(long, value_name = "ADDRESS", help = reply_to_help())]
    reply_to: Option<Email>,
    /// How it confirms.
    #[command(flatten)]
    confirm: ConfirmArgs,
}

/// The `--reply-to` help, naming the default the server fills in when it runs.
fn reply_to_help() -> String {
    format!(
        "Where replies to the notice go [default: the server's SUPPORT_EMAIL_ADDRESS, {SUPPORT_EMAIL} when unset]"
    )
}

/// Reads a username by the username rules.
fn parse_username(raw: &str) -> Result<Username, InvalidUsername> {
    Username::new(raw)
}

impl RenameArgs {
    /// The notice to send, replying to `--reply-to` or else to `support`.
    fn notice(&self, support: Email) -> RenameNotice {
        if self.no_notice {
            return RenameNotice::Skip;
        }
        RenameNotice::Send {
            reply_to: self.reply_to.clone().unwrap_or(support),
        }
    }
}

/// A change a command confirms before making it, worded for the prompt and the dry run.
#[derive(Debug)]
enum Change<'a> {
    /// `lock`.
    Lock,
    /// `sign-out-all`.
    SignOutAll,
    /// `delete`.
    Delete,
    /// `change-email`, to this address.
    Email(&'a Email),
    /// `access revoke`, of this feature.
    Revoke(Feature),
}

impl Change<'_> {
    /// The change done to `who`: "sign zatest1 out everywhere", "delete it".
    fn phrase(&self, who: &str) -> String {
        match self {
            Self::Lock => format!("lock {who}"),
            Self::SignOutAll => format!("sign {who} out everywhere"),
            Self::Delete => format!("delete {who}"),
            Self::Email(email) => format!("move {who} to {email}"),
            Self::Revoke(feature) => format!("take {feature} from {who}"),
        }
    }
}

/// What the confirmation decided.
#[derive(Debug, PartialEq, Eq)]
enum Go {
    /// It acts.
    Ahead,
    /// `--dry-run`: it said what it would do and stops.
    DryRun,
    /// The reply was not the username; it stops with an error.
    Mismatch,
}

/// Asks for `user`'s username back before `change`, unless `--yes`; under `--dry-run` says what
/// would happen and stops.
///
/// # Errors
///
/// An I/O error reading the reply or writing the prompt.
fn confirm(
    args: ConfirmArgs,
    user: &User,
    change: &Change<'_>,
    input: &mut impl BufRead,
    output: &mut impl Write,
) -> io::Result<Go> {
    let name = &user.username;
    if args.dry_run {
        writeln!(
            output,
            "dry run: would {} ({}); nothing changed",
            change.phrase(name),
            user.id
        )?;
        return Ok(Go::DryRun);
    }
    if args.yes {
        return Ok(Go::Ahead);
    }
    write!(output, "Type {name} to {}: ", change.phrase("it"))?;
    output.flush()?;
    let mut reply = String::new();
    input.read_line(&mut reply)?;
    if reply.trim_end_matches(['\r', '\n']) == &**name {
        Ok(Go::Ahead)
    } else {
        Ok(Go::Mismatch)
    }
}

/// Confirms `change` on the terminal: `true` to go ahead, `false` after a dry run.
///
/// # Errors
///
/// A reply that is not the username, or an I/O error on the terminal.
fn confirmed(args: ConfirmArgs, user: &User, change: &Change<'_>) -> anyhow::Result<bool> {
    match confirm(
        args,
        user,
        change,
        &mut io::stdin().lock(),
        &mut io::stdout(),
    )? {
        Go::Ahead => Ok(true),
        Go::DryRun => Ok(false),
        Go::Mismatch => bail!("that is not {}; nothing changed", user.username),
    }
}

/// The account at a glance, one fact per line.
fn summary_lines(summary: &AccountSummary) -> Vec<String> {
    let user = &summary.user;
    let verified = user
        .email_verified_at
        .map_or_else(|| "no".to_owned(), |at| format!("yes, {at}"));
    let locked = summary.lock.as_ref().map_or_else(
        || "no".to_owned(),
        |lock| match &lock.reason {
            Some(reason) => format!("yes, since {} ({reason})", lock.locked_at),
            None => format!("yes, since {}", lock.locked_at),
        },
    );
    let last_active = summary
        .last_active_at
        .map_or_else(|| "never".to_owned(), |at| at.to_string());
    let mut lines = vec![
        format!("username     {}", user.username),
        format!("id           {}", user.id),
        format!("email        {}", user.email),
        format!("verified     {verified}"),
    ];
    if let Some(pending) = &user.pending_email {
        let until = user
            .pending_email_expires_at
            .map_or_else(String::new, |at| format!(" until {at}"));
        lines.push(format!("pending      {pending}{until}"));
    }
    lines.push(format!("locked       {locked}"));
    lines.push(format!("created      {}", summary.created_at));
    lines.push(format!("last active  {last_active}"));
    lines.push(format!("decks        {}", summary.deck_count));
    if summary.recent_audit.is_empty() {
        lines.push("audit        none".to_owned());
    } else {
        lines.push("audit, newest first:".to_owned());
        for entry in &summary.recent_audit {
            lines.push(format!("  {}  {}", entry.occurred_at, entry.action));
        }
    }
    lines
}

/// How an email a command sent did, for its report.
fn mailed(outcome: &NoticeOutcome, what: &str) -> String {
    match outcome {
        NoticeOutcome::Sent => format!("{what} sent"),
        NoticeOutcome::Skipped => format!("no {what} sent"),
        NoticeOutcome::Failed(e) => format!("the change stands, but the {what} failed: {e}"),
    }
}

/// Prints the command's report.
#[expect(
    clippy::print_stdout,
    reason = "a command-line tool reports what it changed"
)]
fn report(line: &str) {
    println!("{line}");
}

/// The services a command runs through.
struct Services {
    /// Accounts, sessions and their emails.
    auth: Auth,
    /// Profiles and the account summary.
    users: Users,
    /// The audit and admin action logs.
    metrics: Metrics,
    /// The card catalog, for the printing removal's preview.
    cards: Cards,
    /// Feature grants.
    access: Access,
    /// The server's support address, the default reply-to.
    support: Email,
    /// Opt-outs and campaign sends, with the unsubscribe secret when it is set.
    outreach: Outreach,
    /// The email sender the auth service holds too.
    sender: Arc<dyn EmailSender>,
    /// The public web base URL, the host of the unsubscribe page.
    web_base_url: String,
    /// The public API base URL, the host of the one-click unsubscribe.
    api_base_url: String,
}

impl Services {
    /// Connects with the settings the command needs, reading the Resend ones only under
    /// [`AdminMail::Sends`].
    ///
    /// The auth service gets a throwaway signing secret and a zero token lifetime: no admin
    /// command mints a token, and one minted anyway would be expired and signed with a key no
    /// server holds.
    ///
    /// # Errors
    ///
    /// A missing or bad setting, or no database.
    async fn connect(mail: AdminMail) -> anyhow::Result<Self> {
        let config = AdminConfig::from_env(mail)?;
        let support = Email::new(&config.support_email_address)
            .context("SUPPORT_EMAIL_ADDRESS is not an email")?;
        let db = Postgres::new(&config.database_url, Jit::Keep).await?;
        let sender: Arc<dyn EmailSender> = match config.mail {
            Some(mail) => Arc::new(Resend::new(mail.resend_api_key, mail.resend_from_email)),
            None => Arc::new(NoMail),
        };
        let auth = auth::services::Service::new(
            db.clone(),
            db.clone(),
            Arc::clone(&sender),
            throwaway_jwt_secret()?,
            Duration::zero(),
            config.web_base_url.clone(),
            config.support_email_address,
        );
        Ok(Self {
            auth,
            users: user::services::Service::new(db.clone()),
            cards: card::services::Service::new(db.clone()),
            access: access::services::Service::new(db.clone()),
            metrics: metrics::services::Service::new(db.clone()),
            support,
            outreach: outreach::services::Service::new(db, config.unsubscribe_secret),
            sender,
            web_base_url: config.web_base_url,
            api_base_url: config.api_base_url,
        })
    }

    /// The account `account` names.
    ///
    /// # Errors
    ///
    /// No such account, or a database failure.
    async fn fetch(&self, account: &AccountRef) -> anyhow::Result<User> {
        Ok(self.auth.fetch_account(account).await?)
    }
}

/// A signing secret of two random v4 uuids in hex, 64 characters, made for one run and never
/// stored.
///
/// # Errors
///
/// Never in practice: the secret is longer than [`JwtSecret`]'s minimum.
fn throwaway_jwt_secret() -> anyhow::Result<JwtSecret> {
    let hex = format!(
        "{}{}",
        uuid::Uuid::new_v4().simple(),
        uuid::Uuid::new_v4().simple()
    );
    Ok(JwtSecret::new(&hex)?)
}

/// The email sender of a command that sends no mail: it read no Resend settings, so a send fails.
#[derive(Debug)]
struct NoMail;

impl EmailSender for NoMail {
    fn send_email(&self, _email: SendEmail) -> SendEmailFuture<'_> {
        Box::pin(async {
            Err(SendEmailError::Network(anyhow::anyhow!(
                "this command read no mail settings"
            )))
        })
    }
}

impl Command {
    /// Whether the command sends mail, and so needs the Resend settings.
    fn mail(&self) -> AdminMail {
        match self {
            Self::Rename(rename) if rename.no_notice => AdminMail::Silent,
            Self::Rename(_) | Self::ResendVerification(_) | Self::ChangeEmail(_) => {
                AdminMail::Sends
            }
            Self::FeedbackAsk(ask) if ask.confirm => AdminMail::Sends,
            Self::VerifyAgain(verify) if verify.confirm => AdminMail::Sends,
            Self::FeedbackAsk(_)
            | Self::VerifyAgain(_)
            | Self::Show(_)
            | Self::Lock(_)
            | Self::Unlock(_)
            | Self::SignOutAll(_)
            | Self::Delete(_)
            | Self::RemovedPrintings
            | Self::Access(_) => AdminMail::Silent,
        }
    }
}

/// Runs `command`.
///
/// # Errors
///
/// Whatever stopped it: a missing account, a refused change, a wrong confirmation, a failure.
async fn run(command: Command) -> anyhow::Result<()> {
    let s = Services::connect(command.mail()).await?;
    match command {
        Command::Show(AccountArgs { account }) => {
            let user = s.fetch(&account).await?;
            let summary = admin::show_account(&s.users, &s.metrics, &user).await?;
            report(&summary_lines(&summary).join("\n"));
        }
        Command::Rename(rename) => {
            let user = s.fetch(&rename.account).await?;
            let notice = rename.notice(s.support.clone());
            let renamed =
                admin::rename_account(&s.auth, &s.metrics, &user, &rename.new_username, notice)
                    .await
                    .with_context(|| {
                        format!("renaming {} to {}", user.username, rename.new_username)
                    })?;
            report(&format!(
                "{} is now {} ({}); {}",
                renamed.old_username,
                renamed.user.username,
                renamed.user.id,
                mailed(&renamed.notice, "notice")
            ));
        }
        Command::Lock(LockArgs {
            account,
            reason,
            confirm,
        }) => {
            let user = s.fetch(&account).await?;
            if confirmed(confirm, &user, &Change::Lock)? {
                admin::lock_account(&s.auth, &s.metrics, &user, reason.as_deref()).await?;
                report(&format!("{} ({}) is locked", user.username, user.id));
            }
        }
        Command::Unlock(AccountArgs { account }) => {
            let user = s.fetch(&account).await?;
            admin::unlock_account(&s.auth, &s.metrics, &user).await?;
            report(&format!("{} ({}) is unlocked", user.username, user.id));
        }
        Command::SignOutAll(DestructiveArgs { account, confirm }) => {
            let user = s.fetch(&account).await?;
            if confirmed(confirm, &user, &Change::SignOutAll)? {
                admin::sign_out_all(&s.auth, &s.metrics, &user).await?;
                report(&format!(
                    "{} ({}) is signed out everywhere",
                    user.username, user.id
                ));
            }
        }
        Command::ResendVerification(AccountArgs { account }) => {
            let user = s.fetch(&account).await?;
            admin::resend_verification(&s.auth, &s.metrics, &user).await?;
            report(&format!(
                "verification email sent to {} for {}",
                user.email, user.username
            ));
        }
        Command::Delete(DestructiveArgs { account, confirm }) => {
            let user = s.fetch(&account).await?;
            if confirmed(confirm, &user, &Change::Delete)? {
                admin::delete_account(&s.auth, &s.metrics, &user).await?;
                report(&format!("{} ({}) is deleted", user.username, user.id));
            }
        }
        Command::ChangeEmail(ChangeEmailArgs {
            account,
            new_email,
            reply_to,
            confirm,
        }) => {
            let user = s.fetch(&account).await?;
            s.auth
                .check_admin_email_change(&user, &new_email)
                .await
                .with_context(|| format!("moving {} to {new_email}", user.username))?;
            if confirmed(confirm, &user, &Change::Email(&new_email))? {
                let reply_to = reply_to.unwrap_or_else(|| s.support.clone());
                let switched =
                    admin::change_email(&s.auth, &s.metrics, &user, &new_email, &reply_to)
                        .await
                        .with_context(|| format!("moving {} to {new_email}", user.username))?;
                report(&format!(
                    "{} is now at {} (was {}); {}; {}",
                    switched.user.username,
                    switched.user.email,
                    switched.old_email,
                    mailed(&switched.verification, "verification email"),
                    mailed(&switched.notice, "old address notice")
                ));
            }
        }
        Command::RemovedPrintings => preview_removed_printings(&s.cards).await?,
        Command::FeedbackAsk(ask) => feedback_ask(&s, &ask).await?,
        Command::VerifyAgain(verify) => verify_again(&s, &verify).await?,
        Command::Access(command) => run_access(&s, command).await?,
    }
    Ok(())
}

/// Runs one `access` command.
///
/// # Errors
///
/// Whatever stopped it: a missing account, a wrong confirmation, a database failure.
async fn run_access(s: &Services, command: AccessCommand) -> anyhow::Result<()> {
    match command {
        AccessCommand::Grant(grant) => grant_access(s, grant).await,
        AccessCommand::Revoke(revoke) => revoke_access(s, &revoke).await,
        AccessCommand::List(list) => list_access(s, &list).await,
    }
}

/// `access grant`: gives the account the feature, or says it already holds it.
///
/// # Errors
///
/// No such account, an `--expires` day that has passed, or a database failure.
async fn grant_access(s: &Services, grant: GrantArgs) -> anyhow::Result<()> {
    let user = s.fetch(&grant.account).await?;
    let expires_at = grant
        .expires
        .map(|day| expires_at(day, Utc::now()))
        .transpose()?;
    let new = NewGrant {
        user_id: user.id,
        feature: grant.feature,
        source: Source::Admin,
        expires_at,
        daily_runs: grant.daily,
        note: grant.note,
        external_ref: None,
    };
    let who = format!("{} ({})", user.username, user.id);
    match admin::grant_access(&s.access, &s.metrics, &new).await? {
        GrantOutcome::Granted(given) => {
            report(&format!("{who} holds {}: {}", new.feature, terms(&given)));
        }
        GrantOutcome::AlreadyHeld(held) => report(&format!(
            "{who} already holds {} ({}, granted {}); nothing changed, revoke it first to change it",
            new.feature,
            terms(&held),
            held.granted_at
        )),
    }
    Ok(())
}

/// `access revoke`: takes the feature back, or says the account holds none.
///
/// # Errors
///
/// No such account, a wrong confirmation, or a database failure.
async fn revoke_access(s: &Services, revoke: &RevokeArgs) -> anyhow::Result<()> {
    let user = s.fetch(&revoke.account).await?;
    let feature = revoke.feature;
    if !confirmed(revoke.confirm, &user, &Change::Revoke(feature))? {
        return Ok(());
    }
    let who = format!("{} ({})", user.username, user.id);
    match admin::revoke_access(&s.access, &s.metrics, &user, feature).await? {
        Some(_) => report(&format!("{who} no longer holds {feature}")),
        None => report(&format!("{who} holds no {feature} grant; nothing changed")),
    }
    Ok(())
}

/// `access list`: prints the grants the filters let through, newest first.
///
/// # Errors
///
/// No such account for `--user`, or a database failure.
async fn list_access(s: &Services, list: &ListArgs) -> anyhow::Result<()> {
    let user_id = match &list.user {
        Some(account) => Some(s.fetch(account).await?.id),
        None => None,
    };
    let grants = s
        .access
        .fetch_grants(GrantFilter {
            feature: list.feature,
            user_id,
        })
        .await?;
    let now = Utc::now();
    for held in &grants {
        report(&grant_line(held, now));
    }
    report(&format!("{} grant(s)", grants.len()));
    Ok(())
}

/// The two unsubscribe links in `user_id`'s feedback email.
fn unsubscribe_urls(
    s: &Services,
    secret: &UnsubscribeSecret,
    user_id: uuid::Uuid,
) -> UnsubscribeUrls {
    let link = UnsubscribeLink::new(secret, user_id);
    UnsubscribeUrls {
        page: format!(
            "{}/unsubscribe/{}/{}",
            s.web_base_url,
            link.u.as_deref().unwrap_or_default(),
            link.t.as_deref().unwrap_or_default()
        ),
        one_click: format!("{}{UNSUBSCRIBE_ROUTE}?{}", s.api_base_url, link.query()),
    }
}

/// One recipient's line in the list.
fn recipient_line(recipient: &Recipient) -> String {
    format!(
        "{}  {}  {} swipes  top {}%",
        recipient.username,
        recipient.email,
        feedback_ask::group_thousands(recipient.swipes),
        recipient.percent
    )
}

/// How a campaign's sends have ended so far.
#[derive(Debug, Default)]
struct Tally {
    /// The provider took them.
    sent: usize,
    /// Passed over without a send.
    skipped: usize,
    /// Refused, or broken off partway.
    failed: usize,
}

impl Tally {
    /// Counts `outcome` and prints it for the account `line` describes.
    fn record(&mut self, line: &str, outcome: SendOutcome) {
        match outcome {
            SendOutcome::Sent => {
                self.sent = self.sent.saturating_add(1);
                report(&format!("sent     {line}"));
            }
            SendOutcome::AlreadyClaimed => self.skip(line, "already claimed"),
            SendOutcome::Failed(e) => {
                self.failed = self.failed.saturating_add(1);
                report(&format!("failed   {line}: {e}; a rerun tries again"));
            }
            SendOutcome::Unknown(e) => {
                self.failed = self.failed.saturating_add(1);
                report(&format!(
                    "unknown  {line}: {e}; it may have gone, so the row stays pending and a rerun skips it"
                ));
            }
        }
    }

    /// Counts an account passed over and prints `why`.
    fn skip(&mut self, line: &str, why: &str) {
        self.skipped = self.skipped.saturating_add(1);
        report(&format!("skipped  {line} ({why})"));
    }

    /// The closing line for `campaign`.
    fn summary(&self, campaign: &Campaign) -> String {
        format!(
            "{campaign}: {} sent, {} skipped, {} failed or unknown",
            self.sent, self.skipped, self.failed
        )
    }
}

/// `feedback-ask`: lists who the campaign would reach and, under `--confirm`, sends to each.
///
/// # Errors
///
/// A database failure, or under `--confirm` a missing `EMAIL_UNSUBSCRIBE_SECRET`.
async fn feedback_ask(s: &Services, ask: &FeedbackAskArgs) -> anyhow::Result<()> {
    let recipients = s
        .outreach
        .fetch_recipients(&ask.campaign, ask.min_swipes)
        .await?;
    if !ask.confirm {
        for recipient in &recipients {
            report(&recipient_line(recipient));
        }
        report(&format!(
            "dry run: {} account(s) with at least {} swipes would get \"{}\" for {}; nothing sent, --confirm sends",
            recipients.len(),
            feedback_ask::group_thousands(ask.min_swipes),
            feedback_ask::SUBJECT,
            ask.campaign
        ));
        if s.outreach.secret().is_none() {
            report("--confirm needs EMAIL_UNSUBSCRIBE_SECRET set");
        }
        return Ok(());
    }
    let secret = s
        .outreach
        .secret()
        .context("EMAIL_UNSUBSCRIBE_SECRET is not set; nothing sent")?;
    let reply_to = s.support.as_ref();
    let mut tally = Tally::default();
    for (i, recipient) in recipients.iter().enumerate() {
        if i > 0 {
            tokio::time::sleep(CAMPAIGN_SEND_GAP).await;
        }
        let urls = unsubscribe_urls(s, secret, recipient.user_id);
        let email = feedback_ask::compose(recipient, &urls, reply_to);
        let outcome = admin::send_feedback_ask(
            &s.outreach,
            &s.metrics,
            s.sender.as_ref(),
            &ask.campaign,
            recipient,
            email,
        )
        .await
        .with_context(|| format!("sending to {}", recipient.username))?;
        let line = recipient_line(recipient);
        tally.record(&line, outcome);
    }
    report(&tally.summary(&ask.campaign));
    Ok(())
}

/// `verify-again`: lists who a new verification link would go to and the other links left unused
/// and, under `--confirm`, sends to each.
///
/// # Errors
///
/// An `--until` not after `--since`, or a database failure.
async fn verify_again(s: &Services, verify: &VerifyAgainArgs) -> anyhow::Result<()> {
    if verify.until <= verify.since {
        bail!("--until must be after --since; nothing listed or sent");
    }
    let recipients = s
        .outreach
        .fetch_unverified_since(&verify.campaign, verify.since, verify.until)
        .await?;
    if !verify.confirm {
        for recipient in &recipients {
            report(&unverified_line(recipient));
        }
        let unused = s.outreach.count_unused_links_since(verify.since).await?;
        report(&format!(
            "also since {}, left alone: {} email change(s) still waiting, {} account(s) with an unused password reset link",
            verify.since, unused.email_changes, unused.password_resets
        ));
        report(&format!(
            "dry run: {} account(s) would get \"{}\" for {}, with a link to {}; nothing sent, --confirm sends",
            recipients.len(),
            verify_again::SUBJECT,
            verify.campaign,
            s.web_base_url
        ));
        return Ok(());
    }
    let mut tally = Tally::default();
    for (i, recipient) in recipients.iter().enumerate() {
        if i > 0 {
            tokio::time::sleep(CAMPAIGN_SEND_GAP).await;
        }
        let outcome = admin::verify_again(
            &s.auth,
            &s.outreach,
            &s.metrics,
            s.sender.as_ref(),
            &verify.campaign,
            recipient.user_id,
            &s.support,
        )
        .await
        .with_context(|| format!("sending to {}", recipient.username))?;
        let line = unverified_line(recipient);
        match outcome {
            VerifyAgainOutcome::Send(outcome) => {
                let broke_off = matches!(outcome, SendOutcome::Unknown(_));
                tally.record(&line, outcome);
                if broke_off {
                    report(&tally.summary(&verify.campaign));
                    bail!(
                        "stopped at {}: that email may or may not have gone; a rerun goes on with the accounts after it",
                        recipient.username
                    );
                }
            }
            VerifyAgainOutcome::Skipped(skip) => tally.skip(
                &line,
                match skip {
                    VerifyAgainSkip::Verified => "verified since",
                    VerifyAgainSkip::Locked => "locked since",
                    VerifyAgainSkip::Gone => "deleted since",
                },
            ),
        }
    }
    report(&tally.summary(&verify.campaign));
    Ok(())
}

/// One unverified recipient's line in the list.
fn unverified_line(recipient: &verify_again::Recipient) -> String {
    format!(
        "{}  {}  signed up {}",
        recipient.username, recipient.email, recipient.signed_up_at
    )
}

/// `removed-printings`: downloads today's `default_cards` bulk file and prints what zervice's
/// printing removal would do with it, changing nothing.
///
/// # Errors
///
/// A failed download or parse, or a database failure.
async fn preview_removed_printings(cards: &Cards) -> anyhow::Result<()> {
    report("downloading Scryfall's default_cards bulk file");
    let file = Scryfall
        .describe(BulkEndpoint::DefaultCards)
        .await
        .context("listing the bulk file")?;
    let bulk = bulk::pull_cards(&Scryfall, file)
        .await
        .context("downloading the bulk file")?
        .items;
    let ids: HashSet<uuid::Uuid> = bulk.iter().map(|sd| sd.id).collect();
    report(&format!("the bulk file lists {} printing(s)", ids.len()));
    let preview = cards
        .remove_deleted_printings(&ids, RemovalMode::Preview)
        .await?;
    for line in preview.plan.lines() {
        report(&line);
    }
    if let Some(refusal) = &preview.refused {
        report(&format!("zervice would refuse to apply this: {refusal}"));
    }
    report("preview only: nothing changed");
    Ok(())
}

/// One line for `error`: the error and each cause after it, with no backtrace.
fn error_line(error: &anyhow::Error) -> String {
    format!("error: {error:#}")
}

#[tokio::main]
async fn main() -> ExitCode {
    let Cli { command } = Cli::parse();
    match run(command).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            #[expect(clippy::print_stderr, reason = "a command-line tool reports its error")]
            {
                eprintln!("{}", error_line(&e));
            }
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use chrono::{TimeZone, Utc};
    use clap::CommandFactory;
    use clap::error::ErrorKind;
    use zwipe::domain::auth::models::account_lock::AccountLock;
    use zwipe::domain::auth::models::account_ref::FetchAccountError;
    use zwipe::domain::user::models::account_summary::AuditEntry;

    use super::*;

    fn command(args: &[&str]) -> Result<Command, clap::Error> {
        Cli::try_parse_from(std::iter::once("zerver-admin").chain(args.iter().copied()))
            .map(|cli| cli.command)
    }

    fn parse(args: &[&str]) -> Result<RenameArgs, clap::Error> {
        match command(args)? {
            Command::Rename(rename) => Ok(rename),
            other @ (Command::Show(_)
            | Command::Lock(_)
            | Command::Unlock(_)
            | Command::SignOutAll(_)
            | Command::ResendVerification(_)
            | Command::Delete(_)
            | Command::ChangeEmail(_)
            | Command::RemovedPrintings
            | Command::FeedbackAsk(_)
            | Command::VerifyAgain(_)
            | Command::Access(_)) => Err(clap::Error::raw(
                ErrorKind::InvalidSubcommand,
                format!("not a rename: {other:?}"),
            )),
        }
    }

    fn support() -> Email {
        Email::new("support@zwipe.net").unwrap()
    }

    fn user() -> User {
        User {
            id: uuid::Uuid::nil(),
            username: Username::new("zatest1").unwrap(),
            email: Email::new("dummy@test.local").unwrap(),
            email_verified_at: None,
            hints_shown: std::collections::HashMap::new(),
            pending_email: None,
            pending_email_expires_at: None,
        }
    }

    /// Runs [`confirm`] for `change` with `reply` typed in, answering what it decided and what it
    /// printed.
    fn confirm_with(args: ConfirmArgs, change: &Change<'_>, reply: &str) -> (Go, String) {
        let mut output = Vec::new();
        let go = confirm(args, &user(), change, &mut reply.as_bytes(), &mut output).unwrap();
        (go, String::from_utf8(output).unwrap())
    }

    const ASK: ConfirmArgs = ConfirmArgs {
        yes: false,
        dry_run: false,
    };

    #[test]
    fn the_command_line_is_well_formed() {
        Cli::command().debug_assert();
    }

    #[test]
    fn removed_printings_takes_no_arguments() {
        assert!(matches!(
            command(&["removed-printings"]),
            Ok(Command::RemovedPrintings)
        ));
        assert!(command(&["removed-printings", "--yes"]).is_err());
    }

    #[test]
    fn rename_reads_the_account_the_name_and_the_flags() {
        let rename = parse(&["rename", "Test", "naxol56196"]).unwrap();
        assert!(matches!(&rename.account, AccountRef::Username(name) if &**name == "Test"));
        assert_eq!(&*rename.new_username, "naxol56196");
        assert_eq!(
            rename.notice(support()),
            RenameNotice::Send {
                reply_to: support()
            },
            "replies go to the support address by default"
        );

        let rename = parse(&[
            "rename",
            "a@b.com",
            "newname",
            "--reply-to",
            "scotty@zwipe.net",
        ])
        .unwrap();
        assert!(matches!(rename.account, AccountRef::Email(_)));
        assert_eq!(
            rename.notice(support()),
            RenameNotice::Send {
                reply_to: Email::new("scotty@zwipe.net").unwrap()
            }
        );

        let id = uuid::Uuid::new_v4().to_string();
        let rename = parse(&["rename", &id, "newname", "--no-notice"]).unwrap();
        assert!(matches!(rename.account, AccountRef::Id(_)));
        assert_eq!(rename.notice(support()), RenameNotice::Skip);
    }

    #[test]
    fn an_unknown_flag_is_refused() {
        let err = parse(&["rename", "Test", "newname", "--dry-run"]).unwrap_err();
        assert_eq!(err.kind(), ErrorKind::UnknownArgument, "{err}");
        let err = command(&["show", "Test", "--yes"]).unwrap_err();
        assert_eq!(err.kind(), ErrorKind::UnknownArgument, "{err}");
        let err = command(&["unlock", "Test", "--reason", "x"]).unwrap_err();
        assert_eq!(err.kind(), ErrorKind::UnknownArgument, "{err}");
        let err = command(&["unknown-command", "Test"]).unwrap_err();
        assert_eq!(err.kind(), ErrorKind::InvalidSubcommand, "{err}");
    }

    #[test]
    fn missing_arguments_are_refused() {
        for args in [
            &["rename", "Test"][..],
            &["rename"][..],
            &["show"][..],
            &["lock"][..],
            &["unlock"][..],
            &["sign-out-all"][..],
            &["resend-verification"][..],
            &["delete", "--yes"][..],
            &["change-email", "Test"][..],
        ] {
            let err = command(args).unwrap_err();
            assert_eq!(
                err.kind(),
                ErrorKind::MissingRequiredArgument,
                "{args:?}: {err}"
            );
        }
        let err = command(&[]).unwrap_err();
        assert_eq!(
            err.kind(),
            ErrorKind::DisplayHelpOnMissingArgumentOrSubcommand,
            "{err}"
        );
    }

    #[test]
    fn reply_to_and_the_new_email_need_an_email() {
        let err = parse(&["rename", "Test", "newname", "--reply-to"]).unwrap_err();
        assert_eq!(err.kind(), ErrorKind::InvalidValue, "{err}");
        let err = parse(&["rename", "Test", "newname", "--reply-to", "nobody"]).unwrap_err();
        assert_eq!(err.kind(), ErrorKind::ValueValidation, "{err}");
        let err = command(&["change-email", "Test", "nobody"]).unwrap_err();
        assert_eq!(err.kind(), ErrorKind::ValueValidation, "{err}");
        let err =
            command(&["change-email", "Test", "new@test.local", "--reply-to", "x"]).unwrap_err();
        assert_eq!(err.kind(), ErrorKind::ValueValidation, "{err}");
    }

    #[test]
    fn a_bad_new_username_is_refused() {
        let err = parse(&["rename", "Test", "ab"]).unwrap_err();
        assert_eq!(err.kind(), ErrorKind::ValueValidation, "{err}");
    }

    #[test]
    fn help_lists_every_command_and_the_reply_to_default() {
        let err = command(&["--help"]).unwrap_err();
        assert_eq!(err.kind(), ErrorKind::DisplayHelp);
        let help = err.to_string();
        for name in [
            "show",
            "rename",
            "lock",
            "unlock",
            "sign-out-all",
            "resend-verification",
            "delete",
            "change-email",
            "access",
        ] {
            assert!(help.contains(name), "{name} in:\n{help}");
        }
        let help = command(&["access", "--help"]).unwrap_err().to_string();
        for name in ["grant", "revoke", "list"] {
            assert!(help.contains(name), "{name} in:\n{help}");
        }

        for sub in ["rename", "change-email"] {
            let err = command(&[sub, "--help"]).unwrap_err();
            assert_eq!(err.kind(), ErrorKind::DisplayHelp);
            let help = err.to_string();
            for part in [
                "--reply-to <ADDRESS>",
                "SUPPORT_EMAIL_ADDRESS",
                SUPPORT_EMAIL,
            ] {
                assert!(help.contains(part), "{sub}: {part} in:\n{help}");
            }
        }

        for sub in ["delete", "sign-out-all", "lock", "change-email"] {
            let help = command(&[sub, "--help"]).unwrap_err().to_string();
            for part in ["--yes", "--dry-run"] {
                assert!(help.contains(part), "{sub}: {part} in:\n{help}");
            }
        }
    }

    #[test]
    fn each_command_reads_its_account_and_flags() {
        assert!(matches!(
            command(&["show", "zatest1"]).unwrap(),
            Command::Show(AccountArgs {
                account: AccountRef::Username(_)
            })
        ));
        assert!(matches!(
            command(&["resend-verification", "dummy@test.local"]).unwrap(),
            Command::ResendVerification(AccountArgs {
                account: AccountRef::Email(_)
            })
        ));
        let Command::Delete(plain) = command(&["delete", "zatest1"]).unwrap() else {
            panic!("a delete");
        };
        assert!(!plain.confirm.yes && !plain.confirm.dry_run);
        let Command::SignOutAll(both) =
            command(&["sign-out-all", "zatest1", "--yes", "--dry-run"]).unwrap()
        else {
            panic!("a sign-out-all");
        };
        assert!(both.confirm.yes && both.confirm.dry_run);
        let Command::Lock(lock) = command(&["lock", "zatest1", "--reason", "spam"]).unwrap() else {
            panic!("a lock");
        };
        assert_eq!(lock.reason.as_deref(), Some("spam"));
        let Command::ChangeEmail(change) =
            command(&["change-email", "zatest1", "new@test.local"]).unwrap()
        else {
            panic!("a change-email");
        };
        assert_eq!(change.new_email.as_ref(), "new@test.local");
        assert!(change.reply_to.is_none(), "the support address fills in");
    }

    #[test]
    fn each_prompt_reads_as_a_sentence() {
        let new = Email::new("new@test.local").unwrap();
        for (change, prompt) in [
            (
                Change::SignOutAll,
                "Type zatest1 to sign it out everywhere: ",
            ),
            (Change::Delete, "Type zatest1 to delete it: "),
            (Change::Lock, "Type zatest1 to lock it: "),
            (
                Change::Email(&new),
                "Type zatest1 to move it to new@test.local: ",
            ),
            (
                Change::Revoke(Feature::Tune),
                "Type zatest1 to take workshop from it: ",
            ),
        ] {
            let (go, output) = confirm_with(ASK, &change, "zatest1\n");
            assert_eq!(go, Go::Ahead);
            assert_eq!(output, prompt);
        }
    }

    #[test]
    fn a_reply_that_is_not_the_username_is_a_mismatch() {
        for reply in ["Zatest1\n", "zatest\n", "\n", "", "zatest1 extra\n"] {
            let (go, _) = confirm_with(ASK, &Change::Delete, reply);
            assert_eq!(go, Go::Mismatch, "{reply:?}");
        }
    }

    #[test]
    fn yes_skips_the_question_and_dry_run_always_stops() {
        let yes = ConfirmArgs {
            yes: true,
            dry_run: false,
        };
        let (go, output) = confirm_with(yes, &Change::Delete, "");
        assert_eq!(go, Go::Ahead);
        assert!(output.is_empty(), "{output}");

        for yes in [false, true] {
            let dry = ConfirmArgs { yes, dry_run: true };
            let (go, output) = confirm_with(dry, &Change::SignOutAll, "zatest1\n");
            assert_eq!(go, Go::DryRun);
            assert!(
                output.starts_with("dry run: would sign zatest1 out everywhere (")
                    && output.contains("nothing changed"),
                "{output}"
            );
        }
    }

    #[test]
    fn an_error_prints_as_one_line_with_its_causes() {
        let missing: anyhow::Error = FetchAccountError::NotFound("zatest1".parse().unwrap()).into();
        assert_eq!(error_line(&missing), "error: no account named zatest1");

        let wrapped = Err::<(), _>(missing)
            .context("renaming zatest1 to zatest2")
            .unwrap_err();
        let line = error_line(&wrapped);
        assert_eq!(
            line,
            "error: renaming zatest1 to zatest2: no account named zatest1"
        );
        assert!(!line.contains('\n'), "no backtrace: {line}");
    }

    #[test]
    fn the_summary_names_every_fact() {
        let at = Utc.with_ymd_and_hms(2026, 11, 12, 9, 30, 0).unwrap();
        let mut summary = AccountSummary {
            user: user(),
            lock: None,
            created_at: at,
            last_active_at: None,
            deck_count: 3,
            recent_audit: vec![AuditEntry {
                action: "username_changed".to_owned(),
                occurred_at: at,
            }],
        };
        let text = summary_lines(&summary).join("\n");
        for part in [
            "username     zatest1",
            "email        dummy@test.local",
            "verified     no",
            "locked       no",
            "last active  never",
            "decks        3",
            "username_changed",
        ] {
            assert!(text.contains(part), "{part} in:\n{text}");
        }
        summary.lock = Some(AccountLock {
            locked_at: at,
            reason: Some("spam".to_owned()),
        });
        let text = summary_lines(&summary).join("\n");
        assert!(
            text.contains("locked       yes, since 2026-11-12 09:30:00 UTC (spam)"),
            "{text}"
        );
    }

    #[test]
    fn only_the_commands_that_send_mail_ask_for_the_resend_settings() {
        let id = "00000000-0000-0000-0000-000000000000";
        for (args, mail) in [
            (&["show", "zatest1"][..], AdminMail::Silent),
            (
                &["rename", "zatest1", "zatest2", "--no-notice"],
                AdminMail::Silent,
            ),
            (&["rename", "zatest1", "zatest2"], AdminMail::Sends),
            (&["lock", "zatest1"], AdminMail::Silent),
            (&["unlock", id], AdminMail::Silent),
            (&["sign-out-all", "zatest1"], AdminMail::Silent),
            (&["resend-verification", "zatest1"], AdminMail::Sends),
            (&["delete", "zatest1"], AdminMail::Silent),
            (
                &["change-email", "zatest1", "new@test.local"],
                AdminMail::Sends,
            ),
            (&["removed-printings"], AdminMail::Silent),
            (
                &["access", "grant", "zatest1", "workshop"],
                AdminMail::Silent,
            ),
            (
                &["access", "revoke", "zatest1", "workshop"],
                AdminMail::Silent,
            ),
            (&["access", "list"], AdminMail::Silent),
            (
                &[
                    "feedback-ask",
                    "--campaign",
                    "feedback-1",
                    "--min-swipes",
                    "1000",
                ],
                AdminMail::Silent,
            ),
            (
                &[
                    "feedback-ask",
                    "--campaign",
                    "feedback-1",
                    "--min-swipes",
                    "1000",
                    "--confirm",
                ],
                AdminMail::Sends,
            ),
        ] {
            assert_eq!(command(args).unwrap().mail(), mail, "{args:?}");
        }
    }

    fn access_command(args: &[&str]) -> AccessCommand {
        let Command::Access(access) = command(args).unwrap() else {
            panic!("not an access command: {args:?}");
        };
        access
    }

    #[test]
    fn access_grant_reads_its_account_feature_and_terms() {
        let AccessCommand::Grant(plain) =
            access_command(&["access", "grant", "zatest1", "workshop"])
        else {
            panic!("a grant");
        };
        assert!(matches!(plain.account, AccountRef::Username(_)));
        assert_eq!(plain.feature, Feature::Tune);
        assert_eq!((plain.daily, plain.expires, plain.note), (None, None, None));

        let AccessCommand::Grant(full) = access_command(&[
            "access",
            "grant",
            "dummy@test.local",
            "workshop",
            "--daily",
            "20",
            "--expires",
            "2027-01-31",
            "--note",
            "beta tester",
        ]) else {
            panic!("a grant");
        };
        assert!(matches!(full.account, AccountRef::Email(_)));
        assert_eq!(full.daily.map(NonZeroU32::get), Some(20));
        assert_eq!(full.expires, NaiveDate::from_ymd_opt(2027, 1, 31));
        assert_eq!(full.note.as_deref(), Some("beta tester"));
    }

    #[test]
    fn access_refuses_an_unknown_feature_a_zero_daily_and_a_bad_date() {
        let err = command(&["access", "grant", "zatest1", "cuts"]).unwrap_err();
        assert_eq!(err.kind(), ErrorKind::ValueValidation, "{err}");
        assert!(
            err.to_string()
                .contains("no feature named cuts (expected workshop)"),
            "{err}"
        );
        for args in [
            &["access", "revoke", "zatest1", "Workshop"][..],
            &["access", "list", "--feature", "adds"],
            &["access", "grant", "zatest1", "workshop", "--daily", "0"],
            &[
                "access",
                "grant",
                "zatest1",
                "workshop",
                "--daily",
                "unlimited",
            ],
            &[
                "access",
                "grant",
                "zatest1",
                "workshop",
                "--expires",
                "tomorrow",
            ],
            &[
                "access",
                "grant",
                "zatest1",
                "workshop",
                "--expires",
                "2027-02-30",
            ],
        ] {
            let err = command(args).unwrap_err();
            assert_eq!(err.kind(), ErrorKind::ValueValidation, "{args:?}: {err}");
        }
        for args in [
            &["access", "grant", "zatest1"][..],
            &["access", "revoke", "zatest1"],
            &["access", "grant"],
        ] {
            let err = command(args).unwrap_err();
            assert_eq!(
                err.kind(),
                ErrorKind::MissingRequiredArgument,
                "{args:?}: {err}"
            );
        }
    }

    #[test]
    fn access_revoke_confirms_and_access_list_filters() {
        let AccessCommand::Revoke(revoke) =
            access_command(&["access", "revoke", "zatest1", "workshop", "--yes"])
        else {
            panic!("a revoke");
        };
        assert_eq!(revoke.feature, Feature::Tune);
        assert!(revoke.confirm.yes && !revoke.confirm.dry_run);
        let (go, output) = confirm_with(
            ConfirmArgs {
                yes: false,
                dry_run: true,
            },
            &Change::Revoke(Feature::Tune),
            "",
        );
        assert_eq!(go, Go::DryRun);
        assert!(
            output.starts_with("dry run: would take workshop from zatest1 ("),
            "{output}"
        );

        let AccessCommand::List(all) = access_command(&["access", "list"]) else {
            panic!("a list");
        };
        assert!(all.feature.is_none() && all.user.is_none());
        let AccessCommand::List(some) = access_command(&[
            "access",
            "list",
            "--feature",
            "workshop",
            "--user",
            "zatest1",
        ]) else {
            panic!("a list");
        };
        assert_eq!(some.feature, Some(Feature::Tune));
        assert!(matches!(some.user, Some(AccountRef::Username(_))));
    }

    #[test]
    fn a_grant_expires_at_the_end_of_its_last_utc_day_and_a_past_day_is_refused() {
        let now = Utc.with_ymd_and_hms(2026, 12, 29, 18, 0, 0).unwrap();
        let day = |d| NaiveDate::from_ymd_opt(2026, 12, d).unwrap();
        assert_eq!(
            expires_at(day(29), now).unwrap(),
            Utc.with_ymd_and_hms(2026, 12, 30, 0, 0, 0).unwrap(),
            "today is good until midnight UTC"
        );
        let err = expires_at(day(28), now).unwrap_err().to_string();
        assert_eq!(
            err,
            "--expires 2026-12-28 has already passed; nothing changed"
        );
    }

    #[test]
    fn a_grants_line_names_its_account_terms_and_standing() {
        let at = Utc.with_ymd_and_hms(2026, 12, 29, 9, 30, 0).unwrap();
        let mut held = HeldGrant {
            username: Username::new("zatest1").unwrap(),
            grant: Grant {
                id: uuid::Uuid::nil(),
                user_id: uuid::Uuid::nil(),
                feature: Some(Feature::Tune),
                feature_name: "tune".to_owned(),
                source: Some(Source::Admin),
                granted_at: at,
                expires_at: None,
                revoked_at: None,
                daily_runs: None,
                note: None,
                external_ref: None,
            },
        };
        assert_eq!(
            grant_line(&held, at),
            "zatest1  workshop  live  the free runs a day, no end  by admin  granted 2026-12-29 09:30:00 UTC"
        );
        held.grant.daily_runs = NonZeroU32::new(20);
        held.grant.expires_at = Some(Utc.with_ymd_and_hms(2027, 2, 1, 0, 0, 0).unwrap());
        held.grant.note = Some("beta tester".to_owned());
        assert_eq!(
            grant_line(&held, at),
            "zatest1  workshop  live  20 runs a day, until 2027-02-01 00:00:00 UTC  by admin  granted 2026-12-29 09:30:00 UTC  (beta tester)"
        );
        held.grant.revoked_at = Some(at);
        assert!(
            grant_line(&held, at).contains("  revoked  20 runs a day")
                && grant_line(&held, at).contains("  revoked 2026-12-29 09:30:00 UTC  (beta"),
            "{}",
            grant_line(&held, at)
        );
    }

    #[test]
    fn feedback_ask_reads_its_campaign_threshold_and_confirm() {
        let Command::FeedbackAsk(ask) = command(&[
            "feedback-ask",
            "--campaign",
            "feedback-2026-12",
            "--min-swipes",
            "1000",
        ])
        .unwrap() else {
            panic!("a feedback-ask");
        };
        assert_eq!(ask.campaign.as_ref(), "feedback-2026-12");
        assert_eq!(ask.min_swipes, 1000);
        assert!(!ask.confirm, "a dry run unless --confirm");

        for args in [
            &["feedback-ask", "--min-swipes", "1000"][..],
            &["feedback-ask", "--campaign", "x"][..],
        ] {
            let err = command(args).unwrap_err();
            assert_eq!(err.kind(), ErrorKind::MissingRequiredArgument, "{args:?}");
        }
        for args in [
            &[
                "feedback-ask",
                "--campaign",
                "Bad Name",
                "--min-swipes",
                "1",
            ][..],
            &["feedback-ask", "--campaign", "x", "--min-swipes", "-1"][..],
        ] {
            assert!(command(args).is_err(), "{args:?}");
        }
    }

    #[test]
    fn verify_again_reads_its_campaign_and_instant_and_sends_only_with_confirm() {
        let args = [
            "verify-again",
            "--campaign",
            "verify-2026-12",
            "--since",
            "2026-12-18T21:40:00-08:00",
            "--until",
            "2026-12-26T12:00:00-08:00",
        ];
        let listing = command(&args).unwrap();
        assert_eq!(listing.mail(), AdminMail::Silent, "a list can't send");
        let Command::VerifyAgain(verify) = listing else {
            panic!("a verify-again");
        };
        assert_eq!(verify.campaign.as_ref(), "verify-2026-12");
        assert_eq!(verify.since.to_rfc3339(), "2026-12-19T05:40:00+00:00");
        assert!(!verify.confirm, "a dry run unless --confirm");

        let sending = command(&[&args[..], &["--confirm"]].concat()).unwrap();
        assert_eq!(sending.mail(), AdminMail::Sends);

        for bad in ["2026-12-18T21:40:00", "yesterday"] {
            assert!(
                command(&[
                    "verify-again",
                    "--campaign",
                    "x",
                    "--since",
                    bad,
                    "--until",
                    "2026-12-26T12:00:00-08:00"
                ])
                .is_err(),
                "{bad}: an instant names its offset"
            );
        }
    }
}
