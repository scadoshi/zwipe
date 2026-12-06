//! A card image keeps the card's box while its bytes download: a ghost at the image's own size
//! holds the box in the ghost fill, the image lies over it unseen, and once the image arrives
//! the ghost lies under it. Without it the box is the image's width and no height until the
//! load event, an empty column where the card will be. The Magic sheet's rules for it are in
//! `magic_rules.rs`.

const GOLDEN: &str = include_str!("html/flip_single.html");

#[test]
fn a_loading_image_draws_its_ghost_ahead_of_it_at_the_image_s_size() {
    assert!(
        GOLDEN.contains(r#"<div class="flip-face"><img class="card-image-ghost" src="data:image/svg+xml,%3Csvg xmlns=&#39;http://www.w3.org/2000/svg&#39; width=&#39;672&#39; height=&#39;936&#39;/%3E" alt="" draggable=false aria-hidden="true"/><img src="#),
        "{GOLDEN}"
    );
    assert!(GOLDEN.contains(r#"class="img-pending""#), "{GOLDEN}");
}
