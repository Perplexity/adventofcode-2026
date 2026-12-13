use crate::day::Day;

mod day01;

/// Every implemented day, in the order the runner executes them.
pub fn all() -> Vec<Box<dyn Day>> {
    vec![Box::new(day01::Day01)]
}
