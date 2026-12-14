use std::collections::hash_map::Entry;
use std::collections::{HashMap, VecDeque};

use crate::day::Day;

pub struct Day06;

// Lights on the edge of the grid have fewer than four wires, and the corners
// have two. That is enough to find the way from a corner to the middle.

/// Light IDs the fast path can index directly. ID 0 is kept free to mean "no
/// light" in an unused neighbour slot.
const IDS: usize = 2048;
/// How many places in the input are read at once.
const CURSORS: usize = 4;
/// How many wires are converted and recorded together.
const BATCH: usize = 512;

/// Bits in a light ID the fast path can index.
const ID_BITS: u32 = IDS.trailing_zeros();

/// Wires as up to four neighbours per light, indexed by ID and packed into
/// one word each: every new neighbour is shifted in at the bottom.
///
/// Packing matters for speed. With a separate count per light, where each
/// neighbour is written depends on a count that has just been read, and the
/// processor will not run ahead past a write whose address it does not know
/// yet. Here the address is always just the light's ID.
struct Wires {
    packed: [u64; IDS],
}

impl Wires {
    /// No wires yet.
    fn new() -> Self {
        Self { packed: [0; IDS] }
    }

    /// Records a wire between two lights. Both IDs must be below `IDS`.
    #[inline(always)]
    fn connect(&mut self, a: usize, b: usize) {
        self.packed[a] = self.packed[a] << ID_BITS | b as u64;
        self.packed[b] = self.packed[b] << ID_BITS | a as u64;
    }

    /// The light's neighbours, with 0 in the unused slots.
    fn neighbours(&self, light: u16) -> [u16; 4] {
        let packed = self.packed[usize::from(light)];
        std::array::from_fn(|slot| (packed >> (ID_BITS * slot as u32)) as u16 % IDS as u16)
    }

    /// How many wires the light has.
    fn count(&self, light: u16) -> u32 {
        (64 - self.packed[usize::from(light)].leading_zeros()).div_ceil(ID_BITS)
    }

    /// The next light along the edge of the grid after `at`, for a walk that
    /// arrived from `from`. An edge light has exactly one neighbour with
    /// fewer than four wires besides the one just left.
    #[inline(always)]
    fn along_edge(&self, from: u16, at: u16) -> Option<u16> {
        self.neighbours(at)
            .into_iter()
            .find(|&next| next != 0 && next != from && self.count(next) < 4)
    }

    /// The light straight on from `at`, for a walk that arrived from `from`.
    /// A tangled grid has no "forward", but straight on is the one neighbour
    /// that shares no light with `from` except `at`; the lights to either
    /// side share a second one, diagonally behind.
    #[inline(always)]
    fn straight_on(&self, from: u16, at: u16) -> Option<u16> {
        let behind = self.neighbours(from);
        self.neighbours(at).into_iter().find(|&next| {
            next != 0
                && next != from
                && !self
                    .neighbours(next)
                    .into_iter()
                    .any(|shared| shared != 0 && shared != at && behind.contains(&shared))
        })
    }
}

/// The value of up to four ASCII digits packed into the top of a word, as
/// `read_wires` leaves them: most significant digit in the lowest byte that
/// is used, zero bytes below.
#[inline(always)]
fn number(digits: u32) -> u32 {
    let digits = digits & 0x0F0F_0F0F;
    let pairs = digits * 10 + (digits >> 8);
    (pairs & 0xFF) * 100 + (pairs >> 16 & 0xFF)
}

/// Records the first `waiting` wires of a batch, each given as the digits of
/// its two lights. Returns false if any ID is 0 or too large to index.
fn record(lights: &[u32; BATCH], others: &[u32; BATCH], waiting: usize, wires: &mut Wires) -> bool {
    // Convert the whole batch; entries past `waiting` are stale but harmless,
    // and a fixed length lets the loop run on several at once.
    let mut light_ids = [0u16; BATCH];
    let mut other_ids = [0u16; BATCH];
    for (id, &digits) in light_ids.iter_mut().zip(lights) {
        *id = number(digits) as u16;
    }
    for (id, &digits) in other_ids.iter_mut().zip(others) {
        *id = number(digits) as u16;
    }

    // Every ID must be from 1 to `IDS - 1`. Taking the largest of each ID
    // less one, so that 0 wraps round to the top, checks both ends at once.
    let largest = light_ids[..waiting]
        .iter()
        .chain(&other_ids[..waiting])
        .fold(0, |largest, &id| largest.max(id.wrapping_sub(1)));

    for wire in 0..waiting {
        wires.connect(
            usize::from(light_ids[wire]) % IDS,
            usize::from(other_ids[wire]) % IDS,
        );
    }
    usize::from(largest) < IDS - 1
}

/// Reads the wires into `wires`, which must start empty, or returns false if a
/// light's ID is 0 or too large for the fast path. Accepts LF or CRLF line
/// endings.
///
/// The caller owns the table so that it is built where it will be used. Handed
/// back by value it was copied on the way, and the extra stack that took was
/// slow the first time it was touched.
///
/// Reading is split in two because the steps have different shapes. Finding
/// where each number ends is a chain of dependent steps, kept as short as
/// possible so that several cursors can run side by side. Turning digits into
/// numbers and recording the wires is independent work on each wire, done a
/// batch at a time.
fn read_wires(bytes: &[u8], wires: &mut Wires) -> bool {
    // Wires read but not yet recorded: the digits of the two lights of each.
    let mut lights = [0u32; BATCH];
    let mut others = [0u32; BATCH];
    let mut waiting = 0;
    let mut fits = true;

    // A cursor before `limit` can read a whole word.
    let limit = bytes.len().saturating_sub(8);

    // One stretch of whole lines per cursor, each starting just after a
    // newline. A stretch that would start at or past `limit` is left empty.
    // Each cursor also keeps the digits of the light whose line it is on.
    let mut position = [limit; CURSORS];
    let mut light = [0u32; CURSORS];
    let mut stop = [limit; CURSORS];
    position[0] = 0;
    let mut last = 0;
    for (index, position) in position.iter_mut().enumerate().skip(1) {
        let near = (bytes.len() / CURSORS * index).min(limit);
        let after_newline = bytes[near..limit]
            .iter()
            .position(|&byte| byte == b'\n')
            .map_or(limit, |at| near + at + 1);
        if after_newline < limit {
            *position = after_newline;
            stop[last] = after_newline;
            last = index;
        }
    }

    // Reads the number at a cursor and the character after it, and queues a
    // wire if the number is one of a light's connections. The bytes must
    // extend eight past the cursor.
    //
    // There are no branches: a number followed by `-` becomes the cursor's
    // light, and any other number is queued as a wire to it. A wire is always
    // written to the end of the batch, and the end only moves if it was real.
    //
    // This is a macro, working on plain local variables, so that the counters
    // stay in registers. Kept in a struct, they were written back to memory
    // on every step, and each step then waited for the one before.
    macro_rules! read {
        ($bytes:expr, $position:expr, $light:expr) => {{
            let word = u64::from_le_bytes($bytes[$position..$position + 8].try_into().unwrap());
            // Of the characters in the input, only digits have bit 4 set.
            let not_digits = !(word >> 4) & 0x0101_0101_0101_0101;
            let digits = not_digits.trailing_zeros() / 8;
            let length = digits.min(4);
            fits &= digits <= 4;

            // Shift the digits to the top of the low four bytes, which pads a
            // short number with zero bytes and drops everything after it.
            let packed = (word << (32 - 8 * length)) as u32;
            let after = (word >> (8 * length)) as u8;
            let is_light = u32::from(after == b'-');
            let is_connection = u32::from(length != 0) & (is_light ^ 1);

            lights[waiting] = $light;
            others[waiting] = packed;
            waiting += is_connection as usize;

            // All ones to take the new light, zero to keep the old one.
            let take = is_light.wrapping_neg();
            $light = (packed & take) | ($light & !take);
            // Step over the number, the character after it, and the LF of a
            // CRLF.
            $position += length as usize + 1 + usize::from(after == b'\r');
        }};
    }
    // Records the waiting wires if there is not room for more.
    macro_rules! make_room {
        ($more:expr) => {
            if waiting + $more > BATCH {
                fits &= record(&lights, &others, waiting, wires);
                waiting = 0;
            }
        };
    }

    // All cursors in step while every stretch has numbers left, then each
    // stretch's leftovers.
    while (0..CURSORS).all(|index| position[index] < stop[index]) {
        make_room!(CURSORS);
        for index in 0..CURSORS {
            read!(bytes, position[index], light[index]);
        }
    }
    for index in 0..CURSORS {
        while position[index] < stop[index] {
            make_room!(1);
            read!(bytes, position[index], light[index]);
        }
    }

    // The last few bytes, copied somewhere with room to read past them. The
    // last cursor may have stopped partway through a line, so it carries on.
    let rest = &bytes[position[last].min(bytes.len())..];
    let mut padded = [0; 24];
    padded[..rest.len()].copy_from_slice(rest);
    let mut at = 0;
    while at < rest.len() {
        make_room!(1);
        read!(padded, at, light[last]);
    }
    fits &= record(&lights, &others, waiting, wires);

    fits
}

/// The light in the middle of an odd-sided square grid, or `None` if the
/// wires do not look like one.
///
/// Rather than search the whole grid, this walks to the middle: from a corner
/// halfway along one edge, then straight inwards the same number of steps.
/// That visits about one light per row instead of all of them.
fn middle(wires: &Wires) -> Option<u16> {
    let lights = wires.packed.iter().filter(|&&packed| packed != 0).count();
    let side = (lights as f64).sqrt().round() as usize;
    if side * side != lights || side.is_multiple_of(2) {
        return None;
    }
    let half = (side - 1) / 2;
    let neighbours = |light: u16| wires.neighbours(light);
    let count = |light: u16| wires.count(light);

    // Along the edge: from a corner, keep to lights with fewer than four
    // wires.
    let corner = (1..IDS as u16).find(|&light| count(light) == 2)?;
    let mut from = corner;
    let mut at = neighbours(corner).into_iter().find(|&next| next != 0)?;
    for _ in 1..half {
        let next = wires.along_edge(from, at)?;
        (from, at) = (at, next);
    }

    // Inwards: the first step is to the edge light's only neighbour with
    // four wires, and after that straight on.
    let inner = neighbours(at).into_iter().find(|&next| count(next) == 4)?;
    (from, at) = (at, inner);
    for _ in 1..half {
        let next = wires.straight_on(from, at)?;
        (from, at) = (at, next);
    }

    Some(at)
}

/// The four ways along the edges of the grid, in the order a walk round the
/// edge takes them.
const HEADINGS: [[i16; 2]; 4] = [[1, 0], [0, 1], [-1, 0], [0, -1]];

/// Where each of `lights` sits in the grid, counting from one corner, or
/// `None` if the wires do not look like a grid at least three lights wide and
/// high. Which corner, and which way round, is arbitrary.
///
/// The grid is never laid out in full. One walk round the edge gives every
/// edge light its place. Any other light then walks in a straight line until
/// it reaches the edge, and its place follows from where it came out and how
/// many steps that took.
fn places<const N: usize>(wires: &Wires, lights: [u16; N]) -> Option<[[i64; 2]; N]> {
    let count = |light: u16| wires.count(light);

    // Where each edge light is.
    let mut edge = [[0i16; 2]; IDS];
    // The corner opposite the one the walk starts from.
    let mut far = [0i16; 2];

    let corner = (1..IDS as u16).find(|&light| count(light) == 2)?;
    let mut side = 0;
    let mut place = [0i16; 2];
    let mut from = corner;
    let mut at = wires.neighbours(corner)[0];
    let mut closed = false;
    for _ in 0..IDS {
        let ahead = HEADINGS[side];
        place = [place[0] + ahead[0], place[1] + ahead[1]];
        edge[usize::from(at)] = place;
        if at == corner {
            closed = true;
            break;
        }
        if count(at) == 2 {
            if side == 1 {
                far = place;
            }
            side += 1;
            if side == 4 {
                return None;
            }
        }
        let next = wires.along_edge(from, at)?;
        (from, at) = (at, next);
    }

    // A real grid brings the walk back to where it started after four sides,
    // and has the right number of lights on the edge and inside it.
    let [width, height] = [far[0] as usize + 1, far[1] as usize + 1];
    let all = wires.packed.iter().filter(|&&packed| packed != 0).count();
    let inside = wires
        .packed
        .iter()
        .filter(|&&packed| packed >> (3 * ID_BITS) != 0)
        .count();
    if !closed
        || side != 3
        || place != [0, 0]
        || width < 3
        || height < 3
        || all != width * height
        || inside != (width - 2) * (height - 2)
    {
        return None;
    }

    let mut found = [[0; 2]; N];
    for (found, &light) in found.iter_mut().zip(&lights) {
        let mut at = light;
        let mut steps = 0;
        match count(light) {
            0 => return None,
            4 => {
                let mut from = light;
                at = wires.neighbours(light)[0];
                steps = 1;
                while count(at) == 4 {
                    if steps as usize > IDS {
                        return None;
                    }
                    let next = wires.straight_on(from, at)?;
                    (from, at) = (at, next);
                    steps += 1;
                }
            }
            _ => {}
        }
        // The light is `steps` inwards from the edge the walk came out at.
        // Only lights inside the grid take steps, and they never come out at
        // a corner, so the edge is not in doubt.
        let [x, y] = edge[usize::from(at)];
        let [x, y] = if y == 0 {
            [x, steps]
        } else if x == far[0] {
            [x - steps, y]
        } else if y == far[1] {
            [x, y - steps]
        } else {
            [steps, y]
        };
        *found = [i64::from(x), i64::from(y)];
    }
    Some(found)
}

/// A light and the coordinates it has to end up at.
type Anchor = (u64, [i64; 2]);

/// Where the puzzle says lights 1, 2 and 3 go.
const ANCHORS: [Anchor; 3] = [(1, [47, 30]), (2, [29, 59]), (3, [56, 35])];
/// The light to find.
const WANTED: u64 = 2026;

/// Where `wanted` ends up once the grid is flipped, turned and moved so that
/// three of its lights land where they should. Each pair is a light's place
/// in the grid and the coordinates it must end up at. `None` if no flip and
/// turn fits all three.
fn orient(anchors: [([i64; 2], [i64; 2]); 3], wanted: [i64; 2]) -> Option<[i64; 2]> {
    let (first, target) = anchors[0];
    for swap in [false, true] {
        for flip_x in [1, -1] {
            for flip_y in [1, -1] {
                // Turn about the first anchor, then put it on its target.
                let moved = |place: [i64; 2]| {
                    let [x, y] = [place[0] - first[0], place[1] - first[1]];
                    let [x, y] = if swap { [y, x] } else { [x, y] };
                    [target[0] + flip_x * x, target[1] + flip_y * y]
                };
                if anchors
                    .iter()
                    .all(|&(place, target)| moved(place) == target)
                {
                    return Some(moved(wanted));
                }
            }
        }
    }
    None
}

/// The coordinates of `wanted` in the correctly oriented grid, or `None` if
/// the fast path cannot tell.
fn locate(wires: &Wires, anchors: &[Anchor; 3], wanted: u64) -> Option<[i64; 2]> {
    let index = |light: u64| {
        u16::try_from(light)
            .ok()
            .filter(|&id| usize::from(id) < IDS)
    };
    let lights = [
        index(anchors[0].0)?,
        index(anchors[1].0)?,
        index(anchors[2].0)?,
        index(wanted)?,
    ];
    let [a, b, c, wanted] = places(wires, lights)?;
    orient(
        [(a, anchors[0].1), (b, anchors[1].1), (c, anchors[2].1)],
        wanted,
    )
}

/// Every light's neighbours, with no limit on light IDs.
fn wires_any_ids(input: &str) -> HashMap<u64, Vec<u64>> {
    let mut wires: HashMap<u64, Vec<u64>> = HashMap::new();
    for line in input.lines() {
        let Some((light, connections)) = line.trim().split_once('-') else {
            continue;
        };
        let light: u64 = light.parse().expect("light ID is a number");
        for connection in connections.split(',') {
            let connection: u64 = connection.parse().expect("light ID is a number");
            wires.entry(light).or_default().push(connection);
            wires.entry(connection).or_default().push(light);
        }
    }
    wires
}

/// How many wires away from `start` every light is.
fn distances(wires: &HashMap<u64, Vec<u64>>, start: u64) -> HashMap<u64, i64> {
    let mut distance = HashMap::from([(start, 0)]);
    let mut queue = VecDeque::from([start]);
    while let Some(light) = queue.pop_front() {
        let next = distance[&light] + 1;
        for &connection in &wires[&light] {
            if let Entry::Vacant(unreached) = distance.entry(connection) {
                unreached.insert(next);
                queue.push_back(connection);
            }
        }
    }
    distance
}

/// The same coordinates with no limit on light IDs, by a different method:
/// a light's distances from two corners that share an edge give its place.
fn locate_any_ids(input: &str, anchors: &[Anchor; 3], wanted: u64) -> Option<[i64; 2]> {
    let wires = wires_any_ids(input);
    let mut corners: Vec<u64> = wires
        .iter()
        .filter(|(_, connections)| connections.len() == 2)
        .map(|(&light, _)| light)
        .collect();
    corners.sort_unstable();
    let (&first, others) = corners.split_first()?;
    let from_first = distances(&wires, first);
    // The nearest other corner is at the far end of one of the first's edges.
    let &second = others.iter().min_by_key(|&corner| from_first[corner])?;
    let from_second = distances(&wires, second);
    let span = from_first[&second];

    // Along that edge the two distances change in opposite directions, and
    // away from it they grow together.
    let place = |light: u64| {
        let (a, b) = (*from_first.get(&light)?, *from_second.get(&light)?);
        Some([(a - b + span) / 2, (a + b - span) / 2])
    };
    orient(
        [
            (place(anchors[0].0)?, anchors[0].1),
            (place(anchors[1].0)?, anchors[1].1),
            (place(anchors[2].0)?, anchors[2].1),
        ],
        place(wanted)?,
    )
}

/// The coordinates of `wanted`, as the puzzle writes them.
fn coordinates(input: &str, anchors: &[Anchor; 3], wanted: u64) -> String {
    let mut wires = Wires::new();
    let [x, y] = read_wires(input.as_bytes(), &mut wires)
        .then(|| locate(&wires, anchors, wanted))
        .flatten()
        .or_else(|| locate_any_ids(input, anchors, wanted))
        .expect("three lights of a grid that fix where the wanted light goes");
    format!("{x},{y}")
}

/// The same answer with no limit on light IDs.
fn middle_any_ids(input: &str) -> u64 {
    let wires = wires_any_ids(input);

    let mut queue: VecDeque<u64> = wires
        .iter()
        .filter(|(_, connections)| connections.len() < 4)
        .map(|(&light, _)| light)
        .collect();
    let mut reached: HashMap<u64, bool> = queue.iter().map(|&light| (light, true)).collect();
    let mut middle = 0;
    while let Some(light) = queue.pop_front() {
        middle = light;
        for &connection in &wires[&light] {
            if reached.insert(connection, true).is_none() {
                queue.push_back(connection);
            }
        }
    }
    middle
}

impl Day for Day06 {
    fn number(&self) -> u8 {
        6
    }

    fn part_one(&self, input: &str) -> String {
        let mut wires = Wires::new();
        let found = read_wires(input.as_bytes(), &mut wires)
            .then(|| middle(&wires))
            .flatten();
        match found {
            Some(light) => light.to_string(),
            None => middle_any_ids(input).to_string(),
        }
    }

    fn part_two(&self, input: &str) -> String {
        coordinates(input, &ANCHORS, WANTED)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXAMPLE: &str = "7-8\n6-9,8\n1-4,6\n5-7,6,2\n9-2,4\n3-1\n8-3\n";

    /// The wires as the fast path reads them, or `None` if it declines.
    fn wires_of(bytes: &[u8]) -> Option<Wires> {
        let mut wires = Wires::new();
        read_wires(bytes, &mut wires).then_some(wires)
    }

    /// A number below `below`, different on every call.
    fn random(seed: &mut u32, below: u64) -> u64 {
        *seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        u64::from(*seed >> 8) % below
    }

    /// A manual for a grid of the given size, with shuffled light IDs and
    /// each wire listed once from a randomly chosen end, and the IDs row by
    /// row.
    fn grid_manual(
        width: usize,
        height: usize,
        largest_id: u64,
        seed: &mut u32,
    ) -> (String, Vec<u64>) {
        // Distinct IDs from 1 to `largest_id`, in a shuffled order.
        let mut ids: Vec<u64> = (1..=largest_id).collect();
        for i in (1..ids.len()).rev() {
            ids.swap(i, random(seed, i as u64 + 1) as usize);
        }
        ids.truncate(width * height);
        let id = |row: usize, column: usize| ids[row * width + column];

        let mut connections: HashMap<u64, Vec<u64>> = HashMap::new();
        let mut wire = |a: u64, b: u64, flip: bool| {
            let (from, to) = if flip { (b, a) } else { (a, b) };
            connections.entry(from).or_default().push(to);
        };
        for row in 0..height {
            for column in 0..width {
                if column + 1 < width {
                    wire(id(row, column), id(row, column + 1), random(seed, 2) == 0);
                }
                if row + 1 < height {
                    wire(id(row, column), id(row + 1, column), random(seed, 2) == 0);
                }
            }
        }

        let mut lines: Vec<String> = connections
            .iter()
            .map(|(light, others)| {
                let others: Vec<String> = others.iter().map(u64::to_string).collect();
                format!("{light}-{}", others.join(","))
            })
            .collect();
        lines.sort();
        (lines.join("\n"), ids)
    }

    #[test]
    fn part_two_example() {
        let anchors = [(1, [11, 20]), (2, [10, 22]), (3, [12, 20])];
        assert_eq!(coordinates(EXAMPLE, &anchors, 7), "12,22");
        assert_eq!(coordinates(EXAMPLE.trim_end(), &anchors, 7), "12,22");
        assert_eq!(
            coordinates(&EXAMPLE.replace('\n', "\r\n"), &anchors, 7),
            "12,22"
        );
        let wires = wires_of(EXAMPLE.as_bytes()).unwrap();
        assert_eq!(locate(&wires, &anchors, 7), Some([12, 22]));
        assert_eq!(locate_any_ids(EXAMPLE, &anchors, 7), Some([12, 22]));
    }

    #[test]
    fn orients_every_flip_and_turn() {
        // Three lights at (0,0), (3,0) and (0,1), and a fourth at (2,5).
        let places = [[0, 0], [3, 0], [0, 1]];
        for (targets, wanted) in [
            ([[10, 10], [13, 10], [10, 11]], [12, 15]),
            ([[10, 10], [7, 10], [10, 11]], [8, 15]),
            ([[10, 10], [13, 10], [10, 9]], [12, 5]),
            ([[10, 10], [7, 10], [10, 9]], [8, 5]),
            ([[10, 10], [10, 13], [11, 10]], [15, 12]),
            ([[10, 10], [10, 7], [11, 10]], [15, 8]),
            ([[10, 10], [10, 13], [9, 10]], [5, 12]),
            ([[10, 10], [10, 7], [9, 10]], [5, 8]),
        ] {
            let anchors = [0, 1, 2].map(|anchor| (places[anchor], targets[anchor]));
            assert_eq!(orient(anchors, [2, 5]), Some(wanted), "{targets:?}");
        }
        // A stretched grid fits no flip or turn.
        let stretched = [([0, 0], [0, 0]), ([3, 0], [6, 0]), ([0, 1], [0, 2])];
        assert_eq!(orient(stretched, [2, 5]), None);
    }

    /// Grids of several shapes, each with several choices of lights and
    /// every flip and turn. The fast path must answer for every grid it can
    /// index that is at least three lights wide and high.
    #[test]
    fn locates_lights_in_random_grids() {
        let mut seed = 0x0606;
        for (width, height) in [
            (3, 3),
            (3, 9),
            (4, 7),
            (8, 3),
            (11, 11),
            (40, 17),
            (41, 41),
            (2, 6),
            (5, 2),
        ] {
            for largest_id in [(width * height) as u64, 2026, 90_000] {
                let largest_id = largest_id.max((width * height) as u64);
                let (manual, ids) = grid_manual(width, height, largest_id, &mut seed);
                let fast = largest_id < IDS as u64 && width >= 3 && height >= 3;
                let wires = wires_of(manual.as_bytes());

                for trial in 0..40 {
                    // Four different lights, the first three not in a line.
                    let cells: [[i64; 2]; 4] = loop {
                        let cells = [(); 4].map(|()| {
                            [
                                random(&mut seed, width as u64) as i64,
                                random(&mut seed, height as u64) as i64,
                            ]
                        });
                        let [a, b, c, d] = cells;
                        let cross = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
                        if cross != 0 && ![a, b, c].contains(&d) {
                            break cells;
                        }
                    };
                    let id = |cell: [i64; 2]| ids[cell[1] as usize * width + cell[0] as usize];

                    // One of the eight flips and turns, and somewhere to put it.
                    let turn = trial % 8;
                    let offset = [
                        random(&mut seed, 200) as i64 - 100,
                        random(&mut seed, 200) as i64 - 100,
                    ];
                    let moved = |[x, y]: [i64; 2]| {
                        let [x, y] = if turn & 1 == 0 { [x, y] } else { [y, x] };
                        let x = if turn & 2 == 0 { x } else { -x };
                        let y = if turn & 4 == 0 { y } else { -y };
                        [x + offset[0], y + offset[1]]
                    };
                    let anchors = [0, 1, 2].map(|anchor| (id(cells[anchor]), moved(cells[anchor])));
                    let wanted = id(cells[3]);
                    let expected = moved(cells[3]);
                    let context = format!("{width}x{height}, IDs to {largest_id}, trial {trial}");

                    let located = wires
                        .as_ref()
                        .and_then(|wires| locate(wires, &anchors, wanted));
                    assert_eq!(located, fast.then_some(expected), "{context}");
                    assert_eq!(
                        locate_any_ids(&manual, &anchors, wanted),
                        Some(expected),
                        "{context}"
                    );

                    if trial == 0 {
                        for ending in ["\n", "\r\n"] {
                            for trailing in ["", ending] {
                                let input = manual.replace('\n', ending) + trailing;
                                assert_eq!(
                                    coordinates(&input, &anchors, wanted),
                                    format!("{},{}", expected[0], expected[1]),
                                    "{context}, {ending:?}, {trailing:?}"
                                );
                            }
                        }
                    }
                }
            }
        }
    }

    /// The fast path and the fallback use different methods, so agreeing on
    /// the real input checks both. Skipped if the input is not there.
    #[test]
    fn both_methods_agree_on_the_real_input() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/inputs/day06.txt");
        let Ok(input) = std::fs::read_to_string(path) else {
            return;
        };
        let wires = wires_of(input.as_bytes()).unwrap();
        let fast = locate(&wires, &ANCHORS, WANTED);
        assert!(fast.is_some());
        assert_eq!(fast, locate_any_ids(&input, &ANCHORS, WANTED));
        println!("day 6 part two on the real input: {fast:?}");
    }

    #[test]
    fn part_one_example() {
        assert_eq!(Day06.part_one(EXAMPLE), "6");
        assert_eq!(Day06.part_one(EXAMPLE.trim_end()), "6");
        assert_eq!(Day06.part_one(&EXAMPLE.replace('\n', "\r\n")), "6");
        assert_eq!(middle_any_ids(EXAMPLE), 6);
    }

    #[test]
    fn numbers_of_every_length_are_read() {
        let wires = wires_of(b"7-12,345,2047\n12-345\n").unwrap();
        let neighbours = |light: u16| {
            let mut lights: Vec<u16> = wires
                .neighbours(light)
                .into_iter()
                .filter(|&light| light != 0)
                .collect();
            lights.sort_unstable();
            lights
        };
        assert_eq!(neighbours(7), [12, 345, 2047]);
        assert_eq!(neighbours(12), [7, 345]);
        assert_eq!(neighbours(345), [7, 12]);
        assert_eq!(neighbours(2047), [7]);
        assert_eq!(wires.count(7), 3);
        assert_eq!(wires.count(12), 2);
        assert_eq!(wires.count(1), 0);
    }

    #[test]
    fn fast_path_declines_ids_it_cannot_index() {
        for input in [
            "1-2048\n2-1\n",
            "1-2,3\n4-99999\n",
            "0-1\n1-2\n",
            "1-2\n2-0",
        ] {
            assert!(wires_of(input.as_bytes()).is_none(), "{input:?}");
        }
    }

    /// Grids of several sizes in every line-ending shape, with IDs both
    /// inside and outside what the fast path can index.
    #[test]
    fn finds_the_middle_of_random_grids() {
        let mut seed = 0x2026;
        for side in [3, 5, 7, 11, 21, 41] {
            for largest_id in [(side * side) as u64, 2026, 90_000] {
                let largest_id = largest_id.max((side * side) as u64);
                let (manual, ids) = grid_manual(side, side, largest_id, &mut seed);
                let middle = ids[(side / 2) * side + side / 2];
                let fast = largest_id < IDS as u64;
                assert_eq!(wires_of(manual.as_bytes()).is_some(), fast);

                for ending in ["\n", "\r\n"] {
                    for trailing in ["", ending] {
                        let input = manual.replace('\n', ending) + trailing;
                        assert_eq!(
                            Day06.part_one(&input),
                            middle.to_string(),
                            "side {side}, IDs to {largest_id}, {ending:?}, {trailing:?}"
                        );
                    }
                }
            }
        }
    }
}
