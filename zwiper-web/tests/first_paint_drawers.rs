//! A drawer drawn before the stylesheets are in is hidden by the page's own head. Without its
//! rule, Safari's engine paints the closed drawers over the page and slides them away as the sheets land.

#[test]
fn the_head_hides_a_closed_drawer() {
    let html = include_str!("../index.html");
    let head = html.split("</style>").next().unwrap_or_default();
    let rule = head
        .split_once(":where(.bottom-sheet:not(.show)) {")
        .and_then(|(_, rest)| rest.split_once('}'))
        .map(|(body, _)| body.trim());
    assert_eq!(rule, Some("visibility: hidden;"));
}
