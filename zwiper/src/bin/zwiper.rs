//! The zwiper app: logging, crash capture, then the Dioxus launch.

use components::hint::HintHost;
use components::{DialogHostView, ThemeConfig, ToastStack, use_dialog_host};
use dioxus::prelude::*;
#[cfg(not(target_arch = "wasm32"))]
use tracing_subscriber::EnvFilter;
use zwipe_core::domain::auth::models::session::Session;
use zwipe_core::domain::logo;
use zwipe_core::domain::user::settings::PipStyle;
use zwiper::config::Config;
use zwiper::inbound::components::auth::session_upkeep;
use zwiper::inbound::components::navigation::deck_opener::DeckOpener;
use zwiper::inbound::components::navigation::leave_guard::GuardedHistory;
use zwiper::inbound::components::navigation::menu::MenuOpen;
use zwiper::inbound::components::navigation::menu_theme::{MenuThemeSheet, ThemeSheetOpen};
use zwiper::inbound::components::update_required::UpdateRequired;
use zwiper::inbound::router::Router;

const FAVICON: Asset = asset!("/assets/favicon/favicon.ico");
const MAIN_CSS: Asset = asset!("/assets/main.css");

// Self-hosted JetBrains Mono. Registered via asset!() (not a CSS url(), which
// manganis does not bundle) so the woff2 files ship in the app bundle. The full
// font includes U+2580–U+259F block elements at the monospace advance width,
// fontsource's subsets drop them, so the ASCII logo's block glyphs otherwise
// fall back to a misaligned symbol font on Android WebView.
const FONT_JBM_400: Asset = asset!("/assets/fonts/jetbrains-mono-400.woff2");
const FONT_JBM_500: Asset = asset!("/assets/fonts/jetbrains-mono-500.woff2");
const FONT_JBM_700: Asset = asset!("/assets/fonts/jetbrains-mono-700.woff2");

fn main() -> anyhow::Result<()> {
    logo::Zwiper::print();
    let config = Config::from_env()?;
    // The web build logs to the browser's console: tracing_subscriber's formatter stamps each
    // line from std's clock, which panics on wasm32 before anything draws.
    #[cfg(not(target_arch = "wasm32"))]
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::new(&config.rust_log))
        .init();
    #[cfg(target_arch = "wasm32")]
    let _ = dioxus::logger::init(tracing::Level::INFO);
    tracing::info!("zwiper v{} starting", env!("CARGO_PKG_VERSION"));
    // Crash capture: a panic writes its report to disk; the next launch posts
    // it (session_upkeep) and clears the file on a 2xx. Native-only.
    #[cfg(not(target_arch = "wasm32"))]
    zwiper::outbound::crash_store::install_panic_hook();
    launch_app(config);
    Ok(())
}

// Native shells (iOS/Android/desktop) render into a WebView that paints dark
// and keeps #main hidden until the styles are in (App mounts BootReveal last
// among its head elements); web has no such config, so it falls back to the
// plain launch. dioxus::mobile and dioxus::desktop are both re-exports of the same
// dioxus-desktop crate, feature-gated by which platform this build targets.
// Either way the config rides in as root context for `spawn_upkeeper`.
#[cfg(any(feature = "desktop", feature = "mobile"))]
fn launch_app(config: Config) {
    dioxus::LaunchBuilder::new()
        .with_context(config)
        .with_cfg(webview_config())
        .launch(App);
}

/// The webview's launch config: dark before any HTML paints, `#main` hidden
/// until the styles are in. A rebuilt window takes the same.
#[cfg(feature = "desktop")]
fn webview_config() -> dioxus::desktop::Config {
    dioxus::desktop::Config::new()
        .with_background_color(components::BOOT_BG)
        .with_custom_head(components::BOOT_HEAD.to_string())
}

/// The webview's launch config: dark before any HTML paints, `#main` hidden
/// until the styles are in. A rebuilt window takes the same.
#[cfg(all(feature = "mobile", not(feature = "desktop")))]
fn webview_config() -> dioxus::mobile::Config {
    dioxus::mobile::Config::new()
        .with_background_color(components::BOOT_BG)
        .with_custom_head(components::BOOT_HEAD.to_string())
}

/// Rebuilds the app in a new window when iOS killed its page, then closes the
/// dead one. orangui calls it on the main thread outside the app's runtime,
/// so it takes the window and the config now. The event loop opens the new
/// window before it closes this one, so the app never runs out of windows.
#[cfg(any(feature = "desktop", feature = "mobile"))]
fn use_rebuild() -> impl Fn() + 'static {
    #[cfg(feature = "desktop")]
    use dioxus::desktop::window;
    #[cfg(all(feature = "mobile", not(feature = "desktop")))]
    use dioxus::mobile::window;

    let config: Config = use_context();
    let dead = window();
    move || {
        tracing::warn!("the page was killed; rebuilding the app in a new window");
        let dom = VirtualDom::new(App).with_root_context(config.clone());
        let _ = dead.new_window(dom, webview_config());
        dead.close();
    }
}

/// No windows to rebuild in a browser.
#[cfg(not(any(feature = "desktop", feature = "mobile")))]
fn use_rebuild() -> impl Fn() + 'static {
    || {}
}

#[cfg(not(any(feature = "desktop", feature = "mobile")))]
fn launch_app(config: Config) {
    dioxus::LaunchBuilder::new()
        .with_context(config)
        .launch(App);
}

#[component]
fn ThemeWrapper(children: Element) -> Element {
    // Whatever sets the theme (the Themes sheet, the dark-mode toggle, a
    // session's settings), the shell wipes over to it.
    let follow = components::use_theme_follow(use_context::<Signal<ThemeConfig>>(), ".app-shell");
    // The Themes sheet reads it to leave inside the wipe that restores a
    // discarded pick.
    use_context_provider(|| follow);
    let class = follow.shown.read().css_class();
    // The page under the shell carries the theme class too, so the strip the
    // WebView shows past the shell (a rubber band, the gap over the keyboard)
    // is the theme's page color and not the launch color.
    let shown = follow.shown;
    use_effect(move || {
        let class = shown.read().css_class();
        document::eval(&format!("document.documentElement.className = {class:?};"));
    });
    let pips = components::pip_style_class(use_context::<Signal<PipStyle>>()());
    let session = try_use_context::<Signal<Option<Session>>>();
    // The swipe style the card motion follows, from the session; signed out, the default.
    let swipe_style = use_memo(move || {
        session
            .and_then(|s| s.read().as_ref().map(|s| s.settings.swipe_style))
            .unwrap_or_default()
    });
    use_context_provider(|| components::SwipeStyleSetting(swipe_style));
    let foil = components::foil_effect_class(
        session
            .and_then(|s| s.read().as_ref().map(|s| s.settings.foil_effect))
            .unwrap_or_default(),
    );
    rsx! {
        // No cover over the first screen: it builds as its parts arrive.
        div { class: "app-shell {class} {pips} {foil}", {children} }
    }
}

#[component]
fn App() -> Element {
    // Not in main(): UIApplication does not exist until the app has launched,
    // so calling this earlier would silently do nothing.
    use_hook(zwiper::outbound::shake_to_edit::disable);
    // Unclaimed link clicks open in the in-app browser, not Safari.
    components::use_in_app_links();
    // A card drawn without its image shrinks its text to fit its box.
    components::use_card_proxy_fit();

    // The router's history, with the guard that asks before a screen with
    // unsaved changes is left, and over it the note of whether a move
    // returned to a screen, which kept screens restore on.
    use_hook(GuardedHistory::provide);
    use_hook(components::KeptHistory::provide);

    // A page iOS killed comes back in a rebuilt window.
    components::use_page_kill_recovery(
        "Zwipe",
        zwiper::inbound::components::navigation::back_handler::webview,
        use_rebuild(),
    );
    // Before the upkeep, which reacts to each return to the foreground.
    zwiper::inbound::components::lifecycle::use_lifecycle_root();
    let upgrade_required = session_upkeep::spawn_upkeeper();
    let dialogs = use_dialog_host();
    use_context_provider(|| dialogs);
    // The screen the toast stack is told about, moved as each route lands.
    let screen = use_signal(String::new);
    // The session's writes whose answer was lost, for every screen's run_write.
    use_context_provider(|| Signal::new(zwipe_ui::write_repeat::Unconfirmed::default()));
    // The main menu's open state, above the router so it carries across
    // screens.
    use_context_provider(|| MenuOpen(Signal::new(false)));
    // The menu's Themes sheet, raised from any screen's header and drawn
    // beside the router.
    use_context_provider(|| ThemeSheetOpen(Signal::new(false)));
    // The deck page's stat panels open the hints from their `?`.
    components::use_stat_hints();
    // Above the router too: the deck view's Back reads what Home or the deck
    // list recorded before it mounted.
    DeckOpener::use_provider();
    rsx! {
        document::Link { rel: "icon", href: FAVICON }
        document::Style {
            {format!(
                "@font-face{{font-family:'JetBrains Mono';font-style:normal;font-weight:400;font-display:swap;src:url({FONT_JBM_400}) format('woff2');}}\
                 @font-face{{font-family:'JetBrains Mono';font-style:normal;font-weight:500;font-display:swap;src:url({FONT_JBM_500}) format('woff2');}}\
                 @font-face{{font-family:'JetBrains Mono';font-style:normal;font-weight:700;font-display:swap;src:url({FONT_JBM_700}) format('woff2');}}"
            )}
        }
        document::Style { {components::THEMES_CSS} }
        document::Style { {components::COMPONENTS_CSS} }
        document::Style { {components::MAGIC_CSS} }
        document::Style { {components::APP_CSS} }
        document::Style { {components::SCREENS_CSS} }
        document::Style { {components::FILTER_CSS} }
        document::Link { rel: "stylesheet", href: MAIN_CSS }
        document::Style { {components::TOAST_CSS} }
        // Drives the edge fades on sideways scrollers where CSS scroll
        // timelines are missing (the dictionary's letter rail).
        document::Script { {components::SCROLL_FADE_JS} }
        // Slides each screen's header away as its content scrolls down and back as it scrolls up.
        document::Script { {components::HEADER_HIDE_JS} }
        document::Script { {components::KEYBOARD_INSET_JS} }
        document::Script { {components::KEYBOARD_JS} }
        document::Meta {
            name: "viewport",
            content: "width=device-width, initial-scale=1.0, maximum-scale=1.0, user-scalable=no, viewport-fit=cover"
        }
        // Last of the head elements: shows #main, which the launch config
        // hides, once every stylesheet above is in.
        components::BootReveal {}

        ThemeWrapper {
            // Min-version gate: a build below the server minimum gets the
            // blocking update screen instead of the app. No dismiss.
            if upgrade_required.required() {
                UpdateRequired {}
            } else {
                ToastStack {
                    default_duration: components::TOAST_NORMAL,
                    screen: Some(ReadSignal::from(screen)),
                    Router::<Router> { config: move |()| components::moving_screen(screen) }
                    // App-root receiver for on-demand "?" hints.
                    HintHost {}
                    // The menu's Themes sheet, outside every header.
                    MenuThemeSheet {}
                    // Every dialog draws here, beside the router, so its
                    // overlay escapes each screen's containing block.
                    DialogHostView {}
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The shell with the root's theme and pip contexts around a stand-in screen.
    fn shell() -> Element {
        use_context_provider(|| Signal::new(ThemeConfig::default()));
        use_context_provider(|| Signal::new(PipStyle::default()));
        rsx! {
            ThemeWrapper { p { "screen" } }
        }
    }

    #[test]
    fn the_app_root_mounts_no_splash_over_the_first_screen() {
        let mut dom = VirtualDom::new(shell);
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        assert!(html.contains("<p>screen</p>"), "{html}");
        assert!(!html.contains("splash"), "{html}");
    }
}
