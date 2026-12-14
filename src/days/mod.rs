use crate::day::Day;

mod day01;
mod day02;
mod day03;

/// Every implemented day, in the order the runner executes them.
pub fn all() -> Vec<Box<dyn Day>> {
    vec![
        Box::new(day01::Day01),
        Box::new(day02::Day02),
        Box::new(day03::Day03),
    ]
}
