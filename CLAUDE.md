# Advent of Code 2026

Solutions for Advent of Code 2026, days 1 through 25. The project is written entirely in Rust.

## Architecture

Every day is solved through one polymorphic interface. Do not write a day as a standalone binary or a free-standing script.

- `Day` is the base trait. Each day (`Day01` to `Day25`) is its own struct that implements it.
- `Day` has two methods, one per puzzle part: `part_one` and `part_two`. These are the `partOne` / `partTwo` of the design, named in snake_case because Rust lints against camelCase method names.
- The day runner holds every day as a `Box<dyn Day>` and calls them through the trait, so adding a day never changes the runner's logic.

```rust
pub trait Day {
    fn number(&self) -> u8;
    fn part_one(&self, input: &str) -> String;
    fn part_two(&self, input: &str) -> String;
}
```

Both parts return `String` so days with numeric and text answers share one signature.

## Timing

- Each part of each day is timed separately, in nanoseconds, using the `quanta` crate (`Clock::raw` before and after, then `Clock::delta_as_nanos`).
- Do not use `std::time::Instant` for timing. On Windows it only ticks every 100 ns; `quanta` reads the CPU cycle counter, which ticks every 10 ns on this machine.
- Time only the call to `part_one` / `part_two`. Reading the input file is not part of the measurement.
- Timing lives in the runner, not in the day implementations.

## Day runner

The runner runs all days in order and prints, for each day:

- the answer to part one and the time it took, in nanoseconds
- the answer to part two and the time it took, in nanoseconds

After the last day it prints the total time taken to run all of them, which is the sum of every part's time.

## Layout

```
src/
  main.rs        day runner
  day.rs         the Day trait
  days/
    mod.rs       registers every day in order
    day01.rs     one file per day, up to day25.rs
inputs/
  day01.txt      puzzle input per day (not committed)
```

## Adding a day

1. Create `src/days/dayNN.rs` with a `DayNN` struct that implements `Day`.
2. Register it in `src/days/mod.rs` so the runner picks it up.
3. Save the puzzle input as `inputs/dayNN.txt`.

## Commands

- `cargo run --release` runs every day. Always use `--release` when looking at timings; debug builds are not representative.
- Builds target the CPU they are compiled on (`target-cpu=native` in `.cargo/config.toml`), so the compiler can use every instruction set this machine has. A binary built here may not run on an older CPU.
- `cargo test` runs the tests. Put each day's example input and expected answers in a `#[cfg(test)]` module in that day's file.

## Rules

- These are LeetCode-style puzzles: optimization, efficiency, and speed are the most important factors. Choose the algorithm and data structures for the lowest runtime, and prefer the faster solution over the shorter or more readable one when they conflict.
- Rust only. No other languages for solutions, tooling, or scripts.- Puzzle inputs stay out of git (`inputs/` is ignored). Advent of Code asks that inputs are not redistributed.
