use crate::day::Day;

pub struct Day01;

/// IDs have at most three digits, so each one indexes a count table directly.
/// The table is a power of two so an index can be masked instead of checked.
const ID_BITS: u32 = 10;
const TABLE_LEN: usize = 1 << ID_BITS;
const ID_MASK: u32 = TABLE_LEN as u32 - 1;

type Counts = [u32; TABLE_LEN];

/// Counts how often each ID appears. Accepts LF or CRLF line endings, with or
/// without a trailing newline.
fn count_ids(input: &str) -> Counts {
    let bytes = input.as_bytes();
    let mut counts = [0; TABLE_LEN];

    let fixed = match bytes {
        [_, _, _, b'\n', ..] => count_fixed_width::<4>(bytes, &mut counts),
        [_, _, _, b'\r', b'\n', ..] => count_fixed_width::<5>(bytes, &mut counts),
        _ => false,
    };
    if !fixed {
        counts = [0; TABLE_LEN];
        count_any_width(bytes, &mut counts);
    }

    counts
}

/// Fast path for the real input, where every line is exactly three digits and
/// a line ending, `STRIDE` bytes in all.
///
/// The loop has no branches: each line is read as one `u32`, anything that is
/// not the expected shape sets bits in `bad`, and the index is masked so a
/// malformed line cannot go out of bounds. Returns false if any line was
/// malformed, in which case `counts` is garbage and the caller must recount
/// with `count_any_width`.
fn count_fixed_width<const STRIDE: usize>(bytes: &[u8], counts: &mut Counts) -> bool {
    // Little-endian view of a line: '0'..='9' three times, then the first
    // byte of the line ending.
    let shape = if STRIDE == 5 {
        0x0D30_3030
    } else {
        0x0A30_3030
    };
    let (lines, last) = bytes.as_chunks::<STRIDE>();
    let mut bad = 0u32;

    for line in lines {
        let word = u32::from_le_bytes([line[0], line[1], line[2], line[3]]);
        // High nibbles must be 3, 3, 3 and the ending byte must match.
        bad |= (word & 0xFFF0_F0F0) ^ shape;
        // Low nibbles must be 9 or less: adding 6 carries into bit 4 otherwise.
        bad |= ((word & 0x000F_0F0F) + 0x0006_0606) & 0x0010_1010;
        bad |= u32::from(line[STRIDE - 1] ^ b'\n');

        let id = (word & 15) * 100 + ((word >> 8) & 15) * 10 + ((word >> 16) & 15);
        counts[(id & ID_MASK) as usize] += 1;
    }

    // The last line may have no line ending.
    match *last {
        [] => {}
        [a @ b'0'..=b'9', b @ b'0'..=b'9', c @ b'0'..=b'9'] => {
            let id =
                usize::from(a - b'0') * 100 + usize::from(b - b'0') * 10 + usize::from(c - b'0');
            counts[id] += 1;
        }
        _ => return false,
    }

    bad == 0
}

/// General parser: one unsigned number per line, any number of digits.
fn count_any_width(bytes: &[u8], counts: &mut Counts) {
    let mut id = 0usize;
    let mut in_number = false;

    for &byte in bytes {
        let digit = byte.wrapping_sub(b'0');
        if digit < 10 {
            id = id * 10 + digit as usize;
            in_number = true;
        } else if in_number {
            counts[id] += 1;
            id = 0;
            in_number = false;
        }
    }
    if in_number {
        counts[id] += 1;
    }
}

/// Multiplies together the three IDs with the highest counts.
fn top_three_product(counts: &Counts) -> u64 {
    // Pack each count above its ID, so the largest key is the most common ID
    // and the ID comes back out of the low bits. Three plain max passes over
    // the keys vectorise, which beats one pass that tracks three maximums.
    let mut keys = [0u32; TABLE_LEN];
    for (id, (key, &count)) in keys.iter_mut().zip(counts).enumerate() {
        *key = (count << ID_BITS) | id as u32;
    }

    let mut product = 1;
    for _ in 0..3 {
        let best = keys.iter().copied().fold(0, u32::max);
        let id = best & ID_MASK;
        product *= u64::from(id);
        keys[id as usize] = 0;
    }
    product
}

/// Multiplies together the three IDs with the lowest counts, ignoring IDs
/// that never appear.
fn bottom_three_product(counts: &Counts) -> u64 {
    // Same packing as `top_three_product`, taking minimums instead. IDs that
    // are absent get the largest key so they are never picked.
    let mut keys = [0u32; TABLE_LEN];
    for (id, (key, &count)) in keys.iter_mut().zip(counts).enumerate() {
        let packed = (count << ID_BITS) | id as u32;
        *key = if count == 0 { u32::MAX } else { packed };
    }

    let mut product = 1;
    for _ in 0..3 {
        let best = keys.iter().copied().fold(u32::MAX, u32::min);
        let id = best & ID_MASK;
        product *= u64::from(id);
        keys[id as usize] = u32::MAX;
    }
    product
}

impl Day for Day01 {
    fn number(&self) -> u8 {
        1
    }

    fn part_one(&self, input: &str) -> String {
        top_three_product(&count_ids(input)).to_string()
    }

    fn part_two(&self, input: &str) -> String {
        bottom_three_product(&count_ids(input)).to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXAMPLE: &str =
        "57\n57\n55\n57\n76\n78\n57\n45\n43\n78\n43\n76\n43\n78\n57\n45\n57\n76\n43\n43\n76\n";

    fn any_width(input: &str) -> Counts {
        let mut counts = [0; TABLE_LEN];
        count_any_width(input.as_bytes(), &mut counts);
        counts
    }

    fn fixed_width(input: &str) -> Option<Counts> {
        let mut counts = [0; TABLE_LEN];
        let ok = match input.as_bytes()[3] {
            b'\n' => count_fixed_width::<4>(input.as_bytes(), &mut counts),
            _ => count_fixed_width::<5>(input.as_bytes(), &mut counts),
        };
        ok.then_some(counts)
    }

    #[test]
    fn part_one_example() {
        assert_eq!(Day01.part_one(EXAMPLE), "186276");
    }

    #[test]
    fn part_two_example() {
        assert_eq!(Day01.part_two(EXAMPLE), "193050");
    }

    #[test]
    fn part_two_with_three_digit_ids() {
        // 500 once, 364 twice, 903 three times, 822 four times.
        let input = "822\n903\n364\n822\n903\n822\n500\n364\n903\n822\n";
        assert_eq!(Day01.part_two(input), (500u64 * 364 * 903).to_string());
        assert_eq!(
            Day01.part_two(&input.replace('\n', "\r\n")),
            (500u64 * 364 * 903).to_string()
        );
    }

    #[test]
    fn part_one_with_crlf_and_no_trailing_newline() {
        let input = EXAMPLE.trim_end().replace('\n', "\r\n");
        assert_eq!(Day01.part_one(&input), "186276");
    }

    /// Three-digit IDs take the fixed-width path; it must agree with the
    /// general parser for every line-ending shape.
    #[test]
    fn fixed_width_path_matches_general_parser() {
        let lf = "364\n903\n364\n822\n903\n364\n500\n822\n903\n822\n822\n109\n990\n";
        let crlf = lf.replace('\n', "\r\n");
        for input in [lf, lf.trim_end(), crlf.as_str(), crlf.trim_end()] {
            assert!(fixed_width(input) == Some(any_width(input)), "{input:?}");
            assert_eq!(Day01.part_one(input), (822u64 * 364 * 903).to_string());
        }
    }

    #[test]
    fn fixed_width_path_rejects_anything_else() {
        for input in [
            "364\n57\n903\n",        // a short line
            "364\n9031\n",           // a long line
            "364\r\n903\n822\r\n",   // mixed line endings
            "364\n9:3\n822\n",       // ':' is just past '9'
            "364\n9/3\n822\n",       // '/' is just before '0'
            "364\n903\n8a2\n",       // a letter
            "364\n903\n82",          // a short last line
            "364\r\n903\r\r822\r\n", // CR where LF belongs
        ] {
            assert!(fixed_width(input).is_none(), "{input:?}");
        }
    }

    #[test]
    fn falls_back_when_lines_are_not_all_three_digits() {
        assert_eq!(
            Day01.part_one("364\n57\n57\n903\n57\n364\n"),
            (57u64 * 364 * 903).to_string()
        );
    }
}
