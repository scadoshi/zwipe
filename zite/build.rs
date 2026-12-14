//! Build script: checks `GUIDE_SLUGS` against the guides in zwipe-core's `content::guides`
//! and writes `public/sitemap.xml`.

#![expect(
    clippy::expect_used,
    reason = "a build script fails the build by panicking"
)]

/// Public base URL. Must match the release `WEB_BASE` in zwipe-core's
/// `domain::site` (build scripts can't import the lib, so this is the one
/// mirrored literal).
const WEB_BASE: &str = "https://zwipe.net";

/// Every prerendered, indexable route with its sitemap hints. Kept here as the
/// single source of truth so `public/sitemap.xml` can't drift from the routes
/// the way a hand-edited file does. Dynamic routes (`/verify/:token`, `/confirm-email/:token`,
/// `/reset/:token`) are excluded: robots.txt `Disallow`s them. So are `/download/ios` and
/// `/download/android`, which only send the visitor on to the stores. So is each `/sets/:code`:
/// the set list comes from the API, which the build doesn't call, and a Pages Function serves them the shell. Each path ends in `/`, the form the host serves
/// a prerendered page at.
/// `(path, changefreq, priority)`.
const ROUTES: &[(&str, &str, &str)] = &[
    ("/", "weekly", "1.0"),
    ("/guides/", "weekly", "0.8"),
    ("/about/", "monthly", "0.7"),
    ("/about/changelog/", "weekly", "0.6"),
    ("/contribute/", "monthly", "0.6"),
    ("/community/", "monthly", "0.5"),
    ("/sets/", "weekly", "0.6"),
    ("/privacy/", "yearly", "0.3"),
];

/// Guide article slugs, each rendered at `/guides/<slug>/` by `GuidePage`.
/// Checked against `GUIDES` in zwipe-core's `content/guides/mod.rs` at build time by
/// [`assert_guide_slugs_match`], so a new guide can't quietly miss the sitemap.
const GUIDE_SLUGS: &[&str] = &[
    "getting-started",
    "swipe-to-build",
    "remove-cards",
    "swipe-memory",
    "filtering",
    "organize-and-browse",
    "deck-card-list",
    "card-search",
    "sets",
    "synergy",
    "commander-and-formats",
    "commander-maybeboard",
    "playstyle",
    "commander-suggestions",
    "activity",
    "budgeting",
    "land-targets",
    "deck-tags",
    "oracle-tags",
    "oracle-tag-dictionary",
    "card-roles",
    "tags-roles-and-oracle-tags",
    "deck-mvps",
    "share-your-deck",
    "deck-stats",
    "import-export",
    "keyboard-shortcuts",
];

fn main() {
    assert_guide_slugs_match();
    generate_sitemap();
}

/// Fail the build if [`GUIDE_SLUGS`] drifts from the `GUIDES` array. A guide
/// missing here is invisible to search engines, and the omission is silent:
/// the page still renders, so nothing else catches it.
fn assert_guide_slugs_match() {
    const CONTENT: &str = "../zwipe-core/src/content/guides/mod.rs";
    println!("cargo:rerun-if-changed={CONTENT}");
    let src = std::fs::read_to_string(CONTENT).expect("failed to read guides content.rs");

    let mut defined: Vec<&str> = src
        .split("slug: \"")
        .skip(1)
        .filter_map(|rest| rest.split('"').next())
        .collect();
    defined.sort_unstable();
    defined.dedup();

    let mut listed: Vec<&str> = GUIDE_SLUGS.to_vec();
    listed.sort_unstable();

    let missing: Vec<&&str> = defined.iter().filter(|s| !listed.contains(s)).collect();
    let extra: Vec<&&str> = listed.iter().filter(|s| !defined.contains(s)).collect();
    assert!(
        missing.is_empty() && extra.is_empty(),
        "GUIDE_SLUGS is out of sync with GUIDES in {CONTENT}.\n  \
         missing from the sitemap: {missing:?}\n  \
         listed but not a real guide: {extra:?}"
    );
}

fn generate_sitemap() {
    use std::fmt::Write as _;

    let mut xml = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\">\n",
    );
    for (path, changefreq, priority) in ROUTES {
        write!(
            xml,
            "  <url>\n    <loc>{WEB_BASE}{path}</loc>\n    \
             <changefreq>{changefreq}</changefreq>\n    \
             <priority>{priority}</priority>\n  </url>\n",
        )
        .expect("writing to a String cannot fail");
    }
    for slug in GUIDE_SLUGS {
        write!(
            xml,
            "  <url>\n    <loc>{WEB_BASE}/guides/{slug}/</loc>\n    \
             <changefreq>monthly</changefreq>\n    \
             <priority>0.6</priority>\n  </url>\n",
        )
        .expect("writing to a String cannot fail");
    }
    xml.push_str("</urlset>\n");

    std::fs::write("public/sitemap.xml", xml).expect("failed to write public/sitemap.xml");
    println!("cargo:rerun-if-changed=build.rs");
}
