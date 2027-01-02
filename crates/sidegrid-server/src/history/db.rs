//! `state/history.db`: a row for every minute with the steps of all values in it, and one for every five minutes. All of them
//! are in one row, because a row for each value would write as many pages as there are values.
use super::earlier::{self, Earlier, Handed, Kept, packed, unpacked};
use super::recent::{MINUTE, Ring, STEP, Step, Steps};
use rusqlite::{Connection, Error, ErrorCode, OpenFlags, OptionalExtension};
use rusqlite::{Transaction, TransactionBehavior, params};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

const FORMAT: i64 = 1;
/// How long another program that holds the file is waited for, each time.
const WAIT: Duration = Duration::from_millis(300);
const DAY: u64 = 24 * 60 * MINUTE;
const TABLES: &str = "
    CREATE TABLE IF NOT EXISTS names (id INTEGER PRIMARY KEY, name TEXT NOT NULL UNIQUE);
    CREATE TABLE IF NOT EXISTS tens (start INTEGER PRIMARY KEY, steps BLOB NOT NULL);
    CREATE TABLE IF NOT EXISTS fives (start INTEGER PRIMARY KEY, steps BLOB NOT NULL);
    CREATE TABLE IF NOT EXISTS readings (id INTEGER PRIMARY KEY, readings BLOB NOT NULL);
    CREATE TABLE IF NOT EXISTS earlier (name TEXT PRIMARY KEY, holds INTEGER NOT NULL, until INTEGER NOT NULL, readings BLOB NOT NULL);";
const EMPTIED: &str = "DELETE FROM tens; DELETE FROM fives; DELETE FROM readings; DELETE FROM names; DELETE FROM earlier;";
/// As many names can have a number.
const NAMES: u16 = 60_000;

/// How long a span the steps of ten seconds are for, and those of five minutes.
pub const TENS_FOR: u64 = DAY;
/// A row of `tens`, and of `fives`.
const TEN_ROW: u64 = MINUTE;
pub const FIVE: u64 = 5 * MINUTE;
/// The rows that stay: a day and thirty days, and the one each begins in.
const KEPT: [(&str, u64); 2] = [("tens", DAY / TEN_ROW + 1), ("fives", 30 * DAY / FIVE + 1)];

#[derive(Debug)]
pub enum Trouble {
    /// It can't be used, and never will be.
    Broken(String),
    /// It can't be used now: why, as the end of a sentence.
    Not(String),
}

impl From<Error> for Trouble {
    fn from(e: Error) -> Self {
        use ErrorCode as Is;
        let why = match e.sqlite_error_code() {
            Some(Is::DatabaseCorrupt | Is::NotADatabase) => return Self::Broken(e.to_string()),
            Some(Is::DiskFull) => "the disk is full",
            Some(Is::ReadOnly | Is::CannotOpen | Is::PermissionDenied) => {
                "its file can't be written to"
            }
            Some(Is::DatabaseBusy | Is::DatabaseLocked) => "another program holds its file",
            _ => return Self::Not(e.to_string()),
        };
        Self::Not(why.to_string())
    }
}

/// The lowest, the mean and the highest.
type Three = [f32; 3];

const EMPTY: Three = [f32::NAN; 3];
const THREE: usize = 12;

fn read_three(bytes: &[u8]) -> Three {
    let mut three = EMPTY;
    for (number, bytes) in three.iter_mut().zip(bytes.as_chunks::<4>().0) {
        *number = f32::from_le_bytes(*bytes);
    }
    three
}

fn write_three(to: &mut Vec<u8>, three: Three) {
    for number in three {
        to.extend_from_slice(&number.to_le_bytes());
    }
}

/// Six steps of each value. In a row that is its number and then three numbers for each step.
type Tens = BTreeMap<u16, [Three; 6]>;
/// New ones, each with what of it can be there already.
type NewTens = BTreeMap<u16, [(Three, Option<Three>); 6]>;
const TEN_SIZE: usize = 2 + 6 * THREE;
/// One step of each value, and how many it was made of. In a row that is its number, how many, and three numbers.
type Fives = BTreeMap<u16, (u8, Three)>;
const FIVE_SIZE: usize = 2 + 1 + THREE;

/// What a row has of each value.
fn each(row: &[u8], size: usize) -> impl Iterator<Item = (u16, &[u8])> {
    let values = row.chunks_exact(size);
    values.map(|v| (u16::from_le_bytes([v[0], v[1]]), &v[2..]))
}

fn read_tens(row: &[u8]) -> Tens {
    let steps = |bytes: &[u8]| std::array::from_fn(|n| read_three(&bytes[n * THREE..][..THREE]));
    each(row, TEN_SIZE)
        .map(|(id, bytes)| (id, steps(bytes)))
        .collect()
}

fn read_fives(row: &[u8]) -> Fives {
    let of = each(row, FIVE_SIZE);
    of.map(|(id, bytes)| (id, (bytes[0], read_three(&bytes[1..]))))
        .collect()
}

fn row(db: &Connection, table: &str, start: u64) -> Result<Vec<u8>, Error> {
    let row = format!("SELECT steps FROM {table} WHERE start = ?");
    let row = db.query_row(&row, [start as i64], |row| row.get(0));
    Ok(row.optional()?.unwrap_or_default())
}

fn put(db: &Connection, table: &str, start: u64, steps: &[u8]) -> Result<(), Error> {
    let put = format!("INSERT OR REPLACE INTO {table} VALUES (?, ?)");
    db.execute(&put, params![start as i64, steps])?;
    Ok(())
}

/// Puts steps in a row. What it has already stays: a server that was started again adds to the minute it ended in, and a clock that
/// was put back never says a time twice. Only the first half of a step that went on makes room for all of it.
fn write_tens(db: &Connection, start: u64, new: NewTens) -> Result<(), Error> {
    let mut tens = read_tens(&row(db, "tens", start)?);
    for (id, steps) in new {
        let own = tens.entry(id).or_insert([EMPTY; 6]);
        for (own, (new, was)) in own.iter_mut().zip(steps) {
            if own[1].is_nan() || was == Some(*own) {
                *own = new;
            }
        }
    }
    let mut bytes = Vec::with_capacity(tens.len() * TEN_SIZE);
    for (id, steps) in tens {
        bytes.extend_from_slice(&id.to_le_bytes());
        steps
            .into_iter()
            .for_each(|step| write_three(&mut bytes, step));
    }
    put(db, "tens", start, &bytes)
}

/// Makes the step of these five minutes from those of ten seconds. One that was made of more stays.
fn join(db: &Connection, start: u64) -> Result<(), Error> {
    let mut fives = Fives::new();
    for minute in (start..start + FIVE).step_by(TEN_ROW as usize) {
        for (id, steps) in read_tens(&row(db, "tens", minute)?) {
            for step in steps.into_iter().filter(|s| !s[1].is_nan()) {
                let (count, all) = fives.entry(id).or_insert((0, step));
                *count += 1;
                all[0] = all[0].min(step[0]);
                all[1] += (step[1] - all[1]) / f32::from(*count);
                all[2] = all[2].max(step[2]);
            }
        }
    }
    for (id, old) in read_fives(&row(db, "fives", start)?) {
        let own = fives.entry(id).or_insert(old);
        if old.0 > own.0 {
            *own = old;
        }
    }
    let mut bytes = Vec::with_capacity(fives.len() * FIVE_SIZE);
    for (id, (count, step)) in fives {
        bytes.extend_from_slice(&id.to_le_bytes());
        bytes.push(count);
        write_three(&mut bytes, step);
    }
    put(db, "fives", start, &bytes)
}

pub struct Db {
    db: Connection,
    ids: HashMap<String, u16>,
    /// The five minutes that have steps of ten seconds and aren't joined yet.
    unjoined: BTreeSet<u64>,
}

impl Db {
    pub fn open(file: &Path) -> Result<Self, Trouble> {
        let db = Connection::open(file)?;
        db.busy_timeout(WAIT)?;
        db.pragma_update(None, "journal_mode", "WAL")?;
        db.pragma_update(None, "synchronous", "NORMAL")?;
        db.pragma_update(None, "cache_size", -512)?;
        let format: i64 = db.pragma_query_value(None, "user_version", |row| row.get(0))?;
        if format > FORMAT {
            return Err(Trouble::Broken("a newer Sidegrid made it".into()));
        }
        let found: String = db.pragma_query_value(None, "quick_check", |row| row.get(0))?;
        if found != "ok" {
            return Err(Trouble::Broken("SQLite finds mistakes in it".into()));
        }
        db.execute_batch(TABLES)?;
        if format != FORMAT {
            db.pragma_update(None, "user_version", FORMAT)?;
        }
        let ids = db
            .prepare("SELECT name, id FROM names")?
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
            .collect::<Result<_, _>>()?;
        let unjoined = db
            .prepare(
                "SELECT DISTINCT start / ?1 * ?1 AS five FROM tens
                 WHERE NOT EXISTS (SELECT 1 FROM fives WHERE fives.start = tens.start / ?1 * ?1)",
            )?
            .query_map([FIVE as i64], |row| row.get::<_, i64>(0))?
            .map(|start| start.map(|start| start as u64))
            .collect::<Result<_, _>>()?;
        Ok(Self { db, ids, unjoined })
    }

    /// Nobody else writes until it is done.
    fn begin(db: &mut Connection) -> Result<Transaction<'_>, Error> {
        db.transaction_with_behavior(TransactionBehavior::Immediate)
    }

    /// Where its last minute begins, which can still go on.
    pub fn last(&self) -> Result<u64, Trouble> {
        let last = "SELECT max(start) FROM tens";
        let last: Option<i64> = self.db.query_row(last, [], |row| row.get(0))?;
        Ok(last.unwrap_or_default() as u64)
    }

    /// Writes steps, all or none, and joins every five minutes that are over by now.
    pub fn write(&mut self, steps: &Steps, now: u64) -> Result<(), Trouble> {
        let all = Self::begin(&mut self.db)?;
        // Before any of them is used below.
        if self.ids.len() + steps.len() > usize::from(NAMES) {
            free_numbers(&all, &mut self.ids)?;
        }
        let mut rows = BTreeMap::<u64, NewTens>::new();
        for (name, steps) in steps {
            let Some(id) = number_of(&all, &mut self.ids, name)? else {
                continue;
            };
            for step in steps {
                let start = step.start / TEN_ROW * TEN_ROW;
                let own = rows.entry(start).or_default().entry(id);
                let own = own.or_insert([(EMPTY, None); 6]);
                own[((step.start - start) / STEP) as usize] = (step.numbers(), step.was);
            }
        }
        for (start, tens) in rows {
            write_tens(&all, start, tens)?;
            self.unjoined.insert(start / FIVE * FIVE);
        }
        let over = |start: &u64| start + FIVE <= now;
        for start in self.unjoined.iter().filter(|s| over(s)) {
            join(&all, *start)?;
        }
        all.commit()?;
        self.unjoined.retain(|start| !over(start));
        Ok(())
    }

    /// Takes away the oldest rows, by their number: whatever the clock says, the newest stay. Of what lies after now the first ones
    /// stay, as many: those are the real ones when the clock is behind. What is up to a day after it goes when the clock is known to be
    /// `right`; what is further is left, because a clock that is months behind goes on evenly too.
    pub fn tidy(&mut self, now: u64, right: bool) -> Result<(), Trouble> {
        let all = Self::begin(&mut self.db)?;
        for (table, kept) in KEPT {
            let old = format!(
                "DELETE FROM {table} WHERE start <
                 (SELECT start FROM {table} WHERE start <= ? ORDER BY start DESC LIMIT 1 OFFSET ?)"
            );
            all.execute(&old, [now as i64, kept as i64 - 1])?;
            let far = format!(
                "DELETE FROM {table} WHERE start >
                 (SELECT start FROM {table} WHERE start > ? ORDER BY start LIMIT 1 OFFSET ?)"
            );
            all.execute(&far, [now as i64, kept as i64 - 1])?;
            if right {
                let after = format!("DELETE FROM {table} WHERE start > ? AND start <= ?");
                all.execute(&after, [now as i64, (now + DAY) as i64])?;
            }
        }
        // With the rows of their time, so the clock has no say here either.
        let old = "DELETE FROM earlier WHERE until < (SELECT min(start) FROM fives)";
        all.execute(old, [])?;
        all.commit()?;
        if right {
            self.unjoined
                .retain(|start| *start <= now || *start > now + DAY);
        }
        Ok(())
    }

    /// Keeps readings from elsewhere, all or none, in a row for each value. `source`: how the names of their connection begin. Of a value
    /// that has some already the first stay.
    pub fn hand_over(
        &mut self,
        source: &str,
        all: &[Earlier],
        (holds, now): (u64, u64),
        first: &HashMap<&str, u64>,
    ) -> Result<Handed, Trouble> {
        let mut handed = Handed::default();
        let db = Self::begin(&mut self.db)?;
        let (mut names, mut room) = (HashSet::new(), earlier::READINGS);
        {
            let of_it = "SELECT name, length(readings) FROM earlier WHERE substr(name, 1, ?) = ?";
            let mut of_it = db.prepare(of_it)?;
            let front = format!("{source}.");
            let mut of_it = of_it.query(params![front.chars().count() as i64, front])?;
            while let Some(row) = of_it.next()? {
                names.insert(row.get::<_, String>(0)?);
                room = room.saturating_sub(row.get::<_, i64>(1)? as usize / 12);
            }
        }
        for own in all {
            let Some(first) = first.get(&*own.name) else {
                handed.left.push(
                    "some are of values that have no reading now, so their older ones are left out",
                );
                continue;
            };
            handed.known += 1;
            if names.contains(&*own.name) {
                handed
                    .left
                    .push("some are of values that had theirs from another ask, which stay");
                continue;
            }
            let until = now.min(*first) / STEP * STEP;
            let before = own.readings.partition_point(|(at, _)| *at < until);
            if before == 0 {
                continue;
            }
            if names.len() >= earlier::NAMES || room == 0 {
                handed
                    .left
                    .push("the last values are left out, the connection has too many");
                break;
            }
            let from = before.saturating_sub(room);
            if from > 0 {
                handed
                    .left
                    .push("the oldest are left out, the connection has too many");
            }
            let readings = packed(&own.readings[from..before]);
            room -= before - from;
            let put = "INSERT INTO earlier VALUES (?, ?, ?, ?)";
            db.execute(put, params![own.name, holds as i64, until as i64, readings])?;
            names.insert(own.name.to_string());
        }
        db.commit()?;
        Ok(handed)
    }

    /// Takes the numbers back of names that are in no row any more.
    pub fn tidy_names(&mut self) -> Result<(), Trouble> {
        let all = Self::begin(&mut self.db)?;
        free_numbers(&all, &mut self.ids)?;
        all.commit()?;
        Ok(())
    }

    #[cfg(test)]
    pub fn names(&self) -> usize {
        self.ids.len()
    }

    /// Keeps the readings themselves while the server doesn't run.
    pub fn keep_readings<'a>(
        &mut self,
        rings: impl Iterator<Item = (&'a Arc<str>, &'a Ring)>,
    ) -> Result<(), Trouble> {
        let all = Self::begin(&mut self.db)?;
        for (name, ring) in rings {
            let Some(id) = number_of(&all, &mut self.ids, name)? else {
                continue;
            };
            let mut bytes = Vec::new();
            for (at, number) in ring.iter() {
                bytes.extend_from_slice(&at.to_le_bytes());
                bytes.extend_from_slice(&number.to_le_bytes());
            }
            let put = "INSERT OR REPLACE INTO readings VALUES (?, ?)";
            all.execute(put, params![id, bytes])?;
        }
        all.commit()?;
        Ok(())
    }

    /// The readings that were kept. They are only in memory from here on.
    pub fn take_readings(&mut self) -> Result<Vec<(String, Ring)>, Trouble> {
        let all = Self::begin(&mut self.db)?;
        let kept = "SELECT name, readings FROM readings JOIN names USING (id)";
        let kept = all
            .prepare(kept)?
            .query_map([], |row| {
                let mut ring = Ring::default();
                for bytes in row.get_ref(1)?.as_blob()?.as_chunks::<12>().0 {
                    let (at, number) = bytes.split_at(8);
                    let at = u64::from_le_bytes(at.try_into().unwrap_or_default());
                    let number = f32::from_le_bytes(number.try_into().unwrap_or_default());
                    ring.push(at, number);
                }
                Ok((row.get(0)?, ring))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        if !kept.is_empty() {
            all.execute("DELETE FROM readings", [])?;
        }
        all.commit()?;
        Ok(kept)
    }

    /// Takes everything away, off the disk too.
    pub fn clear(&mut self) -> Result<(), Trouble> {
        let all = Self::begin(&mut self.db)?;
        all.execute_batch(EMPTIED)?;
        all.commit()?;
        self.ids.clear();
        self.unjoined.clear();
        self.shrink()
    }

    /// Takes these names away with all that is kept of them, off the disk too. Every row has all values in it, so each is written anew.
    pub fn forget(&mut self, is_it: &dyn Fn(&str) -> bool) -> Result<(), Trouble> {
        let gone = self.ids.iter().filter(|(name, _)| is_it(name));
        let gone: HashSet<u16> = gone.map(|(_, id)| *id).collect();
        let all = Self::begin(&mut self.db)?;
        let handed = all
            .prepare("SELECT name FROM earlier")?
            .query_map([], |row| row.get::<_, String>(0))?
            .collect::<Result<Vec<_>, _>>()?;
        let handed: Vec<_> = handed.into_iter().filter(|name| is_it(name)).collect();
        if gone.is_empty() && handed.is_empty() {
            return Ok(());
        }
        for name in handed {
            all.execute("DELETE FROM earlier WHERE name = ?", [name])?;
        }
        for (table, size) in [("tens", TEN_SIZE), ("fives", FIVE_SIZE)] {
            let starts = all
                .prepare(&format!("SELECT start FROM {table}"))?
                .query_map([], |row| row.get::<_, i64>(0))?
                .collect::<Result<Vec<_>, _>>()?;
            for start in starts {
                let steps = row(&all, table, start as u64)?;
                let stays = steps.chunks_exact(size);
                let stays = stays.filter(|v| !gone.contains(&u16::from_le_bytes([v[0], v[1]])));
                let stays: Vec<u8> = stays.flatten().copied().collect();
                if stays.len() < steps.len() {
                    put(&all, table, start as u64, &stays)?;
                }
            }
        }
        for id in &gone {
            all.execute("DELETE FROM readings WHERE id = ?", [id])?;
            all.execute("DELETE FROM names WHERE id = ?", [id])?;
        }
        all.commit()?;
        self.ids.retain(|_, id| !gone.contains(id));
        self.shrink()
    }

    /// What was taken away is in no part of the file any more.
    fn shrink(&self) -> Result<(), Trouble> {
        self.db.execute_batch("VACUUM")?;
        // Somebody who is reading keeps the old pages for a moment. They go with the next one.
        let all = "PRAGMA wal_checkpoint(TRUNCATE)";
        self.db.query_row(all, [], |_| Ok(()))?;
        Ok(())
    }
}

/// The number a name has in the rows, a new one if need be. None when there are no more.
fn number_of(
    db: &Connection,
    ids: &mut HashMap<String, u16>,
    name: &str,
) -> Result<Option<u16>, Error> {
    if let Some(id) = ids.get(name) {
        return Ok(Some(*id));
    }
    let taken: HashSet<u16> = ids.values().copied().collect();
    let Some(id) = (1..=NAMES).find(|id| !taken.contains(id)) else {
        return Ok(None);
    };
    db.execute("INSERT INTO names VALUES (?, ?)", params![id, name])?;
    ids.insert(name.to_string(), id);
    Ok(Some(id))
}

fn free_numbers(db: &Connection, ids: &mut HashMap<String, u16>) -> Result<(), Error> {
    let mut used = HashSet::new();
    for (table, size) in [("tens", TEN_SIZE), ("fives", FIVE_SIZE)] {
        let mut rows = db.prepare(&format!("SELECT steps FROM {table}"))?;
        let mut rows = rows.query([])?;
        while let Some(row) = rows.next()? {
            used.extend(each(row.get_ref(0)?.as_blob()?, size).map(|(id, _)| id));
        }
    }
    for id in ids.values().filter(|id| !used.contains(id)) {
        db.execute("DELETE FROM names WHERE id = ?", [id])?;
    }
    ids.retain(|_, id| used.contains(id));
    Ok(())
}

/// Reads beside the one that writes, on a connection of its own, so neither waits for the other.
pub struct Reader(Connection);

impl Reader {
    pub fn open(file: &Path) -> Result<Self, Trouble> {
        let db = Connection::open_with_flags(file, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        db.busy_timeout(WAIT)?;
        // All that is read is of one moment: a number can be another name's in the next.
        db.execute_batch("BEGIN")?;
        Ok(Self(db))
    }

    fn id(&self, name: &str) -> Result<Option<u16>, Error> {
        let id = "SELECT id FROM names WHERE name = ?";
        self.0.query_row(id, [name], |row| row.get(0)).optional()
    }

    /// When the first own reading was that is kept of each of these. Of one that has none nothing is said.
    pub fn first<'a>(
        &self,
        names: impl Iterator<Item = &'a str>,
    ) -> Result<HashMap<&'a str, u64>, Trouble> {
        let mut of = HashMap::new();
        for name in names {
            if let Some(id) = self.id(name)? {
                of.insert(id, name);
            }
        }
        let mut first = HashMap::new();
        for (table, size) in [("tens", TEN_SIZE), ("fives", FIVE_SIZE)] {
            let mut left = of.clone();
            let rows = format!("SELECT start, steps FROM {table} ORDER BY start");
            let mut rows = self.0.prepare(&rows)?;
            let mut rows = rows.query([])?;
            while !left.is_empty()
                && let Some(row) = rows.next()?
            {
                let start = row.get::<_, i64>(0)? as u64;
                let steps = row.get_ref(1)?.as_blob().map_err(Error::from)?;
                for (id, bytes) in each(steps, size) {
                    let Some(name) = left.remove(&id) else {
                        continue;
                    };
                    if size == TEN_SIZE {
                        let steps = bytes.as_chunks::<THREE>().0.iter();
                        let empty = steps.take_while(|step| read_three(&step[..])[1].is_nan());
                        first.insert(name, start + empty.count() as u64 * STEP);
                        continue;
                    }
                    // The five minutes that it begins in start before it, and the steps of ten seconds know when it was.
                    let own = first.entry(name).or_insert(start);
                    if *own / FIVE * FIVE > start {
                        *own = start;
                    }
                }
            }
        }
        Ok(first)
    }

    /// What was handed over of a value.
    pub fn earlier(&self, name: &str) -> Result<Option<Kept>, Trouble> {
        let row = "SELECT holds, until, readings FROM earlier WHERE name = ?";
        let row = self.0.query_row(row, [name], |row| {
            Ok(Kept {
                holds: row.get::<_, i64>(0)? as u64,
                until: row.get::<_, i64>(1)? as u64,
                readings: unpacked(row.get_ref(2)?.as_blob()?),
            })
        });
        Ok(row.optional()?)
    }

    /// Goes through what the rows of a table have of one value, in the order of time.
    fn walk(
        &self,
        (table, size): (&str, usize),
        name: &str,
        (from, to): (u64, u64),
        mut found: impl FnMut(u64, &[u8]),
    ) -> Result<(), Trouble> {
        let Some(id) = self.id(name)? else {
            return Ok(());
        };
        let rows = format!(
            "SELECT start, steps FROM {table} WHERE start >= ? AND start <= ? ORDER BY start"
        );
        let mut rows = self.0.prepare(&rows)?;
        let mut rows = rows.query([from as i64, to as i64])?;
        while let Some(row) = rows.next()? {
            let start: i64 = row.get(0)?;
            let bytes = row.get_ref(1)?.as_blob().map_err(Error::from)?;
            let own = each(bytes, size).find(|(own, _)| *own == id);
            if let Some((_, bytes)) = own {
                found(start as u64, bytes);
            }
        }
        Ok(())
    }

    /// The steps of ten seconds that begin in this time.
    pub fn tens(&self, name: &str, from: u64, to: u64) -> Result<Vec<Step>, Trouble> {
        let mut steps = Vec::new();
        let rows = (from / TEN_ROW * TEN_ROW, to);
        self.walk(("tens", TEN_SIZE), name, rows, |start, bytes| {
            for (n, bytes) in bytes.as_chunks::<THREE>().0.iter().enumerate() {
                let start = start + n as u64 * STEP;
                if (from..=to).contains(&start) {
                    steps.extend(step(start, read_three(bytes), 1));
                }
            }
        })?;
        Ok(steps)
    }

    /// The steps of five minutes that begin in this time and are over at the end of it.
    pub fn fives(&self, name: &str, from: u64, to: u64) -> Result<Vec<Step>, Trouble> {
        let mut steps = Vec::new();
        let rows = (from, to.saturating_sub(FIVE));
        self.walk(("fives", FIVE_SIZE), name, rows, |start, bytes| {
            steps.extend(step(start, read_three(&bytes[1..]), bytes[0].into()));
        })?;
        Ok(steps)
    }
}

/// None when there was no reading.
fn step(start: u64, [low, mean, high]: Three, weight: u32) -> Option<Step> {
    let step = Step {
        start,
        low,
        mean,
        high,
        weight,
        was: None,
    };
    (!mean.is_nan()).then_some(step)
}
