//! A sheet's or drawer's body is the sheet's own panel color, as the kit draws it: nothing here
//! paints `.sheet-content`, so its title bar and body read as one panel split only by the rule
//! under the title.

const SHEETS: [(&str, &str); 3] = [
    ("screens-a", include_str!("../assets/screens/screens-a.css")),
    ("screens-b", include_str!("../assets/screens/screens-b.css")),
    ("filter", include_str!("../assets/filter.css")),
];

#[test]
fn no_sheet_body_takes_a_fill_of_its_own() {
    for (name, sheet) in SHEETS {
        for block in sheet.split('}') {
            let Some((selector, body)) = block.split_once('{') else {
                continue;
            };
            let paints = body.contains("background-color") || body.contains("background:");
            for one in selector.rsplit(',').map(str::trim) {
                let ends_on_body =
                    one.ends_with(".sheet-content") || one.ends_with(".sheet-content)");
                assert!(
                    !(paints && ends_on_body),
                    "{name}.css paints a sheet body: {one}"
                );
            }
        }
    }
}
