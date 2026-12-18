//! Draws zwipe-ui's typed hint copy with the kit's hint pieces, so every
//! `?` topic and one-time hint reads word for word as the model says it.
//!
//! [`HintBody`] turns a hint's [`Block`]s into `HintLine`s and `HintBullets`,
//! [`KeyGlyph`] draws a [`KeyIcon`] as the button it names draws it, and
//! [`ContentHintDialog`] is a whole [`HintContent`] in a `HintDialog`, and
//! [`HintHost`] draws the `?` topic a [`HintButton`] posts. The
//! site's guides draw their `[[icon]]` tokens through [`KeyGlyph`] too, so an
//! icon looks the same in the app's hint and on the web.
//!
//! [`guide_for_screen`], [`guide_for_one_time`] and [`guide_for_swipe_select`] are the "See guide"
//! action a screen's main hint offers when a guide goes
//! deeper: the one-time hint a screen opens with, or its header hint. A
//! panel's or field's `?` answers its own quick question and offers no guide.
//! Which guide goes with which hint is `zwipe-ui`'s
//! [`guide`] map. The action is a
//! [`DialogAction::Link`]: the phone app opens app.zwipe.net's guide in its
//! in-app browser, and the web app its own guide page in a new tab, so the
//! page under the dialog keeps its state.

use dioxus::prelude::*;
use orangui::icons::{
    ARROW_DOWN, ARROW_LEFT, BoltIcon, CHECK, COG, COPY, CloneIcon, DockIcon, ERASER, EditIcon, EyeIcon, FUNNEL,
    HOUSE, INFO, MINUS, PERSON, PLUS, REFRESH, ShareIcon, UNDO,
};
use orangui::{
    DialogAction, HintBullet, HintBullets, HintDialog, HintKey, HintLine, ModeIcon, PaletteIcon,
};
use zwipe_core::domain::user::hints::OneTimeHint;
use zwipe_ui::hint::guide::GuideBase;
use zwipe_ui::hint::{Block, HintContent, HintTopic, KeyIcon, Span, SwipeSelectMode, guide};

/// A run of blocks as drawn: consecutive bullets share one list.
enum Group<'blocks> {
    Line(&'blocks [Span]),
    Bullets(Vec<&'blocks [Span]>),
}

/// Folds `blocks` into lines and bullet lists, keeping their order.
fn groups(blocks: &[Block]) -> Vec<Group<'_>> {
    let mut out: Vec<Group<'_>> = Vec::new();
    for block in blocks {
        match block {
            Block::Line(spans) => out.push(Group::Line(spans)),
            Block::Bullet(spans) => {
                if let Some(Group::Bullets(list)) = out.last_mut() {
                    list.push(spans);
                } else {
                    out.push(Group::Bullets(vec![spans]));
                }
            }
        }
    }
    out
}

/// A hint dialog's body: each line as a `HintLine`, each run of bullets as
/// one `HintBullets` list.
#[component]
pub fn HintBody(blocks: Vec<Block>) -> Element {
    rsx! {
        for group in groups(&blocks) {
            match group {
                Group::Line(spans) => rsx! { HintLine { HintRun { spans: spans.to_vec() } } },
                Group::Bullets(list) => rsx! {
                    HintBullets {
                        for spans in list {
                            HintBullet { HintRun { spans: spans.to_vec() } }
                        }
                    }
                },
            }
        }
    }
}

/// A hint line's or bullet's spans. A line that opens with an icon key hangs: the key stands
/// alone at the start and the rest of the line is its own block beside it, so wrapped text lines
/// up under the words after the key and not under the key. Lines without a leading icon key keep
/// their plain wrap.
#[component]
fn HintRun(spans: Vec<Span>) -> Element {
    match spans.split_first() {
        Some((first @ Span::Key { icon: Some(_), .. }, rest)) => rsx! {
            span { class: "hint-hang",
                HintSpans { spans: vec![first.clone()] }
                span { class: "hint-hang-text", HintSpans { spans: rest.to_vec() } }
            }
        },
        _ => rsx! { HintSpans { spans } },
    }
}

/// One line's spans: plain text, key chips and colored words. A hint's lines and a swipe card's
/// ghost note draw them.
#[component]
pub(crate) fn HintSpans(spans: Vec<Span>) -> Element {
    rsx! {
        for span in spans {
            match span {
                Span::Text(text) => rsx! { "{text}" },
                Span::Key { label, icon } => rsx! {
                    HintKey {
                        if let Some(icon) = icon {
                            KeyGlyph { icon }
                            if !label.is_empty() {
                                " "
                            }
                        }
                        "{label}"
                    }
                },
                Span::Example(text) => rsx! {
                    span { class: "hint-example", "{text}" }
                },
                Span::Emph { text, role } => rsx! {
                    HintColored { color: role.css_var(), "{text}" }
                },
            }
        }
    }
}

/// A key's icon, drawn as the button it names draws it: the dock icons from
/// their paths, the eye, pencil, clone and share from their components, the
/// palette from the theme button's own icon, the sun or moon from the
/// kit's mode icon, the search glass as the card search draws it, and the
/// stacked cards that stand for Sets.
#[component]
pub fn KeyGlyph(icon: KeyIcon) -> Element {
    let path = match icon {
        KeyIcon::Plus => PLUS,
        KeyIcon::Minus => MINUS,
        KeyIcon::Funnel => FUNNEL,
        KeyIcon::Cart => crate::CART,
        KeyIcon::Image => crate::IMAGE_ICON,
        KeyIcon::Flip => orangui::icons::FLIP,
        KeyIcon::Meld => crate::MELD,
        KeyIcon::Star => crate::STAR,
        KeyIcon::Flag => crate::FLAG,
        KeyIcon::Send => orangui::icons::SEND,
        KeyIcon::Undo => UNDO,
        KeyIcon::ArrowDown => ARROW_DOWN,
        KeyIcon::ArrowLeft => ARROW_LEFT,
        KeyIcon::Eraser => ERASER,
        KeyIcon::Refresh => REFRESH,
        KeyIcon::Check => CHECK,
        KeyIcon::Copy => COPY,
        KeyIcon::Bolt => return rsx! { BoltIcon {} },
        KeyIcon::Person => PERSON,
        KeyIcon::Cog => COG,
        KeyIcon::Info => INFO,
        KeyIcon::Home => HOUSE,
        KeyIcon::Palette => return rsx! { PaletteIcon {} },
        KeyIcon::Eye => return rsx! { EyeIcon {} },
        KeyIcon::Edit => return rsx! { EditIcon {} },
        KeyIcon::Clone => return rsx! { CloneIcon {} },
        KeyIcon::Share => return rsx! { ShareIcon {} },
        KeyIcon::Light => return rsx! { ModeIcon { dark: false } },
        KeyIcon::Dark => return rsx! { ModeIcon { dark: true } },
        KeyIcon::Search => return rsx! { SearchGlyph {} },
        KeyIcon::Sets => return rsx! { crate::SetsGlyph {} },
        KeyIcon::Layers => orangui::icons::LAYERS,
        KeyIcon::UserPlus => crate::USER_PLUS,
        KeyIcon::More => crate::MORE_DOTS,
    };
    rsx! { DockIcon { path } }
}

/// The card search's glass at a key's size: the header's path and its heavier stroke, with
/// round caps and joins, in the key's ink.
#[component]
fn SearchGlyph() -> Element {
    rsx! {
        svg {
            class: "action-dock-icon",
            view_box: "0 0 24 24",
            xmlns: "http://www.w3.org/2000/svg",
            "aria-hidden": "true",
            path {
                d: crate::card_search::SEARCH_ICON,
                stroke_width: crate::card_search::SEARCH_STROKE,
                stroke_linecap: "round",
                stroke_linejoin: "round",
            }
        }
    }
}

/// A colored word inside a hint, such as a swipe direction. `color` names a
/// CSS variable, like `--color-success`; the word draws in that variable's
/// ink, so it reads in every theme.
#[component]
pub fn HintColored(color: String, children: Element) -> Element {
    let ink = orangui::ink_color(&color);
    rsx! {
        span { style: "color: {ink}; font-weight: 700;", {children} }
    }
}

/// A hint's dialog drawn from its `content`, with `actions` (a guide link,
/// as a rule) in its footer.
#[component]
pub fn ContentHintDialog(
    open: Signal<bool>,
    content: HintContent,
    #[props(default)] actions: Vec<DialogAction>,
) -> Element {
    rsx! {
        HintDialog { open, title: content.title.clone(), actions,
            HintBody { blocks: content.blocks }
        }
    }
}

/// Draws the `?` topic a [`HintButton`] posts as the kit's hint, and clears
/// the topic when it closes. Mount once at the root, under the context that
/// holds the `Signal<Option<HintTopic>>`. One hint shows at a time, and none
/// is recorded, so a `?` opens its hint every time. Its x, Escape or a click
/// outside closes it.
#[component]
pub fn HintHost() -> Element {
    let mut hint: Signal<Option<HintTopic>> = use_context();
    let mut open = use_signal(|| false);
    use_effect(move || {
        if hint().is_some() {
            open.set(true);
        }
    });
    use_effect(move || {
        if !open() {
            hint.set(None);
        }
    });
    let topic = hint();
    rsx! {
        HintDialog { open, title: topic.map_or_default(HintTopic::title).to_string(),
            if let Some(topic) = topic {
                HintBody { blocks: topic.blocks() }
            }
        }
    }
}

/// The guide action's label.
pub(crate) const SEE_GUIDE: &str = "See guide";

/// The guide action for a screen's header hint, by the `?` topic that
/// explains the same thing, empty when the topic has no guide.
#[must_use]
pub fn guide_for_screen(topic: HintTopic) -> Vec<DialogAction> {
    guide_action(topic.guide_slug())
}

/// The guide action for a one-time `hint`, empty when it has no guide.
#[must_use]
pub fn guide_for_one_time(hint: OneTimeHint) -> Vec<DialogAction> {
    guide_action(guide::one_time_slug(hint))
}

/// The guide action for the Swipe select hint, whose guide changes with
/// its overlay `mode`.
#[must_use]
pub fn guide_for_swipe_select(mode: SwipeSelectMode) -> Vec<DialogAction> {
    guide_action(Some(guide::swipe_select_slug(mode)))
}

/// Where this build's guide links point: the web app's own guide pages in
/// the browser build, app.zwipe.net's from the phone app (a local build's own web app,
/// [`guide::open_phone_guides_on`]).
const GUIDE_BASE: GuideBase = if cfg!(target_arch = "wasm32") {
    GuideBase::WebApp
} else {
    GuideBase::Phone
};

/// A link to the guide named `slug`, or nothing without one.
fn guide_action(slug: Option<&'static str>) -> Vec<DialogAction> {
    slug.map(|slug| DialogAction::Link {
        label: SEE_GUIDE.to_string(),
        href: guide::url(GUIDE_BASE, slug),
    })
    .into_iter()
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_topic_with_a_guide_links_to_it() {
        let actions = guide_for_screen(HintTopic::LandTarget);
        assert!(
            matches!(
                actions.as_slice(),
                [DialogAction::Link { label, href }]
                    if label == SEE_GUIDE && href == "https://app.zwipe.net/guides/land-targets"
            ),
            "actions {actions:?}"
        );
    }

    #[test]
    fn a_topic_without_a_guide_has_no_action() {
        assert_eq!(guide_for_screen(HintTopic::Password), Vec::new());
    }

    #[test]
    fn a_posted_topic_drops_as_the_kit_s_hint_with_a_close_and_no_got_it() {
        fn app() -> Element {
            let stack = crate::use_overlay_back_stack();
            use_context_provider(|| stack);
            let host = crate::use_dialog_host();
            use_context_provider(|| host);
            use_context_provider(|| Signal::new(Some(HintTopic::Password)));
            rsx! {
                HintHost {}
                crate::DialogHostView {}
            }
        }
        let mut dom = VirtualDom::new(app);
        dom.rebuild_in_place();
        for _ in 0..8 {
            dom.process_events();
            dom.render_immediate(&mut dioxus::dioxus_core::NoOpMutations);
        }
        let html = dioxus_ssr::render(&dom);
        let title = HintTopic::Password.title();
        assert!(
            html.contains(&format!(r#"<h2 class="hint-title">{title}</h2>"#)),
            "{html}"
        );
        assert!(html.contains(r#"class="hint-close""#), "{html}");
        assert!(!html.contains("Got it"), "{html}");
        assert!(!html.contains("alert-dialog-overlay"), "no dim: {html}");
    }

    #[test]
    fn a_one_time_hint_links_to_its_guide() {
        assert!(matches!(
            guide_for_one_time(OneTimeHint::Filter).as_slice(),
            [DialogAction::Link { href, .. }] if href == "https://app.zwipe.net/guides/filtering"
        ));
        assert_eq!(guide_for_one_time(OneTimeHint::Config), Vec::new());
    }

    #[test]
    fn swipe_select_links_by_its_overlay() {
        assert!(matches!(
            guide_for_swipe_select(SwipeSelectMode::Suggested { has_filter: false }).as_slice(),
            [DialogAction::Link { href, .. }] if href == "https://app.zwipe.net/guides/commander-suggestions"
        ));
    }
}

/// The `?` beside a field or row label: posts `topic` to the root hint host, which draws it.
#[component]
pub fn HintButton(topic: HintTopic) -> Element {
    let mut hint: Signal<Option<HintTopic>> = use_context();
    rsx! {
        crate::InfoButton { onclick: move |_| hint.set(Some(topic)) }
    }
}

/// A click handler that posts `topic`, for the `on_info` `?` of a kit field such as
/// [`TextInput`](crate::TextInput).
pub fn open_topic(topic: HintTopic) -> EventHandler<MouseEvent> {
    let mut hint: Signal<Option<HintTopic>> = consume_context();
    EventHandler::new(move |_| hint.set(Some(topic)))
}
