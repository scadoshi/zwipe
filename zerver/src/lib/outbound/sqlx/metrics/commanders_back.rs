//! Taking undone commander swipes back out of the user's own outcome counts.
//!
//! A week, day or bucket row holds how many swipes went each way beside what
//! they came to, but not which outcomes were commanders. An undo names only the
//! commander, never when it was swiped, and one swiped on a server that counted
//! no commander outcome never reached the row. So a commander's outcome comes
//! off a row only where the swipe itself does: it never lowers a row the undo
//! takes no swipe from, and never goes below zero.

use chrono::{DateTime, NaiveDate, Utc};
use sqlx::{PgConnection, query};
use uuid::Uuid;

/// What a flush takes back of one swipe direction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Undone {
    /// Swipes that way, on every screen.
    pub(super) swipes: i64,
    /// The deck cards' outcomes among them.
    pub(super) cards: i64,
    /// The commanders' outcomes among them.
    pub(super) commanders: i64,
}

/// What a flush takes back, by direction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct SwipesBack {
    /// Right swipes: cards added, commanders picked.
    pub(super) right: Undone,
    /// Left swipes: cards and commanders skipped.
    pub(super) left: Undone,
    /// Up swipes: cards and commanders saved to a maybeboard.
    pub(super) up: Undone,
}

impl SwipesBack {
    /// Whether any commander's outcome is taken back.
    fn has_commanders(&self) -> bool {
        [self.right, self.left, self.up]
            .iter()
            .any(|undone| undone.commanders > 0)
    }
}

/// One row's swipes in a direction and the outcomes they came to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Held {
    swipes: i64,
    outcomes: i64,
}

/// The commander outcomes to take off each of `rows`, newest first.
///
/// The rows give up `undone`'s swipes and card outcomes newest first, as the
/// flush's own subtractions take them. A commander outcome then comes off what
/// the cards leave of a row, up to the swipes that row gives up.
fn commanders_off(rows: &[Held], undone: Undone) -> Vec<i64> {
    let mut left = undone;
    rows.iter()
        .map(|row| {
            let swipes = row.swipes.min(left.swipes);
            let cards = row.outcomes.min(left.cards);
            let commanders = row
                .outcomes
                .saturating_sub(cards)
                .min(swipes)
                .min(left.commanders);
            left = Undone {
                swipes: left.swipes.saturating_sub(swipes),
                cards: left.cards.saturating_sub(cards),
                commanders: left.commanders.saturating_sub(commanders),
            };
            commanders
        })
        .collect()
}

/// What comes off one table's rows, as the parallel arrays its update takes.
#[derive(Debug)]
struct Off<K> {
    keys: Vec<K>,
    added: Vec<i64>,
    skipped: Vec<i64>,
    maybed: Vec<i64>,
}

impl<K> Off<K> {
    /// Plans `back` over `rows`, newest first: each its key and its right, left
    /// and up counts.
    fn plan(rows: Vec<(K, [Held; 3])>, back: &SwipesBack) -> Self {
        let mut keys = Vec::with_capacity(rows.len());
        let (mut right, mut left, mut up) = (Vec::new(), Vec::new(), Vec::new());
        for (key, [row_right, row_left, row_up]) in rows {
            keys.push(key);
            right.push(row_right);
            left.push(row_left);
            up.push(row_up);
        }
        Self {
            keys,
            added: commanders_off(&right, back.right),
            skipped: commanders_off(&left, back.left),
            maybed: commanders_off(&up, back.up),
        }
    }
}

/// The commander outcomes a flush takes back, per row of each table.
#[derive(Debug)]
pub(super) struct CommandersBack {
    weeks: Off<NaiveDate>,
    days: Off<NaiveDate>,
    buckets: Off<DateTime<Utc>>,
}

impl CommandersBack {
    /// Reads the rows an undo reaches, as they stand before the flush subtracts
    /// anything, and plans what `back`'s commanders take from each. `None` when
    /// it takes no commander back.
    ///
    /// # Errors
    ///
    /// The database's error.
    pub(super) async fn plan(
        conn: &mut PgConnection,
        user_id: Uuid,
        back: &SwipesBack,
    ) -> Result<Option<Self>, sqlx::Error> {
        if !back.has_commanders() {
            return Ok(None);
        }
        let held = |swipes: i64, outcomes: i64| Held { swipes, outcomes };
        let weeks = query!(
            r#"SELECT week_start, swipes_right, swipes_left, swipes_up, added, skipped, maybed
               FROM user_week_signal
               WHERE user_id = $1
                 AND week_start >= (date_trunc('week', now() AT TIME ZONE 'utc'))::date - 7
               ORDER BY week_start DESC"#,
            user_id,
        )
        .fetch_all(&mut *conn)
        .await?
        .into_iter()
        .map(|row| {
            let counts = [
                held(row.swipes_right.into(), row.added.into()),
                held(row.swipes_left.into(), row.skipped.into()),
                held(row.swipes_up.into(), row.maybed.into()),
            ];
            (row.week_start, counts)
        })
        .collect();
        let days = query!(
            r#"SELECT day, swipes_right, swipes_left, swipes_up, added, skipped, maybed
               FROM user_daily_activity
               WHERE user_id = $1 AND day >= (NOW() AT TIME ZONE 'UTC')::date - 1
               ORDER BY day DESC"#,
            user_id,
        )
        .fetch_all(&mut *conn)
        .await?
        .into_iter()
        .map(|row| {
            let counts = [
                held(row.swipes_right, row.added),
                held(row.swipes_left, row.skipped),
                held(row.swipes_up, row.maybed),
            ];
            (row.day, counts)
        })
        .collect();
        let buckets = query!(
            r#"SELECT bucket, swipes_right, swipes_left, swipes_up, added, skipped, maybed
               FROM user_activity_buckets
               WHERE user_id = $1
                 AND bucket >= ((now() AT TIME ZONE 'UTC')::date - 1)::timestamp AT TIME ZONE 'UTC'
               ORDER BY bucket DESC"#,
            user_id,
        )
        .fetch_all(&mut *conn)
        .await?
        .into_iter()
        .map(|row| {
            let counts = [
                held(row.swipes_right, row.added),
                held(row.swipes_left, row.skipped),
                held(row.swipes_up, row.maybed),
            ];
            (row.bucket, counts)
        })
        .collect();
        Ok(Some(Self {
            weeks: Off::plan(weeks, back),
            days: Off::plan(days, back),
            buckets: Off::plan(buckets, back),
        }))
    }

    /// Takes the planned outcomes off the rows, after the flush's own
    /// subtractions.
    ///
    /// # Errors
    ///
    /// The database's error.
    pub(super) async fn take(
        &self,
        conn: &mut PgConnection,
        user_id: Uuid,
    ) -> Result<(), sqlx::Error> {
        query!(
            r#"UPDATE user_week_signal s
               SET added = s.added - o.added, skipped = s.skipped - o.skipped,
                   maybed = s.maybed - o.maybed
               FROM UNNEST($2::date[], $3::int8[], $4::int8[], $5::int8[])
                    AS o(week_start, added, skipped, maybed)
               WHERE s.user_id = $1 AND s.week_start = o.week_start
                 AND o.added + o.skipped + o.maybed > 0"#,
            user_id,
            &self.weeks.keys,
            &self.weeks.added,
            &self.weeks.skipped,
            &self.weeks.maybed,
        )
        .execute(&mut *conn)
        .await?;
        query!(
            r#"UPDATE user_daily_activity a
               SET added = a.added - o.added, skipped = a.skipped - o.skipped,
                   maybed = a.maybed - o.maybed
               FROM UNNEST($2::date[], $3::int8[], $4::int8[], $5::int8[])
                    AS o(day, added, skipped, maybed)
               WHERE a.user_id = $1 AND a.day = o.day
                 AND o.added + o.skipped + o.maybed > 0"#,
            user_id,
            &self.days.keys,
            &self.days.added,
            &self.days.skipped,
            &self.days.maybed,
        )
        .execute(&mut *conn)
        .await?;
        query!(
            r#"UPDATE user_activity_buckets b
               SET added = b.added - o.added, skipped = b.skipped - o.skipped,
                   maybed = b.maybed - o.maybed
               FROM UNNEST($2::timestamptz[], $3::int8[], $4::int8[], $5::int8[])
                    AS o(bucket, added, skipped, maybed)
               WHERE b.user_id = $1 AND b.bucket = o.bucket
                 AND o.added + o.skipped + o.maybed > 0"#,
            user_id,
            &self.buckets.keys,
            &self.buckets.added,
            &self.buckets.skipped,
            &self.buckets.maybed,
        )
        .execute(&mut *conn)
        .await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What comes off `rows`, newest first, each (swipes, outcomes).
    fn off<const N: usize>(
        rows: [(i64, i64); N],
        [swipes, cards, commanders]: [i64; 3],
    ) -> Vec<i64> {
        let rows = rows.map(|(swipes, outcomes)| Held { swipes, outcomes });
        commanders_off(
            &rows,
            Undone {
                swipes,
                cards,
                commanders,
            },
        )
    }

    #[test]
    fn an_undo_takes_the_commander_off_the_row_its_swipe_leaves() {
        assert_eq!(off([(3, 3), (5, 5)], [1, 0, 1]), [1, 0]);
        assert_eq!(off([(0, 0), (5, 5)], [1, 0, 1]), [0, 1], "past midnight");
        assert_eq!(off([(1, 1), (5, 5)], [2, 0, 2]), [1, 1], "across it");
    }

    #[test]
    fn a_swipe_whose_outcome_never_counted_leaves_other_rows_alone() {
        assert_eq!(off([(1, 0), (5, 5)], [1, 0, 1]), [0, 0]);
        assert_eq!(off([(0, 0), (0, 0)], [1, 0, 1]), [0, 0]);
        assert_eq!(off([], [1, 0, 1]), Vec::<i64>::new());
    }

    #[test]
    fn a_card_undone_beside_it_comes_first() {
        assert_eq!(off([(2, 1), (5, 5)], [2, 1, 1]), [0, 0]);
        assert_eq!(off([(2, 2), (5, 5)], [2, 1, 1]), [1, 0]);
    }
}
