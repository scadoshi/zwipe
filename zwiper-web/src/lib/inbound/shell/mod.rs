//! The frame around every screen: the top nav, with the screens on authed
//! routes and `Log in` and `Create account` on public ones, the app's menu
//! footer below the breakpoint, and the screen header.

mod deck_opener;
mod footer_lift;
mod frame;
mod menu_footer;
mod menu_theme;
pub mod nav;
mod top_nav;

pub use deck_opener::DeckOpener;
pub use footer_lift::use_footer_lift;
pub(crate) use frame::WebFooter;
pub use frame::{AuthFrame, OpenFrame, PublicFrame, ScreenFrame};
pub use nav::MenuOpen;
pub use top_nav::{Shell, use_overlay_nav};
