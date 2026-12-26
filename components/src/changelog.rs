//! Shared changelog rendering.
//!
//! The release history, rendered identically on the website (`zite`) and in the
//! app (`zwiper`). The data lives in `zwipe_core::content::changelog` (pure, so
//! the server can serve it too); this crate owns the rendering and styling so
//! the surfaces never drift. Each consumer wraps the two components in its
//! own chrome (a page with nav/footer on the web, the About screen in the app).
//! Styling is in `assets/magic.css`.
//!
//! Every client draws [`Changelog`], which takes the changelog as a prop. Each
//! starts it at the copy compiled into the binary ([`HttpChangelog::current`]),
//! so zite's prerender holds the whole history, then fetches `/api/changelog`
//! once and passes the server's copy in when it differs
//! (`zwipe_ui::changelog::ChangelogCache`), so new entries appear without a
//! redeploy or an app resubmit. A failed fetch leaves the compiled copy.
//!
//! The filing (where each release goes, which chips each row holds, what a
//! filter shows) is zwipe-ui's `changelog`, which every client shares; this
//! module draws it. The chips narrow the list as a tree. The first row is Latest and then each
//! year, newest first; picking a year adds a row of its months, and picking a
//! month adds a row of its minor versions (`1.12` for 1.12.0 to 1.12.2), so
//! the row stays short however many patches ship. Picking a minor shows its
//! releases in that month. Latest, the default, shows the upcoming
//! release, the newest shipped one, and the one the stores serve when the web
//! is ahead of it; each carries its tags (Upcoming, Web, Mobile, Web and Mobile
//! on a release both serve; see [`Tag`]). The upcoming release counts in the
//! newest shipped month. The day comes from [`HttpRelease::released_on`], which
//! also reads the display string an older server sends; a release whose day
//! cannot be read goes under a last "Earlier" chip rather than vanishing.
//!
//! Every release carries an id from its version ([`anchor_id`], `v1-12-1` for
//! 1.12.1). zite links each version heading to it and passes the URL fragment
//! in as `anchor`, which selects the chips down to that release's minor; zite
//! then scrolls the release into view.
//!
//! The chips and the releases are two components, [`ChangelogFilters`] and
//! [`ChangelogReleases`], sharing a `Signal<Filter>` the caller owns. The
//! whole changelog is a feed on the page color: no panel, no cards, each
//! release a section under a window-wide rule. zite, the web app and the app
//! draw the same feed; only the page around it differs. A click anywhere on a
//! version's header shuts its notes, and [`ChangelogCollapseAll`], at the
//! end of the Changelog title, shuts or opens them
//! all; the caller owns the [`CollapseSet`] the two share.

use std::ptr;

use dioxus::prelude::*;
use orangui::{CollapseAll, CollapseBody, CollapseHeader, CollapseSet, use_collapse_set};
use zwipe_core::http::contracts::changelog::HttpChangelog;
pub use zwipe_ui::changelog::Filter;
use zwipe_ui::changelog::{Listed, Tag, listed, minors, months, visible, years};

use crate::entry_ease::{EntryEase, EntryPhase};

/// The label of the chip that goes back to [`Filter::Latest`].
const LATEST_LABEL: &str = "Latest";

/// One chip: its label, whether it lights up, and what clicking it selects.
/// Clicking the deepest lit chip goes up a level; clicking any other chip
/// selects it, which clears the levels below.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Chip {
    label: String,
    selected: bool,
    target: Filter,
}

/// The chip rows for a selection: Latest and the years (Earlier last, when
/// any release landed there), then the selected year's months, then the
/// selected month's minor versions.
fn chip_rows(listed: &[Listed<'_>], selection: &Filter) -> Vec<Vec<Chip>> {
    let chip = |label: String, own: Filter, lit: bool| Chip {
        label,
        selected: lit,
        target: if lit && own == *selection {
            own.parent()
        } else {
            own
        },
    };

    let mut first = vec![chip(
        LATEST_LABEL.to_string(),
        Filter::Latest,
        *selection == Filter::Latest,
    )];
    first.extend(years(listed).into_iter().map(|(year, label)| {
        let lit = selection.year() == Some(year.as_str());
        chip(label, Filter::Year(year), lit)
    }));
    let mut rows = vec![first];

    let Some(year) = selection.year() else {
        return rows;
    };
    rows.push(
        months(listed, year)
            .into_iter()
            .map(|(month, label)| {
                let lit = selection.month() == Some(month.as_str());
                let own = Filter::Month {
                    year: year.to_string(),
                    month,
                };
                chip(label, own, lit)
            })
            .collect(),
    );

    let Some(month) = selection.month() else {
        return rows;
    };
    rows.push(
        minors(listed, month)
            .into_iter()
            .map(|minor| {
                let lit = selection.minor() == Some(minor.as_str());
                let own = Filter::Minor {
                    year: year.to_string(),
                    month: month.to_string(),
                    minor: minor.clone(),
                };
                chip(minor, own, lit)
            })
            .collect(),
    );
    rows
}

/// The release a link from another screen (Home's What's new) asked the next [`Changelog`] to
/// open at, as an [`anchor_id`]. The changelog takes it on mount, so it opens there once.
static OPEN_AT: GlobalSignal<Option<String>> = Signal::global(|| None);

/// Polls a few frames for the release `__ID__` names, since the chips' pick redraws the list
/// after the first render, then scrolls it to the top of the view.
const SCROLL_TO_RELEASE_JS: &str = "(function seek(tries) { const el = document.getElementById('__ID__'); if (el) { el.scrollIntoView({ block: 'start' }); } else if (tries > 0) { requestAnimationFrame(() => seek(tries - 1)); } })(30);";

/// Asks the next [`Changelog`] to open at `version`'s release: its chips select down to that
/// release and it scrolls into view.
pub(crate) fn open_changelog_at(version: &str) {
    *OPEN_AT.write() = Some(anchor_id(version));
}

/// The element id of a release's section: `v` and the version with its dots as
/// dashes, `v1-12-1` for 1.12.1, so it needs no escaping in a CSS selector.
pub(crate) fn anchor_id(version: &str) -> String {
    format!("v{}", version.replace('.', "-"))
}

/// The selection down to the minor of the release `fragment` names, in that
/// release's month. Takes the fragment with or without its `#`. `None` when
/// no release has that anchor.
fn anchor_selection(fragment: &str, listed: &[Listed<'_>]) -> Option<Filter> {
    let fragment = fragment.strip_prefix('#').unwrap_or(fragment);
    listed
        .iter()
        .find(|item| anchor_id(&item.release.version) == fragment)
        .map(Listed::minor_filter)
}

/// The changelog's title, over the chips.
const TITLE: &str = "Changelog";

/// The whole changelog every client draws, as a feed on the page color: the title with the
/// client's version and Collapse all, the chip rows, then the releases under it. Draws `data`,
/// which a client starts at the compiled copy and swaps for the server's when its fetch brings a
/// different one (`zwipe_ui::changelog::ChangelogCache`); the chips' pick and the open releases
/// live here, so a swap redraws the list in place.
#[component]
pub fn Changelog(
    data: HttpChangelog,
    /// The release the page's URL fragment names, selected once read.
    #[props(default)]
    anchor: Option<String>,
    /// Whether each release's version links to its anchor.
    #[props(default)]
    link_versions: bool,
    /// How many releases show before "Show more", all when `None`.
    #[props(default)]
    page_size: Option<usize>,
    /// The client's own version, a chip beside the title; none on zite.
    #[props(default)]
    version: Option<String>,
    /// Whether the title is the page's `h1`, for a page with no other heading; else an `h2`
    /// under the screen's own title.
    #[props(default)]
    title_h1: bool,
) -> Element {
    let selection = use_signal(|| Filter::Latest);
    // A release another screen asked for, taken once so a later visit opens at the top.
    let open_at = use_hook(|| OPEN_AT.write().take());
    use_effect({
        let open_at = open_at.clone();
        move || {
            if let Some(id) = open_at.as_deref() {
                document::eval(&SCROLL_TO_RELEASE_JS.replace("__ID__", id));
            }
        }
    });
    let anchor = anchor.or(open_at);
    // Every release starts open; a header or Collapse all shuts them.
    let collapse = use_collapse_set();
    let revealed: Revealed = use_signal(|| None);
    rsx! {
        div { class: "changelog",
            div { class: "changelog-head",
                if title_h1 {
                    h1 { class: "changelog-title", {TITLE} }
                } else {
                    h2 { class: "changelog-title", {TITLE} }
                }
                if let Some(version) = version {
                    span { class: "stat-chip stat-chip-muted", "{version}" }
                }
                ChangelogCollapseAll {
                    data: data.clone(),
                    selection,
                    set: collapse,
                    page_size,
                    revealed,
                }
            }
            ChangelogFilters { data: data.clone(), selection, anchor }
            ChangelogReleases {
                data,
                selection,
                collapse,
                link_versions,
                page_size,
                revealed,
                version_h2: title_h1,
            }
        }
    }
}

/// The chip rows that narrow the release list, under the Changelog title, drawn for the [`Filter`] in `selection`, which [`ChangelogReleases`] reads. Starts wherever the caller
/// started the signal, [`Filter::Latest`] as a rule.
///
/// `data` defaults to the compiled-in changelog; pass a fetched
/// [`HttpChangelog`] to render a server-updated copy. `anchor` is a release id
/// (see [`anchor_id`]) to select down to; an unknown one leaves the
/// selection alone.
#[component]
pub fn ChangelogFilters(
    #[props(default = HttpChangelog::current())] data: HttpChangelog,
    mut selection: Signal<Filter>,
    #[props(default)] anchor: Option<String>,
) -> Element {
    let listed = listed(&data);
    let target = anchor
        .as_deref()
        .and_then(|fragment| anchor_selection(fragment, &listed));
    use_effect(use_reactive!(|target| {
        if let Some(target) = target {
            selection.set(target);
        }
    }));

    let chip_rows = chip_rows(&listed, &selection());

    rsx! {
        div { class: "changelog-filters",
            for (r , row) in chip_rows.into_iter().enumerate() {
                div { key: "{r}", class: "changelog-filter",
                    for chip in row {
                        {
                            let Chip { label, selected, target } = chip;
                            rsx! {
                                button {
                                    key: "{label}",
                                    class: if selected { "chip selected" } else { "chip" },
                                    onclick: move |_| selection.set(target.clone()),
                                    "{label}"
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// How far "Show more" has opened a capped release list: the selection it was pressed under and
/// how many releases that selection then shows. `None`, or a different selection, is one page.
pub type Revealed = Signal<Option<(Filter, usize)>>;

/// How many releases a list capped at `page_size` shows for `selection`: one page, or what a
/// "Show more" under that same selection revealed. `None` when the list has no cap.
fn page_cap(
    page_size: Option<usize>,
    revealed: Option<&(Filter, usize)>,
    selection: &Filter,
) -> Option<usize> {
    page_size.map(|page| match revealed {
        Some((filter, count)) if filter == selection => *count,
        Some(_) | None => page,
    })
}

/// The versions on screen for `selection`, newest first: the ones it shows, cut to `cap`. Collapse
/// all covers these, so its key reads Expand all exactly when every release on screen is shut.
fn collapse_keys(data: &HttpChangelog, selection: &Filter, cap: Option<usize>) -> Vec<String> {
    visible(&listed(data), selection)
        .iter()
        .take(cap.unwrap_or(usize::MAX))
        .map(|item| item.release.version.clone())
        .collect()
}

/// The Collapse all icon for a changelog, for the caller to put at the right
/// end of its Changelog title row. `set` is the one the caller hands
/// [`ChangelogReleases`]; it covers every release on screen, so pass the same `page_size` and
/// `revealed` too.
#[component]
pub fn ChangelogCollapseAll(
    #[props(default = HttpChangelog::current())] data: HttpChangelog,
    selection: Signal<Filter>,
    set: CollapseSet,
    #[props(default)] page_size: Option<usize>,
    #[props(default)] revealed: Option<Revealed>,
) -> Element {
    let current = selection();
    let revealed = revealed.and_then(|revealed| revealed());
    let cap = page_cap(page_size, revealed.as_ref(), &current);
    let keys = collapse_keys(&data, &current, cap);
    rsx! {
        if !keys.is_empty() {
            CollapseAll { set, keys }
        }
    }
}

/// The newest-first list of the releases `selection` shows, each a section
/// of the feed with its version as a heading (`h2` with `version_h2`, else
/// `h3`), its date, its tags and its notes. `data` is the same copy [`ChangelogFilters`] draws.
/// `link_versions` makes each version heading a link to its release. `collapse`
/// holds which releases are shut; a click anywhere on a release's header
/// opens or shuts it, and [`ChangelogCollapseAll`] over the same set shuts
/// or opens them all.
/// `page_size` caps the list at that many releases, with a "Show more"
/// button under it that reveals that many more; a new selection starts
/// back at one page. `None` shows every release. `revealed` holds how far Show more has gone,
/// shared with [`ChangelogCollapseAll`]; without it the list keeps its own. Releases Show more
/// reveals while every one on screen is shut come in shut too.
#[component]
pub fn ChangelogReleases(
    #[props(default = HttpChangelog::current())] data: HttpChangelog,
    selection: Signal<Filter>,
    collapse: CollapseSet,
    #[props(default)] link_versions: bool,
    #[props(default)] page_size: Option<usize>,
    #[props(default)] revealed: Option<Revealed>,
    #[props(default)] version_h2: bool,
) -> Element {
    let own: Revealed = use_signal(|| None);
    let mut revealed = revealed.unwrap_or(own);
    let listed = listed(&data);
    let current = selection();
    let mut shown = visible(&listed, &current);
    let cap = page_cap(page_size, revealed().as_ref(), &current);
    let more = cap.filter(|&cap| shown.len() > cap);
    // The releases on screen, and the next page's, for Show more to shut as it reveals them while
    // every one on screen is shut.
    let version = |item: &Listed<'_>| item.release.version.clone();
    let on_screen: Vec<String> = shown
        .iter()
        .take(cap.unwrap_or(usize::MAX))
        .map(version)
        .collect();
    let next_page: Vec<String> = match (cap, page_size) {
        (Some(cap), Some(page)) => shown.iter().skip(cap).take(page).map(version).collect(),
        (Some(_) | None, _) => Vec::new(),
    };
    if let Some(cap) = cap {
        shown.truncate(cap);
    }
    // Every listed release keeps its slot, shown or not, so a filter change
    // toggles cards in place.
    // A release past the first page grows in as Show more reveals it, so what sits below slides
    // down instead of jumping.
    let place = |item: &Listed<'_>| shown.iter().position(|s| ptr::eq(s.release, item.release));
    // Included in each release's key so switching filters remounts the visible
    // releases, replaying their ease-in animation.
    let filter_key = format!("{current:?}");

    rsx! {
        div { class: "changelog-releases",
            for (item , release) in listed.iter().map(|item| (item, item.release)) {
                if let Some(place) = place(item) {
                    EntryEase {
                        key: "{filter_key}-{release.version}",
                        phase: if page_size.is_some_and(|page| place >= page) {
                            EntryPhase::Entering
                        } else {
                            EntryPhase::Settled
                        },
                        Release {
                            set: collapse,
                            version: release.version.clone(),
                            date: (!release.date.is_empty()).then(|| release.date.clone()),
                            tags: item.tags.clone(),
                            entries: release.entries.clone(),
                            link: link_versions,
                            h2: version_h2,
                        }
                    }
                }
            }
            if let (Some(cap), Some(page)) = (more, page_size) {
                button {
                    class: "chip changelog-more",
                    onclick: move |_| {
                        let mut set = collapse;
                        if set.all_shut(on_screen.iter().map(String::as_str)) {
                            set.collapse_all(next_page.iter().map(String::as_str));
                        }
                        revealed.set(Some((current.clone(), cap.saturating_add(page))));
                        // The button sits after the releases it reveals, so focus left on it, or
                        // dropped with it, would Tab past them.
                        if let Some(first) = next_page.first() {
                            document::eval(&focus_revealed_js(&anchor_id(first)));
                        }
                    },
                    "Show more"
                }
            }
        }
    }
}

/// Script that waits for the release with anchor `id` to mount, then focuses its first key (the
/// caret, then the version link), so the next Tab walks on through what Show more revealed.
fn focus_revealed_js(id: &str) -> String {
    format!(
        "(() => {{ let tries = 0; const go = () => {{ const key = document.getElementById('{id}')?.querySelector('button, a[href]'); if (key) {{ key.focus({{ preventScroll: true }}); return; }} if (++tries < 20) requestAnimationFrame(go); }}; requestAnimationFrame(go); }})();"
    )
}

/// One release of the feed: a header that opens and shuts the notes through
/// `set` (the caret, the version, the date, the tags), then the notes as a
/// list. With `link` the version links to the release's own anchor, and
/// following it leaves the notes open or shut as they were.
#[component]
fn Release(
    set: CollapseSet,
    version: String,
    date: Option<String>,
    tags: Vec<Tag>,
    entries: Vec<String>,
    link: bool,
    h2: bool,
) -> Element {
    let id = anchor_id(&version);
    let label = if link {
        rsx! {
            a {
                href: "#{id}",
                onclick: |event: MouseEvent| event.stop_propagation(),
                "{version}"
            }
        }
    } else {
        rsx! { "{version}" }
    };
    rsx! {
        section { class: "changelog-release", id,
            CollapseHeader {
                set,
                section: version.clone(),
                label: version.clone(),
                class: "changelog-release-head collapse-header-quiet",
                if h2 {
                    h2 { class: "changelog-version", {label} }
                } else {
                    h3 { class: "changelog-version", {label} }
                }
                if let Some(date) = date {
                    span { class: "changelog-date", "{date}" }
                }
                for tag in tags {
                    span {
                        class: if tag == Tag::Upcoming { "changelog-tag upcoming" } else { "changelog-tag" },
                        {tag.label()}
                    }
                }
            }
            CollapseBody { set, section: version,
                ul { class: "changelog-notes",
                    for entry in entries {
                        li { "{entry}" }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use zwipe_core::content::changelog::MOBILE_STORE_VERSION;
    use zwipe_core::http::contracts::changelog::HttpRelease;
    use zwipe_ui::changelog::{EARLIER_LABEL, minor_of};

    use super::*;

    fn release(version: &str, date: &str) -> HttpRelease {
        HttpRelease {
            version: version.to_string(),
            date: date.to_string(),
            released_on: None,
            entries: Vec::new(),
        }
    }

    fn changelog(upcoming: &[&str], releases: &[(&str, &str)]) -> HttpChangelog {
        HttpChangelog {
            upcoming: upcoming
                .iter()
                .map(|version| release(version, ""))
                .collect(),
            releases: releases
                .iter()
                .map(|(version, date)| release(version, date))
                .collect(),
        }
    }

    /// Dec 2026 into Jan 2027, with an upcoming release.
    fn two_years() -> HttpChangelog {
        changelog(
            &["1.16.0"],
            &[
                ("1.15.1", "Jan 20, 2027"),
                ("1.15.0", "Jan 4, 2027"),
                ("1.14.2", "Dec 30, 2026"),
                ("1.14.1", "Dec 9, 2026"),
                ("1.14.0", "Nov 2, 2026"),
            ],
        )
    }

    #[test]
    fn show_more_focuses_the_first_revealed_releases_key() {
        let js = focus_revealed_js(&anchor_id("1.27.0"));
        assert!(js.contains("document.getElementById('v1-27-0')"), "{js}");
        assert!(js.contains("querySelector('button, a[href]')"), "{js}");
    }

    fn year(year: &str) -> Filter {
        Filter::Year(year.to_string())
    }

    fn month(year: &str, month: &str) -> Filter {
        Filter::Month {
            year: year.to_string(),
            month: month.to_string(),
        }
    }

    fn minor(year: &str, month: &str, minor: &str) -> Filter {
        Filter::Minor {
            year: year.to_string(),
            month: month.to_string(),
            minor: minor.to_string(),
        }
    }

    fn labels(row: &[Chip]) -> Vec<&str> {
        row.iter().map(|chip| chip.label.as_str()).collect()
    }

    fn lit(rows: &[Vec<Chip>]) -> Vec<&str> {
        rows.iter()
            .flatten()
            .filter(|chip| chip.selected)
            .map(|chip| chip.label.as_str())
            .collect()
    }

    fn shown<'a>(data: &'a HttpChangelog, selection: &Filter) -> Vec<&'a str> {
        visible(&listed(data), selection)
            .into_iter()
            .map(|item| item.release.version.as_str())
            .collect()
    }

    fn rows(data: &HttpChangelog, selection: &Filter) -> Vec<Vec<Chip>> {
        chip_rows(&listed(data), selection)
    }

    #[test]
    fn collapse_all_covers_every_release_the_selection_shows() {
        let data = two_years();
        assert_eq!(
            collapse_keys(&data, &Filter::Latest, None),
            ["1.16.0", "1.15.1"]
        );
        assert_eq!(
            collapse_keys(&data, &year("2026"), None),
            ["1.14.2", "1.14.1", "1.14.0"]
        );
    }

    #[test]
    fn collapse_all_covers_only_the_releases_on_screen() {
        let data = two_years();
        let cap = page_cap(Some(2), None, &year("2026"));
        assert_eq!(
            collapse_keys(&data, &year("2026"), cap),
            ["1.14.2", "1.14.1"]
        );
    }

    #[test]
    fn a_reveal_holds_only_under_its_own_selection() {
        let revealed = (year("2026"), 4);
        assert_eq!(page_cap(Some(2), Some(&revealed), &year("2026")), Some(4));
        assert_eq!(page_cap(Some(2), Some(&revealed), &Filter::Latest), Some(2));
        assert_eq!(page_cap(None, Some(&revealed), &year("2026")), None);
    }

    #[test]
    fn latest_shows_upcoming_and_the_newest_release() {
        let data = two_years();
        let rows = rows(&data, &Filter::Latest);
        assert_eq!(rows.len(), 1);
        assert_eq!(labels(&rows[0]), ["Latest", "2027", "2026"]);
        assert_eq!(lit(&rows), ["Latest"]);
        assert_eq!(shown(&data, &Filter::Latest), ["1.16.0", "1.15.1"]);
    }

    #[test]
    fn one_year_still_gets_a_year_chip() {
        let one_year = changelog(&[], &[("1.14.1", "Dec 9, 2026"), ("1.14.0", "Nov 2, 2026")]);
        let chips = rows(&one_year, &Filter::Latest);
        assert_eq!(labels(&chips[0]), ["Latest", "2026"]);
        let data = HttpChangelog::current();
        // Upcoming, the newest shipped, and the store's release when the web is ahead of it.
        let web_ahead = data
            .releases
            .first()
            .is_some_and(|r| r.version != MOBILE_STORE_VERSION.to_string());
        assert_eq!(
            shown(&data, &Filter::Latest).len(),
            data.upcoming.len() + 1 + usize::from(web_ahead)
        );
    }

    #[test]
    fn a_year_adds_its_months_and_shows_the_year() {
        let data = two_years();
        let rows = rows(&data, &year("2026"));
        assert_eq!(rows.len(), 2);
        assert_eq!(labels(&rows[1]), ["Dec", "Nov"]);
        assert_eq!(lit(&rows), ["2026"]);
        assert_eq!(shown(&data, &year("2026")), ["1.14.2", "1.14.1", "1.14.0"]);
    }

    #[test]
    fn upcoming_counts_in_the_newest_month() {
        let data = two_years();
        let rows = rows(&data, &month("2027", "2027-01"));
        assert_eq!(rows.len(), 3);
        assert_eq!(labels(&rows[1]), ["Jan"]);
        assert_eq!(labels(&rows[2]), ["1.16", "1.15"]);
        assert_eq!(lit(&rows), ["2027", "Jan"]);
    }

    #[test]
    fn a_month_adds_its_minors_and_shows_the_month() {
        let data = two_years();
        let selection = month("2026", "2026-12");
        let rows = rows(&data, &selection);
        assert_eq!(labels(&rows[2]), ["1.14"]);
        assert_eq!(shown(&data, &selection), ["1.14.2", "1.14.1"]);
    }

    #[test]
    fn a_minor_shows_its_patches_in_that_month() {
        let data = two_years();
        let selection = minor("2026", "2026-12", "1.14");
        let rows = rows(&data, &selection);
        assert_eq!(rows.len(), 3);
        assert_eq!(lit(&rows), ["2026", "Dec", "1.14"]);
        assert_eq!(shown(&data, &selection), ["1.14.2", "1.14.1"]);
        // 1.14.0 shipped in November, so it shows under November's 1.14.
        assert_eq!(shown(&data, &minor("2026", "2026-11", "1.14")), ["1.14.0"]);
    }

    #[test]
    fn the_compiled_in_months_list_each_minor_once() {
        let data = HttpChangelog::current();
        // The newest month holds the upcoming release, so its minor leads.
        let all = listed(&data);
        let newest = all[0].minor_filter().parent();
        let rows = chip_rows(&all, &newest);
        let minors = labels(&rows[2]);
        assert_eq!(minors.first(), Some(&minor_of(&all[0].release.version)));
        assert!(minors.iter().all(|label| label.matches('.').count() == 1));
        let unique: std::collections::BTreeSet<&str> = minors.iter().copied().collect();
        assert_eq!(unique.len(), minors.len());
    }

    #[test]
    fn higher_chips_clear_the_levels_below() {
        let data = two_years();
        let rows = rows(&data, &minor("2026", "2026-12", "1.14"));
        // Latest, the other year, the lit year, the other month.
        assert_eq!(rows[0][0].target, Filter::Latest);
        assert_eq!(rows[0][1].target, year("2027"));
        assert_eq!(rows[0][2].target, year("2026"));
        assert_eq!(rows[1][1].target, month("2026", "2026-11"));
        assert_eq!(rows[1][0].target, month("2026", "2026-12"));
    }

    #[test]
    fn the_deepest_lit_chip_goes_up_a_level() {
        let data = two_years();
        let rows_v = rows(&data, &minor("2026", "2026-12", "1.14"));
        assert_eq!(rows_v[2][0].target, month("2026", "2026-12"));
        let rows_m = rows(&data, &month("2026", "2026-12"));
        assert_eq!(rows_m[1][0].target, year("2026"));
        let rows_y = rows(&data, &year("2026"));
        assert_eq!(rows_y[0][2].target, Filter::Latest);
        let rows_l = rows(&data, &Filter::Latest);
        assert_eq!(rows_l[0][0].target, Filter::Latest);
    }

    #[test]
    fn the_compiled_in_history_has_its_months() {
        let data = HttpChangelog::current();
        let rows = rows(&data, &year("2026"));
        // Newer months join the front as releases ship; these are the history.
        let months = labels(&rows[1]);
        assert!(
            months.ends_with(&["Oct", "Sep", "Aug", "Jul", "Jun"]),
            "months {months:?}"
        );
    }

    #[test]
    fn unreadable_dates_go_under_a_last_earlier_chip() {
        let data = changelog(
            &[],
            &[
                ("1.3.0", "Jan 3, 2027"),
                ("1.2.0", "someday"),
                ("1.1.0", "Sep 3, 2026"),
            ],
        );
        let earlier = rows(&data, &Filter::Latest)[0][3].target.clone();
        let chips = rows(&data, &earlier);
        assert_eq!(labels(&chips[0]), ["Latest", "2027", "2026", EARLIER_LABEL]);
        assert_eq!(shown(&data, &earlier), ["1.2.0"]);
        let readable = rows(&two_years(), &Filter::Latest);
        assert!(!labels(&readable[0]).contains(&EARLIER_LABEL));
    }

    #[test]
    fn anchor_ids_are_selector_safe() {
        assert_eq!(anchor_id("1.12.1"), "v1-12-1");
        assert_eq!(anchor_id("1.0.10"), "v1-0-10");
    }

    #[test]
    fn an_anchor_selects_down_to_its_minor() {
        let data = two_years();
        let all = listed(&data);
        assert_eq!(
            anchor_selection("#v1-14-1", &all),
            Some(minor("2026", "2026-12", "1.14"))
        );
        assert_eq!(
            anchor_selection("v1-16-0", &all),
            Some(minor("2027", "2027-01", "1.16"))
        );
        let current = HttpChangelog::current();
        assert_eq!(
            anchor_selection("v1-9-1", &listed(&current)),
            Some(minor("2026", "2026-08", "1.9"))
        );
    }

    #[test]
    fn an_unknown_anchor_selects_nothing() {
        let data = HttpChangelog::current();
        let all = listed(&data);
        assert_eq!(anchor_selection("", &all), None);
        assert_eq!(anchor_selection("v9-9-9", &all), None);
        assert_eq!(anchor_selection("1.12.1", &all), None);
    }
}
