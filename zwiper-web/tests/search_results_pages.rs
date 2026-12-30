//! The card search's results page, on the web and in the app: a next page that fails ends the
//! list on its line with Retry.

/// Both clients' card search results, the web's first.
const SEARCH: [&str; 2] = [
    include_str!("../src/lib/inbound/screens/search.rs"),
    include_str!("../../zwiper/src/lib/inbound/screens/card/search.rs"),
];

/// `source` with each run of whitespace as one space, so a check doesn't hang on line breaks.
fn on_one_line(source: &str) -> String {
    source.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[test]
fn a_failed_next_page_ends_the_list_on_its_line_with_retry() {
    for source in SEARCH {
        assert!(on_one_line(source).contains(
            "if page_failed { LoadFailed { message: card_results::MORE_FAILED, \
             on_retry: move |()| dispatch(Action::Retry), } } else if has_more { ListEnd {} }"
        ));
    }
}
