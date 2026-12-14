use crate::day::Day;

pub struct Day03;

/// Largest map side supported. Each row is held as three 64-bit words.
const MAX_SIDE: usize = 192;
/// Row storage is padded with empty rows so loops can run in blocks of 8
/// without a remainder.
const BLOCK: usize = 8;
const ROWS: usize = MAX_SIDE + BLOCK;

/// The map as bitsets, stored word by word so that the same word of
/// neighbouring rows is contiguous: `words[w][row]` holds columns
/// `64 * w..64 * w + 64` of `row`, lowest column in the lowest bit.
struct Forest {
    words: [[u64; ROWS]; 3],
    width: usize,
    height: usize,
}

/// Tree bits for eight map cells. `#` is the only cell with its low bit set,
/// so mask the low bit of each byte and gather the eight bits with a multiply.
#[inline(always)]
fn bits8(cells: [u8; 8]) -> u64 {
    (u64::from_le_bytes(cells) & 0x0101_0101_0101_0101).wrapping_mul(0x0102_0408_1020_4080) >> 56
}

/// Tree bits for up to 64 cells, `cells`, taken from the start of a word
/// boundary in `row`.
#[inline(always)]
fn word_of(cells: &[u8], row: &[u8]) -> u64 {
    let (eights, rest) = cells.as_chunks::<8>();
    let mut word = 0;
    for (i, &eight) in eights.iter().enumerate() {
        word |= bits8(eight) << (i * 8);
    }

    if let Some(last) = row.last_chunk::<8>() {
        // Read the final eight cells of the row again and drop the ones
        // already used, rather than handling the leftover cells one by one.
        if !rest.is_empty() {
            word |= (bits8(*last) >> (8 - rest.len())) << (eights.len() * 8);
        }
    } else {
        // Rows narrower than eight cells only occur in the examples.
        for (i, &cell) in rest.iter().enumerate() {
            word |= u64::from(cell & 1) << i;
        }
    }
    word
}

/// Reads the map. Accepts LF or CRLF line endings, with or without a trailing
/// newline. Every row must be the same width.
fn parse(input: &str) -> Forest {
    let bytes = input.trim_ascii_end().as_bytes();
    let line = bytes
        .iter()
        .position(|&byte| byte == b'\n')
        .unwrap_or(bytes.len());
    let width = line - usize::from(line > 0 && bytes[line - 1] == b'\r');
    let stride = line + 1;
    let height = if width == 0 {
        0
    } else {
        (bytes.len() + stride - width) / stride
    };
    assert!(
        width <= MAX_SIDE && height <= MAX_SIDE,
        "map is {width}x{height}, larger than {MAX_SIDE}x{MAX_SIDE}"
    );

    let mut words = [[0u64; ROWS]; 3];
    for row_index in 0..height {
        let row = &bytes[row_index * stride..row_index * stride + width];
        let mut cells = row.chunks(64);
        for word in &mut words {
            word[row_index] = cells.next().map_or(0, |cells| word_of(cells, row));
        }
    }

    Forest {
        words,
        width,
        height,
    }
}

/// `lo` shifted right by `shift` (0 to 63), with the low bits of `hi` shifted
/// in at the top.
#[inline(always)]
fn shift_in(lo: u64, hi: u64, shift: u32) -> u64 {
    (lo >> shift) | ((hi << 1) << (63 - shift))
}

/// Counts squares whose four corners are all trees.
///
/// For a side length `d`, AND each row with the row `d` below it: a bit
/// survives where both ends of a vertical edge are trees. A square is two such
/// edges `d` columns apart, so AND that with itself shifted by `d` and count
/// the bits. The shift is the same for every row at a given `d`, which lets
/// the compiler run the row loop on several rows at once.
fn count_squares(forest: &Forest) -> u64 {
    let [w0, w1, w2] = &forest.words;
    let mut total = 0;

    for side in 1..forest.height.min(forest.width) {
        // Rows past the end of the map are empty, so rounding up is harmless.
        let rows = (forest.height - side).next_multiple_of(BLOCK);
        let shift = (side % 64) as u32;
        let (top0, bottom0) = (&w0[..rows], &w0[side..side + rows]);
        let (top1, bottom1) = (&w1[..rows], &w1[side..side + rows]);
        let (top2, bottom2) = (&w2[..rows], &w2[side..side + rows]);

        // Which words line up after the shift depends on how many whole words
        // the side length spans.
        let mut count = 0u64;
        match side / 64 {
            0 => {
                for row in 0..rows {
                    let x0 = top0[row] & bottom0[row];
                    let x1 = top1[row] & bottom1[row];
                    let x2 = top2[row] & bottom2[row];
                    count += u64::from((x0 & shift_in(x0, x1, shift)).count_ones())
                        + u64::from((x1 & shift_in(x1, x2, shift)).count_ones())
                        + u64::from((x2 & (x2 >> shift)).count_ones());
                }
            }
            1 => {
                for row in 0..rows {
                    let x0 = top0[row] & bottom0[row];
                    let x1 = top1[row] & bottom1[row];
                    let x2 = top2[row] & bottom2[row];
                    count += u64::from((x0 & shift_in(x1, x2, shift)).count_ones())
                        + u64::from((x1 & (x2 >> shift)).count_ones());
                }
            }
            _ => {
                for row in 0..rows {
                    let x0 = top0[row] & bottom0[row];
                    let x2 = top2[row] & bottom2[row];
                    count += u64::from((x0 & (x2 >> shift)).count_ones());
                }
            }
        }
        total += count;
    }

    total
}

/// Bitsets for the two other directions a rotated square's corners run in,
/// laid out like `Forest::words` so one loop can walk all three in step.
struct Crossings {
    /// `columns[w][width - 1 - x]`: the trees of column `x`, one bit per row.
    /// Columns are stored right to left.
    columns: [[u64; ROWS]; 3],
    /// The trees of each down-right diagonal, one bit per `(x + y) / 2`.
    /// Diagonal `x - y` is numbered `q = width - 1 - (x - y)` and stored at
    /// `diagonals[q % 2][w][q / 2]`, so every second diagonal is contiguous.
    diagonals: [[[u64; ROWS]; 3]; 2],
    /// Stands in for the words past the end of a bitset.
    empty: [u64; ROWS],
}

fn crossings(forest: &Forest) -> Crossings {
    let mut crossings = Crossings {
        columns: [[0; ROWS]; 3],
        diagonals: [[[0; ROWS]; 3]; 2],
        empty: [0; ROWS],
    };

    for y in 0..forest.height {
        for word in 0..3 {
            let mut trees = forest.words[word][y];
            while trees != 0 {
                let x = word * 64 + trees.trailing_zeros() as usize;
                trees &= trees - 1;

                crossings.columns[y / 64][forest.width - 1 - x] |= 1 << (y % 64);
                let q = forest.width - 1 + y - x;
                let along = (x + y) / 2;
                crossings.diagonals[q % 2][along / 64][q / 2] |= 1 << (along % 64);
            }
        }
    }

    crossings
}

/// Word `index` of a bitset, or the empty words if the bitset has no such word.
#[inline(always)]
fn plane<'a>(planes: &'a [[u64; ROWS]; 3], index: usize, empty: &'a [u64; ROWS]) -> &'a [u64] {
    planes.get(index).map_or(&empty[..], |words| &words[..])
}

/// For `count` consecutive entries of three bitsets, shifts each one right and
/// counts the bits set in all three. Each bitset is given as the word the
/// result starts in and the word above it.
#[inline(always)]
fn count_common(
    count: usize,
    rows: [&[u64]; 2],
    columns: [&[u64]; 2],
    diagonals: [&[u64]; 2],
    shifts: [u32; 3],
) -> u64 {
    let (row_lo, row_hi) = (&rows[0][..count], &rows[1][..count]);
    let (column_lo, column_hi) = (&columns[0][..count], &columns[1][..count]);
    let (diagonal_lo, diagonal_hi) = (&diagonals[0][..count], &diagonals[1][..count]);

    let mut common = 0;
    for i in 0..count {
        let bits = shift_in(row_lo[i], row_hi[i], shifts[0])
            & shift_in(column_lo[i], column_hi[i], shifts[1])
            & shift_in(diagonal_lo[i], diagonal_hi[i], shifts[2]);
        common += u64::from(bits.count_ones());
    }
    common
}

/// Counts squares at any rotation whose four corners are all trees.
///
/// Every square has exactly one corner `(x, y)` whose next corner, going
/// round, is `a >= 1` columns right and `b >= 0` rows down. The others are
/// then at `(x + a, y + b)`, `(x - b, y + a)` and `(x + a - b, y + a + b)`.
/// Hold a tree and `b` fixed and let `a` vary: the three other corners slide
/// along a row, a column and a diagonal. So for each tree and each `b`, the
/// valid values of `a` are the bits common to that row, column and diagonal
/// once each is shifted to start just past the tree, and a whole word of `a`
/// values is tested at once.
///
/// As `b` rises the row moves down one, the column moves left one and the
/// diagonal moves over two, while the shifts stay the same. With the bitsets
/// stored in those orders, the loop over `b` reads three arrays in step and
/// the compiler runs it on several values of `b` at once.
fn count_rotated_squares(forest: &Forest) -> u64 {
    let crossings = crossings(forest);
    let empty = &crossings.empty;
    let mut total = 0;

    for y in 0..forest.height.saturating_sub(1) {
        for word in 0..3 {
            let mut trees = forest.words[word][y];
            while trees != 0 {
                let x = word * 64 + trees.trailing_zeros() as usize;
                trees &= trees - 1;

                // `b` can be at most `x`, or the third corner leaves the map
                // on the left, and must leave a row below for `a`.
                let count = (x.min(forest.height - 2 - y) + 1).next_multiple_of(BLOCK);
                let column = forest.width - 1 - x;
                let q = forest.width - 1 + y - x;
                let diagonals = &crossings.diagonals[q % 2];

                // Shift each bitset so that bit 0 is `a = 1`.
                let shifts = [x + 1, y + 1, (x + y) / 2 + 1];
                let skip = shifts.map(|shift| shift / 64);
                let shifts = shifts.map(|shift| (shift % 64) as u32);

                // Only as many words as the shortest shifted bitset has left.
                let words = 3 - skip[0].max(skip[1]).max(skip[2]);
                for i in 0..words {
                    total += count_common(
                        count,
                        [
                            &plane(&forest.words, skip[0] + i, empty)[y..],
                            &plane(&forest.words, skip[0] + i + 1, empty)[y..],
                        ],
                        [
                            &plane(&crossings.columns, skip[1] + i, empty)[column..],
                            &plane(&crossings.columns, skip[1] + i + 1, empty)[column..],
                        ],
                        [
                            &plane(diagonals, skip[2] + i, empty)[q / 2..],
                            &plane(diagonals, skip[2] + i + 1, empty)[q / 2..],
                        ],
                        shifts,
                    );
                }
            }
        }
    }

    total
}

impl Day for Day03 {
    fn number(&self) -> u8 {
        3
    }

    fn part_one(&self, input: &str) -> String {
        count_squares(&parse(input)).to_string()
    }

    fn part_two(&self, input: &str) -> String {
        count_rotated_squares(&parse(input)).to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXAMPLES: [(&str, u64); 10] = [
        ("#...#\n.....\n.....\n.....\n#...#", 1),
        (".#..#\n.....\n.....\n.#..#\n.....", 1),
        (".....\n.....\n.##..\n.##..\n.....", 1),
        ("#.###\n.##.#\n##.##\n.#.#.\n.##.#", 1),
        ("#..#\n.##.\n.##.\n#..#", 2),
        ("#...#\n.....\n..#.#\n.....\n#.#.#", 2),
        (
            "#...#..\n.......\n..#...#\n.......\n#...#..\n.......\n..#...#",
            2,
        ),
        (".##..\n.##.#\n.....\n#.##.\n..##.", 2),
        ("#.#.#\n.....\n#.#.#\n.....\n#.#.#", 5),
        ("#####\n#####\n#####\n#####\n#####", 30),
    ];

    const ROTATED_EXAMPLES: [(&str, u64); 8] = [
        ("#...#\n.....\n.....\n.....\n#...#", 1),
        (".#...\n....#\n.....\n#....\n...#.", 1),
        ("..#..\n.....\n#...#\n.....\n..#..", 1),
        (
            "....#..\n.......\n#......\n.......\n......#\n.......\n..#....",
            1,
        ),
        (
            "#..#..#\n.......\n.......\n#..#..#\n.......\n.......\n#..#..#",
            6,
        ),
        (
            "..#....\n....#..\n.#....#\n...#...\n#....#.\n..#....\n....#..",
            6,
        ),
        ("#.###\n.##.#\n##.##\n.#.#.\n.##.#", 5),
        (
            "#######\n#######\n#######\n#######\n#######\n#######\n#######",
            196,
        ),
    ];

    /// Tries every corner and every edge direction that points right and not
    /// up, which finds each rotated square exactly once.
    fn brute_force_rotated(map: &[Vec<bool>]) -> u64 {
        let height = map.len() as i64;
        let width = map.first().map_or(0, Vec::len) as i64;
        let tree = |x: i64, y: i64| {
            (0..width).contains(&x) && (0..height).contains(&y) && map[y as usize][x as usize]
        };
        let mut squares = 0;
        for y in 0..height {
            for x in (0..width).filter(|&x| tree(x, y)) {
                // Past these bounds the second or fourth corner is off the map.
                for a in 1..width - x {
                    for b in 0..=x {
                        squares += u64::from(
                            tree(x + a, y + b) && tree(x + a - b, y + a + b) && tree(x - b, y + a),
                        );
                    }
                }
            }
        }
        squares
    }

    #[test]
    fn part_two_examples() {
        for (map, squares) in ROTATED_EXAMPLES {
            assert_eq!(Day03.part_two(map), squares.to_string(), "{map}");
            let crlf = format!("{}\r\n", map.replace('\n', "\r\n"));
            assert_eq!(Day03.part_two(&crlf), squares.to_string(), "{crlf:?}");
        }
    }

    #[test]
    fn part_two_handles_empty_and_single_cell_maps() {
        assert_eq!(Day03.part_two(""), "0");
        assert_eq!(Day03.part_two("#"), "0");
        assert_eq!(Day03.part_two("##\n##"), "1");
    }

    /// Sizes on both sides of every word boundary, including non-square maps
    /// and the largest supported.
    #[test]
    fn rotated_count_matches_brute_force_on_random_maps() {
        let mut seed = 0x2026;
        let sizes = [
            (2, 2),
            (7, 9),
            (9, 7),
            (20, 8),
            (63, 63),
            (64, 64),
            (65, 70),
            (70, 65),
            (100, 30),
            (30, 100),
            (128, 128),
            (129, 131),
            (192, 150),
            (150, 192),
        ];
        for (width, height) in sizes {
            // The brute force is too slow for large maps that are half trees.
            let sparsities = if width * height <= 5000 {
                [2, 12]
            } else {
                [5, 12]
            };
            for sparsity in sparsities {
                let map = random_map(width, height, sparsity, &mut seed);
                assert_eq!(
                    Day03.part_two(&render(&map, "\n")),
                    brute_force_rotated(&map).to_string(),
                    "{width}x{height}, 1 in {sparsity}"
                );
            }
        }
    }

    /// Tries every top-left corner and side length, as the puzzle describes.
    fn brute_force(map: &[Vec<bool>]) -> u64 {
        let height = map.len();
        let width = map.first().map_or(0, Vec::len);
        let mut squares = 0;
        for row in 0..height {
            for col in 0..width {
                for side in 1..(height - row).min(width - col) {
                    squares += u64::from(
                        map[row][col]
                            && map[row][col + side]
                            && map[row + side][col]
                            && map[row + side][col + side],
                    );
                }
            }
        }
        squares
    }

    /// A reproducible map with roughly one tree in `sparsity` cells.
    fn random_map(width: usize, height: usize, sparsity: u32, seed: &mut u32) -> Vec<Vec<bool>> {
        (0..height)
            .map(|_| {
                (0..width)
                    .map(|_| {
                        *seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                        (*seed >> 16).is_multiple_of(sparsity)
                    })
                    .collect()
            })
            .collect()
    }

    fn render(map: &[Vec<bool>], line_ending: &str) -> String {
        map.iter()
            .map(|row| {
                row.iter()
                    .map(|&tree| if tree { '#' } else { '.' })
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
            .join(line_ending)
    }

    #[test]
    fn part_one_examples() {
        for (map, squares) in EXAMPLES {
            assert_eq!(Day03.part_one(map), squares.to_string(), "{map}");
        }
    }

    #[test]
    fn part_one_accepts_any_line_ending() {
        for (map, squares) in EXAMPLES {
            let crlf = map.replace('\n', "\r\n");
            for text in [format!("{map}\n"), crlf.clone(), format!("{crlf}\r\n")] {
                assert_eq!(Day03.part_one(&text), squares.to_string(), "{text:?}");
            }
        }
    }

    #[test]
    fn part_one_handles_empty_and_single_cell_maps() {
        assert_eq!(Day03.part_one(""), "0");
        assert_eq!(Day03.part_one("#"), "0");
        assert_eq!(Day03.part_one("#\n"), "0");
    }

    /// Widths and heights on both sides of every word boundary, including
    /// non-square maps and the size of the real input.
    #[test]
    fn count_matches_brute_force_on_random_maps() {
        let mut seed = 0x2026;
        let sizes = [
            (1, 1),
            (7, 9),
            (8, 8),
            (9, 20),
            (63, 63),
            (64, 64),
            (65, 70),
            (70, 65),
            (127, 40),
            (128, 128),
            (129, 130),
            (141, 141),
            (192, 150),
            (150, 192),
        ];
        for (width, height) in sizes {
            for sparsity in [2, 12] {
                let map = random_map(width, height, sparsity, &mut seed);
                let expected = brute_force(&map).to_string();
                assert_eq!(
                    Day03.part_one(&render(&map, "\n")),
                    expected,
                    "{width}x{height}, 1 in {sparsity}"
                );
                assert_eq!(
                    Day03.part_one(&render(&map, "\r\n")),
                    expected,
                    "{width}x{height}, 1 in {sparsity}, CRLF"
                );
            }
        }
    }
}
