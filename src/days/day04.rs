use crate::day::Day;

pub struct Day04;

// A barcode can be printed from `p` repeating instructions exactly when no two
// cells a multiple of `p` apart hold different known colours. So the answer
// for a barcode is the smallest `p` that divides none of its "conflict
// distances": the gaps between pairs of cells with different known colours.

/// Fewest instructions for one barcode of any length: tries each period and
/// checks that every `p`-th cell agrees. Used when a barcode is too long for
/// the fast path, and as the reference in tests.
fn fewest_instructions(barcode: &[u8]) -> u64 {
    'period: for period in 1..barcode.len() {
        for first in 0..period {
            let mut seen = b'?';
            for &cell in barcode[first..].iter().step_by(period) {
                if cell != b'?' {
                    if seen != b'?' && seen != cell {
                        continue 'period;
                    }
                    seen = cell;
                }
            }
        }
        return period as u64;
    }
    barcode.len() as u64
}

fn total_any_length(input: &str) -> u64 {
    input
        .lines()
        .map(|line| fewest_instructions(line.trim_ascii_end().as_bytes()))
        .sum()
}

/// `SMALLEST_PERIOD[conflicts]` is the smallest period, 1 to 8, with no
/// multiple among the conflict distances; bit `i` stands for distance `i + 1`.
/// A barcode of `n` cells has no distance of `n` or more, so the result is
/// never more than `n`.
const SMALLEST_PERIOD: [u8; 128] = {
    let mut table = [0; 128];
    let mut conflicts = 0;
    while conflicts < 128 {
        let mut period = 1;
        loop {
            let mut clear = true;
            let mut multiple = period;
            while multiple <= 7 {
                clear &= conflicts >> (multiple - 1) & 1 == 0;
                multiple += period;
            }
            if clear {
                break;
            }
            period += 1;
        }
        table[conflicts] = period;
        conflicts += 1;
    }
    table
};

const LOW_FIVE: u64 = 0x1F1F_1F1F_1F1F_1F1F;
const BIT_FIVE: u64 = 0x2020_2020_2020_2020;
const BIT_SIX: u64 = 0x4040_4040_4040_4040;

/// Bit 6 of every byte that ends a barcode. Colour letters have bit 6 set and
/// `?` has bit 5 set; CR, LF and the zero padding have neither.
#[inline(always)]
fn line_ends(word: u64) -> u64 {
    !(word | (word << 1)) & BIT_SIX
}

/// Conflict distances of a barcode of up to eight cells held in one word, one
/// cell per byte, as the index for `SMALLEST_PERIOD`. Bytes past the end of
/// the barcode must not be colour letters.
#[inline(always)]
fn conflict_distances(word: u64) -> usize {
    let mut conflicts = 0;
    let mut distance = 1;
    while distance <= 7 {
        let other = word >> (8 * distance);
        // The six letters differ in their low five bits, so a non-zero
        // difference there carries into bit 5 when 31 is added.
        let differ = ((word ^ other) & LOW_FIVE) + LOW_FIVE;
        // Bit 6 marks a known colour; move it down to line up with bit 5.
        let both_known = (word & other) >> 1;
        conflicts |= usize::from(differ & both_known & BIT_FIVE != 0) << (distance - 1);
        distance += 1;
    }
    conflicts
}

/// How many barcodes are scored together.
const BATCH: usize = 512;
/// How many places in the input are read at once.
const CURSORS: usize = 4;

/// Barcodes waiting to be scored. Finding where one barcode ends and the next
/// starts is a chain of dependent steps, while scoring is independent work on
/// each barcode. Keeping them apart lets several cursors walk different parts
/// of the input at once, and lets the scoring loop run on several barcodes at
/// once.
struct Batch {
    barcodes: [u64; BATCH],
    waiting: usize,
    total: u64,
    too_long: bool,
    /// Bytes in a line ending: 1 for LF, 2 for CRLF.
    ending: usize,
}

impl Batch {
    /// Reads the barcode at `position` as one eight-byte word and returns
    /// where the next one starts. `bytes` must extend nine bytes past
    /// `position`.
    #[inline(always)]
    fn read(&mut self, bytes: &[u8], position: usize) -> usize {
        let word = u64::from_le_bytes(bytes[position..position + 8].try_into().unwrap());
        let ends = line_ends(word);
        // Eight if the word holds no line end at all.
        let length = (ends.trailing_zeros() / 8) as usize;
        self.too_long |= (ends == 0) & (bytes[position + 8] & 0x60 != 0);

        // Keep the cells before the first line end. The byte that ends the
        // line survives too, which is harmless as it is not a colour letter.
        self.barcodes[self.waiting] = word & (ends ^ ends.wrapping_sub(1));
        // An empty line is not a barcode, so its slot is reused.
        self.waiting += usize::from(length != 0);
        position + length + self.ending
    }

    /// Scores the waiting barcodes if there is not room for `more`.
    #[inline(always)]
    fn make_room(&mut self, more: usize) {
        if self.waiting + more > BATCH {
            self.score();
        }
    }

    fn score(&mut self) {
        let mut conflicts = [0u8; BATCH];
        for (conflicts, &barcode) in conflicts.iter_mut().zip(&self.barcodes) {
            *conflicts = conflict_distances(barcode) as u8;
        }
        self.total += conflicts[..self.waiting]
            .iter()
            .map(|&conflicts| u64::from(SMALLEST_PERIOD[conflicts as usize]))
            .sum::<u64>();
        self.waiting = 0;
    }
}

/// Bytes in a line ending: 2 if the first line ends CRLF, otherwise 1.
fn line_ending(bytes: &[u8]) -> usize {
    match bytes.iter().position(|&byte| byte == b'\n') {
        Some(at) if at > 0 && bytes[at - 1] == b'\r' => 2,
        _ => 1,
    }
}

/// The input split into one stretch of whole lines per cursor.
struct Stretches {
    /// Where each cursor starts.
    position: [usize; CURSORS],
    /// Where each cursor stops: the start of the next stretch, or the limit.
    stop: [usize; CURSORS],
    /// The last stretch that is not empty.
    last: usize,
}

/// Splits everything before `limit` into stretches, each starting just after
/// a newline. A stretch that would start at or past `limit` is left empty.
fn stretches(bytes: &[u8], limit: usize) -> Stretches {
    let mut position = [limit; CURSORS];
    let mut stop = [limit; CURSORS];
    position[0] = 0;
    let mut last = 0;
    for (cursor, position) in position.iter_mut().enumerate().skip(1) {
        let near = (bytes.len() / CURSORS * cursor).min(limit);
        let after_newline = bytes[near..limit]
            .iter()
            .position(|&byte| byte == b'\n')
            .map_or(limit, |at| near + at + 1);
        if after_newline < limit {
            *position = after_newline;
            stop[last] = after_newline;
            last = cursor;
        }
    }
    Stretches {
        position,
        stop,
        last,
    }
}

/// Fast path for input where every barcode has at most eight cells and every
/// line ends the same way. Returns `None` if a barcode is longer.
fn total_short(bytes: &[u8]) -> Option<u64> {
    let mut batch = Batch {
        barcodes: [0; BATCH],
        waiting: 0,
        total: 0,
        too_long: false,
        ending: line_ending(bytes),
    };

    // A cursor before `limit` can read a whole word and the byte after it.
    let limit = bytes.len().saturating_sub(8);
    let Stretches {
        mut position,
        stop,
        last,
    } = stretches(bytes, limit);

    // All cursors in step while every stretch has barcodes left, then each
    // stretch's leftovers.
    while (0..CURSORS).all(|cursor| position[cursor] < stop[cursor]) {
        batch.make_room(CURSORS);
        for position in &mut position {
            *position = batch.read(bytes, *position);
        }
    }
    for cursor in 0..CURSORS {
        while position[cursor] < stop[cursor] {
            batch.make_room(1);
            position[cursor] = batch.read(bytes, position[cursor]);
        }
    }

    // The last few bytes, copied somewhere with room to read past them.
    let rest = &bytes[position[last].min(bytes.len())..];
    let mut padded = [0; 32];
    padded[..rest.len()].copy_from_slice(rest);
    let mut at = 0;
    while at < rest.len() {
        batch.make_room(1);
        at = batch.read(&padded, at);
    }

    batch.score();
    (!batch.too_long).then_some(batch.total)
}

/// Cells compared at a time when testing a period on the joined barcode. The
/// joined barcode is followed by this many unknown cells so a comparison can
/// run past its end.
const WINDOW: usize = 32;
/// Space left between the stretches while they are being joined, so that a
/// word-sized write at the end of one cannot reach the next.
const GAP: usize = 8;

/// Copies the line at `from` to `cells[to..]` as one eight-byte word and
/// returns where the next line starts and where its cells go. The bytes
/// written past the end of the line are overwritten by the next copy. `bytes`
/// must extend nine bytes past `from`.
#[inline(always)]
fn copy_line(
    bytes: &[u8],
    from: usize,
    cells: &mut [u8],
    to: usize,
    ending: usize,
    too_long: &mut bool,
) -> (usize, usize) {
    let word: [u8; 8] = bytes[from..from + 8].try_into().unwrap();
    let ends = line_ends(u64::from_le_bytes(word));
    let length = (ends.trailing_zeros() / 8) as usize;
    *too_long |= (ends == 0) & (bytes[from + 8] & 0x60 != 0);

    cells[to..to + 8].copy_from_slice(&word);
    (from + length + ending, to + length)
}

/// Room `join_short` needs in its buffer beyond the length of the input.
const JOIN_SLACK: usize = CURSORS * GAP + 2 * WINDOW;
/// Inputs up to this length are joined in a buffer on the stack, which is
/// memory the program has usually touched already; a fresh heap buffer costs
/// more in page faults than the join itself.
const STACK_INPUT: usize = 32 * 1024;

/// Joins the lines into one barcode at the start of `cells`, followed by
/// `WINDOW` unknown cells, and returns its length. `cells` must be at least
/// `JOIN_SLACK` longer than `bytes`. Fast path for input where every line has
/// at most eight cells and ends the same way; returns `None` if a line is
/// longer.
fn join_short(bytes: &[u8], cells: &mut [u8]) -> Option<usize> {
    let ending = line_ending(bytes);
    let limit = bytes.len().saturating_sub(8);
    let Stretches {
        mut position,
        stop,
        last,
    } = stretches(bytes, limit);

    // Each stretch is joined at the offset it has in the input, moved along
    // by one gap per stretch before it, so no stretch needs to know how many
    // cells come before it.
    let start: [usize; CURSORS] = std::array::from_fn(|cursor| position[cursor] + cursor * GAP);
    let mut to = start;
    let mut too_long = false;

    while (0..CURSORS).all(|cursor| position[cursor] < stop[cursor]) {
        for cursor in 0..CURSORS {
            (position[cursor], to[cursor]) = copy_line(
                bytes,
                position[cursor],
                cells,
                to[cursor],
                ending,
                &mut too_long,
            );
        }
    }
    for cursor in 0..CURSORS {
        while position[cursor] < stop[cursor] {
            (position[cursor], to[cursor]) = copy_line(
                bytes,
                position[cursor],
                cells,
                to[cursor],
                ending,
                &mut too_long,
            );
        }
    }

    // Close the gaps between the stretches.
    let mut length = to[0];
    for cursor in 1..=last {
        cells.copy_within(start[cursor]..to[cursor], length);
        length += to[cursor] - start[cursor];
    }

    // The last few bytes, copied somewhere with room to read past them.
    let rest = &bytes[position[last].min(bytes.len())..];
    let mut padded = [0; 32];
    padded[..rest.len()].copy_from_slice(rest);
    let mut at = 0;
    while at < rest.len() {
        (at, length) = copy_line(&padded, at, cells, length, ending, &mut too_long);
    }

    cells[length..length + WINDOW].fill(b'?');
    (!too_long).then_some(length)
}

/// Joins lines of any length into a new buffer, followed by `WINDOW` unknown
/// cells.
fn join_any_length(input: &str) -> Vec<u8> {
    let mut cells: Vec<u8> = input
        .bytes()
        .filter(|byte| !byte.is_ascii_whitespace())
        .collect();
    cells.resize(cells.len() + WINDOW, b'?');
    cells
}

/// Whether any cell of `first` and the cell in the same place in `second`
/// hold different known colours. Checks every pair rather than stopping at
/// the first conflict, so it runs on many cells at once.
#[inline(always)]
fn any_conflict(first: &[u8], second: &[u8]) -> bool {
    first.iter().zip(second).fold(false, |conflict, (&a, &b)| {
        conflict | ((a != b) & (a != b'?') & (b != b'?'))
    })
}

/// Whether the barcode can be printed from `period` repeating instructions:
/// every `period`-th cell must agree. Keeps the colour seen so far for each
/// instruction and checks one repeat of the instructions at a time.
fn repeats_every(barcode: &[u8], period: usize) -> bool {
    let (first, rest) = barcode.split_at(period);
    let mut seen = first.to_vec();

    for repeat in rest.chunks(period) {
        let mut conflict = false;
        for (seen, &cell) in seen.iter_mut().zip(repeat) {
            conflict |= (cell != *seen) & (cell != b'?') & (*seen != b'?');
            *seen = if cell != b'?' { cell } else { *seen };
        }
        if conflict {
            return false;
        }
    }
    true
}

/// Fewest instructions for a joined barcode of `length` cells, which must be
/// followed in `cells` by at least `WINDOW` unknown cells.
///
/// Tries each period in turn. Almost every wrong period is ruled out by its
/// first window: with a third of the cells known, 32 cells and the 32 cells
/// one period later nearly always disagree somewhere. Only a period whose
/// whole first repeat matches its second gets the full check, which is needed
/// because cells two or more periods apart can conflict through unknown cells
/// in between.
fn fewest_instructions_joined(cells: &[u8], length: usize) -> usize {
    'period: for period in 1..length {
        let compared = period.min(length - period);
        let mut at = 0;
        while at < compared {
            let first = &cells[at..at + WINDOW];
            let second = &cells[period + at..period + at + WINDOW];
            if any_conflict(first, second) {
                continue 'period;
            }
            at += WINDOW;
        }

        if repeats_every(&cells[..length], period) {
            return period;
        }
    }
    length
}

impl Day for Day04 {
    fn number(&self) -> u8 {
        4
    }

    fn part_one(&self, input: &str) -> String {
        total_short(input.as_bytes())
            .unwrap_or_else(|| total_any_length(input))
            .to_string()
    }

    fn part_two(&self, input: &str) -> String {
        let bytes = input.as_bytes();
        let mut on_stack = [0; STACK_INPUT + JOIN_SLACK];
        let mut on_heap = Vec::new();
        let cells: &mut [u8] = if bytes.len() <= STACK_INPUT {
            &mut on_stack
        } else {
            on_heap.resize(bytes.len() + JOIN_SLACK, 0);
            &mut on_heap
        };

        let instructions = match join_short(bytes, cells) {
            Some(length) => fewest_instructions_joined(cells, length),
            None => {
                let joined = join_any_length(input);
                fewest_instructions_joined(&joined, joined.len() - WINDOW)
            }
        };
        instructions.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXAMPLE: &str = "rgbrgbrgbr\n?rv\no??v???y\n??bg?v??\n??b?????\n???\n";

    const JOINED_EXAMPLE: &str = "rro??\n?g\n?g???\n??r?????\n??g?\n??\nyy?v?o\n???v\nb?g??\n?y??v?or\n????r?o\n??\n?????\n?r??v?r";

    /// `join_short` into a buffer of its own.
    fn join(bytes: &[u8]) -> Option<(Vec<u8>, usize)> {
        let mut cells = vec![0; bytes.len() + JOIN_SLACK];
        join_short(bytes, &mut cells).map(|length| (cells, length))
    }

    /// Splits a barcode into lines of one to `longest` cells.
    fn split_into_lines(
        barcode: &str,
        longest: u32,
        ending: &str,
        random: &mut impl FnMut(u32) -> u32,
    ) -> String {
        let mut lines = Vec::new();
        let mut rest = barcode;
        while !rest.is_empty() {
            let (line, after) = rest.split_at((1 + random(longest) as usize).min(rest.len()));
            lines.push(line);
            rest = after;
        }
        lines.join(ending)
    }

    #[test]
    fn part_two_example() {
        assert_eq!(Day04.part_two(JOINED_EXAMPLE), "16");
        assert_eq!(Day04.part_two(&format!("{JOINED_EXAMPLE}\n")), "16");
        assert_eq!(
            Day04.part_two(&format!("{}\r\n", JOINED_EXAMPLE.replace('\n', "\r\n"))),
            "16"
        );
    }

    #[test]
    fn part_two_joins_the_example_as_the_puzzle_shows() {
        let joined = "rro???g?g?????r???????g???yy?v?o???vb?g???y??v?or????r?o????????r??v?r";
        let (cells, length) = join(JOINED_EXAMPLE.as_bytes()).unwrap();
        assert_eq!(&cells[..length], joined.as_bytes());
        assert!(
            cells[length..length + WINDOW]
                .iter()
                .all(|&cell| cell == b'?')
        );
        assert_eq!(join_any_length(JOINED_EXAMPLE)[..length], cells[..length]);
    }

    #[test]
    fn part_two_checks_cells_more_than_one_period_apart() {
        // Every neighbouring pair is compatible, but the unknown cells cannot
        // be both red and blue, so one instruction is not enough.
        assert_eq!(Day04.part_two("r?b?r?b"), "4");
        assert_eq!(Day04.part_two("r?b"), "3");
    }

    #[test]
    fn part_two_handles_empty_input_and_long_lines() {
        assert_eq!(Day04.part_two(""), "0");
        assert_eq!(Day04.part_two("\n"), "0");
        assert_eq!(Day04.part_two("???\n??\n"), "1");
        // One line longer than eight cells sends the whole input the slow way.
        assert_eq!(join(b"rgbrgbrgbr\n?rv\n"), None);
        assert_eq!(Day04.part_two("rgbrgbrgbr\ngb?g\n"), "3");
    }

    /// Barcodes built by repeating random instructions and hiding most cells,
    /// split into lines at random, compared with the period-by-period
    /// reference on the joined barcode.
    #[test]
    fn part_two_matches_reference_on_random_barcodes() {
        let mut seed = 0x2026_u32;
        let mut random = |below: u32| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 16) % below
        };

        for (period, length) in [
            (1, 1),
            (1, 40),
            (3, 7),
            (5, 100),
            (16, 70),
            (31, 400),
            (33, 400),
            (64, 1000),
            (97, 1500),
            (200, 450),
            (700, 700),
        ] {
            for unknown_in_ten in [0, 5, 8] {
                let instructions: Vec<u8> =
                    (0..period).map(|_| b"roygbv"[random(6) as usize]).collect();
                let barcode: String = (0..length)
                    .map(|cell| {
                        if random(10) < unknown_in_ten {
                            '?'
                        } else {
                            instructions[cell % period] as char
                        }
                    })
                    .collect();
                let expected = fewest_instructions(barcode.as_bytes()).to_string();

                for ending in ["\n", "\r\n"] {
                    let short = split_into_lines(&barcode, 8, ending, &mut random);
                    assert!(join(short.as_bytes()).is_some());
                    assert_eq!(Day04.part_two(&short), expected, "{short:?}");
                    assert_eq!(
                        Day04.part_two(&format!("{short}{ending}")),
                        expected,
                        "{short:?}"
                    );

                    let long = split_into_lines(&barcode, 30, ending, &mut random);
                    assert_eq!(Day04.part_two(&long), expected, "{long:?}");
                }
            }
        }
    }

    #[test]
    fn part_one_example() {
        assert_eq!(Day04.part_one(EXAMPLE), "16");
        assert_eq!(Day04.part_one(&EXAMPLE.replace('\n', "\r\n")), "16");
    }

    #[test]
    fn fewest_instructions_for_each_example_barcode() {
        for (barcode, instructions) in [
            ("rgbrgbrgbr", 3),
            ("?rv", 2),
            ("o??v???y", 5),
            ("??bg?v??", 4),
            ("??b?????", 1),
            ("???", 1),
            // The unknown cell cannot be both red and blue.
            ("r?b", 3),
            ("", 0),
        ] {
            assert_eq!(
                fewest_instructions(barcode.as_bytes()),
                instructions,
                "{barcode}"
            );
        }
    }

    #[test]
    fn fast_path_agrees_on_the_short_example_barcodes() {
        let short = "?rv\no??v???y\n??bg?v??\n??b?????\n???\nr?b\n";
        assert_eq!(total_short(short.as_bytes()), Some(2 + 5 + 4 + 1 + 1 + 3));
    }

    #[test]
    fn fast_path_declines_a_long_barcode_wherever_it_is() {
        for input in [
            "rgbrgbrgbr\n?rv\n",
            "?rv\nrgbrgbrgbr\n?rv\n?rv\n?rv\n",
            "?rv\n?rv\n?rv\n?rv\nrgbrgbrgb",
            "rgbrgbrgb",
        ] {
            assert_eq!(total_short(input.as_bytes()), None, "{input:?}");
            assert_eq!(
                Day04.part_one(input),
                total_any_length(input).to_string(),
                "{input:?}"
            );
        }
    }

    #[test]
    fn part_one_handles_empty_input_and_blank_lines() {
        assert_eq!(Day04.part_one(""), "0");
        assert_eq!(Day04.part_one("\n"), "0");
        assert_eq!(Day04.part_one("?rv\n\n???\n"), "3");
    }

    /// Random files of barcodes one to eight cells long, in every line-ending
    /// shape, compared with the period-by-period reference.
    #[test]
    fn fast_path_matches_reference_on_random_barcodes() {
        let mut seed = 0x2026_u32;
        let mut random = |below: u32| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 16) % below
        };

        for lines in [1, 2, 3, 5, 9, 40, 600] {
            let barcodes: Vec<String> = (0..lines)
                .map(|_| {
                    (0..1 + random(8))
                        .map(|_| b"??????roygbvrb"[random(14) as usize] as char)
                        .collect()
                })
                .collect();

            for ending in ["\n", "\r\n"] {
                for trailing in ["", ending] {
                    let input = barcodes.join(ending) + trailing;
                    assert_eq!(
                        total_short(input.as_bytes()),
                        Some(total_any_length(&input)),
                        "{input:?}"
                    );
                }
            }
        }
    }
}
