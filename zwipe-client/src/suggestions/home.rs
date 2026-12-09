//! Fetch everything personal Home draws in one call.

use zwipe_core::domain::auth::models::session::Session;
use zwipe_core::http::contracts::suggestions::HttpHome;
use zwipe_core::http::endpoints::suggestions::GetHome;

use crate::{ClientError, ZwipeClient};

impl ZwipeClient {
    /// Reads the user's lifetime counters, play style, this week's swipes and
    /// the hand's cards.
    ///
    /// # Errors
    ///
    /// Returns a [`ClientError`] when the request fails to complete, the server answers with an
    /// error status, or the reply doesn't decode.
    pub async fn fetch_home(&self, session: &Session) -> Result<HttpHome, ClientError> {
        self.call(GetHome, Some(session)).await
    }
}
