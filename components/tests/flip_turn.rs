//! A card that turns (Flip or Meld) shows only its forward spin (QW293). Its shadow and any ring
//! sit on the sides that turn, never on the box they turn in, so nothing stays behind the card
//! while it spins; a meld half turns onto its melded card through the same turn as Flip; a flip
//! card (layout "flip") counts its halves the one way every site shares.

const SHEETS: [(&str, &str); 8] = [
    ("deck_page.css", include_str!("../assets/deck_page.css")),
    ("magic.css", include_str!("../assets/magic.css")),
    ("card_lift.css", include_str!("../assets/card_lift.css")),
    ("guides.css", include_str!("../assets/guides.css")),
    (
        "screens/base.css",
        include_str!("../assets/screens/base.css"),
    ),
    (
        "screens/components.css",
        include_str!("../assets/screens/components.css"),
    ),
    (
        "screens/screens-a.css",
        include_str!("../assets/screens/screens-a.css"),
    ),
    (
        "screens/screens-b.css",
        include_str!("../assets/screens/screens-b.css"),
    ),
];

/// Every `(selector, body)` pair of a sheet, nested rules included.
fn rules(css: &str) -> Vec<(String, String)> {
    let mut plain = String::new();
    let mut rest = css;
    while let Some(start) = rest.find("/*") {
        plain.push_str(&rest[..start]);
        rest = rest[start..]
            .split_once("*/")
            .map_or("", |(_, after)| after);
    }
    plain.push_str(rest);
    let css = plain.as_str();
    let mut out = Vec::new();
    let mut stack: Vec<(String, String)> = Vec::new();
    let mut prelude = String::new();
    for ch in css.chars() {
        match ch {
            '{' => {
                stack.push((prelude.trim().to_string(), String::new()));
                prelude.clear();
            }
            '}' => {
                if let Some(done) = stack.pop() {
                    out.push(done);
                }
                prelude.clear();
            }
            _ => {
                if let Some(top) = stack.last_mut() {
                    top.1.push(ch);
                }
                prelude.push(ch);
            }
        }
    }
    out
}

/// Whether `selector`'s subject, its last compound, is the face a card turns in.
fn targets_flip_face(selector: &str) -> bool {
    selector
        .rsplit([' ', '>', '+', '~'])
        .find(|part| !part.is_empty())
        .is_some_and(|subject| subject.contains(".flip-face"))
}

#[test]
fn no_shadow_or_ring_stays_on_the_box_a_card_turns_in() {
    for (name, css) in SHEETS {
        for (selectors, body) in rules(css) {
            for selector in selectors.split(',').map(str::trim) {
                if !targets_flip_face(selector) {
                    continue;
                }
                for line in body.split(';').map(str::trim) {
                    if let Some(shadow) = line.strip_prefix("box-shadow:") {
                        let shadow = shadow.trim();
                        assert!(
                            shadow == "none" || shadow.starts_with("var(--face-shadow"),
                            "{name}: `{selector}` casts `{shadow}` from the box a card turns in; set `--face-shadow` so the turning sides cast it"
                        );
                    }
                    if let Some(outline) = line.strip_prefix("outline:") {
                        let lifted = format!("{selector}:has(> .two-sided)");
                        let turning_drops_it = rules(css).iter().any(|(other, body)| {
                            other.split(',').map(str::trim).any(|o| o == lifted)
                                && body.contains("outline: none")
                        });
                        assert!(
                            outline.trim() == "none" || turning_drops_it,
                            "{name}: `{selector}` rings the box a card turns in; drop it for `{lifted}` and ring the turning sides"
                        );
                    }
                    assert!(
                        !line.starts_with("border:") || line.ends_with("none"),
                        "{name}: `{selector}` draws a border on the box a card turns in"
                    );
                }
            }
        }
    }
}

#[test]
fn a_meld_half_turns_onto_its_melded_card() {
    for (name, src) in [
        ("card_stack.rs", include_str!("../src/card_stack.rs")),
        ("card_row.rs", include_str!("../src/card_row.rs")),
        (
            "flippable_card_image.rs",
            include_str!("../src/flippable_card_image.rs"),
        ),
    ] {
        assert!(
            src.contains("meld.turn(") && src.contains("two_sided("),
            "{name} must draw a meld half and its melded card as one card that turns (MeldToggle::turn)"
        );
    }
}

#[test]
fn every_flip_counts_a_flip_card_s_halves_the_shared_way() {
    for (name, src) in [
        ("card_lift.rs", include_str!("../src/card_lift.rs")),
        (
            "card_face_buttons.rs",
            include_str!("../src/card_face_buttons.rs"),
        ),
        (
            "flippable_card_image.rs",
            include_str!("../src/flippable_card_image.rs"),
        ),
        ("printing_face.rs", include_str!("../src/printing_face.rs")),
    ] {
        assert!(
            src.contains("turn_faces"),
            "{name} offers Flip without zwipe_ui::card::turn::turn_faces, so a flip card (layout \"flip\") gets no Flip there"
        );
    }
}
