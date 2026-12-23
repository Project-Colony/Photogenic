//! The cells that say something, and what each of them says of a distance.

use super::page::{CELLS, Side, apart, is_close, is_same};

/// The most cells that vote, for each of the two pictures.
const VOTERS: usize = 700;
/// The fewest that can decide.
pub const QUORUM: usize = 14;
/// What a cell that disagrees takes back. Three out of five have to agree: a
/// film can play in the page.
const AGAINST: usize = 3;
const FOR: usize = 2;
/// What a distance is compared with has to see at most so many times more.
pub const PART: usize = 4;

/// A cell that says something.
#[derive(Debug, Clone, Copy)]
pub struct Voter {
    pub line: usize,
    pub cell: usize,
}

/// The cells of `page` that differ from the line above, and that are not the same
/// in `other` at the same place.
pub fn moving<H, O>(page: &Side<H>, other: &Side<O>) -> Vec<Voter>
where
    H: Fn(usize, usize) -> bool,
    O: Fn(usize, usize) -> bool,
{
    let mut voters = Vec::new();
    for line in 1..page.sketch.len() {
        for cell in 0..CELLS {
            let now = page.sketch[line][cell];
            let is_telling = !is_same(now, page.sketch[line - 1][cell]);
            let other = other.sketch.get(line);
            let is_fixed = other.is_some_and(|other| is_same(now, other[cell]));
            if is_telling && !is_fixed && !(page.is_hidden)(line, cell) {
                voters.push(Voter { line, cell });
            }
        }
    }
    voters
}

/// Some of them, from everywhere. Not at regular steps: the rows of a table have as
/// many voters each, and the same ones would always be left out.
pub fn a_few(voters: &[Voter]) -> Vec<Voter> {
    if voters.len() <= VOTERS {
        return voters.to_vec();
    }
    let mut dice = 0x9E37_79B9_u32;
    let start = |index| index * voters.len() / VOTERS;
    (0..VOTERS)
        .map(|index| {
            dice ^= dice << 13;
            dice ^= dice >> 17;
            dice ^= dice << 5;
            let (from, to) = (start(index), start(index + 1));
            voters[from + dice as usize % (to - from)]
        })
        .collect()
}

/// What a voter says of a distance.
#[derive(Clone, Copy)]
enum Vote {
    /// Out of the picture, or under something.
    Nothing,
    /// The pixels are the same, this far apart.
    For(u32),
    Against,
}

/// A distance, and what each voter says of it.
pub struct Trial {
    pub by: isize,
    votes: Vec<Vote>,
}

impl Trial {
    pub fn new<O, N>(
        by: isize,
        come: &[Voter],
        gone: &[Voter],
        old: &Side<O>,
        new: &Side<N>,
    ) -> Option<Self>
    where
        O: Fn(usize, usize) -> bool,
        N: Fn(usize, usize) -> bool,
    {
        let vote = |there: Option<(&[u8], &[u8])>, cell| match there {
            None => Vote::Nothing,
            Some((here, there)) => match apart(here, there, cell) {
                (sum, most) if is_close(sum, most) => Vote::For(sum),
                _ => Vote::Against,
            },
        };
        let come = come.iter().map(|Voter { line, cell }| {
            let there = old.seen(*line, by, *cell);
            vote(there.map(|there| (new.line(*line), old.line(there))), *cell)
        });
        let gone = gone.iter().map(|Voter { line, cell }| {
            let there = new.seen(*line, -by, *cell);
            vote(there.map(|there| (old.line(*line), new.line(there))), *cell)
        });
        let votes: Vec<Vote> = come.chain(gone).collect();
        let count = |is: fn(&&Vote) -> bool| votes.iter().filter(is).count();
        let same = count(|vote| matches!(vote, Vote::For(_)));
        let others = count(|vote| matches!(vote, Vote::Against));
        agrees(same, others).then_some(Self { by, votes })
    }

    /// Whether `other` is out of the question next to this one: all of the page is not
    /// needed to see it.
    pub fn beats(&self, other: &Self) -> bool {
        let seen = |trial: &Self| {
            let votes = trial.votes.iter();
            votes.filter(|vote| !matches!(vote, Vote::Nothing)).count()
        };
        if seen(self) * PART < seen(other) {
            return false;
        }
        let mut score = Score::default();
        for votes in self.votes.iter().zip(&other.votes) {
            match votes {
                (Vote::For(_), Vote::Against) => score.better += 1,
                (Vote::Against, Vote::For(_)) => score.worse += 1,
                _ => {}
            }
        }
        score.is_clear()
    }

    /// The least difference, among what both see.
    pub fn is_closer(&self, other: &Self) -> bool {
        let sums = self.votes.iter().zip(&other.votes);
        let (a, b) = sums.fold((0, 0), |(a, b), votes| match votes {
            (Vote::For(one), Vote::For(two)) => (a + one, b + two),
            _ => (a, b),
        });
        a < b
    }
}

/// How often one distance is right where another one is wrong.
#[derive(Default)]
pub struct Score {
    pub better: usize,
    pub worse: usize,
}

impl Score {
    pub fn is_clear(&self) -> bool {
        /// Fewer than this can be an accident.
        const FEW: usize = 6;
        const TIMES: usize = 4;
        self.better >= FEW + TIMES * self.worse
    }
}

pub fn agrees(same: usize, others: usize) -> bool {
    same >= QUORUM && FOR * same > AGAINST * others
}
