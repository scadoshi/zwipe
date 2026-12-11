//! Fetch what Home shows that no other reply carries.

use zwipe_core::domain::auth::models::session::Session;
use zwipe_core::http::contracts::suggestions::HttpHome;
use zwipe_core::http::endpoints::suggestions::GetHome;

use crate::{ClientError, ZwipeClient};

impl ZwipeClient {
    /// Reads this and last week's swipe outcomes per day, the card in the
    /// most of the user's decks and the card they added last.
    ///
    /// # Errors
    ///
    /// Returns a [`ClientError`] when the request fails to complete, the server answers with an
    /// error status (an older server has no such route and answers 404), or the reply doesn't
    /// decode.
    pub async fn home(&self, session: &Session) -> Result<HttpHome, ClientError> {
        self.call(GetHome, Some(session)).await
    }
}
