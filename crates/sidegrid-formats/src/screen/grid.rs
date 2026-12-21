//! Where things lie on a screen's grid: inside it, and not on each other.
use crate::finding::{Rule, Sink};
use serde_json::Value;

/// Column, row, columns, rows.
pub(super) type Place = [i64; 4];

/// The most columns or rows a grid has, so the most a place can hold.
const MOST: i64 = 96;

pub(super) fn place(value: Option<&Value>) -> Option<Place> {
    let items = value?.as_array()?;
    let numbers: Vec<i64> = items
        .iter()
        .filter_map(Value::as_i64)
        .filter(|n| (0..=MOST).contains(n))
        .collect();
    numbers.try_into().ok()
}

/// The grid of the screen: its columns and rows.
pub(super) fn size(doc: &Value) -> (i64, i64) {
    let of = |key: &str| {
        doc.pointer(&format!("/grid/{key}"))
            .and_then(Value::as_i64)
            .unwrap_or(0)
    };
    (of("columns"), of("rows"))
}

/// A place has room for something, and lies inside the grid.
pub(super) fn inside(place: Place, grid: (i64, i64), at: &str, sink: &mut Sink) {
    let [column, row, columns, rows] = place;
    if columns < 1 || rows < 1 {
        sink.error(
            Rule::Meaning,
            at,
            "it is less than one column and one row large",
            "give it at least 1 column and 1 row",
        );
    } else if column + columns > grid.0 || row + rows > grid.1 {
        sink.error(
            Rule::Meaning,
            at,
            format!(
                "it reaches column {} and row {}, and the grid has {} columns and {} rows",
                column + columns,
                row + rows,
                grid.0,
                grid.1
            ),
            "move it or make it smaller",
        );
    }
}

pub(super) fn overlap(a: Place, b: Place) -> bool {
    a[0] < b[0] + b[2] && b[0] < a[0] + a[2] && a[1] < b[1] + b[3] && b[1] < a[1] + a[3]
}

/// Each pair of these that lie on each other, as the names of the two.
pub(super) fn crossing(places: &[(String, Place)]) -> Vec<(&str, &str)> {
    let mut found = Vec::new();
    for (i, (first, a)) in places.iter().enumerate() {
        for (second, b) in &places[i + 1..] {
            if overlap(*a, *b) {
                found.push((first.as_str(), second.as_str()));
            }
        }
    }
    found
}
