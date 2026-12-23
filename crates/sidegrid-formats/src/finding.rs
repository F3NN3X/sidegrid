//! What the checker says: a finding is one thing wrong, with where and how to fix it.
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    Error,
    Warning,
    Note,
}

/// Which kind of mistake it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Rule {
    /// The file doesn't have the shape the format asks for.
    Format,
    /// A name that is unknown, or not written as a name is.
    Names,
    /// Something is in the wrong place in the folder.
    Inside,
    /// A colour that isn't a role.
    Roles,
    /// It's written right but doesn't make sense.
    Meaning,
    /// Something that is needed isn't there.
    Complete,
    /// Work of others without its credit.
    Credit,
    /// Text that is too hard to read.
    Readable,
    /// More than three large changes of light a second.
    Flash,
    /// Something that has to be seen is out of sight.
    Visible,
    /// Too much drawn at once, or too large to be fast.
    Fast,
    /// A script that broke or ran too long, and is stopped.
    Stop,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Finding {
    pub rule: Rule,
    pub level: Level,
    /// Relative to the package, with forward slashes.
    pub file: String,
    /// Where in the file: `view.col[1].row[0].gauge`. Empty for the file as a whole.
    pub at: String,
    pub problem: String,
    pub fix: String,
}

/// More errors, and more warnings and notes together, than this in one file are not worth listing. Errors are still counted:
/// one more says how many were left out, so a file with an error never passes.
const MOST_FINDINGS: usize = 200;
/// A name longer than this is cut short where it is shown.
const LONGEST_NAME: usize = 60;

/// The findings of one file, as they are found.
pub struct Sink {
    pub file: String,
    pub findings: Vec<Finding>,
    /// A size the schema caps was broken, so what's inside is not worth checking further.
    pub capped: bool,
    /// Errors found, listed or not, and the other findings.
    errors: usize,
    others: usize,
    /// Where the line that says how many errors are left out lies.
    summary: Option<usize>,
}

/// Names a person wrote can be any length, and a message must not be.
fn short(text: &str) -> String {
    let mut shown = String::with_capacity(text.len().min(512));
    let mut run = 0usize;
    // What is printed never holds a control character or one that turns text round: a package wrote some of it.
    for c in sidegrid_scripts::clean(text).chars() {
        if matches!(c, ' ' | '"' | '.' | '[' | ']') {
            run = 0;
        } else {
            run += 1;
        }
        if run <= LONGEST_NAME {
            shown.push(c);
        } else if run == LONGEST_NAME + 1 {
            shown.push('…');
        }
    }
    shown
}

impl Sink {
    pub fn new(file: impl Into<String>) -> Self {
        Self {
            file: file.into(),
            findings: Vec::new(),
            capped: false,
            errors: 0,
            others: 0,
            summary: None,
        }
    }

    pub fn add(
        &mut self,
        level: Level,
        rule: Rule,
        at: &str,
        problem: impl Into<String>,
        fix: impl Into<String>,
    ) {
        if level == Level::Error {
            self.errors += 1;
            if self.errors > MOST_FINDINGS {
                let left = self.errors - MOST_FINDINGS;
                let problem = format!("... and {left} more errors, which are not listed");
                match self.summary {
                    Some(at) => self.findings[at].problem = problem,
                    None => {
                        self.summary = Some(self.findings.len());
                        self.findings.push(Finding {
                            rule: Rule::Format,
                            level: Level::Error,
                            file: self.file.clone(),
                            at: String::new(),
                            problem,
                            fix: "fix the first ones and check again".to_string(),
                        });
                    }
                }
                return;
            }
        } else {
            self.others += 1;
            if self.others > MOST_FINDINGS {
                if self.others == MOST_FINDINGS + 1 {
                    self.findings.push(Finding {
                        rule: Rule::Format,
                        level: Level::Note,
                        file: self.file.clone(),
                        at: String::new(),
                        problem: "... and more warnings and notes".to_string(),
                        fix: String::new(),
                    });
                }
                return;
            }
        }
        self.findings.push(Finding {
            rule,
            level,
            file: self.file.clone(),
            at: short(at),
            problem: short(&problem.into()),
            fix: short(&fix.into()),
        });
    }

    /// Whether so many errors are found that going on with this file is not worth it.
    pub fn stopped(&self) -> bool {
        self.errors > MOST_FINDINGS
    }

    /// The errors found, listed or not.
    pub fn errors(&self) -> usize {
        self.errors
    }

    pub fn error(
        &mut self,
        rule: Rule,
        at: &str,
        problem: impl Into<String>,
        fix: impl Into<String>,
    ) {
        self.add(Level::Error, rule, at, problem, fix);
    }

    pub fn warning(
        &mut self,
        rule: Rule,
        at: &str,
        problem: impl Into<String>,
        fix: impl Into<String>,
    ) {
        self.add(Level::Warning, rule, at, problem, fix);
    }
}

/// Everything found in one package.
#[derive(Debug, Clone, Serialize)]
pub struct Report {
    pub package: String,
    pub findings: Vec<Finding>,
    /// What the package may do, worked out from its files.
    pub access: Vec<crate::access::Access>,
    /// Whether a theme in it has something that moves: a loop in a drawing, or an effect that moves.
    pub moves: bool,
}

impl Report {
    pub fn count(&self, level: Level) -> usize {
        self.findings.iter().filter(|f| f.level == level).count()
    }

    pub fn errors(&self) -> usize {
        self.count(Level::Error)
    }

    pub fn warnings(&self) -> usize {
        self.count(Level::Warning)
    }

    /// One block per finding, then the totals.
    pub fn to_text(&self) -> String {
        let mut text = String::new();
        for f in &self.findings {
            let level = match f.level {
                Level::Error => "ERROR",
                Level::Warning => "WARNING",
                Level::Note => "NOTE",
            };
            let rule = serde_json::to_value(f.rule)
                .ok()
                .and_then(|v| v.as_str().map(str::to_string));
            text.push_str(&format!("{level} {}  {}", rule.unwrap_or_default(), f.file));
            if !f.at.is_empty() {
                text.push_str(&format!("  {}", f.at));
            }
            text.push_str(&format!("\n  {}\n", f.problem));
            if !f.fix.is_empty() {
                text.push_str(&format!("  Fix: {}\n", f.fix));
            }
            text.push('\n');
        }
        if !self.access.is_empty() {
            text.push_str("What the package may do:\n");
            for a in &self.access {
                text.push_str(&format!(
                    "  {}  {}\n",
                    sidegrid_scripts::clean(&a.id),
                    sidegrid_scripts::clean(&a.detail)
                ));
            }
            text.push('\n');
        }
        if self.moves {
            text.push_str("This theme has moving parts and may contain flashing.\n\n");
        }
        let plural = |n: usize, word: &str| format!("{n} {word}{}", if n == 1 { "" } else { "s" });
        text.push_str(&format!(
            "{}: {}, {}, {}\n",
            self.package,
            plural(self.errors(), "error"),
            plural(self.warnings(), "warning"),
            plural(self.count(Level::Note), "note"),
        ));
        text
    }
}
