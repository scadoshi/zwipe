//! Table rows for a stylesheet's guarded declarations, shared by the crates' stylesheet guard
//! tests through `#[path]`. A row names the block a rule sits in, one line of the rule's
//! selector, what the rule must hold, and why.

/// What a guarded rule holds.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Want {
    /// Some rule for the selector declares this.
    Has(&'static str),
    /// No rule for the selector mentions this.
    Lacks(&'static str),
}

/// One guarded rule: the opening of every block it may sit in (`""` for the whole sheet), one
/// line of its selector, what it must hold, and why.
pub(crate) type Row = (&'static str, &'static str, Want, &'static str);

/// The text of every block in `css` that opens with `within`, up to the block's closing brace
/// at the start of a line. An empty `within` is the whole sheet.
fn blocks<'css>(css: &'css str, within: &str) -> Vec<&'css str> {
    if within.is_empty() {
        return vec![css];
    }
    css.match_indices(within)
        .filter_map(|(at, _)| {
            let block = css.get(at..)?;
            Some(
                block
                    .split_once("\n}\n")
                    .map_or(block, |(inside, _)| inside),
            )
        })
        .collect()
}

/// The declarations of every rule in `block` that has a selector line reading `selector`: the
/// whole selector, or one of a list's lines.
fn rules<'css>(block: &'css str, selector: &str) -> Vec<&'css str> {
    let listed = format!("{selector},");
    let opening = format!("{selector} {{");
    let mut bodies = Vec::new();
    let mut offset = 0_usize;
    for line in block.split_inclusive('\n') {
        let text = line.trim();
        if text == selector || text == listed || text == opening {
            let body = block
                .get(offset..)
                .and_then(|rest| rest.split_once('{'))
                .and_then(|(_, rest)| rest.split_once('}'))
                .map(|(declarations, _)| declarations);
            bodies.extend(body);
        }
        offset = offset.saturating_add(line.len());
    }
    bodies
}

/// Checks every row of `rows` against `css`, named `sheet` in failures.
pub(crate) fn check(sheet: &str, css: &str, rows: &[Row]) {
    for &(within, selector, want, why) in rows {
        let bodies: Vec<&str> = blocks(css, within)
            .into_iter()
            .flat_map(|block| rules(block, selector))
            .collect();
        assert!(!bodies.is_empty(), "{sheet}: no rule `{selector}` ({why})");
        match want {
            Want::Has(declaration) => assert!(
                bodies.iter().any(|body| body.contains(declaration)),
                "{sheet}: `{selector}` lacks `{declaration}` ({why}): {bodies:?}"
            ),
            Want::Lacks(text) => assert!(
                bodies.iter().all(|body| !body.contains(text)),
                "{sheet}: `{selector}` sets `{text}` ({why}): {bodies:?}"
            ),
        }
    }
}
