//! A shared deck lives on the web app: zwipe.net's owner and slug link answers with a permanent
//! redirect there (`functions/[owner]/deck/[slug]/[token].js`), so a pasted zwipe.net link keeps
//! opening. The bare token form has no page.

use std::path::Path;

#[test]
fn the_bare_token_link_has_no_function() {
    let bare = Path::new(env!("CARGO_MANIFEST_DIR")).join("functions/deck");
    assert!(!bare.exists(), "{} is gone", bare.display());
}
