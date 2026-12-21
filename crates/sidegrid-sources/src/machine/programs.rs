//! The programs that use the most: every process added up under the program's name, with its share of the whole PC.
use super::Process;
use std::collections::HashMap;
use tokio::time::Instant;

/// How many programs are listed.
const MOST: usize = 40;
/// Of those, this many are the ones that use the most processor; the rest use the most memory.
const BY_CPU: usize = 20;

#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub name: String,
    /// Percent of the whole PC: 100 is every core. None until there are two looks, and when a look came too soon after the last.
    pub cpu: Option<f64>,
    pub memory: u64,
    pub count: u32,
}

/// A look that comes sooner than this share of its time after the last says nothing of percentages.
const SOONEST: f64 = 1.0 / 3.0;

/// Keeps the times of the last look, so that the next one can tell what was used in between.
#[derive(Default)]
pub struct Sampler {
    last: HashMap<(u32, u64), u64>,
    at: Option<Instant>,
}

/// What a look at every process makes: the rows, and how many processes and threads there are.
pub struct Look {
    pub rows: Vec<Row>,
    pub processes: usize,
    pub threads: u64,
}

struct Group {
    /// Places in the list of processes.
    members: Vec<usize>,
    cpu: f64,
    memory: u64,
}

impl Sampler {
    /// `cores` is how many the PC has, and `period` how often it is looked at. `identify` says what a program is called and where
    /// its file is, if that is known; it is asked only for the processes of programs that are listed.
    pub fn look(
        &mut self,
        now: Instant,
        period: f64,
        processes: &[Process],
        cores: f64,
        mut identify: impl FnMut(&Process) -> (String, Option<String>),
    ) -> Look {
        let seconds = self.at.map(|at| now.duration_since(at).as_secs_f64());
        // Percentages need a look before, and not one that came too soon after it.
        let measured = seconds.filter(|s| *s >= period * SOONEST);
        let mut cpu: Vec<Option<f64>> = Vec::with_capacity(processes.len());
        let mut groups: HashMap<String, Group> = HashMap::new();
        for (n, p) in processes.iter().enumerate() {
            let share = measured.map(|seconds| {
                // A process that is new has no time to take away: it starts from nothing at the next look.
                let used = self
                    .last
                    .get(&(p.pid, p.create))
                    .map_or(0, |before| p.cpu.saturating_sub(*before));
                used as f64 / 1e7 / seconds / cores.max(1.0) * 100.0
            });
            cpu.push(share);
            let group = groups.entry(p.image.to_lowercase()).or_insert(Group {
                members: Vec::new(),
                cpu: 0.0,
                memory: 0,
            });
            group.members.push(n);
            group.cpu += share.unwrap_or(0.0);
            group.memory += p.memory;
        }
        // A look that was too soon leaves the last one standing, so that the next is measured from it.
        if seconds.is_none() || measured.is_some() {
            self.last = processes
                .iter()
                .map(|p| ((p.pid, p.create), p.cpu))
                .collect();
            self.at = Some(now);
        }

        let mut all: Vec<&Group> = groups.values().collect();
        all.sort_by(|a, b| b.cpu.total_cmp(&a.cpu));
        let mut chosen: Vec<&Group> = all
            .iter()
            .take(BY_CPU)
            .filter(|g| g.cpu > 0.0)
            .copied()
            .collect();
        let mut rest: Vec<&Group> = all.iter().skip(chosen.len()).copied().collect();
        rest.sort_by_key(|g| std::cmp::Reverse(g.memory));
        chosen.extend(rest.into_iter().take(MOST - chosen.len()));

        // Processes of one name are one program, unless their files are in different places, when that is known.
        let mut rows: Vec<(Row, Option<String>)> = Vec::new();
        for group in chosen {
            for &n in &group.members {
                let p = &processes[n];
                let (name, path) = identify(p);
                let same = |(row, at): &(Row, Option<String>)| {
                    row.name == name && (at.is_none() || path.is_none() || *at == path)
                };
                let share = cpu[n];
                match rows.iter_mut().find(|r| same(r)) {
                    Some((row, at)) => {
                        row.cpu = match (row.cpu, share) {
                            (None, None) => None,
                            (a, b) => Some(a.unwrap_or(0.0) + b.unwrap_or(0.0)),
                        };
                        row.memory += p.memory;
                        row.count += 1;
                        *at = at.take().or(path);
                    }
                    None => rows.push((
                        Row {
                            name,
                            cpu: share,
                            memory: p.memory,
                            count: 1,
                        },
                        path,
                    )),
                }
            }
        }
        // The key of the list is the name, so a second program of the same name has a number. It follows the order of the files' places,
        // and not the use of the processor, so that a row keeps its key from one look to the next.
        let mut order: Vec<usize> = (0..rows.len()).collect();
        order.sort_by(|&a, &b| (&rows[a].0.name, &rows[a].1).cmp(&(&rows[b].0.name, &rows[b].1)));
        let mut seen: HashMap<String, u32> = HashMap::new();
        let mut keys: Vec<String> = vec![String::new(); rows.len()];
        for n in order {
            let times = seen.entry(rows[n].0.name.clone()).or_insert(0);
            *times += 1;
            keys[n] = if *times > 1 {
                format!("{} ({times})", rows[n].0.name)
            } else {
                rows[n].0.name.clone()
            };
        }
        let mut rows: Vec<Row> = rows
            .into_iter()
            .zip(keys)
            .map(|((mut row, _), key)| {
                row.name = key;
                // A program is at most the whole PC, however its processes' looks were timed.
                row.cpu = row.cpu.map(|c| c.min(100.0));
                row
            })
            .collect();
        rows.sort_by(|a, b| {
            b.cpu
                .unwrap_or(0.0)
                .total_cmp(&a.cpu.unwrap_or(0.0))
                .then(b.memory.cmp(&a.memory))
        });
        // Two programs with one file name were chosen as one.
        rows.truncate(MOST);
        Look {
            rows,
            processes: processes.len(),
            threads: processes.iter().map(|p| u64::from(p.threads)).sum(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn process(pid: u32, image: &str, cpu: u64, memory: u64) -> Process {
        Process {
            pid,
            create: 1,
            image: image.into(),
            cpu,
            memory,
            threads: 4,
        }
    }

    fn name(p: &Process) -> (String, Option<String>) {
        let name = if p.image.starts_with("alpha") {
            "Alpha"
        } else {
            "Beta"
        };
        (name.to_string(), None)
    }

    #[test]
    fn the_processes_of_a_program_are_added_up_and_the_share_is_of_the_whole_pc() {
        let mut sampler = Sampler::default();
        let t = Instant::now();
        let before = [
            process(1, "alpha.exe", 0, 100),
            process(2, "alpha.exe", 0, 100),
            process(3, "alpha2.exe", 0, 50),
            process(4, "beta.exe", 0, 900),
        ];
        let first = sampler.look(t, 2.0, &before, 4.0, name);
        // Nothing is known of what was used before the first look: the processor is empty, not 0.
        assert!(first.rows.iter().all(|r| r.cpu.is_none()));
        // Two seconds on, each alpha process has used two seconds of one core: 25 % of four.
        let after = [
            process(1, "alpha.exe", 20_000_000, 100),
            process(2, "alpha.exe", 20_000_000, 100),
            process(3, "alpha2.exe", 0, 50),
            process(4, "beta.exe", 0, 900),
        ];
        // A look that came too soon after the last says nothing of percentages, and the next is measured from the first.
        let soon = sampler.look(t + Duration::from_millis(300), 2.0, &after, 4.0, name);
        assert!(soon.rows.iter().all(|r| r.cpu.is_none()));
        let look = sampler.look(t + Duration::from_secs(2), 2.0, &after, 4.0, name);
        assert_eq!(look.rows.len(), 2);
        assert_eq!(
            look.rows[0],
            Row {
                name: "Alpha".into(),
                cpu: Some(50.0),
                memory: 250,
                count: 3
            }
        );
        assert_eq!(look.rows[1].name, "Beta");
        assert_eq!((look.processes, look.threads), (4, 16));
    }

    #[test]
    fn a_number_follows_the_place_of_the_file_and_not_the_use_of_the_processor() {
        let there = |p: &Process| ("Same".to_string(), Some(format!("C:\\{}\\same.exe", p.pid)));
        let mut sampler = Sampler::default();
        let t = Instant::now();
        let at = |a: u64, b: u64| [process(1, "same.exe", a, 10), process(2, "same.exe", b, 20)];
        sampler.look(t, 2.0, &at(0, 0), 1.0, there);
        // The second is the busier now, and then the first: each keeps its name.
        let one = sampler.look(
            t + Duration::from_secs(2),
            2.0,
            &at(10_000_000, 20_000_000),
            1.0,
            there,
        );
        let two = sampler.look(
            t + Duration::from_secs(4),
            2.0,
            &at(50_000_000, 20_000_000),
            1.0,
            there,
        );
        let memory =
            |look: &Look, name: &str| look.rows.iter().find(|r| r.name == name).map(|r| r.memory);
        for look in [&one, &two] {
            assert_eq!(
                (memory(look, "Same"), memory(look, "Same (2)")),
                (Some(10), Some(20))
            );
        }
    }

    #[test]
    fn a_row_is_at_most_the_whole_pc_and_not_each_of_its_processes() {
        let mut sampler = Sampler::default();
        let t = Instant::now();
        let at = |a: u64| [process(1, "alpha.exe", a, 1), process(2, "alpha.exe", a, 1)];
        sampler.look(t, 2.0, &at(0), 1.0, name);
        let look = sampler.look(t + Duration::from_secs(2), 2.0, &at(10_000_000), 1.0, name);
        // Each process used half of the one core: 50 + 50.
        assert_eq!(look.rows[0].cpu, Some(100.0));
        let look = sampler.look(t + Duration::from_secs(4), 2.0, &at(40_000_000), 1.0, name);
        assert_eq!(look.rows[0].cpu, Some(100.0));
    }

    #[test]
    fn two_programs_of_one_name_in_other_places_are_two_with_names_that_differ() {
        let mut sampler = Sampler::default();
        let there = |p: &Process| ("Same".to_string(), Some(format!("C:\\{}\\same.exe", p.pid)));
        let both = [process(1, "same.exe", 0, 10), process(2, "same.exe", 0, 20)];
        let look = sampler.look(Instant::now(), 2.0, &both, 1.0, there);
        let names: Vec<&str> = look.rows.iter().map(|r| r.name.as_str()).collect();
        assert_eq!(names, ["Same (2)", "Same"]);
    }
}
