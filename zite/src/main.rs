//! zite, the zwipe.net site: a Dioxus fullstack app that `dx build --ssg` prerenders to static
//! pages. The per-token pages (shared deck, verify, confirm email, reset) render in the browser.

use ::components::{
    BRAND_RESET_JS, COMPONENTS_CSS, Decode, FONTS_CSS, MAGIC_CSS, ModePair, NAV_GLIDE_JS, NavBar,
    NavCtaIcon, PaletteIcon, REVEAL_JS, Replay, SCROLL_FADE_JS, SITE_CSS, SheetFrame, SheetWide,
    THEMES_CSS, ThemeConfig, ThemeSheet, data_action, use_theme_ease,
};
use dioxus::prelude::*;

mod api;
mod catalog;
mod components;
mod pages;
mod route;
use route::Route;
// Base URLs + contact points live in zwipe-core's `site` module (shared with
// zwiper and zerver so they can't drift); re-exported so pages keep importing
// them from crate root. Debug builds resolve the URLs to the local dev servers.
pub use zwipe_core::domain::site::{API_BASE, APP_BASE, DISCORD_URL, SUPPORT_EMAIL, WEB_BASE};

use crate::components::{HeaderTitleStyle, NavCardSearch, use_demo_keep};

const STYLE: Asset = asset!("/assets/style.css");
const FAVICON: Asset = asset!("/assets/favicon.ico");
const FAVICON_16: Asset = asset!("/assets/favicon-16x16.png");
const FAVICON_32: Asset = asset!("/assets/favicon-32x32.png");
const APPLE_TOUCH_ICON: Asset = asset!("/assets/icon-180.png");
const MANIFEST: Asset = asset!("/assets/site.webmanifest");
const Z_LOGO: &str = zwipe_core::domain::logo::Z;

/// The complete `JetBrains Mono` faces components' `FONTS_CSS` names, bundled
/// without a hash suffix so its `/assets/` urls find them. They are the
/// app's files, byte for byte, so both sites draw every glyph the same.
const FONTS: [Asset; 3] = [
    asset!(
        "/assets/fonts/jetbrains-mono-400.woff2",
        AssetOptions::builder().with_hash_suffix(false)
    ),
    asset!(
        "/assets/fonts/jetbrains-mono-500.woff2",
        AssetOptions::builder().with_hash_suffix(false)
    ),
    asset!(
        "/assets/fonts/jetbrains-mono-700.woff2",
        AssetOptions::builder().with_hash_suffix(false)
    ),
];

/// A store the nav links as an icon pill.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Store {
    /// The link's accessible name and tooltip.
    label: &'static str,
    /// The store page the pill opens.
    href: &'static str,
    /// A filled 24-unit icon path, drawn in the pill's color.
    path: &'static str,
}

/// The nav's store links, left to right.
pub(crate) const STORES: [Store; 2] = [
    Store {
        label: "App Store",
        href: "https://apps.apple.com/us/app/zwipe-tcg/id6761341603",
        path: APPLE,
    },
    Store {
        label: "Play Store",
        href: "https://play.google.com/store/apps/details?id=com.scadoshi.zwipe",
        path: GOOGLE_PLAY,
    },
];

/// The Apple mark (Simple Icons).
const APPLE: &str = "M12.152 6.896c-.948 0-2.415-1.078-3.96-1.04-2.04.027-3.91 1.183-4.961 3.014-2.117 3.675-.546 9.103 1.519 12.09 1.013 1.454 2.208 3.09 3.792 3.039 1.52-.065 2.09-.987 3.935-.987 1.831 0 2.35.987 3.96.948 1.637-.026 2.676-1.48 3.676-2.948 1.156-1.688 1.636-3.325 1.662-3.415-.039-.013-3.182-1.221-3.22-4.857-.026-3.04 2.48-4.494 2.597-4.559-1.429-2.09-3.623-2.324-4.39-2.376-2-.156-3.675 1.09-4.61 1.09zM15.53 3.83c.843-1.012 1.4-2.427 1.245-3.83-1.207.052-2.662.805-3.532 1.818-.78.896-1.454 2.338-1.273 3.714 1.338.104 2.715-.688 3.559-1.701";

/// The Google Play mark (Simple Icons).
const GOOGLE_PLAY: &str = "M3.609 1.814L13.792 12 3.61 22.186a.996.996 0 0 1-.61-.92V2.734a1 1 0 0 1 .609-.92zm10.89 10.893l2.302 2.302-10.937 6.333 8.635-8.635zm3.199-3.198l2.807 1.626a1 1 0 0 1 0 1.73l-2.808 1.626L15.206 12l2.492-2.491zM5.864 2.658L16.8 8.99l-2.302 2.302-8.634-8.634z";

#[cfg_attr(
    not(all(feature = "server", not(debug_assertions))),
    expect(
        clippy::unnecessary_wraps,
        reason = "only the release server build can fail, when it looks for its prerender folder"
    )
)]
fn main() -> std::io::Result<()> {
    // Native only: under `dx serve` this is the server binary and the logo
    // lands in the terminal, like zwiper's does. The wasm client's stdout
    // goes nowhere, so it does not carry the art.
    #[cfg(not(target_arch = "wasm32"))]
    zwipe_core::domain::logo::Zite::print();

    dioxus::LaunchBuilder::new()
        .with_cfg(server_only! {
            {
                let config = dioxus::server::ServeConfig::builder();
                // The incremental cache exists for `dx build --ssg` (release):
                // it snapshots each prerendered route to public/<route>/. Under
                // `dx serve` it instead caches dynamic routes to disk on first
                // hit and 404s cache misses (with a broken trailing-slash
                // redirect on hits), so debug builds skip it and SSR every
                // request fresh.
                #[cfg(not(debug_assertions))]
                let config = config.incremental(
                    dioxus::server::IncrementalRendererConfig::new()
                        .static_dir(prerender_dir()?)
                        .clear_cache(false)
                );
                config.enable_out_of_order_streaming()
            }
        })
        .launch(App);
    Ok(())
}

/// Where `dx build --ssg` writes the prerendered pages: `public/` beside the
/// server binary.
///
/// # Errors
///
/// Fails when the binary's own path can't be read or has no parent directory.
#[cfg(all(feature = "server", not(debug_assertions)))]
fn prerender_dir() -> std::io::Result<std::path::PathBuf> {
    let exe = std::env::current_exe()?;
    let dir = exe
        .parent()
        .ok_or_else(|| std::io::Error::other("the server binary's path has no parent directory"))?;
    Ok(dir.join("public"))
}

/// Whether the app has hydrated: false through the server's render and the browser's first, which
/// must draw the same page, then true for the rest of the visit.
#[derive(Clone, Copy)]
pub(crate) struct Hydrated(pub(crate) Signal<bool>);

/// What Escape does once no sheet is left to close: a set's swipe mode sets its Back here, as the
/// web app's does, and every other page leaves it empty.
#[derive(Clone, Copy)]
pub(crate) struct EscBack(pub(crate) Signal<Option<Callback<()>>>);

/// The path the not-found page is prerendered at; the build moves its page to the top-level
/// `404.html`, which Cloudflare Pages serves with a 404 for a path it has no file for.
#[cfg(any(feature = "server", test))]
const NOT_FOUND_PATH: &str = "/404/";

/// The path the set page's shell is prerendered at. `functions/sets/[code].js` serves it for every
/// `/sets/<code>`, naming the set's code in a shared link's preview; keep the two in step.
#[cfg(any(feature = "server", test))]
const SET_SHELL_PATH: &str = "/sets/_shell/";

/// The paths the per-token pages' shells are prerendered at, a stand-in for each token. The
/// Functions beside each page (`functions/verify/[token].js` and its neighbors) serve them for
/// every link; keep the two in step. Each page's first render draws nothing of its token, so the
/// browser hydrates any link onto its page's shell.
#[cfg(any(feature = "server", test))]
const TOKEN_SHELL_PATHS: [&str; 4] = [
    "/verify/_shell/",
    "/confirm-email/_shell/",
    "/reset/_shell/",
    "/unsubscribe/_shell/_shell/",
];

/// Every path the SSG prerenders: each route with no dynamic segments, each guide, the set page's
/// shell at [`SET_SHELL_PATH`], the per-token pages' shells at [`TOKEN_SHELL_PATHS`] and the
/// not-found page at [`NOT_FOUND_PATH`].
#[cfg(any(feature = "server", test))]
fn prerendered_paths() -> Vec<String> {
    let mut paths: Vec<String> = Route::static_routes()
        .iter()
        .map(ToString::to_string)
        .collect();
    paths.extend(pages::guide_slugs().map(|slug| format!("/guides/{slug}/")));
    paths.push(SET_SHELL_PATH.to_owned());
    paths.extend(TOKEN_SHELL_PATHS.map(str::to_owned));
    paths.push(NOT_FOUND_PATH.to_owned());
    paths
}

/// Endpoint hit by `dx build --ssg` to enumerate routes to prerender ([`prerendered_paths`]).
/// `Route::static_routes()` returns every route with no dynamic segments,
/// so `/verify/:token`, `/confirm-email/:token`, `/reset/:token` and `/unsubscribe/:user/:tag` are
/// excluded automatically: their content is per-token. Each is prerendered once at its shell path
/// in [`TOKEN_SHELL_PATHS`], which its Pages Function serves for every link.
///
/// The guides are the exception. `/guides/:slug` is one dynamic route over a
/// fixed set of articles, so `static_routes()` drops all of them, and an
/// unprerendered path is served by `404.html` with a 404 status. Appending
/// them here prerenders each article at its own path. Slugs come from `GUIDES`, the same source `build.rs` checks its
/// sitemap list against.
#[expect(
    clippy::unused_async,
    reason = "`#[server]` requires an async fn; this one has nothing to await"
)]
#[server(endpoint = "static_routes")]
async fn static_routes() -> ServerFnResult<Vec<String>> {
    Ok(prerendered_paths())
}

/// Sends `true` on every Escape, for the root to close the top sheet, or with none open to run
/// [`EscBack`], as the web app's root does. While a kit dialog or a hint is open its own listener
/// takes Escape, so this one steps aside and the sheet or page under it stays. In a field inside
/// a sheet the kit's sheet takes it. Anywhere else Escape is marked taken, so the kit's sheet
/// doesn't close the same layer again and only the top one goes. It listens in the capture phase,
/// ahead of the kit's, which closes a hint before a later listener could see it open, and sends
/// once the key's dispatch is over.
const ESCAPE_JS: &str = r#"document.addEventListener('keydown', (e) => {
    if (e.key !== 'Escape') return;
    if (document.querySelector('.alert-dialog[data-state="open"], .hint-popover[data-state="open"]')) {
        e.preventDefault();
        return;
    }
    const focus = document.activeElement;
    const inField = focus && focus.closest('input, textarea, select, [contenteditable="true"]');
    if (inField && focus.closest('.bottom-sheet.show')) return;
    e.preventDefault();
    if (inField) {
        focus.blur();
        return;
    }
    setTimeout(() => dioxus.send(true), 0);
}, true);"#;

#[component]
fn App() -> Element {
    // The picked theme, remembered in localStorage. It starts at the default
    // so the browser's first render matches the prerender, and adopts the
    // stored theme just after mount; the shell's script already put the body
    // on it, so nothing visible changes.
    let theme = ::components::use_persisted_theme("zwipe.theme");
    use_context_provider(|| theme);
    // The prerender's year reaches the browser with the page. Kept here, past any one footer,
    // since only the first page opened carries it.
    let built = use_server_cached(::components::current_year);
    use_context_provider(|| BuiltYear(built));
    use_context_provider(|| Replay(Signal::new(0u32)));
    // The keyboard shortcuts sheet, which Shift+H opens on a page that offers it.
    let shortcuts_open = ::components::keys::use_shortcuts_root(None);
    // A card drawn without its image shrinks its text to fit its box.
    ::components::use_card_proxy_fit();
    // Lists marked to settle, as Guides' cards under a filter, ease into place.
    ::components::use_settle();
    // Sheets register here, so Escape closes the top one.
    let mut overlay_back_stack = ::components::use_overlay_back_stack();
    use_context_provider(|| overlay_back_stack);
    // Dialogs draw at the root.
    // The catalog lists the Sets pages and the set chips read.
    catalog::use_site_catalog();
    // The demo's run, kept for the visit so a set chip's round trip comes back to it.
    use_demo_keep();
    let dialogs = ::components::use_dialog_host();
    use_context_provider(|| dialogs);
    let esc_back = use_context_provider(|| EscBack(Signal::new(None))).0;
    use_effect(move || {
        spawn(async move {
            document::eval(::components::keys::HELD_ESCAPE_JS);
            let mut escapes = document::eval(ESCAPE_JS);
            while escapes.recv::<bool>().await.is_ok() {
                // One layer at a time: Back only from a bare page.
                if overlay_back_stack.close_top() {
                    continue;
                }
                if let Some(back) = *esc_back.peek() {
                    back.call(());
                }
            }
        });
    });
    // `hydrated` on the document tells the shell's script the app is up, and
    // the context tells pages their first render is behind them.
    let mut hydrated = use_context_provider(|| Hydrated(Signal::new(false))).0;
    use_effect(move || {
        hydrated.set(true);
        spawn(async {
            let _ = document::eval("document.documentElement.classList.add('hydrated');").await;
        });
    });

    // Track the sticky nav's real height into --nav-height so sticky content
    // (the guide gallery) docks below it even when the nav wraps taller at
    // narrow widths. A body-level ResizeObserver catches every layout change
    // and re-queries the nav fresh, so per-route nav remounts can't hold a
    // stale node. use_future: install exactly once, not per re-render.
    use_future(|| async {
        let _ = document::eval(
            r"(() => {
                const set = () => {
                    const nav = document.querySelector('.nav-wrapper');
                    if (nav) document.documentElement.style.setProperty('--nav-height', nav.offsetHeight + 'px');
                };
                new ResizeObserver(set).observe(document.body);
                set();
            })();",
        )
        .await;
    });

    // Apply the theme class to <body> so CSS variable lookups (e.g.
    // body { background-color: var(--bg-primary) }) resolve. The kit's theme
    // ease copies the page, text and border colors onto the root.
    use_effect(move || {
        let class = theme.read().css_class();
        spawn(async move {
            // Swap only the theme class, leaving any other class on the body.
            let _ = document::eval(&format!(
                "Array.from(document.body.classList).forEach(c => /^theme-.+-(dark|light)$/.test(c) && document.body.classList.remove(c)); document.body.classList.add('{class}');"
            ))
            .await;
        });
    });

    let toast_life = ::components::TOAST_NORMAL;
    rsx! {
        document::Meta { name: "viewport", content: "width=device-width, initial-scale=1, viewport-fit=cover" }
        // Tells Dark Reader to leave the site alone: theming is first-class
        // here (user-picked theme + dark/light), and Dark Reader's dynamic
        // mode mangles the color-mix()/var() palette into monochrome.
        document::Meta { name: "darkreader-lock" }
        document::Link { rel: "icon", href: FAVICON }
        document::Link { rel: "icon", r#type: "image/png", sizes: "16x16", href: FAVICON_16 }
        document::Link { rel: "icon", r#type: "image/png", sizes: "32x32", href: FAVICON_32 }
        document::Link { rel: "apple-touch-icon", href: APPLE_TOUCH_ICON }
        document::Link { rel: "manifest", href: MANIFEST }
        // Preloading the three weights the site draws in starts those fetches
        // before the font rule is parsed, so text rarely shows in a fallback
        // and the nav links, in the 500, hold their place from the first paint.
        document::Link { rel: "preload", href: FONTS[0], r#as: "font", r#type: "font/woff2", crossorigin: "anonymous" }
        document::Link { rel: "preload", href: FONTS[1], r#as: "font", r#type: "font/woff2", crossorigin: "anonymous" }
        document::Link { rel: "preload", href: FONTS[2], r#as: "font", r#type: "font/woff2", crossorigin: "anonymous" }
        document::Style { {FONTS_CSS} }
        document::Style { {THEMES_CSS} }
        document::Style { {COMPONENTS_CSS} }
        // The kit's dialogs, without the app shell.
        document::Style { {::components::DIALOG_CSS} }
        document::Style { {::components::TOAST_CSS} }
        document::Style { {MAGIC_CSS} }
        // After style.css and before SITE_CSS, where the guide rules sit.
        document::Style { {::components::GUIDES_CSS} }
        document::Style { {SITE_CSS} }
        // The nav's title at the fold, drawn as the web app's header draws it.
        HeaderTitleStyle {}
        document::Stylesheet { href: STYLE }
        // Scroll reveal for panels below the fold; everything it does is
        // progressive.
        document::Script { {REVEAL_JS} }
        // Nav items pushed by a wider theme label slide over instead of jumping.
        document::Script { {NAV_GLIDE_JS} }
        // Edge fades on sideways scrollers where CSS can't drive them.
        document::Script { {SCROLL_FADE_JS} }
        // A framed screenshot or video fades in once it can paint.
        document::Script { {::components::MEDIA_FRAME_JS} }
        // A mouse drags a sideways chip row to scroll it, as in the web app.
        document::Script { {::components::CHIP_DRAG_JS} }
        // Enter runs an open sheet's main action, as in the web app: the filter's Apply.
        document::Script { {::components::keys::SHEET_ENTER_JS} }
        // The filter's and the dictionary's toasts, as the web app shows them.
        ::components::ToastStack { default_duration: toast_life,
            Router::<Route> {}
            ::components::keys::ShortcutsSheet { open: shortcuts_open }
            ::components::DialogHostView {}
        }
    }
}

/// The site's top bar: the brand, the page links, the store buttons and the theme button, with
/// the Themes sheet it raises mounted beside the bar.
///
/// At the nav's fold the bar drops the Z mark, as the web app's does, and a back arrow takes its
/// corner on every page but Home, where the card search takes it: the page before this one, else
/// the page's parent. `back` replaces that arrow with the page's own, which a wide bar also shows,
/// right of the mark.
///
/// `title` is a titled page's own title, with its `?` (`on_hint`): at the nav's fold it shows in
/// the middle of the bar ([`HeaderTitle`](fn@::components::HeaderTitle)) and the page's own
/// heading leaves the view but stays the page's one `h1` for readers and crawlers. Log in, then the store buttons, leave the bar where the title needs their room;
/// the drawer holds both in its foot row, beside the theme button, at every folded width.
/// `title_ghost` draws the title as a bar while the page waits for its name.
#[component]
pub fn Nav(
    #[props(default)] back: Option<Callback<()>>,
    #[props(default)] title: Option<String>,
    #[props(default)] title_ghost: bool,
    #[props(default)] on_hint: Option<Callback<()>>,
) -> Element {
    let theme = use_context::<Signal<ThemeConfig>>();
    use_theme_ease("body");
    let mut open = use_signal(|| false);
    let mut themes_open = use_signal(|| false);
    let mut replay = use_context::<Replay>().0;
    let mut hovering = use_signal(|| false);
    let navigator = use_navigator();
    let route: Route = use_route();
    let on_home = matches!(route, Route::Home {});
    rsx! {
        // First in the tab order, shown only while focused.
        a { class: "skip-link btn-action", href: "#content", "Skip to content" }
        NavBar {
            open,
            brand: rsx! {
                Link {
                    to: Route::Home {},
                    class: "nav-brand",
                    aria_label: "Zwipe",
                    onclick: move |_| {
                        open.set(false);
                        // On the home page this runs the entrance again.
                        replay += 1;
                        spawn(async {
                            let _ = document::eval(BRAND_RESET_JS).await;
                        });
                    },
                    span {
                        class: "nav-logo",
                        "aria-hidden": "true",
                        // Served blank for the decode; drawn from here without script.
                        "data-art": Z_LOGO,
                        onmouseenter: move |_| hovering.set(true),
                        onmouseleave: move |_| hovering.set(false),
                        Decode { text: Z_LOGO, hover: hovering }
                    }
                }
                if let Some(back) = back {
                    ::components::BackArrow {
                        class: "zite-nav-back".to_owned(),
                        onclick: move |()| {
                            open.set(false);
                            back.call(());
                        },
                    }
                } else if !on_home {
                    ::components::BackArrow {
                        class: "zite-nav-back zite-nav-back-fold".to_owned(),
                        onclick: move |()| {
                            open.set(false);
                            if navigator.can_go_back() {
                                navigator.go_back();
                            } else {
                                navigator.replace(parent_of(&route));
                            }
                        },
                    }
                }
                NavCardSearch {}
            },
            // The title centered on the bar, then the store pair and Log in at its right end. What
            // doesn't fit them wraps to a second row, which the bar clips, so Log in leaves first.
            persistent: rsx! {
                if let Some(title) = title {
                    ::components::HeaderTitle { title, on_hint, mirrors_page: true, ghost: title_ghost }
                }
                div { class: "nav-bar-ctas",
                    div { class: "nav-stores",
                        for cta in STORES {
                            NavCtaIcon {
                                key: "{cta.label}",
                                href: cta.href,
                                label: cta.label,
                                path: cta.path,
                            }
                        }
                    }
                    a { class: "nav-cta", href: "{APP_BASE}/login", "Log in" }
                }
            },
            links: rsx! {
                li {
                    Link { to: Route::Sets {}, onclick: move |_| open.set(false), "Sets" }
                }
                li {
                    Link { to: Route::Guides {}, onclick: move |_| open.set(false), "Guides" }
                }
                li {
                    Link { to: Route::About {}, onclick: move |_| open.set(false), "About" }
                }
                li {
                    Link { to: Route::Community {}, onclick: move |_| open.set(false), "Community" }
                }
            },
            trailing: rsx! {
                // The palette only: its sheet mounts beside the bar, so in the drawer it rises
                // over the drawer and the bar as the web app's does, not inside the drawer's box.
                div { class: "theme-controls",
                    div { class: "theme-picker",
                        button {
                            r#type: "button",
                            class: "btn-action nav-icon",
                            "data-action": data_action::THEMES,
                            "aria-label": "Theme",
                            title: "Theme",
                            aria_expanded: "{themes_open()}",
                            onclick: move |_| {
                                let next = !themes_open();
                                themes_open.set(next);
                            },
                            PaletteIcon {}
                        }
                    }
                }
                // Theme, then the store pair and Log in, one group at a wide bar's right end and
                // at the foot of the drawer.
                div { class: "nav-ctas",
                    for cta in STORES {
                        NavCtaIcon {
                            key: "{cta.label}",
                            href: cta.href,
                            label: cta.label,
                            path: cta.path,
                            onclick: move |_| open.set(false),
                        }
                    }
                    a { class: "nav-cta", href: "{APP_BASE}/login", onclick: move |_| open.set(false), "Log in" }
                }
            },
        }
        div { class: "theme-picker-sheet",
            SheetFrame { wide: SheetWide::Drawer,
                ThemeSheet {
                    open: themes_open,
                    theme,
                    on_save: |_| {},
                    trailing: rsx! {
                        ModePair { theme }
                    },
                }
            }
        }
    }
}

/// Where the folded bar's back arrow goes when the tab has no page before this one: a guide's
/// list, the changelog's About, a set's list, else Home.
fn parent_of(route: &Route) -> Route {
    match route {
        Route::GuidePage { .. } => Route::Guides {},
        Route::Changelog {} => Route::About {},
        Route::SetCards { .. } => Route::Sets {},
        Route::Home {}
        | Route::Guides {}
        | Route::About {}
        | Route::Contribute {}
        | Route::Community {}
        | Route::Android {}
        | Route::Ios {}
        | Route::Sets {}
        | Route::Privacy {}
        | Route::Verify { .. }
        | Route::ConfirmEmail { .. }
        | Route::Reset { .. }
        | Route::Unsubscribe { .. }
        | Route::NotFound { .. } => Route::Home {},
    }
}

/// The year the site was prerendered, which its footers start from.
#[derive(Clone, Copy)]
struct BuiltYear(i32);

/// The site footer: the shared [`SiteFooter`](fn@::components::SiteFooter) with Privacy policy,
/// Community and Contribute as its pills.
#[component]
pub fn Footer() -> Element {
    let built = use_hook(|| {
        try_consume_context::<BuiltYear>()
            .map_or_else(::components::current_year, |BuiltYear(year)| year)
    });
    rsx! {
        ::components::SiteFooter { built,
            Link { to: Route::Privacy {}, "Privacy policy" }
            Link { to: Route::Community {}, "Community" }
            Link { to: Route::Contribute {}, "Contribute" }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_not_found_page_is_prerendered_for_404_html() {
        let paths = prerendered_paths();
        assert!(paths.iter().any(|p| p == NOT_FOUND_PATH), "{paths:?}");
        assert!(
            matches!(NOT_FOUND_PATH.parse::<Route>(), Ok(Route::NotFound { .. })),
            "the path draws the not-found page"
        );
        assert!(
            paths.iter().any(|p| p == "/"),
            "the home page still prerenders"
        );
    }

    #[test]
    fn the_set_page_shell_is_prerendered_as_a_set_s_grid() {
        let paths = prerendered_paths();
        assert!(paths.iter().any(|p| p == SET_SHELL_PATH), "{paths:?}");
        assert!(
            matches!(
                SET_SHELL_PATH.parse::<Route>(),
                Ok(Route::SetCards { swipe: None, .. })
            ),
            "the shell draws a set page's grid: {:?}",
            SET_SHELL_PATH.parse::<Route>().map(|r| r.to_string())
        );
    }

    #[test]
    fn each_per_token_page_s_shell_is_prerendered_as_that_page() {
        let paths = prerendered_paths();
        for shell in TOKEN_SHELL_PATHS {
            assert!(paths.iter().any(|p| p == shell), "{shell} in {paths:?}");
            assert!(
                shell.trim_end_matches('/').ends_with(api::SHELL_TOKEN),
                "the pages know {shell}'s stand-in from a link's token"
            );
        }
        let routes: Vec<Result<Route, String>> = TOKEN_SHELL_PATHS
            .iter()
            .map(|shell| shell.parse::<Route>().map_err(|e| e.to_string()))
            .collect();
        assert!(
            matches!(
                routes.as_slice(),
                [
                    Ok(Route::Verify { .. }),
                    Ok(Route::ConfirmEmail { .. }),
                    Ok(Route::Reset { .. }),
                    Ok(Route::Unsubscribe { .. }),
                ]
            ),
            "{:?}",
            routes
                .iter()
                .map(|r| r.as_ref().map(ToString::to_string))
                .collect::<Vec<_>>()
        );
    }

    #[test]
    fn the_fonts_are_the_app_s_files_and_the_shared_rule_names_them() {
        let app =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../zwiper-web/assets/fonts");
        for font in FONTS {
            let ours = std::path::PathBuf::from(font.bundled().absolute_source_path());
            let name = ours.file_name().unwrap();
            assert_eq!(
                std::fs::read(&ours).unwrap(),
                std::fs::read(app.join(name)).unwrap(),
                "{name:?} differs from the app's"
            );
            let url = format!("url(/assets/{})", name.to_string_lossy());
            assert!(FONTS_CSS.contains(&url), "FONTS_CSS does not name {url}");
        }
    }

    #[test]
    fn the_first_paint_has_the_nav_s_height_folded_and_wide() {
        let css = include_str!("../assets/style.css");
        assert_eq!(css.matches("\n    --nav-height: 53px;").count(), 1);
        assert_eq!(css.matches("\n        --nav-height: 73px;").count(), 1);
    }

    #[test]
    fn between_a_phone_and_a_wide_window_a_set_s_cards_share_the_row() {
        let css = include_str!("../assets/style.css");
        let rule = css
            .split("@media (min-width: 600px) and (max-width: 899px) {")
            .nth(1)
            .expect("the width's rules");
        let rule: String = rule.split_whitespace().collect::<Vec<_>>().join(" ");
        assert!(
            rule.starts_with(".zite-card-list .deck-stacks.card-list-results { grid-template-columns: repeat(auto-fill, minmax(12.75rem, 1fr)); }"),
            "{rule}"
        );
    }

    #[test]
    fn the_old_suggested_commanders_slug_redirects_to_playstyle() {
        for path in [
            "/guides/suggested-commanders",
            "/guides/suggested-commanders/",
        ] {
            let route: Route = path.parse().unwrap();
            assert!(
                route
                    == Route::GuidePage {
                        slug: "playstyle".to_string()
                    },
                "{path} went to {route}"
            );
        }
    }

    #[test]
    fn prerendered_pages_link_to_the_slashed_path_the_host_serves() {
        assert_eq!(Route::Guides {}.to_string(), "/guides/");
        assert_eq!(
            Route::GuidePage {
                slug: "filtering".to_string()
            }
            .to_string(),
            "/guides/filtering/"
        );
        assert_eq!(Route::Home {}.to_string(), "/");
        let route: Route = "/about".parse().unwrap();
        assert!(route == Route::About {}, "/about went to {route}");
    }

    #[test]
    fn the_first_paint_script_paints_orangui_s_dark_only_themes_dark() {
        let html = include_str!("../index.html");
        let slugs: Vec<String> = ::components::DARK_ONLY_THEMES
            .iter()
            .map(|slug| format!("\"{slug}\""))
            .collect();
        let list = format!("var darkOnly = [{}];", slugs.join(", "));
        assert!(html.contains(&list), "index.html lacks {list}");
    }

    #[test]
    fn the_first_paint_script_retires_the_themes_orangui_retires() {
        let html = include_str!("../index.html");
        for (from, to) in ::components::RETIRED_THEMES {
            assert!(
                html.contains(&format!("\"{from}\": \"{to}\"")),
                "index.html's retired map lacks {from} -> {to}"
            );
        }
    }
}
