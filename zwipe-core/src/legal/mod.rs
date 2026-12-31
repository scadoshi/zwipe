//! Shared legal copy.
//!
//! The privacy policy body lives here as a single HTML `const` so the mobile app
//! (`zwiper`) and the website (`zite`) render identical text from one source and
//! can never drift apart. It is pure data, a `&'static str`, so it adds no
//! dependencies and respects this crate's purity rules. Both apps render it with
//! `div { dangerous_inner_html: PRIVACY_POLICY_HTML }`; this is safe because the
//! copy is our own static text, never user input.
//!
//! The support `mailto:` contact line is intentionally NOT included here: a raw
//! `mailto:` anchor silently fails inside the mobile webview, so each app renders
//! its own contact line. Inline `https://` links work in both apps for free.

/// A link that leaves the site, as an HTML literal: it opens in a new tab and ends in the arrow
/// the apps draw after every such link (orangui's `ExternalArrow`, the path `M7 17L17 7M8 7h9v9`).
macro_rules! out_link {
    ($href:literal, $words:literal) => {
        concat!(
            r#"<a href=""#,
            $href,
            r#"" target="_blank" rel="noopener noreferrer">"#,
            $words,
            r#"<svg class="external-arrow" viewBox="0 0 24 24" xmlns="http://www.w3.org/2000/svg" aria-hidden="true"><path d="M7 17L17 7M8 7h9v9"></path></svg></a>"#,
        )
    };
}

/// The card data credit, as an HTML fragment: Scryfall supplies the card data
/// and images. Shown on the app's About screen and in zite's footer.
pub const SCRYFALL_CREDIT_HTML: &str = concat!(
    "Card data and images from ",
    out_link!("https://scryfall.com", "Scryfall"),
    "."
);

/// The Fan Content notice Wizards' policy asks for, as an HTML fragment,
/// shown on the app's About screen and in zite's footer.
pub const FAN_CONTENT_HTML: &str = concat!(
    "Zwipe is unofficial Fan Content permitted under the ",
    out_link!(
        "https://company.wizards.com/en/legal/fancontentpolicy",
        "Fan Content Policy"
    ),
    r#". Not approved/endorsed by Wizards. Portions of the materials used are property of Wizards of the Coast. ©Wizards of the Coast LLC."#
);

/// When the privacy policy was last revised, shown as a chip in each app's
/// first panel.
pub const PRIVACY_LAST_UPDATED: &str = "December 2026";

/// The policy's opening paragraph. Each app renders it under its own
/// "Privacy policy" heading, beside the [`PRIVACY_LAST_UPDATED`] chip.
pub const PRIVACY_INTRO_HTML: &str = concat!(
    "<p>Zwipe is a ",
    out_link!("https://magic.wizards.com/en", "Magic: The Gathering"),
    r#" deck builder for mobile and the web. This policy describes what data we collect, how we use it, and your rights.</p>"#
);

/// The privacy policy body as an HTML fragment: headings, paragraphs, lists, and
/// inline `https://` links. Rendered via `dangerous_inner_html` in both apps. The
/// contact line (support `mailto:`) is rendered per-app and is not part of this.
pub const PRIVACY_POLICY_HTML: &str = concat!(
    r#"<h2>Data we collect</h2>
<ul>
<li><strong>Account data</strong>: email address, username, and a hashed password (never stored in plaintext). When you change your email, the new address is kept as pending until you confirm it from that address, for up to 24 hours.</li>
<li><strong>Deck data</strong>: the decks and card selections you create within the app, including cards you skip or remove per deck so they stop being suggested for that deck (you can clear this anytime with Clear skips in the deck's ··· menu).</li>
<li><strong>Session data</strong>: authentication tokens stored securely on your device.</li>
<li><strong>Usage activity</strong>: how you interact with the app, including swiping, searches, and card decisions (adds, skips, maybes, removals). This is kept both in aggregate and per account, so the app can improve overall and personalize your experience.</li>
<li><strong>Diagnostics</strong>: anonymous error and crash reports, covering what went wrong, which screen it happened on, the app version, and the platform. These are not linked to your account.</li>
<li><strong>Workshop data</strong>: each time you run Workshop, the answer the AI gave for that deck, what you did with each suggestion (cut, kept, undid, or opened to read more), and how many runs you have used that day. Ratings and notes you send about a suggestion are stored with the run.</li>
</ul>
<p>We do not collect location data or device identifiers, or any data beyond what is required to operate and improve the app. Your device's time zone is sent to group your activity into your own days, and is not kept.</p>

<h2>How we use your data</h2>
<ul>
<li>To authenticate your account and maintain sessions.</li>
<li>To store and sync your decks across devices.</li>
<li>To send transactional emails: email verification, password reset, confirming an email change, and notices about changes to your account.</li>
<li>To send occasional product and feedback emails, a few a year at most. Each one has a link that stops them, and stopping them leaves the account emails above unchanged.</li>
<li>To remember which cards you've skipped or removed for a deck so we stop suggesting them there.</li>
<li>To analyze swiping and usage patterns, in aggregate and per account, so we can improve the app and personalize card suggestions.</li>
<li>To find and fix bugs, using anonymous error and crash reports.</li>
<li>To run Workshop when you ask for it, limit how many runs each account gets per day, and show a saved answer again when the deck has not changed.</li>
<li>To see which Workshop suggestions people accept, so we can improve them.</li>
</ul>
<p>We do not sell, share, or use your data for advertising.</p>

<h2>Workshop and AI</h2>
<p>Workshop uses an AI model to suggest changes to a deck. It runs only when you press a Workshop button. Nothing is sent to an AI model at any other time.</p>
<p>AI suggestions can be wrong. Check a suggestion against the card before you act on it.</p>
<p>Workshop is in beta. It is free with a limit on runs per day, and that limit can change.</p>

<h2>Third-party services</h2>
<ul>
<li><strong>"#,
    out_link!("https://scryfall.com", "Scryfall"),
    r#"</strong>: card data (names, images, oracle text) is sourced from the Scryfall API and stored on our servers. Your account data is never shared with Scryfall.</li>
<li><strong>"#,
    out_link!("https://resend.com", "Resend"),
    r#"</strong>: email delivery, for the account emails and the occasional product and feedback emails listed above. Your email address is passed to Resend only to deliver these messages.</li>
<li><strong>"#,
    out_link!("https://archidekt.com", "Archidekt"),
    r#"</strong>: when you import a deck from Archidekt, we request that deck's public card data from the Archidekt API. This only happens when you use the import feature, and no account data is shared with Archidekt.</li>
<li><strong>"#,
    "AI model providers",
    r#"</strong>: Workshop is in beta and uses an AI model from an outside provider. We switch among the main providers, such as Anthropic, Google, OpenAI, xAI and OpenCode, to find the best suggestions. When you run Workshop on a deck, we send that deck to the provider in use: its name, format, tags, commander and cards, and the deck's stats. Your email, username and account are not sent. A deck's name and tags are text you typed and are sent as typed, so keep personal details out of them. This only happens when you use Workshop. To ask which provider is in use right now, email support.</li>
<li><strong>"#,
    out_link!("https://www.cloudflare.com", "Cloudflare"),
    r#"</strong>: all traffic between the app and our server passes through Cloudflare's network, which forwards requests to our server.</li>
</ul>

<h2>Data retention</h2>
<p>Your data is retained as long as your account exists. You can delete your account at any time from within the app, which permanently removes all associated data. Workshop answers and your choices on them are kept with your account. Deleting a deck does not remove the record of Workshop runs made on it. Deleting your account does. Anonymous diagnostic reports are deleted automatically after 90 days. If you want a copy of your data, or can't reach the app to delete your account, contact support and we will do it for you.</p>

<h2>Where your data lives</h2>
<p>Zwipe's server and database run on a virtual server rented from Hetzner in Hillsboro, Oregon, in the United States.</p>

<h2>Security</h2>
<p>Passwords are hashed with argon2. Refresh tokens are SHA-256 hashed before storage. All traffic is encrypted in transit via HTTPS. We do not have access to your plaintext password.</p>

<h2>Children</h2>
<p>Zwipe is not directed at children under 13. We do not knowingly collect data from children under 13.</p>"#
);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_link_leaves_in_a_new_tab_with_the_arrow() {
        for html in [
            SCRYFALL_CREDIT_HTML,
            FAN_CONTENT_HTML,
            PRIVACY_INTRO_HTML,
            PRIVACY_POLICY_HTML,
        ] {
            let links = html.matches("<a ").count();
            assert!(links > 0, "{html}");
            assert_eq!(html.matches(r#"target="_blank""#).count(), links, "{html}");
            assert_eq!(
                html.matches(r#"class="external-arrow""#).count(),
                links,
                "{html}"
            );
        }
    }

    #[test]
    fn the_privacy_policy_leaves_the_fan_content_notice_to_about() {
        assert!(!PRIVACY_POLICY_HTML.contains("Fan Content"));
        assert!(FAN_CONTENT_HTML.contains("Fan Content Policy"));
    }
}
