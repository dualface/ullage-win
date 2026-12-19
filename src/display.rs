//! How a card row reads on the floating window: which words, which colour,
//! and how many bar cells. The card model says what a row means; the rules
//! here are the window's own.

use std::collections::HashSet;

use ullage_cli::usage_view::{Reading, Severity, UsageCard, UsageNotice, UsageRow};

use crate::theme::Role;

/// Cells in the progress bar of a card row.
pub const BAR_CELLS: u8 = 10;

/// A reading split into the faint prefix and the coloured value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReadingText {
    pub prefix: Option<&'static str>,
    pub value: String,
    pub color: Role,
}

/// A progress bar: how many of its cells are filled, from the right, and in
/// which colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bar {
    pub filled: u8,
    pub color: Role,
}

pub fn severity_role(severity: Severity) -> Role {
    match severity {
        Severity::Ample => Role::Ample,
        Severity::Low => Role::Low,
        Severity::Critical => Role::Crit,
    }
}

/// The words and the colour of a row's reading.
pub fn reading_text(reading: &Reading, severity: Option<Severity>) -> ReadingText {
    let (prefix, value) = match reading {
        Reading::Remaining(text) => (None, text.clone()),
        Reading::UsedUp => (None, "0%".to_owned()),
        Reading::Used(text) | Reading::Counted(text) => (Some("used"), text.clone()),
        Reading::Balance(text) => (Some("balance"), text.clone()),
        Reading::Spent(text) => (None, text.clone()),
        Reading::Credits(text) => (Some("credits"), text.clone()),
        Reading::CreditsUnlimited => (None, "unlimited".to_owned()),
        Reading::Disabled => (None, "disabled".to_owned()),
    };
    let color = match (reading, severity) {
        (Reading::UsedUp, _) => Role::Crit,
        (Reading::CreditsUnlimited, _) => Role::Ample,
        (Reading::Disabled, _) => Role::Faint,
        (_, Some(severity)) => severity_role(severity),
        (_, None) => Role::Text,
    };
    ReadingText {
        prefix,
        value,
        color,
    }
}

/// The bar of a row, or `None` when the row has none.
/// The bar of `row` drawn with `cells` cells.
pub fn bar(row: &UsageRow, cells: u8) -> Option<Bar> {
    match row.reading {
        Reading::CreditsUnlimited => {
            return Some(Bar {
                filled: cells,
                color: Role::Ample,
            });
        }
        Reading::UsedUp => {
            return Some(Bar {
                filled: 0,
                color: Role::Crit,
            });
        }
        Reading::Balance(_) | Reading::Spent(_) | Reading::Disabled => return None,
        _ => {}
    }
    let ratio = row.remaining_ratio?;
    let filled = (ratio.clamp(0.0, 1.0) * f64::from(cells)).round() as u8;
    Some(Bar {
        filled,
        color: row.severity.map_or(Role::Text, severity_role),
    })
}

/// The time to the next fetch as `1m32s`: minutes without padding, seconds
/// padded to two digits.
pub fn countdown_label(seconds: u64) -> String {
    format!("{}m{:02}s", seconds / 60, seconds % 60)
}

/// The prefix ullage-cli puts on the rows of the Gemini models, which the
/// window leaves out: the card already says which subscription it is.
const GEMINI_PREFIX: &str = "Gemini Models ";
/// What the window calls the rows ullage-cli names `Claude and GPT models ...`.
const CLAUDE_AND_GPT_PREFIX: &str = "Claude and GPT models ";

/// The cards as the window shows them: some rows are hidden and some renamed.
/// - Claude shows only its weekly row once that one is used up, because
///   nothing else is usable then.
/// - Grok shows the shared usage pool, independent of product names.
/// - The rows of the Gemini models lose their `Gemini Models` prefix, and
///   the `Claude and GPT models` prefix reads `Claude`.
pub fn tidy_cards(mut cards: Vec<UsageCard>) -> Vec<UsageCard> {
    for card in &mut cards {
        match card.title.provider.as_str() {
            "claude" => hide_after_weekly_used_up(card),
            "grok" => keep_grok_usage(card),
            _ => {}
        }
        rename_gemini_rows(card);
    }
    cards
}

fn hide_after_weekly_used_up(card: &mut UsageCard) {
    let used_up = card
        .rows
        .iter()
        .any(|row| row.name == "weekly" && row.reading == Reading::UsedUp);
    if used_up {
        card.rows.retain(|row| row.name == "weekly");
    }
}

fn keep_grok_usage(card: &mut UsageCard) {
    // usage_view can omit either the period or the "usage" suffix
    // depending on which other metrics share the card.
    card.rows.retain_mut(|row| match row.name.as_str() {
        "usage" => true,
        // The pinned client renders monthly_pool literally, with the
        // window prefix still attached when it is the only row.
        "weekly"
        | "weekly-usage"
        | "monthly"
        | "monthly-usage"
        | "monthly pool"
        | "monthly  monthly pool" => {
            row.name = "usage".into();
            true
        }
        _ => false,
    });
    if card.rows.is_empty() && !card.notices.contains(&UsageNotice::NoMetrics) {
        card.notices.push(UsageNotice::NoMetrics);
    }
}

fn rename_gemini_rows(card: &mut UsageCard) {
    for row in &mut card.rows {
        if let Some(rest) = row.name.strip_prefix(GEMINI_PREFIX) {
            row.name = rest.to_owned();
        } else if let Some(rest) = row.name.strip_prefix(CLAUDE_AND_GPT_PREFIX) {
            row.name = format!("Claude {rest}");
        }
    }
}

/// Rows an expanded card draws.
///
/// A weekly quota that is used up hides the 5h limit of the same pool.
/// That session window cannot be spent, so the row would only repeat the
/// weekly one. Other weekly names, such as `Weekly Opus` or `weekly spend`,
/// are separate quotas and hide nothing.
pub(crate) fn shown_rows(card: &UsageCard) -> Vec<&UsageRow> {
    let exhausted = exhausted_weekly_pools(&card.rows);
    if exhausted.is_empty() {
        return card.rows.iter().collect();
    }
    card.rows
        .iter()
        .filter(|row| row_stays(&row.name, &exhausted))
        .collect()
}

fn exhausted_weekly_pools(rows: &[UsageRow]) -> HashSet<&str> {
    rows.iter()
        .filter(|row| quota_used_up(row))
        .filter_map(|row| weekly_pool(&row.name))
        .collect()
}

/// Used up when the reading says so, or when nothing of the quota is left.
fn quota_used_up(row: &UsageRow) -> bool {
    matches!(row.reading, Reading::UsedUp) || row.remaining_ratio.is_some_and(|ratio| ratio <= 0.0)
}

fn row_stays(name: &str, exhausted: &HashSet<&str>) -> bool {
    five_hour_pool(name).is_none_or(|pool| !exhausted.contains(pool))
}

/// Pool key of a weekly quota row. `""` is the account's own weekly window
/// (`weekly`, `weekly-usage`). A grouped window keeps the words before
/// ` weekly`, as in `Gemini Models weekly`.
fn weekly_pool(name: &str) -> Option<&str> {
    if name == "weekly" || name == "weekly-usage" {
        return Some("");
    }
    name.strip_suffix(" weekly").filter(|stem| !stem.is_empty())
}

/// Pool key of a 5h limit row. Extra metrics of the bare window (`5h-5.3`,
/// `5h auto`) share `""`. A grouped window keeps the words before ` 5h`.
fn five_hour_pool(name: &str) -> Option<&str> {
    if name == "5h" || name == "5h-usage" || name.starts_with("5h-") || name.starts_with("5h ") {
        return Some("");
    }
    if let Some(stem) = name.strip_suffix(" 5h").filter(|stem| !stem.is_empty()) {
        return Some(stem);
    }
    for marker in [" 5h-", " 5h "] {
        if let Some(index) = name.rfind(marker) {
            let stem = &name[..index];
            if !stem.is_empty() {
                return Some(stem);
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use ullage_cli::usage_view::UsageTitle;

    use super::*;

    fn row(reading: Reading, ratio: Option<f64>, severity: Option<Severity>) -> UsageRow {
        UsageRow {
            name: "5h".into(),
            reading,
            off: false,
            resets_in: None,
            remaining_ratio: ratio,
            severity,
        }
    }

    fn named_row(name: &str, reading: Reading) -> UsageRow {
        UsageRow {
            name: name.into(),
            reading,
            off: false,
            resets_in: None,
            remaining_ratio: None,
            severity: None,
        }
    }

    fn card_of(provider: &str, rows: &[(&str, Reading)]) -> UsageCard {
        UsageCard {
            title: UsageTitle {
                provider: provider.into(),
                plan: None,
                account: "a".into(),
                label: None,
            },
            rows: rows
                .iter()
                .map(|(name, reading)| named_row(name, reading.clone()))
                .collect(),
            notices: Vec::new(),
        }
    }

    fn names(card: &UsageCard) -> Vec<&str> {
        card.rows.iter().map(|row| row.name.as_str()).collect()
    }

    fn left() -> Reading {
        Reading::Remaining("40%".into())
    }

    #[test]
    fn claude_keeps_only_weekly_once_weekly_is_used_up() {
        let rows = [
            ("5h", left()),
            ("weekly", Reading::UsedUp),
            ("fable", left()),
        ];
        let cards = tidy_cards(vec![card_of("claude", &rows)]);
        assert_eq!(names(&cards[0]), ["weekly"]);
    }

    #[test]
    fn claude_keeps_every_row_while_weekly_has_quota() {
        let rows = [
            ("5h", Reading::UsedUp),
            ("weekly", left()),
            ("fable", left()),
        ];
        let cards = tidy_cards(vec![card_of("claude", &rows)]);
        assert_eq!(names(&cards[0]), ["5h", "weekly", "fable"]);
    }

    #[test]
    fn other_providers_keep_every_row_when_weekly_is_used_up() {
        let rows = [("5h", left()), ("weekly", Reading::UsedUp)];
        let cards = tidy_cards(vec![card_of("codex", &rows)]);
        assert_eq!(names(&cards[0]), ["5h", "weekly"]);
    }

    #[test]
    fn grok_shows_the_pool_in_both_views_regardless_of_product() {
        use crate::remote::limits::tests::{now, reading, snapshot, usage_mut, window};
        use ullage_cli::usage_view::usage_cards;
        use ullage_protocol::{
            ProviderId,
            UsageWindowKind::{Monthly, Weekly},
        };

        for (kind, pool_name, product) in [
            (Weekly, "weekly_pool", None),
            (Weekly, "weekly_pool", Some("product:GrokBuild")),
            (Weekly, "weekly_pool", Some("product:GrokBot")),
            (Monthly, "monthly_pool", None),
            (Monthly, "monthly_pool", Some("product:GrokBot")),
            (Monthly, "total", Some("product:GrokBuild")),
        ] {
            let mut pool = reading(pool_name);
            pool.limit = Some(100.0);
            pool.used = 2.0;
            let mut metrics = vec![pool];
            if let Some(name) = product {
                let mut detail = reading(name);
                detail.limit = Some(100.0);
                detail.used = 80.0;
                metrics.push(detail);
            }
            let mut period = window(kind, metrics);
            period.resets_at = Some(now() + chrono::Duration::hours(1));
            let mut account = snapshot("grok", vec![period]);
            usage_mut(&mut account).provider = ProviderId::new("grok");
            let cards = tidy_cards(usage_cards(&[account], now()));
            let card = &cards[0];
            assert_eq!(names(card), ["usage"], "{pool_name} {product:?}");
            assert!(card.notices.is_empty());
            let row = crate::compact::strip_row(card).unwrap();
            assert_eq!(row.reading, Reading::Remaining("98%".into()));
            assert_eq!(row.remaining_ratio, Some(0.98));
            assert_eq!(row.resets_in, Some(3600));
        }
    }

    #[test]
    fn grok_normalizes_period_labels_without_losing_used_up_state() {
        for name in ["weekly-usage", "monthly-usage", "monthly"] {
            let rows = [(name, Reading::UsedUp), ("Balance", left())];
            let cards = tidy_cards(vec![card_of("grok", &rows)]);
            assert_eq!(names(&cards[0]), ["usage"]);
            assert_eq!(cards[0].rows[0].reading, Reading::UsedUp);
        }
    }

    #[test]
    fn grok_without_usage_shows_no_rows_and_says_so() {
        let rows = [("GrokBuild", left()), ("GrokBot", left())];
        let cards = tidy_cards(vec![card_of("grok", &rows)]);
        assert!(cards[0].rows.is_empty());
        assert_eq!(cards[0].notices, [UsageNotice::NoMetrics]);
    }

    #[test]
    fn gemini_rows_lose_their_prefixes() {
        let rows = [
            ("Gemini Models weekly", left()),
            ("Gemini Models 5h", left()),
            ("Claude and GPT models weekly", left()),
        ];
        // The provider may be any agy instance.
        let cards = tidy_cards(vec![card_of("agy-2", &rows)]);
        assert_eq!(names(&cards[0]), ["weekly", "5h", "Claude weekly"]);
    }

    #[test]
    fn a_used_up_third_party_weekly_hides_its_5h_after_the_rename() {
        let rows = [
            ("Gemini Models weekly", left()),
            ("Gemini Models 5h", left()),
            ("Claude and GPT models weekly", Reading::UsedUp),
            ("Claude and GPT models 5h", left()),
        ];
        let card = tidy_cards(vec![card_of("agy", &rows)]).remove(0);
        let shown: Vec<&str> = shown_rows(&card).iter().map(|r| r.name.as_str()).collect();
        assert_eq!(shown, ["weekly", "5h", "Claude weekly"]);
    }

    #[test]
    fn remaining_reads_as_the_bare_number_in_the_severity_colour() {
        let text = reading_text(&Reading::Remaining("83%".into()), Some(Severity::Ample));
        assert_eq!(text.prefix, None);
        assert_eq!(text.value, "83%");
        assert_eq!(text.color, Role::Ample);
        let text = reading_text(&Reading::Remaining("<1%".into()), Some(Severity::Critical));
        assert_eq!((text.value.as_str(), text.color), ("<1%", Role::Crit));
    }

    #[test]
    fn used_up_reads_as_zero_percent_in_the_critical_colour() {
        let text = reading_text(&Reading::UsedUp, Some(Severity::Critical));
        assert_eq!(text.prefix, None);
        assert_eq!(text.value, "0%");
        assert_eq!(text.color, Role::Crit);
        // Even a row that carries no severity is critical.
        assert_eq!(reading_text(&Reading::UsedUp, None).color, Role::Crit);
    }

    #[test]
    fn other_readings_keep_a_faint_prefix() {
        let cases = [
            (Reading::Used("34%".into()), "used", "34%"),
            (Reading::Counted("12 of 50".into()), "used", "12 of 50"),
            (Reading::Balance("$12.50".into()), "balance", "$12.50"),
            (
                Reading::Credits("120 of 500".into()),
                "credits",
                "120 of 500",
            ),
        ];
        for (reading, prefix, value) in cases {
            let text = reading_text(&reading, None);
            assert_eq!(text.prefix, Some(prefix));
            assert_eq!(text.value, value);
            assert_eq!(text.color, Role::Text);
        }
        let spent = reading_text(&Reading::Spent("$3.20".into()), None);
        assert_eq!((spent.prefix, spent.value.as_str()), (None, "$3.20"));
    }

    #[test]
    fn unlimited_and_disabled_have_their_own_colours() {
        let unlimited = reading_text(&Reading::CreditsUnlimited, None);
        assert_eq!(unlimited.value, "unlimited");
        assert_eq!(unlimited.color, Role::Ample);
        let disabled = reading_text(&Reading::Disabled, None);
        assert_eq!(disabled.value, "disabled");
        assert_eq!(disabled.color, Role::Faint);
    }

    #[test]
    fn severity_colours_follow_the_three_levels() {
        assert_eq!(severity_role(Severity::Ample), Role::Ample);
        assert_eq!(severity_role(Severity::Low), Role::Low);
        assert_eq!(severity_role(Severity::Critical), Role::Crit);
        let low = reading_text(&Reading::Used("80%".into()), Some(Severity::Low));
        assert_eq!(low.color, Role::Low);
    }

    #[test]
    fn bar_fills_round_half_up_from_the_remaining_ratio() {
        let filled = |ratio: f64, cells: u8| {
            bar(
                &row(
                    Reading::Remaining("x".into()),
                    Some(ratio),
                    Some(Severity::of(ratio)),
                ),
                cells,
            )
            .unwrap()
            .filled
        };
        assert_eq!(filled(1.0, 10), 10);
        assert_eq!(filled(0.83, 10), 8);
        assert_eq!(filled(0.85, 10), 9);
        assert_eq!(filled(0.54, 10), 5);
        assert_eq!(filled(0.045, 10), 0);
        assert_eq!(filled(0.05, 10), 1);
        assert_eq!(filled(0.0, 10), 0);
        // Five cells: each is a fifth.
        assert_eq!(filled(1.0, 5), 5);
        assert_eq!(filled(0.73, 5), 4);
        assert_eq!(filled(0.69, 5), 3);
        assert_eq!(filled(0.09, 5), 0);
        assert_eq!(filled(0.1, 5), 1);
    }

    #[test]
    fn bar_takes_the_colour_of_the_reading() {
        let low = bar(
            &row(Reading::Used("80%".into()), Some(0.2), Some(Severity::Low)),
            BAR_CELLS,
        )
        .unwrap();
        assert_eq!((low.filled, low.color), (2, Role::Low));
    }

    #[test]
    fn a_used_up_weekly_pool_hides_only_its_five_hour_rows() {
        let open = row_names(vec![
            quota("5h", Reading::Remaining("40%".into()), Some(0.4)),
            quota("weekly", Reading::Remaining("12%".into()), Some(0.12)),
        ]);
        assert_eq!(open, ["5h", "weekly"]);

        let gone = row_names(vec![
            quota("5h", Reading::Remaining("40%".into()), Some(0.4)),
            quota("5h-5.3", Reading::Remaining("20%".into()), Some(0.2)),
            quota("5h auto", Reading::Remaining("30%".into()), Some(0.3)),
            quota("weekly", Reading::UsedUp, Some(0.0)),
            quota("weekly-5.3", Reading::Remaining("80%".into()), Some(0.8)),
            quota("Weekly Opus", Reading::UsedUp, Some(0.0)),
        ]);
        assert_eq!(gone, ["weekly", "weekly-5.3", "Weekly Opus"]);

        let by_ratio = row_names(vec![
            quota("5h-usage", Reading::Remaining("40%".into()), Some(0.4)),
            quota("weekly-usage", Reading::Remaining("0%".into()), Some(0.0)),
        ]);
        assert_eq!(by_ratio, ["weekly-usage"]);

        let groups = row_names(vec![
            quota(
                "Gemini Models 5h",
                Reading::Remaining("75%".into()),
                Some(0.75),
            ),
            quota(
                "Gemini Models 5h-auto",
                Reading::Remaining("10%".into()),
                Some(0.1),
            ),
            quota("Gemini Models weekly", Reading::UsedUp, Some(0.0)),
            quota(
                "Claude and GPT models 5h",
                Reading::Remaining("90%".into()),
                Some(0.9),
            ),
            quota(
                "Claude and GPT models weekly",
                Reading::Remaining("50%".into()),
                Some(0.5),
            ),
        ]);
        assert_eq!(
            groups,
            [
                "Gemini Models weekly",
                "Claude and GPT models 5h",
                "Claude and GPT models weekly",
            ]
        );

        let spend = row_names(vec![
            quota("5h", Reading::Remaining("40%".into()), Some(0.4)),
            quota("weekly spend", Reading::UsedUp, None),
        ]);
        assert_eq!(spend, ["5h", "weekly spend"]);
    }

    fn quota(name: &str, reading: Reading, ratio: Option<f64>) -> UsageRow {
        let mut row = row(reading, ratio, None);
        row.name = name.into();
        row
    }

    fn row_names(rows: Vec<UsageRow>) -> Vec<String> {
        let card = UsageCard {
            title: ullage_cli::usage_view::UsageTitle {
                provider: "p".into(),
                plan: None,
                account: "a".into(),
                label: None,
            },
            rows,
            notices: Vec::new(),
        };
        shown_rows(&card)
            .into_iter()
            .map(|row| row.name.clone())
            .collect()
    }

    #[test]
    fn unlimited_is_a_full_ample_bar_and_used_up_an_empty_critical_one() {
        let full = bar(&row(Reading::CreditsUnlimited, None, None), BAR_CELLS).unwrap();
        assert_eq!((full.filled, full.color), (10, Role::Ample));
        let empty = bar(
            &row(Reading::UsedUp, Some(0.0), Some(Severity::Critical)),
            BAR_CELLS,
        )
        .unwrap();
        assert_eq!((empty.filled, empty.color), (0, Role::Crit));
    }

    #[test]
    fn rows_without_a_ratio_have_no_bar() {
        assert_eq!(
            bar(&row(Reading::Balance("$1".into()), None, None), BAR_CELLS),
            None
        );
        assert_eq!(
            bar(&row(Reading::Spent("$1".into()), None, None), BAR_CELLS),
            None
        );
        assert_eq!(bar(&row(Reading::Disabled, None, None), BAR_CELLS), None);
        assert_eq!(
            bar(&row(Reading::Credits("5".into()), None, None), BAR_CELLS),
            None
        );
        assert_eq!(
            bar(&row(Reading::Remaining("-".into()), None, None), BAR_CELLS),
            None
        );
    }

    #[test]
    fn countdown_pads_seconds_and_not_minutes() {
        assert_eq!(countdown_label(92), "1m32s");
        assert_eq!(countdown_label(120), "2m00s");
        assert_eq!(countdown_label(0), "0m00s");
        assert_eq!(countdown_label(9), "0m09s");
    }
}
