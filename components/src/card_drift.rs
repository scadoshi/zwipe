//! A dimmed drift of card art behind a screen, for the sign-in screens.
//!
//! The screen draws first, and the drift eases in once every image has
//! loaded, so it is never a field of empty tiles; if one image fails it stays
//! hidden. A phone gets half the art. It is pure decoration: hidden from
//! assistive tech, fixed behind the page so it moves nothing, and still under
//! reduced motion (the rules are in `magic.css`).

use dioxus::prelude::*;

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

/// The narrowest window that gets all the art; a narrower one gets half.
const WIDE: &str = "(min-width: 900px)";

/// The drift. Fixed behind its page, so mount it once in the layout.
#[component]
pub fn CardDrift() -> Element {
    let mut count = use_signal(|| 0usize);
    let mut loaded = use_signal(|| 0usize);
    let mut failed = use_signal(|| false);
    use_effect(move || {
        spawn(async move {
            let mut query = document::eval(&format!("dioxus.send(matchMedia('{WIDE}').matches);"));
            let wide = query.recv::<bool>().await.unwrap_or(false);
            count.set(if wide { ART.len() } else { ART.len() / 2 });
        });
    });
    // Drawn twice, so the loop has no seam.
    let tiles = count().saturating_mul(2);
    let ready = tiles > 0 && loaded() >= tiles && !failed();
    rsx! {
        if tiles > 0 {
            div { class: "card-drift", "aria-hidden": "true", "data-ready": "{ready}",
                div { class: "card-drift-field",
                    for (n , src) in ART.iter().take(count()).cycle().take(tiles).enumerate() {
                        img {
                            key: "{n}",
                            class: "card-drift-tile",
                            src: *src,
                            alt: "",
                            draggable: false,
                            onload: move |_| loaded += 1,
                            onerror: move |_| failed.set(true),
                        }
                    }
                }
            }
        }
    }
}
