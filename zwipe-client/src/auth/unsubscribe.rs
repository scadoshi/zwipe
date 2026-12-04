//! Stop the occasional emails Scotty sends, from the link in one of them.

use zwipe_core::http::endpoints::auth::Unsubscribe;

use crate::{ClientError, ZwipeClient};

impl ZwipeClient {
    /// Stops the occasional emails Scotty sends for the account the unsubscribe link names, with
    /// the link's `u` and `t` as it carried them.
    ///
    /// Unauthenticated: the link is the proof. A link that does not verify answers 422.
    ///
    /// # Errors
    ///
    /// Returns a [`ClientError`] when the request fails to complete, the server answers with an
    /// error status, or the reply doesn't decode.
    pub async fn unsubscribe(&self, u: String, t: String) -> Result<(), ClientError> {
        self.call(Unsubscribe { u, t }, None).await
    }
}
