use crate::day::Day;

pub struct Day02;

/// Maps a colour letter to a byte that sorts in waypoint order:
/// `r < o < y < g < b < v`. Three byte operations, so a loop over it
/// vectorises where a lookup table would not.
#[inline(always)]
fn rank(color: u8) -> u8 {
    (color.wrapping_add(7) ^ 12).wrapping_add(139)
}

/// Position of a colour within one `roygbv` cycle.
fn index(color: u8) -> u64 {
    match color {
        b'r' => 0,
        b'o' => 1,
        b'y' => 2,
        b'g' => 3,
        b'b' => 4,
        _ => 5,
    }
}

/// Total distance travelled, starting on red.
///
/// A move from colour `a` to colour `b` covers `index(b) - index(a)`, plus 6
/// if that is not positive because the robot had to pass into the next cycle.
/// Summed over the program the differences telescope to the index of the last
/// colour, so only the moves that wrap need counting. The input must contain
/// only the six colour letters.
fn distance(program: &[u8]) -> u64 {
    let Some(&last) = program.last() else {
        return 0;
    };

    // The first move is from red, and only wraps if it is to red.
    let mut wraps = u64::from(program[0] == b'r');

    // Every other move is a neighbouring pair. Counting in blocks of 128 keeps
    // each block's count in a `u8`, so the comparison runs on full byte lanes.
    let from = &program[..program.len() - 1];
    let to = &program[1..];
    for (from, to) in from.chunks(128).zip(to.chunks(128)) {
        let block = from
            .iter()
            .zip(to)
            .fold(0u8, |count, (&a, &b)| count + u8::from(rank(b) <= rank(a)));
        wraps += u64::from(block);
    }

    index(last) + 6 * wraps
}

/// Total distance after rearranging the program so every move is the longest
/// one still available.
///
/// From any colour the longest move is to the same colour (6), then to the
/// colour one place back in the cycle (5), and so on. So the robot spends all
/// of its current colour, steps back to the nearest colour it still has, and
/// repeats: it visits the colours in the order `r v b g y o`, skipping any the
/// program lacks. Each instruction is worth 6, less the number of places the
/// robot stepped back in total, which is just how far along that order the
/// last colour present is.
fn rearranged_distance(program: &[u8]) -> u64 {
    // Search from the far end of the visiting order; the first colour found
    // is the last one visited. `o` is 5 places back from red, `v` is 1.
    let places_back = b"oygbv"
        .iter()
        .position(|color| program.contains(color))
        .map_or(0, |found| 5 - found as u64);

    (6 * program.len() as u64).saturating_sub(places_back)
}

impl Day for Day02 {
    fn number(&self) -> u8 {
        2
    }

    fn part_one(&self, input: &str) -> String {
        distance(input.trim_ascii_end().as_bytes()).to_string()
    }

    fn part_two(&self, input: &str) -> String {
        rearranged_distance(input.trim_ascii_end().as_bytes()).to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Walks the waypoints one instruction at a time, as the puzzle describes.
    fn simulate(program: &[u8]) -> u64 {
        let mut at = 0;
        let mut total = 0;
        for &color in program {
            let to = index(color);
            total += (to + 6 - at - 1) % 6 + 1;
            at = to;
        }
        total
    }

    #[test]
    fn part_one_examples() {
        assert_eq!(Day02.part_one("obbvb"), "16");
        assert_eq!(Day02.part_one("roygbv"), "11");
        assert_eq!(Day02.part_one("vbgyor"), "30");
        assert_eq!(Day02.part_one("vvvvvv"), "35");
    }

    #[test]
    fn part_one_ignores_a_trailing_line_ending() {
        assert_eq!(Day02.part_one("obbvb\n"), "16");
        assert_eq!(Day02.part_one("obbvb\r\n"), "16");
        assert_eq!(Day02.part_one(""), "0");
    }

    #[test]
    fn rank_sorts_colors_in_waypoint_order() {
        let ranks = b"roygbv".map(rank);
        assert!(ranks.is_sorted_by(|a, b| a < b), "{ranks:?}");
    }

    /// Picks the longest available move one instruction at a time, as the
    /// puzzle describes.
    fn simulate_rearranged(program: &[u8]) -> u64 {
        let mut left = [0u32; 6];
        for &color in program {
            left[index(color) as usize] += 1;
        }

        let mut at = 0;
        let mut total = 0;
        for _ in program {
            let (distance, to) = (0..6)
                .filter(|&to| left[to] > 0)
                .map(|to| ((to + 6 - at - 1) % 6 + 1, to))
                .max()
                .unwrap();
            left[to] -= 1;
            total += distance as u64;
            at = to;
        }
        total
    }

    #[test]
    fn part_two_examples() {
        assert_eq!(Day02.part_two("rybryb"), "32");
        assert_eq!(Day02.part_two("vrvbvg"), "33");
        assert_eq!(Day02.part_two("groovyyoyo"), "55");
        assert_eq!(Day02.part_two("roygbvroygbvroygbv"), "103");
    }

    #[test]
    fn part_two_ignores_a_trailing_line_ending() {
        assert_eq!(Day02.part_two("rybryb\n"), "32");
        assert_eq!(Day02.part_two("rybryb\r\n"), "32");
        assert_eq!(Day02.part_two(""), "0");
    }

    /// Every subset of the six colours, at several program lengths.
    #[test]
    fn rearranged_distance_matches_simulation_for_every_color_subset() {
        let mut seed = 0x2026_u32;
        for subset in 1..64u32 {
            let colors: Vec<u8> = (0..6)
                .filter(|bit| subset >> bit & 1 == 1)
                .map(|bit| b"roygbv"[bit])
                .collect();
            for len in [1, 2, 7, 40] {
                let program: Vec<u8> = (0..len)
                    .map(|_| {
                        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                        colors[(seed >> 24) as usize % colors.len()]
                    })
                    .collect();
                assert_eq!(
                    rearranged_distance(&program),
                    simulate_rearranged(&program),
                    "{}",
                    String::from_utf8_lossy(&program)
                );
            }
        }
    }

    /// Every program length up to several blocks, so block boundaries and
    /// partial blocks are all compared against the step-by-step simulation.
    #[test]
    fn distance_matches_simulation_at_every_length() {
        let mut seed = 0x2026_u32;
        let program: Vec<u8> = (0..700)
            .map(|_| {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                b"roygbv"[(seed >> 24) as usize % 6]
            })
            .collect();

        for len in 0..=program.len() {
            let program = &program[..len];
            assert_eq!(distance(program), simulate(program), "length {len}");
        }
    }
}
