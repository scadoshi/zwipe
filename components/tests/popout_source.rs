//! A popout's source hides in the frame the popout starts growing from it. The Year chip, like
//! every kit chip, transitions all its properties, so without this it stays drawn under the
//! growing box for its 0.2s while the two shapes overlap.

const SCREENS_B: &str = include_str!("../assets/screens/screens-b.css");

#[test]
fn the_source_hides_with_no_transition() {
    assert!(
        SCREENS_B.contains(".popout-source {\n    visibility: hidden;\n    transition: none;\n}"),
        "the source hides at once"
    );
}
