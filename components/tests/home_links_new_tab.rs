//! Home's links leave a click with Cmd, Ctrl, Shift or Alt held to the browser, which opens a new tab.

/// Each group of Home that links somewhere, with its source.
const LINKS: [(&str, &str); 3] = [
    ("Activity", include_str!("../src/home_counts.rs")),
    ("Playstyle", include_str!("../src/home_colors.rs")),
    ("Explore", include_str!("../src/home_explore.rs")),
];

#[test]
fn a_modified_click_on_home_s_links_is_the_browser_s() {
    for (link, source) in LINKS {
        assert!(source.contains("if follows_here(&e) {"), "{link}");
        assert!(!source.contains("prevent_default()"), "{link}");
    }
}
