//! Card image with a built-in flip control for double-faced cards.
//!
//! Shared by zwiper (swipe stack, printing sheet, fullscreen preview) and zite
//! (the featured flavor card's image overlay) so the flip affordance behaves
//! identically everywhere. Owns its `face_idx` internally; a host can seed the first face
//! shown via `initial_face` (e.g. to open an overlay already on the back side),
//! or hold the face itself through `face` to flip the card from outside, such
//! as from a key.

use std::collections::HashSet;
use std::sync::{Mutex, OnceLock};

use dioxus::prelude::*;
use uuid::Uuid;
use zwipe_core::domain::card::card_profile::CardProfile;
use zwipe_core::domain::card::scryfall_data::{ImageSize, ScryfallData};
use zwipe_ui::card::finish::Finish;
use zwipe_ui::card::turn::{Turn, UPSIDE_CLASS, is_flip_layout, turn_faces, upside_rotate};

use crate::card_face_buttons::{flip_button, meld_button};
use crate::meld::use_meld;
use crate::two_sided::two_sided;
use crate::{CardProxy, CardSheen, SheenMotion, use_shown_finish};

/// Image URLs whose bytes have already arrived once this session. These
/// render instantly; only first-time loads play the ease-in. Keyed by URL
/// (not component) because stack shifts recreate component instances, which
/// would otherwise replay the fade on every already-cached image.
fn seen_urls() -> &'static Mutex<HashSet<String>> {
    static SEEN: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();
    SEEN.get_or_init(|| Mutex::new(HashSet::new()))
}

/// Whether the image at `url` has already arrived once this session.
pub(crate) fn image_seen(url: &str) -> bool {
    seen_urls().lock().is_ok_and(|seen| seen.contains(url))
}

/// Records that the image at `url` has arrived.
pub(crate) fn mark_image_seen(url: &str) {
    if let Ok(mut seen) = seen_urls().lock() {
        seen.insert(url.to_owned());
    }
}

/// Waits for the images showing `url` to decode, so they paint on the next
/// frame once shown. Returns at once where the browser can't say, or when a
/// decode fails.
pub(crate) async fn decoded(url: &str) {
    let mut decode = document::eval(DECODE_JS);
    if decode.send(url).is_ok() {
        let _settled: Result<bool, _> = decode.recv().await;
    }
}

/// Takes an image URL, awaits the decode of every image showing it, where
/// the browser has one, then answers.
const DECODE_JS: &str = r#"
const url = await dioxus.recv();
const imgs = [...document.querySelectorAll("img")].filter((img) => img.src === url && img.decode);
await Promise.allSettled(imgs.map((img) => img.decode()));
dioxus.send(true);
"#;

/// Forgets all seen URLs so every image's next render eases in again. Called
/// on deliberate stack refreshes, where the fade doubles as feedback that fresh
/// results arrived.
pub fn reset_image_ease() {
    if let Ok(mut seen) = seen_urls().lock() {
        seen.clear();
    }
}

/// A transparent image the size Scryfall serves a card at `size`, which a
/// no-art proxy sits over so the host's image rules give it the image's box.
fn sizer(size: ImageSize) -> &'static str {
    match size {
        ImageSize::Small => {
            "data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' width='146' height='204'/%3E"
        }
        ImageSize::Normal => {
            "data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' width='488' height='680'/%3E"
        }
        ImageSize::Large => {
            "data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' width='672' height='936'/%3E"
        }
    }
}

/// Where an image's ghost lies.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum GhostState {
    /// In the image's place, holding its box, while the image downloads.
    Holding,
    /// Under the image, which arrived here and covers it.
    Covered,
}

impl GhostState {
    /// The ghost's classes in this state.
    fn class(self) -> &'static str {
        match self {
            Self::Holding => "card-image-ghost",
            Self::Covered => "card-image-ghost covered",
        }
    }
}

/// The image of face `face` of `view` at `size`, or `None` for its text proxy: a card with no
/// art, or a printing whose image already failed to load here (`failed`), whose other faces'
/// images are gone too, so a flip draws the text at once instead of trying the next face's image.
fn face_image(
    view: &ScryfallData,
    face: usize,
    size: ImageSize,
    failed: Option<Uuid>,
) -> Option<String> {
    if failed == Some(view.id) {
        return None;
    }
    view.face_image_url(face, size).map(str::to_owned)
}

/// The name of face `face` of `view`, its image's alt text: the card's own name for a
/// single-faced card.
fn face_name(view: &ScryfallData, face: usize) -> String {
    view.card_faces
        .as_ref()
        .and_then(|faces| faces.get(face))
        .map_or_else(|| view.name.clone(), |f| f.name.clone())
}

/// Whether the image at `url` has arrived: loaded here (`loaded`), or, where the host trusts it
/// (`trust_seen`), loaded once anywhere this session.
fn arrived(loaded: &[String], url: &str, trust_seen: bool) -> bool {
    loaded.iter().any(|u| u == url) || (trust_seen && image_seen(url))
}

/// One face's art: its image, or `None` where it has none, and its alt text.
#[derive(Debug, Clone, PartialEq)]
struct FaceArt {
    /// The image's URL.
    url: Option<String>,
    /// The face's name.
    alt: String,
}

/// How a card's face images load here, for each face drawn.
#[derive(Clone, Copy)]
struct ImageLoad {
    /// The size the images are served at.
    size: ImageSize,
    /// Whether the images are draggable.
    draggable: bool,
    /// Whether an image loaded once this session shows at once.
    trust_seen: bool,
    /// The image URLs loaded and decoded here.
    loaded_here: Signal<Vec<String>>,
    /// The printing whose image failed to load here.
    failed_here: Signal<Option<Uuid>>,
    /// The printing shown.
    printing: Uuid,
}

impl ImageLoad {
    /// Face `art` drawn: its ghost, the card's box in the ghost fill, in the image's place while
    /// its bytes download, then under the image this element loaded itself, so the image eases
    /// in over it; and the image, shown only once decoded so it never paints half drawn or a
    /// frame late. `mark` names the card and face for the card details' crossfade, where no
    /// two-sided card around it does.
    /// `spin`, for a flip card, is the in-place turn ([`upside_rotate`]) of a box holding the image
    /// and its ghost, which casts the host's shadow and ring, so nothing stays behind as it turns.
    fn draw(self, art: FaceArt, mark: Option<&str>, spin: Option<&str>) -> Element {
        let Self {
            size,
            draggable,
            trust_seen,
            loaded_here,
            failed_here,
            printing,
        } = self;
        let FaceArt { url, alt } = art;
        let Some(url) = url else {
            return rsx! {};
        };
        let loaded = loaded_here.read().contains(&url);
        let already = arrived(&loaded_here.read(), &url, trust_seen);
        let ghost = match (already, loaded) {
            (false, _) => Some(GhostState::Holding),
            (true, true) => Some(GhostState::Covered),
            (true, false) => None,
        };
        let art = rsx! {
            if let Some(state) = ghost {
                img {
                    class: state.class(),
                    src: "{sizer(size)}",
                    alt: "",
                    draggable: false,
                    "aria-hidden": "true",
                }
            }
            img {
                src: "{url}",
                alt: "{alt}",
                draggable,
                class: if already { "img-loaded" } else { "img-pending" },
                "data-face": mark,
                onload: {
                    move |_| {
                        let url = url.clone();
                        let mut loaded_here = loaded_here;
                        spawn(async move {
                            decoded(&url).await;
                            mark_image_seen(&url);
                            if !loaded_here.peek().contains(&url) {
                                loaded_here.write().push(url);
                            }
                        });
                    }
                },
                onerror: move |_| {
                    let mut failed_here = failed_here;
                    failed_here.set(Some(printing));
                },
            }
        };
        match spin {
            Some(spin) => rsx! {
                div { class: UPSIDE_CLASS, style: "{spin}", {art} }
            },
            None => art,
        }
    }
}

/// Where a [`FlippableCardImage`] draws its Flip and Meld buttons.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum FlipControls {
    /// In a row under the card, centered.
    #[default]
    Under,
    /// Not at all: the host draws them in a row of its own (the deck page's featured cards, in
    /// their label row).
    Host,
}

/// A number no other image has.
fn next_instance() -> u64 {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

/// Renders a card image with a flip-icon overlay for cards that have multiple faces.
///
/// Owns the `face_idx` state internally (seeded from `initial_face`), unless
/// the host passes `face`. When a parent re-renders this component with a
/// different `sd`, Dioxus destroys and recreates it and an internal face
/// resets to `initial_face`.
///
/// Single-faced cards render just the image; the flip control is hidden so
/// non-DFC cards look identical to before.
#[component]
pub fn FlippableCardImage(
    sd: ReadSignal<ScryfallData>,
    size: ImageSize,
    #[props(default = String::new())] class: String,
    #[props(default = true)] draggable: bool,
    /// Whether to render the flip button overlay. Set `false` on non-interactive
    /// surfaces like exiting swipe-stack cards or peeking-underneath cards where
    /// the button would be confusingly visible without being tappable.
    #[props(default = true)]
    flippable: bool,
    /// Face to show first (0 = front). Lets a host open the image already flipped
    /// to the side the user was viewing elsewhere.
    #[props(default = 0)]
    initial_face: usize,
    /// Fires with the new face index on flip, so a host can mirror the shown
    /// side (e.g. open its image overlay on the face being viewed).
    #[props(default)]
    on_face_change: Option<EventHandler<usize>>,
    /// The face shown, held by the host: the flip control writes the next
    /// face here, and the host may set it too. `None` keeps the face inside
    /// the component, seeded from `initial_face`. An index past the last face
    /// shows the last.
    #[props(default)]
    face: Option<Signal<usize>>,
    /// Fires once, when the first face shown has its bytes and is decoded (or
    /// failed, or has no art), so a host can hold an entrance until every
    /// image is real.
    #[props(default)]
    on_load: Option<EventHandler<()>>,
    /// Whether an image already loaded once this session shows at once, as
    /// arrived. A host that must not show an image before this element has
    /// its bytes (a swipe stack, whose top card would otherwise draw while
    /// still downloading) passes `false`, so the image waits for its own
    /// load.
    #[props(default = true)]
    trust_seen: bool,
    /// The card's roles and tags, which a no-art proxy lists as an expanded
    /// row does. Left out, the proxy shows no roles.
    #[props(default)]
    profile: Option<CardProfile>,
    /// The finish the copy shown has, where the host knows it (a deck entry that records one).
    /// Left out, the printing's own finish shows ([`Finish::of`]).
    #[props(default)]
    finish: Option<Finish>,
    /// How the foil sheen over a shining card moves: still by default, drifting for one big
    /// card on its own.
    #[props(default)]
    sheen: SheenMotion,
    /// Where Flip and Meld go: under the card by default, or nowhere here where the host draws
    /// them itself ([`FlipControls::Host`]).
    #[props(default)]
    controls: FlipControls,
) -> Element {
    let own_face: Signal<usize> = use_signal(move || initial_face);
    crate::turn_mark::use_turn_mark();
    // This image's own name for the turn it keeps, so two images of one card never share one.
    let instance = use_hook(next_instance);
    let face_idx = face.unwrap_or(own_face);
    let mut announced: Signal<bool> = use_signal(|| false);
    let mut announce = move || {
        if !announced() {
            announced.set(true);
            if let Some(handler) = on_load {
                handler.call(());
            }
        }
    };
    // The image URLs this element has loaded and decoded itself, a face of each side.
    let loaded_here: Signal<Vec<String>> = use_signal(Vec::new);
    // The printing whose image failed to load here, which then draws the text proxy on every
    // face: a failed image would otherwise leave the card see-through, and a printing whose
    // image is gone has lost every face's.
    let failed_here: Signal<Option<Uuid>> = use_signal(|| None);
    // A meld half can show its melded card in its place.
    let meld = use_meld(&sd.read());
    let sd_now = sd.read();
    let view: &ScryfallData = meld.shown().unwrap_or(&sd_now);
    // A flip card (Kamigawa) prints its second half upside down on its one face: it flips
    // through both halves, the image turning half a turn on the second while its details show
    // that half, and every half draws the one face's image.
    let flip_card = is_flip_layout(view);
    let total = turn_faces(view);
    // Clamp so a stale/over-large `initial_face` still resolves to a real face.
    let cur = face_idx().min(total.saturating_sub(1));
    let alt = face_name(view, cur);
    let failed = *failed_here.read();
    let image_url = face_image(view, if flip_card { 0 } else { cur }, size, failed);
    let is_no_image = image_url.is_none();
    // A double-faced card with art draws both faces, one on each side of a card that turns; a
    // meld half draws itself and its melded card the same way, so Meld spins it onto the whole
    // melded card instead of crossfading one image into the other.
    let own_id = sd_now.id;
    let spin = upside_rotate((instance, own_id, "upside"), view, cur);
    let mut turn = Turn::track((instance, own_id), cur, total);
    let melded_turn = meld.turn((instance, own_id, "meld"));
    let sides = if total > 1 && !is_no_image && !flip_card {
        Some(turn.sides(total).map(|face| FaceArt {
            url: face_image(view, face, size, failed),
            alt: face_name(view, face),
        }))
    } else if let Some(melded_turn) =
        melded_turn.filter(|_| total == 1 && !flip_card && failed != Some(own_id))
    {
        turn = melded_turn;
        meld.fetched().map(|melded| {
            turn.sides(2).map(|side| {
                if side == 0 {
                    FaceArt {
                        url: face_image(&sd_now, 0, size, failed),
                        alt: face_name(&sd_now, 0),
                    }
                } else {
                    FaceArt {
                        url: face_image(melded, 0, size, failed),
                        alt: face_name(melded, 0),
                    }
                }
            })
        })
    } else {
        None
    };
    // The card and face shown, which the card details' crossfade reads (`drawer_swap`). A flip
    // card's one image only turns, so its mark names the card alone and nothing crossfades.
    let face_mark = if flip_card {
        view.id.to_string()
    } else {
        format!("{}:{cur}", view.id)
    };
    let printing = view.id;
    let shown_finish = use_shown_finish(view, finish);

    // The no-art proxy's card, the shown face of what shows (a melded card
    // while Meld is on).
    let proxy_sd = is_no_image.then(|| view.clone());
    drop(sd_now);

    let already_loaded = image_url
        .as_deref()
        .is_some_and(|u| arrived(&loaded_here.read(), u, trust_seen));
    let image = ImageLoad {
        size,
        draggable,
        trust_seen,
        loaded_here,
        failed_here,
        printing,
    };

    // A cached image or a no-art card is settled before any load event.
    let settled = already_loaded || is_no_image;
    use_effect(use_reactive!(|settled| {
        if settled {
            announce();
        }
    }));

    let flippable_class = if flippable && total > 1 {
        " flippable"
    } else {
        ""
    };

    rsx! {
        div { class: "flippable-card-wrapper{flippable_class} {class}",
            // Inner box shrink-wraps the image so the flip button anchors to the
            // image's own top-right corner, not the letterboxed wrapper, so there is
            // no layout shift between DFC and single-faced cards.
            div { class: "flip-face",
                if let Some([up, down]) = sides {
                    {two_sided(turn, Some(&face_mark), image.draw(up, None, None), image.draw(down, None, None))}
                } else if let Some(url) = image_url {
                    {image.draw(FaceArt { url: Some(url), alt }, Some(&face_mark), spin.as_deref())}
                } else {
                    // No art, or art that failed: the card's text in the box the
                    // image would fill, Flip in its head for a multi-faced card.
                    // A transparent stand-in with the image's own shape and size,
                    // so every host's image rules size the proxy's box exactly as
                    // they would size the image.
                    if let Some(sd) = proxy_sd {
                        div { class: "card-proxy-slot", "data-face": "{face_mark}",
                        img { class: "card-proxy-sizer", src: "{sizer(size)}", alt: "", draggable: false }
                        CardProxy {
                            sd,
                            face: cur,
                            profile,
                            trailing: (flippable && total > 1).then(|| {
                                flip_button("card-action-btn card-action-icon", face_idx, cur, total, on_face_change)
                            }),
                        }
                        }
                    }
                }
                // The foil sheen waits for the image too, and lies under Flip and Meld.
                if !is_no_image && already_loaded {
                    CardSheen { finish: shown_finish, motion: sheen }
                }
                // Flip and Meld, under the card, wait for the image itself, so neither shows
                // under an empty image box while it loads; a stock card has its own Flip in its
                // head. A host that draws them itself (`FlipControls::Host`) has none here.
                if controls == FlipControls::Under && flippable && (total > 1 || meld.available()) && !is_no_image && already_loaded {
                    div { class: "card-face-buttons",
                        if total > 1 {
                            {flip_button("card-flip-button", face_idx, cur, total, on_face_change)}
                        }
                        if meld.available() {
                            {meld_button(meld)}
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use dioxus::dioxus_core::NoOpMutations;
    use zwipe_core::domain::card::Card;

    use super::*;

    /// A transform card with an image per face, as Delver of Secrets is served.
    fn two_faced() -> Card {
        let json = include_str!("../../zwipe-ui/src/test_support/card.json");
        let mut card: serde_json::Value =
            serde_json::from_str(json).expect("the fixture card parses");
        let sd = card.get_mut("scryfall_data").expect("its data");
        let front = sd["image_uris"].clone();
        sd["image_uris"] = serde_json::Value::Null;
        sd["oracle_text"] = serde_json::Value::Null;
        sd["card_faces"] = serde_json::json!([
            { "object": "card_face", "name": "Delver of Secrets", "mana_cost": "{U}",
              "type_line": "Creature — Human Wizard", "oracle_text": "Upkeep.", "image_uris": front },
            { "object": "card_face", "name": "Insectile Aberration", "mana_cost": "",
              "type_line": "Creature — Human Insect", "oracle_text": "Flying", "image_uris": front }
        ]);
        serde_json::from_value(card).expect("the two-faced card parses")
    }

    #[test]
    fn a_printing_whose_image_failed_shows_its_text_on_every_face() {
        let card = two_faced();
        let sd = &card.scryfall_data;
        assert!(
            face_image(sd, 1, ImageSize::Large, None).is_some(),
            "an image to try"
        );
        assert_eq!(
            face_image(sd, 1, ImageSize::Large, Some(sd.id)),
            None,
            "once one face's image failed, every face draws its text at once"
        );
    }

    #[test]
    fn the_image_marks_the_card_and_face_it_shows_for_the_crossfade() {
        fn app() -> Element {
            let card = two_faced();
            let face = use_signal(|| 1);
            rsx! {
                FlippableCardImage { sd: card.scryfall_data, size: ImageSize::Large, face }
            }
        }
        let mut dom = VirtualDom::new(app);
        dom.rebuild_in_place();
        dom.render_immediate(&mut NoOpMutations);
        let html = dioxus_ssr::render(&dom);
        let id = two_faced().scryfall_data.id;
        assert!(html.contains(&format!(r#"data-face="{id}:1""#)), "{html}");
    }

    #[test]
    fn the_flip_button_waits_for_the_card_s_image() {
        fn seen() -> Element {
            rsx! {
                FlippableCardImage { sd: two_faced().scryfall_data, size: ImageSize::Small }
            }
        }
        fn unloaded() -> Element {
            rsx! {
                FlippableCardImage { sd: two_faced().scryfall_data, size: ImageSize::Small, trust_seen: false }
            }
        }
        let mut dom = VirtualDom::new(unloaded);
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        assert!(
            !html.contains("card-flip-button"),
            "no button over an empty image box: {html}"
        );
        // An image this page already loaded shows at once, and its button with it.
        let card = two_faced();
        if let Some(url) = card.scryfall_data.face_image_url(0, ImageSize::Small) {
            mark_image_seen(url);
        }
        let mut dom = VirtualDom::new(seen);
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        assert!(html.contains("card-flip-button"), "{html}");
    }
}
