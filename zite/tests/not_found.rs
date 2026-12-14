//! zwipe.net answers a path it has no page for with its not-found page and a 404: the build moves
//! the prerendered not-found page to the top-level `404.html`, which Cloudflare Pages serves with
//! that status. Pages stops falling back to the site's shell once `404.html` exists, so the
//! per-token pages get a Function that serves the shell with a 200, and the router's client-side
//! redirects answer as 301s from `_redirects`.

const WORKFLOW: &str = include_str!("../../.github/workflows/deploy-zite.yml");
const REDIRECTS: &str = include_str!("../public/_redirects");

#[test]
fn the_build_makes_the_not_found_page_the_site_s_404_html() {
    let ssg = WORKFLOW
        .find("dx build --release --platform web --ssg")
        .expect("the SSG build");
    let moved = WORKFLOW
        .find(r#"mv "$public/404/index.html" "$public/404.html""#)
        .expect("the not-found page moves to 404.html");
    assert!(ssg < moved, "after the SSG writes it");
    assert!(
        !WORKFLOW.contains("rm -f site/404.html"),
        "nothing drops it"
    );
}

#[test]
fn the_router_s_redirects_answer_as_301s() {
    for line in [
        "/discord /community/ 301",
        "/guides/suggested-commanders /guides/playstyle/ 301",
        "/changelog /about/changelog/ 301",
    ] {
        assert!(REDIRECTS.contains(line), "{line}");
    }
}

#[test]
fn every_set_page_answers_with_the_shell_and_a_200() {
    const SET_FUNCTION: &str = include_str!("../functions/sets/[code].js");
    const SITEMAP: &str = include_str!("../public/sitemap.xml");
    const MAIN: &str = include_str!("../src/main.rs");
    const ROBOTS: &str = include_str!("../public/robots.txt");
    assert!(
        SET_FUNCTION.contains(r#"const SHELL = "/sets/_shell/";"#)
            && SET_FUNCTION.contains("status: 200"),
        "a set's page is served the prerendered set page shell with a 200"
    );
    assert!(
        MAIN.contains(r#"const SET_SHELL_PATH: &str = "/sets/_shell/";"#),
        "the build prerenders the shell where the function looks for it"
    );
    assert!(
        ROBOTS.contains("Disallow: /sets/_shell/"),
        "search stays out of the shell"
    );
    assert!(
        SITEMAP.contains("<loc>https://zwipe.net/sets/</loc>"),
        "the prerendered Sets list is in the sitemap"
    );
}
