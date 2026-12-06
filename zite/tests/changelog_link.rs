//! zwipe.net's Changelog's first address, /changelog, moves to /about/changelog/ for good at the
//! host, and the sitemap lists only the new address. The page's place on the site is tested where
//! the About page renders (`src/pages/about.rs`).

/// Cloudflare Pages' redirects, served from the site's root.
const REDIRECTS: &str = include_str!("../public/_redirects");
/// The sitemap `build.rs` writes.
const SITEMAP: &str = include_str!("../public/sitemap.xml");

#[test]
fn the_changelog_s_old_address_moves_under_about_for_good() {
    let rules: Vec<Vec<&str>> = REDIRECTS
        .lines()
        .filter(|line| !line.starts_with('#') && !line.trim().is_empty())
        .map(|line| line.split_whitespace().collect())
        .collect();
    for from in ["/changelog", "/changelog/"] {
        assert!(
            rules.contains(&vec![from, "/about/changelog/", "301"]),
            "{from} answers 301: {rules:?}"
        );
    }
    assert!(SITEMAP.contains("<loc>https://zwipe.net/about/changelog/</loc>"));
    assert!(!SITEMAP.contains("<loc>https://zwipe.net/changelog/</loc>"));
}
