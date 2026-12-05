//! Fetch the set catalog.

use zwipe_core::domain::card::set_catalog::CatalogSet;
use zwipe_core::http::endpoints::card::GetSetCatalog;

use crate::{ClientError, ZwipeClient};

impl ZwipeClient {
    /// Fetches the set catalog: every set a card search can show, newest first, with sets still in
    /// previews leading. Open to signed-out callers.
    ///
    /// # Errors
    ///
    /// Returns a [`ClientError`] when the request fails to complete, the server answers with an
    /// error status, or the reply doesn't decode.
    pub async fn fetch_set_catalog(&self) -> Result<Vec<CatalogSet>, ClientError> {
        self.call(GetSetCatalog, None).await
    }
}
