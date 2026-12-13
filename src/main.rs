mod day;
mod days;

use std::fs;
use std::io::{self, Write};
use std::path::Path;

use quanta::Clock;

use day::Day;

const PROJECT_DIR: &str = env!("CARGO_MANIFEST_DIR");

/// Runs one part and returns its answer with the elapsed time in nanoseconds.
///
/// Reads the CPU cycle counter through `quanta` because the OS clock behind
/// `std::time::Instant` only ticks every 100 ns on Windows.
fn timed(clock: &Clock, part: impl FnOnce() -> String) -> (String, u64) {
    let start = clock.raw();
    let answer = part();
    let end = clock.raw();
    (answer, clock.delta_as_nanos(start, end))
}

/// Runs every day against its input file in `input_dir`, writing answers and
/// timings to `out`. Returns the total time of all parts in nanoseconds.
fn run(
    days: &[Box<dyn Day>],
    input_dir: &Path,
    clock: &Clock,
    out: &mut impl Write,
) -> io::Result<u64> {
    let mut total = 0;

    for day in days {
        let number = day.number();
        let path = input_dir.join(format!("day{number:02}.txt"));
        let input = match fs::read_to_string(&path) {
            Ok(input) => input,
            Err(error) => {
                writeln!(out, "Day {number:02}: skipped, {}: {error}", path.display())?;
                continue;
            }
        };

        let (answer_one, nanos_one) = timed(clock, || day.part_one(&input));
        let (answer_two, nanos_two) = timed(clock, || day.part_two(&input));
        total += nanos_one + nanos_two;

        writeln!(out, "Day {number:02}")?;
        writeln!(out, "  Part 1: {answer_one:<24} {nanos_one:>14} ns")?;
        writeln!(out, "  Part 2: {answer_two:<24} {nanos_two:>14} ns")?;
    }

    writeln!(out, "Total: {total} ns")?;
    Ok(total)
}

fn main() -> io::Result<()> {
    // Creating the clock calibrates it, so do that before any part is timed.
    let clock = Clock::new();
    let mut out = io::stdout().lock();
    run(
        &days::all(),
        &Path::new(PROJECT_DIR).join("inputs"),
        &clock,
        &mut out,
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Fake(u8);

    impl Day for Fake {
        fn number(&self) -> u8 {
            self.0
        }

        fn part_one(&self, input: &str) -> String {
            format!("one:{}", input.trim())
        }

        fn part_two(&self, input: &str) -> String {
            format!("two:{}", input.trim())
        }
    }

    fn temp_input_dir(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("aoc2026-{name}-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn prints_each_part_and_a_total() {
        let dir = temp_input_dir("runs");
        fs::write(dir.join("day03.txt"), "abc\n").unwrap();
        let days: Vec<Box<dyn Day>> = vec![Box::new(Fake(3))];
        let mut out = Vec::new();

        let total = run(&days, &dir, &Clock::new(), &mut out).unwrap();

        let text = String::from_utf8(out).unwrap();
        assert!(text.contains("Day 03"), "{text}");
        assert!(text.contains("Part 1: one:abc"), "{text}");
        assert!(text.contains("Part 2: two:abc"), "{text}");
        assert!(text.ends_with(&format!("Total: {total} ns\n")), "{text}");
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn skips_a_day_with_no_input_file() {
        let dir = temp_input_dir("skips");
        let days: Vec<Box<dyn Day>> = vec![Box::new(Fake(7))];
        let mut out = Vec::new();

        let total = run(&days, &dir, &Clock::new(), &mut out).unwrap();

        let text = String::from_utf8(out).unwrap();
        assert!(text.contains("Day 07: skipped"), "{text}");
        assert!(!text.contains("Part 1"), "{text}");
        assert_eq!(total, 0);
        fs::remove_dir_all(dir).unwrap();
    }
}
