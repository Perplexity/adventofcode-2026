/// One Advent of Code day. Every day implements this and is run through it.
pub trait Day {
    /// The day of the month, 1 to 25.
    fn number(&self) -> u8;

    fn part_one(&self, input: &str) -> String;

    fn part_two(&self, input: &str) -> String;
}
