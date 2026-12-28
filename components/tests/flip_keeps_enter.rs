//! Enter on Flip or Meld turns the card, as Space does. A featured card on a phone opens its
//! details on Enter and holds both buttons, so each keeps Enter from the card around it.

const BUTTONS: &str = include_str!("../src/card_face_buttons.rs");

#[test]
fn flip_and_meld_keep_enter_from_the_card_around_them() {
    for button in ["fn flip_button(", "fn meld_button("] {
        let (_, body) = BUTTONS
            .split_once(button)
            .expect("the button is drawn here");
        let own = body.split("\npub(crate) fn ").next().unwrap_or(body);
        assert!(own.contains("onkeydown: keep_enter_here,"), "{button}");
    }
}
