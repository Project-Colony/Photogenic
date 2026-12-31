//! Where each photo of the table lies: in rows, by day, under the name of the
//! month. Worked out for all of them at once, so that ten thousand photos cost
//! no more to draw than the ones in sight.

use super::pile::CARD;
use crate::engine::album::Album;
use iced::{Point, Rectangle, Size, Vector};
use std::ops::Range;

/// Between two photos, in points of the design.
const GAP: Size = Size::new(16.0, 18.0);
/// How much larger the photos can be to fill their rows.
const LARGER: f32 = 1.18;
/// The name of a month, with the space around.
const MONTH: f32 = 64.0;
/// Between two days.
const NEXT_DAY: f32 = 14.0;

#[derive(Debug, Clone, PartialEq)]
pub struct Rows {
    pub rows: Vec<Row>,
    pub width: f32,
    pub height: f32,
    /// Pixels of the window for a point of the design.
    pub unit: f32,
    /// The width of the dates, at the left of the photos.
    pub dates: f32,
    columns: usize,
    /// From one photo to the next.
    step: Vector,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Row {
    pub top: f32,
    pub height: f32,
    pub kind: Kind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// The name of a month, by its place in the album.
    Month(usize),
    /// `day` is the one that starts with this row.
    Photos {
        first: usize,
        count: usize,
        day: Option<usize>,
    },
}

impl Rows {
    /// `dates` is the room for the dates. `below` is left free under the last
    /// row: something lies there.
    pub fn new(album: &Album, width: f32, unit: f32, dates: f32, below: f32) -> Self {
        let step = Vector::new(CARD.width + GAP.width, CARD.height + GAP.height);
        // The last photo of a row has nothing after it.
        let room = width - dates + GAP.width * unit;
        let columns = ((room / (step.x * unit)) as usize).max(1);
        // As large as the rows allow, so that they end where the window does.
        let unit = unit * (room / (step.x * unit * columns as f32)).clamp(1.0, LARGER);
        let step = step * unit;
        let mut rows = Vec::new();
        let mut top = 0.0;
        let mut push = |height: f32, kind| {
            rows.push(Row { top, height, kind });
            top += height;
        };
        let mut months = album.months.iter().enumerate().peekable();
        for (index, day) in album.days.iter().enumerate() {
            if let Some((month, _)) = months.next_if(|(_, month)| month.first == day.first) {
                push(MONTH * unit, Kind::Month(month));
            }
            let end = day.first + day.count;
            for first in (day.first..end).step_by(columns) {
                let count = columns.min(end - first);
                let is_last = first + count == end;
                let kind = Kind::Photos {
                    first,
                    count,
                    day: (first == day.first).then_some(index),
                };
                push(step.y + if is_last { NEXT_DAY * unit } else { 0.0 }, kind);
            }
        }
        Self {
            rows,
            width,
            height: top + below,
            unit,
            dates,
            columns,
            step,
        }
    }

    /// The rows that can be seen between two heights.
    pub fn between(&self, top: f32, bottom: f32) -> &[Row] {
        let first = self.rows.partition_point(|row| row.top + row.height <= top);
        let end = self.rows.partition_point(|row| row.top < bottom);
        &self.rows[first..end.max(first)]
    }

    /// The photos of these rows.
    pub fn photos_between(&self, top: f32, bottom: f32) -> Range<usize> {
        let rows = self.between(top, bottom).iter();
        let photos = rows.filter_map(|row| match row.kind {
            Kind::Photos { first, count, .. } => Some(first..first + count),
            Kind::Month(_) => None,
        });
        photos
            .reduce(|all, next| all.start..next.end)
            .unwrap_or(0..0)
    }

    /// Where a photo lies, without its tilt.
    pub fn place(&self, photo: usize) -> Rectangle {
        let row = &self.rows[self.row_of(photo)];
        let Kind::Photos { first, .. } = row.kind else {
            return Rectangle::default();
        };
        self.in_row(row, photo - first)
    }

    fn in_row(&self, row: &Row, column: usize) -> Rectangle {
        let corner = Point::new(self.dates + column as f32 * self.step.x, row.top);
        Rectangle::new(corner, CARD * self.unit)
    }

    pub fn at(&self, at: Point) -> Option<usize> {
        let [row, ..] = self.between(at.y, at.y + 1.0) else {
            return None;
        };
        let Kind::Photos { first, count, .. } = row.kind else {
            return None;
        };
        (0..count)
            .find(|column| self.in_row(row, *column).contains(at))
            .map(|column| first + column)
    }

    /// The row of a photo. There is at least one photo.
    fn row_of(&self, photo: usize) -> usize {
        // A month counts as its first photo: the row right after its name.
        let is_before = |rank: usize| match self.rows[rank].kind {
            Kind::Photos { first, .. } => first <= photo,
            Kind::Month(_) => matches!(
                self.rows.get(rank + 1).map(|row| row.kind),
                Some(Kind::Photos { first, .. }) if first <= photo
            ),
        };
        let (mut low, mut high) = (0, self.rows.len());
        while low < high {
            let middle = low.midpoint(high);
            if is_before(middle) {
                low = middle + 1;
            } else {
                high = middle;
            }
        }
        low.saturating_sub(1)
    }

    /// The photo beside `photo`, in one of the four directions. Up and down keep
    /// the column, as far as the next row goes.
    pub fn beside(&self, photo: usize, count: usize, way: Vector) -> usize {
        let last = count.saturating_sub(1);
        if way.x < 0.0 {
            return photo.saturating_sub(1);
        }
        if way.x > 0.0 {
            return (photo + 1).min(last);
        }
        let own = self.row_of(photo);
        let Kind::Photos { first, .. } = self.rows[own].kind else {
            return photo;
        };
        let column = photo - first;
        let into = |row: &Row| match row.kind {
            Kind::Photos { first, count, .. } => Some(first + column.min(count - 1)),
            Kind::Month(_) => None,
        };
        let next = if way.y < 0.0 {
            self.rows[..own].iter().rev().find_map(into)
        } else {
            self.rows[own + 1..].iter().find_map(into)
        };
        next.unwrap_or(photo)
    }

    /// The month whose photos are at this height.
    pub fn month_at(&self, y: f32) -> Option<usize> {
        let end = self.rows.partition_point(|row| row.top <= y);
        let above = self.rows[..end].iter().rev();
        above.into_iter().find_map(|row| match row.kind {
            Kind::Month(month) => Some(month),
            Kind::Photos { .. } => None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::album::tests::photo;
    use jiff::civil::date;

    /// Seven photos on the 22nd, one on the 3rd, two in November.
    fn album() -> Album {
        let days = [(12, 22); 7].into_iter().chain([(12, 3), (11, 9), (11, 9)]);
        let photos = days.map(|(month, day)| photo("a", date(2026, month, day)));
        Album::new(photos.collect())
    }

    fn rows() -> Rows {
        // Room for three photos.
        Rows::new(&album(), 640.0, 1.0, 100.0, 50.0)
    }

    #[test]
    fn a_day_starts_a_row_and_a_month_has_its_name_above() {
        let kinds: Vec<_> = rows().rows.iter().map(|row| row.kind).collect();
        let photos = |first, count, day| Kind::Photos { first, count, day };
        assert_eq!(
            kinds,
            [
                Kind::Month(0),
                photos(0, 3, Some(0)),
                photos(3, 3, None),
                photos(6, 1, None),
                photos(7, 1, Some(1)),
                Kind::Month(1),
                photos(8, 2, Some(2)),
            ]
        );
        let rows = rows();
        for pair in rows.rows.windows(2) {
            assert_eq!(pair[0].top + pair[0].height, pair[1].top);
        }
    }

    #[test]
    fn a_photo_is_found_where_it_was_placed() {
        let rows = rows();
        for photo in 0..10 {
            let place = rows.place(photo);
            assert_eq!(rows.at(place.center()), Some(photo));
            assert!(place.x >= 100.0 && place.x + place.width <= 640.5);
            let seen = rows.photos_between(place.y, place.y + 1.0);
            assert!(seen.contains(&photo));
        }
        assert_eq!(rows.at(Point::new(50.0, 100.0)), None, "on the dates");
        assert_eq!(rows.photos_between(0.0, 9999.0), 0..10);
        assert_eq!(rows.photos_between(-50.0, 10.0), 0..0);
        assert_eq!(rows.month_at(0.0), Some(0));
        assert_eq!(rows.month_at(rows.place(9).y), Some(1));
    }

    #[test]
    fn the_arrow_keys_reach_every_photo() {
        let rows = rows();
        let go = |photo, x, y| rows.beside(photo, 10, Vector::new(x, y));
        assert_eq!(go(0, -1.0, 0.0), 0);
        assert_eq!(go(2, 1.0, 0.0), 3);
        assert_eq!(go(9, 1.0, 0.0), 9);
        assert_eq!(go(1, 0.0, 1.0), 4);
        assert_eq!(go(4, 0.0, 1.0), 6, "a shorter row");
        assert_eq!(go(7, 0.0, 1.0), 8, "over the name of a month");
        assert_eq!(go(9, 0.0, -1.0), 7);
        assert_eq!(go(1, 0.0, -1.0), 1);
        assert_eq!(go(9, 0.0, 1.0), 9);
    }

    #[test]
    fn a_narrow_window_and_an_empty_album_have_their_rows() {
        let narrow = Rows::new(&album(), 90.0, 1.0, 40.0, 0.0);
        assert_eq!(narrow.place(3).x, 40.0);
        let none = Rows::new(&Album::default(), 700.0, 1.0, 100.0, 0.0);
        assert_eq!((none.height, none.month_at(0.0)), (0.0, None));
        assert_eq!(none.photos_between(0.0, 100.0), 0..0);
    }
}
