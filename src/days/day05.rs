use std::collections::HashSet;

use crate::day::Day;

pub struct Day05;

#[derive(Clone, Debug, PartialEq)]
enum Button {
    /// `[A]`: append the digits of A. `shift` is 10 to the number of digits.
    Append { digits: u64, shift: u64 },
    /// `[*A]`
    Multiply(u64),
    /// `[/A]`, rounding down.
    Divide(u64),
    /// `[A->B]` where A and B are single digits.
    ReplaceDigit { from: u64, to: u64 },
    /// `[A->B]` where A or B has several digits.
    ReplaceText { from: String, to: String },
    /// `[oct]`
    Octal,
    /// `[bksp]`
    Backspace,
}

impl Button {
    fn press(&self, value: u64) -> u64 {
        match self {
            // Appending to 0 replaces it, which the arithmetic already does.
            Button::Append { digits, shift } => value * shift + digits,
            Button::Multiply(by) => value * by,
            Button::Divide(by) => value / by,
            Button::ReplaceDigit { from, to } => replace_digit(value, *from, *to),
            Button::ReplaceText { from, to } => value
                .to_string()
                .replace(from, to)
                .parse()
                .expect("replacing digits with digits leaves a number"),
            Button::Octal => octal_digits(value),
            Button::Backspace => value / 10,
        }
    }
}

/// Replaces every decimal digit `from` in `value` with `to`.
fn replace_digit(value: u64, from: u64, to: u64) -> u64 {
    if value == 0 {
        // The display shows a single 0, which is a digit like any other.
        return if from == 0 { to } else { 0 };
    }

    let mut rest = value;
    let mut result = 0;
    let mut place = 1;
    while rest > 0 {
        let digit = rest % 10;
        result += place * if digit == from { to } else { digit };
        place *= 10;
        rest /= 10;
    }
    result
}

/// The digits of `value` written in base 8, read back as a decimal number.
fn octal_digits(value: u64) -> u64 {
    let mut rest = value;
    let mut result = 0;
    let mut place = 1;
    while rest > 0 {
        result += place * (rest & 7);
        place *= 10;
        rest >>= 3;
    }
    result
}

fn number(text: &str) -> u64 {
    text.parse()
        .unwrap_or_else(|_| panic!("button number {text:?} is not a number"))
}

fn parse(input: &str) -> Vec<Button> {
    input
        .split(['[', ']'])
        .map(str::trim)
        .filter(|label| !label.is_empty())
        .map(|label| {
            if label == "oct" {
                Button::Octal
            } else if label == "bksp" {
                Button::Backspace
            } else if let Some(by) = label.strip_prefix('*') {
                Button::Multiply(number(by))
            } else if let Some(by) = label.strip_prefix('/') {
                Button::Divide(number(by))
            } else if let Some((from, to)) = label.split_once("->") {
                if from.len() == 1 && to.len() == 1 {
                    Button::ReplaceDigit {
                        from: number(from),
                        to: number(to),
                    }
                } else {
                    // Checked here so that pressing it cannot fail.
                    number(from);
                    number(to);
                    Button::ReplaceText {
                        from: from.to_string(),
                        to: to.to_string(),
                    }
                }
            } else {
                Button::Append {
                    digits: number(label),
                    shift: 10u64.pow(label.len() as u32),
                }
            }
        })
        .collect()
}

/// Slots in the stack table of values seen. It is kept at most half full.
const SLOTS: usize = 2048;

/// Sum of every distinct value reachable from 0 in at most `presses` presses.
///
/// Works outwards one press at a time, pressing every button only on the
/// values first reached by the previous press; a value reached again later
/// can lead nowhere new. Values seen are kept in a small hash table on the
/// stack. Returns `None` if there are more values than the table holds.
fn sum_reachable(buttons: &[Button], presses: usize) -> Option<u64> {
    // Each slot holds a value plus one, so zero means empty.
    let mut seen = [0u64; SLOTS];
    let mut values = [0u64; SLOTS / 2];
    let mut count = 1;
    let mut sum = 0;
    seen[slot(0)] = 1;

    // `values[fresh..count]` are the values the last press reached first.
    let mut fresh = 0;
    for _ in 0..presses {
        let reached = count;
        for from in fresh..reached {
            for button in buttons {
                let value = button.press(values[from]);

                let mut at = slot(value);
                while seen[at] != 0 && seen[at] != value + 1 {
                    at = (at + 1) % SLOTS;
                }
                if seen[at] == 0 {
                    if count == values.len() {
                        return None;
                    }
                    seen[at] = value + 1;
                    values[count] = value;
                    count += 1;
                    sum += value;
                }
            }
        }
        fresh = reached;
    }

    Some(sum)
}

/// Where a value's search of the table starts.
#[inline(always)]
fn slot(value: u64) -> usize {
    (value.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> (64 - SLOTS.trailing_zeros())) as usize
}

/// The same sum with no limit on how many values there are.
fn sum_reachable_any_size(buttons: &[Button], presses: usize) -> u64 {
    let mut seen = HashSet::from([0]);
    let mut fresh = vec![0];
    for _ in 0..presses {
        let mut next = Vec::new();
        for &from in &fresh {
            for button in buttons {
                let value = button.press(from);
                if seen.insert(value) {
                    next.push(value);
                }
            }
        }
        fresh = next;
    }
    seen.iter().sum()
}

/// Largest value the four-digit display can show.
const DISPLAY_MAX: u32 = 9999;
/// How many values the display can show.
const DISPLAYABLE: usize = DISPLAY_MAX as usize + 1;

/// A button on the four-digit display, where a press that would overflow the
/// display does nothing. Each is reduced to a few arithmetic steps or small
/// table lookups on a value from 0 to 9999.
enum Limited {
    /// `value * scale + add` while `value` is at most `last`, else unchanged.
    /// Covers both appending and multiplying.
    Affine {
        scale: u32,
        add: u32,
        last: u32,
    },
    /// Division as a multiplication: `value * magic >> 32`.
    Divide {
        magic: u64,
    },
    /// Single-digit replacement, done two digits at a time.
    ReplaceDigit(Box<DigitTables>),
    Octal,
    /// Any other button, as a table of where each value goes.
    Table(Vec<u16>),
}

/// Two octal digits read as a decimal number, indexed by their value.
const OCTAL_PAIR: [u8; 64] = {
    let mut pairs = [0; 64];
    let mut value = 0;
    while value < 64 {
        pairs[value] = (value / 8 * 10 + value % 8) as u8;
        value += 1;
    }
    pairs
};

/// The tables are longer than they need to be so that an index can be masked
/// instead of checked.
struct DigitTables {
    /// The replaced top two digits times 100, indexed by `value / 100`.
    high: [u16; 128],
    /// The replaced bottom two digits, indexed by `value % 100`. The first
    /// hundred entries are for values below 100, which show no leading zero;
    /// the second hundred are for when there are digits above, so a leading
    /// zero is on the display and gets replaced too.
    low: [u16; 256],
}

impl Limited {
    /// The limited form of `button`, or `None` if it can never change the
    /// display.
    fn new(button: &Button) -> Option<Limited> {
        let max = u64::from(DISPLAY_MAX);
        Some(match *button {
            Button::Append { digits, shift } => {
                if digits > max {
                    return None;
                }
                Limited::Affine {
                    // Only used on values up to `last`, so the clamp is safe.
                    scale: shift.min(max + 1) as u32,
                    add: digits as u32,
                    last: ((max - digits) / shift) as u32,
                }
            }
            Button::Multiply(by) => Limited::Affine {
                scale: by.min(max + 1) as u32,
                add: 0,
                last: max.checked_div(by).unwrap_or(max) as u32,
            },
            Button::Divide(1) => return None,
            // Rounds down correctly for every value the display can show.
            Button::Divide(by) => Limited::Divide {
                magic: (1 << 32) / by + 1,
            },
            Button::Backspace => Limited::Divide {
                magic: (1 << 32) / 10 + 1,
            },
            Button::ReplaceDigit { from, to } => {
                let replace = |value: usize| replace_digit(value as u64, from, to) as u16;
                let mut tables = Box::new(DigitTables {
                    high: [0; 128],
                    low: [0; 256],
                });
                for pair in 0..100 {
                    tables.high[pair] = if pair == 0 { 0 } else { replace(pair) * 100 };
                    tables.low[pair] = replace(pair);
                    tables.low[100 + pair] = replace(pair / 10) * 10 + replace(pair % 10);
                }
                Limited::ReplaceDigit(tables)
            }
            Button::Octal => Limited::Octal,
            Button::ReplaceText { .. } => Limited::Table(
                (0..=max)
                    .map(|value| {
                        let pressed = button.press(value);
                        (if pressed > max { value } else { pressed }) as u16
                    })
                    .collect(),
            ),
        })
    }
}

impl Limited {
    /// Values at or above this are never changed by the button: appending
    /// and multiplying overflow the display past a certain value, and so does
    /// octal from 4096 up.
    fn changes_below(&self) -> u32 {
        match *self {
            Limited::Affine { last, .. } => last + 1,
            Limited::Octal => 1 << 12,
            _ => DISPLAYABLE as u32,
        }
    }
}

/// Sum of every distinct value reachable from 0 with any number of presses on
/// the four-digit display.
///
/// A breadth-first search over the 10,000 possible values. `queue` holds
/// every value reached, in the order found, and each round presses every
/// button on the values the round before found.
///
/// Most presses do nothing, because most values are too large to append to
/// or multiply. So each round first picks out the values small enough for
/// each such button, and those buttons only see their own short list.
///
/// The buttons are the outer loop so that each kind gets its own tight inner
/// loop, and adding a value to the queue is done without a branch: it is
/// always written to the end, and the end only moves if the value was new.
fn sum_reachable_limited(buttons: &[Button]) -> u64 {
    let buttons: Vec<Limited> = buttons.iter().filter_map(Limited::new).collect();

    // The distinct cut-offs below which some button can change a value,
    // largest first, so each list of small values is picked from the last.
    let mut cutoffs: Vec<u32> = buttons
        .iter()
        .map(Limited::changes_below)
        .filter(|&cutoff| cutoff < DISPLAYABLE as u32)
        .collect();
    cutoffs.sort_unstable_by(|a, b| b.cmp(a));
    cutoffs.dedup();
    let mut small: Vec<u16> = Vec::new();
    let mut lists = vec![0..0; cutoffs.len()];

    // One spare slot for the write past the end when every value is reached.
    let mut queue = [0u16; DISPLAYABLE + 1];
    // Indexed through a mask, so its length is a power of two.
    let mut reached = [false; 1 << 14];
    reached[0] = true;
    let mut end = 1;

    let mut fresh = 0;
    while fresh < end {
        let found = end;

        // Pick out the values below each cut-off, each list from the one
        // before. Every list gets a spare slot for the write past its end.
        small.resize(cutoffs.len() * (found - fresh + 1), 0);
        let mut next = 0;
        for (list, &cutoff) in cutoffs.iter().enumerate() {
            let start = next;
            if list == 0 {
                for &value in &queue[fresh..found] {
                    small[next] = value;
                    next += usize::from(u32::from(value) < cutoff);
                }
            } else {
                for from in lists[list - 1].clone() {
                    let value = small[from];
                    small[next] = value;
                    next += usize::from(u32::from(value) < cutoff);
                }
            }
            lists[list] = start..next;
            next += 1;
        }

        for button in &buttons {
            // Presses the button on `$value` for each `$index` in `$range`.
            macro_rules! press_all {
                ($index:ident in $range:expr => $value:expr, $press:expr) => {
                    for $index in $range {
                        let value: u32 = $press(u32::from($value));
                        let seen = &mut reached[value as usize & (reached.len() - 1)];
                        queue[end] = value as u16;
                        end += usize::from(!*seen);
                        *seen = true;
                    }
                };
            }
            // Presses the button on every value the last round found.
            macro_rules! press_fresh {
                ($press:expr) => {
                    press_all!(from in fresh..found => queue[from], $press)
                };
            }
            // Presses the button on the values small enough for it to change.
            macro_rules! press_small {
                ($press:expr) => {
                    match cutoffs.iter().position(|&cutoff| cutoff == button.changes_below()) {
                        Some(list) => press_all!(from in lists[list].clone() => small[from], $press),
                        None => press_fresh!($press),
                    }
                };
            }

            match button {
                &Limited::Affine { scale, add, last } => press_small!(|value: u32| {
                    if value <= last {
                        value * scale + add
                    } else {
                        value
                    }
                }),
                &Limited::Divide { magic } => {
                    press_fresh!(|value: u32| ((u64::from(value) * magic) >> 32) as u32)
                }
                Limited::ReplaceDigit(tables) => press_fresh!(|value: u32| {
                    let (high, low) = (value / 100, value % 100);
                    let shown = low + 100 * u32::from(high != 0);
                    u32::from(tables.high[high as usize & 127])
                        + u32::from(tables.low[shown as usize & 255])
                }),
                Limited::Octal => press_small!(|value: u32| {
                    // Four octal digits are the most that fit on the display.
                    if value < 1 << 12 {
                        u32::from(OCTAL_PAIR[(value >> 6) as usize & 63]) * 100
                            + u32::from(OCTAL_PAIR[value as usize & 63])
                    } else {
                        value
                    }
                }),
                Limited::Table(table) => {
                    press_fresh!(|value: u32| u32::from(table[value as usize]))
                }
            }
        }
        fresh = found;
    }

    queue[..end].iter().map(|&value| u64::from(value)).sum()
}

impl Day for Day05 {
    fn number(&self) -> u8 {
        5
    }

    fn part_one(&self, input: &str) -> String {
        let buttons = parse(input);
        sum_reachable(&buttons, 3)
            .unwrap_or_else(|| sum_reachable_any_size(&buttons, 3))
            .to_string()
    }

    fn part_two(&self, input: &str) -> String {
        sum_reachable_limited(&parse(input)).to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXAMPLE: &str = "[9] [*9] [/2] [1->9] [oct] [bksp]";

    /// What the four-digit display shows after pressing `button`.
    fn press_limited(button: &Button, value: u64) -> u64 {
        let pressed = button.press(value);
        if pressed > u64::from(DISPLAY_MAX) {
            value
        } else {
            pressed
        }
    }

    /// The part two sum by pressing every button on every value in a set
    /// until nothing new turns up.
    fn sum_reachable_limited_reference(buttons: &[Button]) -> u64 {
        let mut seen = HashSet::from([0]);
        let mut fresh = vec![0];
        while let Some(from) = fresh.pop() {
            for button in buttons {
                let value = press_limited(button, from);
                if seen.insert(value) {
                    fresh.push(value);
                }
            }
        }
        seen.iter().sum()
    }

    #[test]
    fn part_two_example() {
        assert_eq!(Day05.part_two(EXAMPLE), "35332647");
        assert_eq!(Day05.part_two(&format!("{EXAMPLE}\r\n")), "35332647");
    }

    #[test]
    fn a_press_that_would_overflow_the_display_does_nothing() {
        let double = &parse("[*2]")[0];
        assert_eq!(press_limited(double, 4096), 8192);
        assert_eq!(press_limited(double, 8192), 8192);
        // From 4096 the search reaches 8192 and then stops.
        assert_eq!(Day05.part_two("[4096] [*2]"), (4096 + 8192).to_string());
    }

    #[test]
    fn part_two_with_no_useful_buttons() {
        assert_eq!(Day05.part_two(""), "0");
        assert_eq!(Day05.part_two("[*3] [/1] [bksp] [oct] [12345]"), "0");
        assert_eq!(
            Day05.part_two("[7] [/1]"),
            (7 + 77 + 777 + 7777).to_string()
        );
    }

    /// Every kind of button, alone and together, against the reference.
    #[test]
    fn limited_search_matches_the_reference() {
        for labels in [
            EXAMPLE,
            "[*7] [*5] [bksp] [1->9] [0->2] [9] [7] [oct] [/2]",
            "[1] [*2]",
            "[1] [*3] [/2]",
            "[3] [oct]",
            "[5] [*3] [oct] [bksp]",
            "[1] [0] [/3]",
            "[1] [*0] [5]",
            "[12] [*7] [/13]",
            "[9999] [/7] [/9999] [/10000]",
            "[10000] [3]",
            "[7] [*3] [7->0] [0->5]",
            "[1] [*2] [1->1] [2->9] [9->0]",
            "[1] [*2] [12->5] [5->12] [0->10]",
            "[2] [3] [*7] [/3] [2->8] [8->3] [oct] [bksp] [41] [3->70]",
        ] {
            let buttons = parse(labels);
            assert_eq!(
                sum_reachable_limited(&buttons),
                sum_reachable_limited_reference(&buttons),
                "{labels}"
            );
        }
    }

    #[test]
    fn division_by_multiplying_is_exact_for_every_displayable_value() {
        for by in (2..200).chain([999, 1000, 4999, 5000, 9999, 10_000, 65_536, 1 << 40]) {
            let Some(Limited::Divide { magic }) = Limited::new(&Button::Divide(by)) else {
                panic!("dividing by {by} should be a division");
            };
            for value in 0..=u64::from(DISPLAY_MAX) {
                assert_eq!((value * magic) >> 32, value / by, "{value} / {by}");
            }
        }
    }

    #[test]
    fn digit_tables_replace_every_displayable_value() {
        for from in 0..10 {
            for to in 0..10 {
                let button = Button::ReplaceDigit { from, to };
                let Some(Limited::ReplaceDigit(tables)) = Limited::new(&button) else {
                    panic!("{from}->{to} should be a digit replacement");
                };
                for value in 0..=DISPLAY_MAX as usize {
                    let (high, low) = (value / 100, value % 100);
                    let shown = low + 100 * usize::from(high != 0);
                    assert_eq!(
                        u64::from(tables.high[high]) + u64::from(tables.low[shown]),
                        button.press(value as u64),
                        "{value} with {from}->{to}"
                    );
                }
            }
        }
    }

    /// Presses the buttons with these labels in order, starting from `value`.
    fn press(mut value: u64, labels: &str) -> u64 {
        for button in parse(labels) {
            value = button.press(value);
        }
        value
    }

    #[test]
    fn part_one_example() {
        assert_eq!(Day05.part_one(EXAMPLE), "4268");
        assert_eq!(Day05.part_one(&format!("{EXAMPLE}\r\n")), "4268");
    }

    #[test]
    fn buttons_behave_as_the_puzzle_describes() {
        assert_eq!(press(0, "[3]"), 3);
        assert_eq!(press(0, "[3][3]"), 33);
        assert_eq!(press(0, "[*11]"), 0);
        assert_eq!(press(123, "[*11]"), 1353);
        assert_eq!(press(118, "[/7]"), 16);
        assert_eq!(press(118, "[/7][/7]"), 2);
        assert_eq!(press(101, "[1->8]"), 808);
        assert_eq!(press(0, "[0->8]"), 8);
        assert_eq!(press(123, "[oct]"), 173);
        assert_eq!(press(123, "[oct][oct]"), 255);
        assert_eq!(press(26, "[bksp]"), 2);
        assert_eq!(press(26, "[bksp][bksp]"), 0);
        assert_eq!(press(26, "[bksp][bksp][bksp]"), 0);
    }

    #[test]
    fn example_numbers_are_reached_the_way_the_puzzle_shows() {
        for (labels, value) in [
            ("[9][oct][bksp]", 1),
            ("[9][/2][/2]", 2),
            ("[9][oct][/2]", 5),
            ("[9][*9][bksp]", 8),
            ("[9][oct][oct]", 13),
            ("[9][*9][1->9]", 89),
            ("[9][oct][9]", 119),
            ("[9][*9][oct]", 121),
            ("[9][9][oct]", 143),
            ("[9][*9][9]", 819),
        ] {
            assert_eq!(press(0, labels), value, "{labels}");
        }
    }

    #[test]
    fn buttons_with_several_digits() {
        assert_eq!(press(7, "[42]"), 742);
        assert_eq!(press(0, "[42]"), 42);
        assert_eq!(press(7, "[0]"), 70);
        assert_eq!(press(0, "[0]"), 0);
        assert_eq!(press(12_123, "[12->9]"), 993);
        assert_eq!(press(505, "[5->12]"), 12_012);
        // Leading zeros left by a replacement are not part of the number.
        assert_eq!(press(101, "[1->0]"), 0);
        assert_eq!(press(1_203, "[12->0]"), 3);
        assert_eq!(press(0, "[0->10]"), 10);
    }

    #[test]
    fn no_presses_reaches_only_zero() {
        let buttons = parse(EXAMPLE);
        assert_eq!(sum_reachable(&buttons, 0), Some(0));
        assert_eq!(sum_reachable(&buttons, 1), Some(9));
        assert_eq!(sum_reachable(&[], 3), Some(0));
    }

    #[test]
    fn stack_table_matches_the_unlimited_version() {
        for labels in [
            EXAMPLE,
            "[*7] [*5] [bksp] [1->9] [0->2] [9] [7] [oct] [/2]",
            "[1] [2] [3] [4] [5] [6] [7] [8]",
            "[12] [*3] [/4] [2->31] [12->5] [oct] [bksp] [0->7]",
        ] {
            let buttons = parse(labels);
            for presses in 0..=3 {
                assert_eq!(
                    sum_reachable(&buttons, presses),
                    Some(sum_reachable_any_size(&buttons, presses)),
                    "{labels} with {presses} presses"
                );
            }
        }
    }

    #[test]
    fn falls_back_when_there_are_too_many_values() {
        // Ten append buttons reach 1,111 distinct values in three presses.
        let labels = "[1] [2] [3] [4] [5] [6] [7] [8] [9] [10]";
        let buttons = parse(labels);
        assert_eq!(sum_reachable(&buttons, 3), None);
        assert_eq!(
            Day05.part_one(labels),
            sum_reachable_any_size(&buttons, 3).to_string()
        );
    }
}
