"""The page Scotty reads: one deck, one section per size, today's order beside the new one."""

from html import escape

from orders import moved, movement, role_counts

STYLE = """
:root { color-scheme: light dark; --muted: light-dark(#5b6170, #9aa3b5); --up: light-dark(#17723b, #7fd6a0); }
body { font: 14px/1.5 "JetBrains Mono", ui-monospace, monospace; max-width: 72rem; margin: 2rem auto; padding: 0 1rem; }
h1 { font-size: 21px; } h2 { font-size: 18px; margin-top: 2.5rem; } h3 { font-size: 16px; margin-top: 1.5rem; }
table { border-collapse: collapse; width: 100%; } th { text-align: left; font-weight: 700; }
td, th { padding: .3rem .75rem .3rem 0; vertical-align: top; }
.sides { display: grid; grid-template-columns: 1fr 1fr; gap: 2rem; }
.muted, .roles { color: var(--muted); } .roles { display: block; font-size: 12px; }
.in { color: var(--up); font-weight: 700; } .scroll { overflow-x: auto; }
@media (max-width: 45rem) { .sides { grid-template-columns: 1fr; } }
"""


def roles_text(card):
    """A card's kinds in words."""
    names = [role.replace("_", " ") for role in card.roles]
    if card.is_land:
        names.insert(0, "land")
    if card.related:
        names.append("from past the commander's list")
    return ", ".join(names) or "no role"


def card_cell(card):
    """A card's name over its roles."""
    return f'{escape(card.name)}<span class="roles">{escape(roles_text(card))}</span>'


def table(head, rows):
    """A table from header words and rows of ready HTML cells."""
    top = "".join(f"<th>{escape(cell)}</th>" for cell in head)
    body = "".join("<tr>" + "".join(f"<td>{cell}</td>" for cell in row) + "</tr>" for row in rows)
    return f'<div class="scroll"><table><thead><tr>{top}</tr></thead><tbody>{body}</tbody></table></div>'


def number(value):
    """A count, or a pace with one decimal."""
    return "none set" if value is None else f"{value:.1f}".removesuffix(".0")


def standing_table(rows):
    """The deck's counts against its targets."""
    return table(
        ["Kind", "In the deck", "Target", "Where it should be by now", "Short by"],
        [
            [escape(r["label"]), number(r["held"]), number(r["target"]),
             "" if r["pace"] is None else number(r["pace"]), number(r["behind"]) if r["behind"] else ""]
            for r in rows
        ],
    )


def counts_table(left, right, names):
    """How many cards of each kind lead each order."""
    return table(
        ["In the first " + str(max(len(left), len(right))), *names],
        [[escape(label), str(a), str(b)]
         for (label, a), (_, b) in zip(role_counts(left), role_counts(right))],
    )


def order_section(before, after, top, names):
    """Two orders side by side, what moved, and what fell out."""
    rows, gone = movement(before, after, top)
    out = [counts_table(before[:top], after[:top], names)]
    lines = []
    for i in range(max(len(rows), min(top, len(before)))):
        left = card_cell(before[i]) if i < min(top, len(before)) else ""
        right, word = "", ""
        if i < len(rows):
            card, place, old = rows[i]
            right, word = card_cell(card), moved(place, old, top)
            if word.startswith(("in", "new")):
                word = f'<span class="in">{word}</span>'
        lines.append([str(i + 1), left, right, word])
    out.append(table(["", names[0], names[1], "Moved"], lines))
    if gone:
        items = "".join(
            f"<li>{escape(card.name)}, was {was}, "
            + ("out of the pile" if now is None else f"now {now}")
            + f' <span class="muted">({escape(roles_text(card))})</span></li>'
            for card, was, now in gone
        )
        out.append(f"<h3>Fell out of the first {top}</h3><ul>{items}</ul>")
    else:
        out.append(f"<p>The same {top} cards lead both.</p>")
    return "".join(out)


def hand_section(today, new):
    """The page each server really answered, shuffled, with the cards only one side served."""
    ids = [{card.oracle_id for card in side} for side in (today, new)]

    def side(title, cards, other):
        items = "".join(
            f"<li>{escape(c.name)}</li>" if c.oracle_id in other else f"<li><b>{escape(c.name)}</b></li>"
            for c in cards
        )
        return f"<div><h3>{title}</h3><ol>{items}</ol></div>"

    shared = len(ids[0] & ids[1])
    return (
        "<h3>As the app deals it</h3><p>Both sides shuffle the same way. "
        f"{shared} cards are in both hands. Bold is only in that one.</p>"
        f'<div class="sides">{side("Today", today, ids[1])}{side("New", new, ids[0])}</div>'
    )


def render(deck):
    """The whole page. `deck` holds title, commander, notes, and sections of (heading, html)."""
    notes = "".join(f"<li>{escape(note)}</li>" for note in deck["notes"])
    body = "".join(f"<h2>{escape(head)}</h2>{html}" for head, html in deck["sections"])
    title = escape(deck["title"])
    return (
        '<!DOCTYPE html><html lang="en"><head><meta charset="utf-8">'
        '<meta name="viewport" content="width=device-width, initial-scale=1">'
        f"<title>{title}, next card order</title><style>{STYLE}</style></head><body>"
        f'<h1>{title}</h1><p>{escape(deck["commander"])}</p><ul class="muted">{notes}</ul>{body}</body></html>\n'
    )
