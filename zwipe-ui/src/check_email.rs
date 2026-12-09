//! Check your email: what Create account and Forgot password show in their form's place once the
//! server took the request, a line naming the address the link went to, masked, and Back to log
//! in.

/// The title over the confirmation.
pub const TITLE: &str = "Check your email";

/// The way back from the confirmation, which goes to Login in its screen's place.
pub const BACK: &str = "Back to log in";

/// The confirmation's line: `lead`, then the masked `address` set apart, then `tail`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SentLine {
    /// The words before the address.
    pub lead: &'static str,
    /// The address, masked by [`masked`].
    pub address: String,
    /// The words after the address.
    pub tail: &'static str,
}

impl SentLine {
    /// After Create account: the verification link went to `email`.
    #[must_use]
    pub fn verify(email: &str) -> Self {
        Self {
            lead: "We sent a link to ",
            address: masked(email),
            tail: " to verify your email.",
        }
    }

    /// After Forgot password. It never says whether `email` has an account, as the server's
    /// answer doesn't.
    #[must_use]
    pub fn reset(email: &str) -> Self {
        Self {
            lead: "If ",
            address: masked(email),
            tail: " has an account, we sent it a reset link.",
        }
    }
}

/// `email` with its name cut to the first letter: `a***@example.com`. Without an `@` it is
/// `***` alone.
#[must_use]
pub fn masked(email: &str) -> String {
    let email = email.trim();
    match email.split_once('@') {
        Some((name, domain)) => {
            let first: String = name.chars().take(1).collect();
            format!("{first}***@{domain}")
        }
        None => "***".to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_keeps_its_first_letter_and_its_domain() {
        assert_eq!(masked(" alice@example.com "), "a***@example.com");
        assert_eq!(masked("@example.com"), "***@example.com");
        assert_eq!(masked("Élodie@x.fr"), "É***@x.fr");
        assert_eq!(masked("nobody"), "***");
    }

    #[test]
    fn a_reset_line_never_says_whether_the_address_has_an_account() {
        let line = SentLine::reset("a@b.co");
        assert_eq!(line.address, "a***@b.co");
        assert!(line.tail.starts_with(" has an account"), "{line:?}");
        assert!(line.lead.starts_with("If"), "{line:?}");
    }
}
