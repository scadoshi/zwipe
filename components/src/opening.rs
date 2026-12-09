//! The opening sequence of the signed-out entry: the logo alone on a blank
//! page, then the cards swoop in to form a sphere behind the screen, then the
//! header appears, the logo dissipates and the pane eases in.
//!
//! [`OpeningState`] is the whole sequence as a pure machine; [`Opening`] is
//! the provider and the layer that runs it. The layer is a ball of cards in
//! CSS 3D (the rules are in `magic.css`), seen from inside, dimmed behind the
//! page color. Nothing shows before it is loaded: the cards stay hidden until
//! every image has loaded, and one that fails keeps the sphere hidden while
//! the page works. The host holds its header and footer back through the
//! `data-header` attribute on the `.opening` element, which keeps their boxes
//! so nothing shifts when they appear.

use std::time::Duration;

use dioxus::prelude::*;
use zwipe_core::domain::logo;

use crate::Decode;
use crate::swipe_stack::sleep;

/// Art crops from Scryfall's CDN, the same host the card images come from.
const ART: [&str; 24] = [
    "https://cards.scryfall.io/art_crop/front/4/1/4131fa63-5afc-4b63-a4b4-f47b4bced87f.jpg?1783907100",
    "https://cards.scryfall.io/art_crop/front/6/7/673c21f8-02b6-4ac4-b2fc-df065b4ac662.jpg?1783909597",
    "https://cards.scryfall.io/art_crop/front/a/2/a24b4cb6-cebb-428b-8654-74347a6a8d63.jpg?1783915679",
    "https://cards.scryfall.io/art_crop/front/7/a/7a8b1c49-8594-426d-b585-41140235bb0e.jpg?1783903761",
    "https://cards.scryfall.io/art_crop/front/9/6/9685e2a0-5573-41bc-a914-f40c3011459b.jpg?1783928196",
    "https://cards.scryfall.io/art_crop/front/6/2/621cfd79-be4e-41e3-95ce-62b0eeff5baf.jpg?1783936010",
    "https://cards.scryfall.io/art_crop/front/d/0/d0b7cecf-b51b-4d30-b7e9-cd7976271e07.jpg?1783908891",
    "https://cards.scryfall.io/art_crop/front/5/9/594cb7dc-ea88-4909-ab40-1d40fecc9817.jpg?1783932950",
    "https://cards.scryfall.io/art_crop/front/5/2/52d3005f-a1c7-4ef5-911f-ccc0752f4181.jpg?1783917037",
    "https://cards.scryfall.io/art_crop/front/e/c/eca092fc-7c67-4a73-989e-5297bbaaea76.jpg?1783912883",
    "https://cards.scryfall.io/art_crop/front/5/1/51710b19-68e3-4853-901f-e618bde61161.jpg?1783909052",
    "https://cards.scryfall.io/art_crop/front/f/c/fc019ffa-4461-4f3d-ab8d-e4d20e77ca0c.jpg?1783903774",
    "https://cards.scryfall.io/art_crop/front/4/2/42ce2d7f-5924-47c0-b5ed-dacf9f9617a0.jpg?1783909087",
    "https://cards.scryfall.io/art_crop/front/b/c/bc6ffc1c-575b-4116-83c9-d13b29886c35.jpg?1783908915",
    "https://cards.scryfall.io/art_crop/front/d/0/d0d33d52-3d28-4635-b985-51e126289259.jpg?1783930136",
    "https://cards.scryfall.io/art_crop/front/0/f/0fab9ee8-776a-48e5-b309-bcd381e67bf7.jpg?1783928238",
    "https://cards.scryfall.io/art_crop/front/e/e/ee008d81-df28-49a8-917d-44f66527e469.jpg?1783907079",
    "https://cards.scryfall.io/art_crop/front/3/3/33c2e889-d2e1-4197-ba97-81a2b8512746.jpg?1783911395",
    "https://cards.scryfall.io/art_crop/front/2/d/2da5f3f8-5eef-498f-ba2c-2f3fbc3745aa.jpg?1783933164",
    "https://cards.scryfall.io/art_crop/front/8/3/83f43730-1c1f-4150-8771-d901c54bedc4.jpg?1783932548",
    "https://cards.scryfall.io/art_crop/front/b/a/bae6a5fb-39f5-4cf8-85f7-661cb4570507.jpg?1783926470",
    "https://cards.scryfall.io/art_crop/front/7/3/7373fe95-ad1c-44b9-8c7f-464ce8cbffc6.jpg?1783926501",
    "https://cards.scryfall.io/art_crop/front/a/0/a062a004-984e-4b62-960c-af7288f7a3e9.jpg?1783923833",
    "https://cards.scryfall.io/art_crop/front/e/d/ed8d665e-9df6-4ae9-a567-977c687fa8e2.jpg?1789753065",
];

/// How long the page waits for the cards before the header and screen come in without them.
const CAP: Duration = Duration::from_millis(1200);

/// How long the swoop takes to land the last card, after which the header comes in.
const SWOOP: Duration = Duration::from_millis(1600);

/// The fade that stands in for the swoop under reduced motion.
const FADE: Duration = Duration::from_millis(900);

/// The cards on a wide window, and on a narrow one.
const WIDE_CARDS: usize = 40;
const NARROW_CARDS: usize = 24;

/// The session flag that marks the sequence as played.
const SEEN_KEY: &str = "zwipe.opening";

/// The narrowest window that gets the full ball of cards.
const WIDE: &str = "(min-width: 900px)";

/// Where the sequence stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    /// The logo alone on a blank page, waiting for the cards.
    Logo,
    /// Every image has loaded and the cards are swooping in; the header and screen follow.
    CardsIn,
    /// The header and screen are in, and so are the cards.
    Settled,
    /// The cap passed first: the header and screen are in and the cards are not.
    Capped,
}

/// What happens to the sequence.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Input {
    /// Every card image has loaded.
    ImagesLoaded,
    /// The swoop has landed.
    Landed,
    /// The cap timer ran out.
    Cap,
    /// The visitor asks for reduced motion.
    ReducedMotion,
}

/// How the cards come in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Motion {
    /// Flying in and turning slowly.
    Swoop,
    /// Fading in, still.
    Fade,
}

/// The opening sequence as a pure machine: [`Self::on`] takes an [`Input`] and
/// the questions say what shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OpeningState {
    phase: Phase,
    reduced: bool,
    quick: bool,
}

impl OpeningState {
    /// The start of a visit. One that has seen the sequence skips it: the
    /// header and screen are in at once and the cards fade in when ready.
    #[must_use]
    pub fn start(seen: bool) -> Self {
        Self {
            phase: if seen { Phase::Capped } else { Phase::Logo },
            reduced: false,
            quick: seen,
        }
    }

    /// The state after `input`.
    #[must_use]
    pub fn on(self, input: Input) -> Self {
        let phase = match (self.phase, input) {
            (Phase::Logo, Input::ImagesLoaded) => Phase::CardsIn,
            (Phase::Logo, Input::Cap) => Phase::Capped,
            (Phase::CardsIn, Input::Landed | Input::Cap) | (Phase::Capped, Input::ImagesLoaded) => {
                Phase::Settled
            }
            (
                Phase::Logo | Phase::CardsIn | Phase::Settled | Phase::Capped,
                Input::ImagesLoaded | Input::Landed | Input::Cap | Input::ReducedMotion,
            ) => self.phase,
        };
        Self {
            phase,
            reduced: self.reduced || input == Input::ReducedMotion,
            quick: self.quick,
        }
    }

    /// Where the sequence stands.
    #[must_use]
    pub fn phase(self) -> Phase {
        self.phase
    }

    /// Whether the header, the footer and the screen are in.
    #[must_use]
    pub fn header_shown(self) -> bool {
        matches!(self.phase, Phase::Settled | Phase::Capped)
    }

    /// Whether the logo is still on the page.
    #[must_use]
    pub fn logo_shown(self) -> bool {
        matches!(self.phase, Phase::Logo | Phase::CardsIn)
    }

    /// Whether the cards are in or on their way.
    #[must_use]
    pub fn cards_shown(self) -> bool {
        matches!(self.phase, Phase::CardsIn | Phase::Settled)
    }

    /// How the cards come in: a visit that already saw the sequence, or one that asks for reduced
    /// motion, gets a fade.
    #[must_use]
    pub fn motion(self) -> Motion {
        if self.reduced || self.quick {
            Motion::Fade
        } else {
            Motion::Swoop
        }
    }

    /// How long the cards take to come in before the header follows.
    #[must_use]
    pub fn landing(self) -> Duration {
        match self.motion() {
            Motion::Swoop => SWOOP,
            Motion::Fade => FADE,
        }
    }
}

/// The sequence for the host's screens to read.
#[derive(Debug, Clone, Copy)]
pub struct OpeningContext(pub Signal<OpeningState>);

/// The sequence the nearest [`Opening`] runs; `None` outside one.
#[must_use]
pub fn use_opening() -> Option<OpeningState> {
    try_use_context::<OpeningContext>().map(|context| (context.0)())
}

/// One card of the sphere.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Spot {
    /// Turn about the vertical axis, in degrees.
    yaw: f32,
    /// Tilt up or down, in degrees.
    pitch: f32,
    /// Which art it shows.
    art: usize,
    /// Where its swoop starts, across and up, in sphere radii.
    from: (f32, f32),
    /// How far it twists on the way in, in degrees.
    twist: f32,
}

/// `n` cards spread evenly over a sphere (a Fibonacci spiral), each with its art and the start of
/// its swoop.
fn spots(n: usize) -> Vec<Spot> {
    let golden = 137.507_77_f32;
    let count = f32::from(u16::try_from(n).unwrap_or(u16::MAX)).max(1.0);
    (0..n)
        .map(|i| {
            let step = f32::from(u16::try_from(i).unwrap_or(u16::MAX));
            let height = 1.0 - 2.0 * (step + 0.5) / count;
            let wrap = |spread: usize, scale: f32| {
                let slot = i.wrapping_mul(spread).checked_rem(11).unwrap_or(0);
                (f32::from(u16::try_from(slot).unwrap_or(0)) - 5.0) * scale
            };
            Spot {
                yaw: (step * golden + 180.0).rem_euclid(360.0) - 180.0,
                pitch: height.asin().to_degrees(),
                art: i.wrapping_mul(7).checked_rem(ART.len()).unwrap_or(0),
                from: (wrap(5, 0.16), wrap(3, 0.12)),
                twist: wrap(7, 9.0),
            }
        })
        .collect()
}

/// The provider and the layer: runs the sequence, draws the logo and the sphere, and wraps
/// `children`, the page, in an element that says what shows through `data-header` ("hold" or
/// "show") for the host's rules. Mount it above the screens that keep the sphere from one to the
/// next.
#[component]
pub fn Opening(children: Element) -> Element {
    let mut state = use_signal(|| OpeningState::start(false));
    let mut count = use_signal(|| 0usize);
    let mut loaded = use_signal(|| 0usize);
    let mut failed = use_signal(|| false);
    use_context_provider(|| OpeningContext(state));
    use_future(move || async move {
        let mut probe = document::eval(&format!(
            "let seen = false;\
             try {{ seen = sessionStorage.getItem('{SEEN_KEY}') === '1'; sessionStorage.setItem('{SEEN_KEY}', '1'); }} catch (_) {{}}\
             dioxus.send([seen, matchMedia('(prefers-reduced-motion: reduce)').matches, matchMedia('{WIDE}').matches]);"
        ));
        let [seen, reduced, wide] = probe
            .recv::<[bool; 3]>()
            .await
            .unwrap_or([true, true, false]);
        let mut next = OpeningState::start(seen);
        if reduced {
            next = next.on(Input::ReducedMotion);
        }
        state.set(next);
        count.set(if wide { WIDE_CARDS } else { NARROW_CARDS });
        if !seen {
            sleep(CAP).await;
            let now = state();
            state.set(now.on(Input::Cap));
        }
    });
    use_effect(move || {
        let total = count();
        if total > 0 && loaded() >= total && !failed() {
            let now = *state.peek();
            state.set(now.on(Input::ImagesLoaded));
        }
    });
    use_effect(move || {
        if state().phase() == Phase::CardsIn {
            let wait = state.peek().landing();
            spawn(async move {
                sleep(wait).await;
                let now = state();
                state.set(now.on(Input::Landed));
            });
        }
    });
    let now = state();
    let known = count() > 0;
    let spots = spots(count());
    rsx! {
        div {
            class: "opening",
            "data-header": if known && now.header_shown() { "show" } else { "hold" },
            "data-cards": if now.cards_shown() { "in" } else { "out" },
            "data-motion": if now.motion() == Motion::Fade { "fade" } else { "swoop" },
            "data-logo": if known && now.logo_shown() { "show" } else { "gone" },
            div { class: "opening-logo", "aria-hidden": "true",
                // The ghost holds the art's full size while it decodes, so the logo never drifts.
                div { class: "logo opening-logo-ghost", {logo::ZWIPE} }
                div { class: "logo", Decode { text: logo::ZWIPE } }
            }
            div { class: "opening-sphere", "aria-hidden": "true",
                div { class: "sphere-spin",
                    for (n , spot) in spots.iter().enumerate() {
                        div {
                            key: "{n}",
                            class: "sphere-card",
                            style: "--n:{n};--yaw:{spot.yaw:.1}deg;--pitch:{spot.pitch:.1}deg;--fx:{spot.from.0:.2};--fy:{spot.from.1:.2};--tw:{spot.twist:.0}deg;",
                            img {
                                class: "sphere-art",
                                src: ART.get(spot.art).copied().unwrap_or_default(),
                                alt: "",
                                draggable: false,
                                onload: move |_| loaded += 1,
                                onerror: move |_| failed.set(true),
                            }
                        }
                    }
                }
            }
            {children}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(start: OpeningState, inputs: &[Input]) -> OpeningState {
        inputs.iter().fold(start, |state, input| state.on(*input))
    }

    #[test]
    fn a_first_visit_starts_on_the_logo_alone() {
        let state = OpeningState::start(false);
        assert_eq!(state.phase(), Phase::Logo);
        assert!(state.logo_shown());
        assert!(!state.header_shown());
        assert!(!state.cards_shown());
        assert_eq!(state.motion(), Motion::Swoop);
    }

    #[test]
    fn loaded_images_swoop_the_cards_in_and_the_header_follows_the_landing() {
        let state = OpeningState::start(false).on(Input::ImagesLoaded);
        assert_eq!(state.phase(), Phase::CardsIn);
        assert!(state.cards_shown());
        assert!(state.logo_shown());
        assert!(!state.header_shown());
        let state = state.on(Input::Landed);
        assert_eq!(state.phase(), Phase::Settled);
        assert!(state.header_shown() && state.cards_shown() && !state.logo_shown());
    }

    #[test]
    fn the_cap_brings_the_header_in_without_the_cards() {
        let state = OpeningState::start(false).on(Input::Cap);
        assert_eq!(state.phase(), Phase::Capped);
        assert!(state.header_shown());
        assert!(!state.cards_shown());
        assert!(!state.logo_shown());
    }

    #[test]
    fn cards_that_arrive_after_the_cap_swoop_in_behind_the_screen() {
        let state = run(
            OpeningState::start(false),
            &[Input::Cap, Input::ImagesLoaded],
        );
        assert_eq!(state.phase(), Phase::Settled);
        assert!(state.header_shown() && state.cards_shown());
        assert_eq!(state.motion(), Motion::Swoop);
    }

    #[test]
    fn the_cap_during_the_swoop_brings_the_header_in_over_it() {
        let state = run(
            OpeningState::start(false),
            &[Input::ImagesLoaded, Input::Cap],
        );
        assert_eq!(state.phase(), Phase::Settled);
        assert!(state.header_shown() && state.cards_shown());
    }

    #[test]
    fn a_failed_image_never_loads_so_only_the_cap_moves_the_page() {
        let state = run(OpeningState::start(false), &[Input::Landed, Input::Cap]);
        assert_eq!(state.phase(), Phase::Capped);
        assert!(!state.cards_shown());
    }

    #[test]
    fn inputs_out_of_turn_change_nothing() {
        let logo = OpeningState::start(false);
        assert_eq!(logo.on(Input::Landed), logo);
        let settled = run(logo, &[Input::ImagesLoaded, Input::Landed]);
        for input in [Input::ImagesLoaded, Input::Landed, Input::Cap] {
            assert_eq!(settled.on(input), settled);
        }
        let capped = logo.on(Input::Cap);
        assert_eq!(capped.on(Input::Cap), capped);
        assert_eq!(capped.on(Input::Landed), capped);
        let cards = logo.on(Input::ImagesLoaded);
        assert_eq!(cards.on(Input::ImagesLoaded), cards);
    }

    #[test]
    fn reduced_motion_fades_in_every_phase_and_keeps_the_order() {
        let start = OpeningState::start(false).on(Input::ReducedMotion);
        assert_eq!(start.phase(), Phase::Logo);
        assert_eq!(start.motion(), Motion::Fade);
        let state = start.on(Input::ImagesLoaded);
        assert_eq!(state.phase(), Phase::CardsIn);
        assert_eq!(state.motion(), Motion::Fade);
        assert_eq!(state.landing(), FADE);
        assert_eq!(state.on(Input::Landed).phase(), Phase::Settled);
        let late = start.on(Input::Cap).on(Input::ImagesLoaded);
        assert_eq!(late.phase(), Phase::Settled);
        assert_eq!(late.motion(), Motion::Fade);
    }

    #[test]
    fn reduced_motion_can_arrive_mid_sequence() {
        let state = OpeningState::start(false)
            .on(Input::ImagesLoaded)
            .on(Input::ReducedMotion);
        assert_eq!(state.phase(), Phase::CardsIn);
        assert_eq!(state.motion(), Motion::Fade);
    }

    #[test]
    fn a_seen_visit_skips_the_logo_and_fades_the_cards_in_when_ready() {
        let state = OpeningState::start(true);
        assert_eq!(state.phase(), Phase::Capped);
        assert!(state.header_shown());
        assert!(!state.logo_shown());
        assert!(!state.cards_shown());
        assert_eq!(state.motion(), Motion::Fade);
        let state = state.on(Input::ImagesLoaded);
        assert_eq!(state.phase(), Phase::Settled);
        assert!(state.cards_shown());
        assert_eq!(state.motion(), Motion::Fade);
        assert_eq!(state.landing(), FADE);
    }

    #[test]
    fn a_swoop_lands_in_its_own_time() {
        assert_eq!(OpeningState::start(false).landing(), SWOOP);
    }

    #[test]
    fn the_sphere_spreads_its_cards_evenly() {
        let all = spots(WIDE_CARDS);
        assert_eq!(all.len(), WIDE_CARDS);
        assert!(all.iter().all(|s| s.yaw >= -180.0 && s.yaw <= 180.0));
        assert!(all.iter().all(|s| s.pitch.abs() < 90.0));
        let above = all.iter().filter(|s| s.pitch > 0.0).count();
        assert_eq!(above, WIDE_CARDS / 2);
        assert!(all.iter().all(|s| s.art < ART.len()));
        let mut near = all.iter();
        let first = near.next().unwrap();
        assert!(
            near.all(|s| (s.yaw - first.yaw).abs() > 1.0 || (s.pitch - first.pitch).abs() > 1.0)
        );
    }

    #[test]
    fn no_cards_make_an_empty_sphere() {
        assert_eq!(spots(0).len(), 0);
    }
}
