//! What Sidegrid and Rust Panel say to each other, one line of JSON at a time. `messages.md` says what each means, and `messages.jsonl` has one of
//! each: both programs are tested against the same file. What is said with a key in it has no `Debug`, so it can't get into a log.
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::time::{Instant, timeout, timeout_at};

pub const PROTOCOL: u32 = 1;
/// A line is never longer.
const MOST: usize = 16 * 1024;
/// Whoever doesn't take what is said within this time is gone.
const TAKES: Duration = Duration::from_secs(2);

/// The first line of each side.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hello {
    pub protocol: u32,
    pub app: String,
    pub version: String,
}

impl Hello {
    pub fn ours() -> Self {
        Self {
            protocol: PROTOCOL,
            app: "sidegrid".into(),
            version: env!("CARGO_PKG_VERSION").into(),
        }
    }

    pub fn is_from(&self, app: &str) -> bool {
        self.protocol == PROTOCOL && self.app == app
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Monitor {
    pub title: String,
    /// Windows' own path of it.
    pub path: String,
}

/// A display that has a window on a monitor now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Window {
    pub display: String,
    pub title: String,
    pub monitor: Monitor,
}

/// A panel of Rust Panel that shows a display now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Panel {
    pub panel: String,
    pub name: String,
    pub display: String,
    pub monitor: Monitor,
    /// It covers the whole monitor, as a window of Sidegrid does.
    pub fills: bool,
}

/// What Rust Panel asks.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "ask", rename_all = "kebab-case")]
pub enum Ask {
    Shown,
    Whose {
        display: String,
    },
    Which {
        keys: Vec<String>,
    },
    LetGo {
        display: String,
        monitor: String,
    },
    Taken {
        display: String,
    },
    Back {
        display: String,
    },
    Take {
        panel: String,
        display: String,
    },
    /// Of a later version.
    #[serde(other)]
    Unknown,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Answer {
    Shown(Vec<Window>),
    Whose(Whose),
    Which(Vec<Option<String>>),
    /// The one place where a key is said.
    LetGo {
        port: u16,
        key: String,
    },
    Done {},
    No(No),
}

/// What Sidegrid asks.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "ask", rename_all = "kebab-case")]
pub enum AskThem {
    Shown,
    LetGo {
        panel: String,
        display: String,
        monitor: String,
    },
    Taken {
        panel: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum TheirAnswer {
    Shown(Vec<Panel>),
    Done {},
    No(No),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Whose {
    Window,
    Page,
    Nobody,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum No {
    Busy,
    NotThere,
    NotClosed,
    Changed,
    Unknown,
    /// Also whatever a later version says.
    #[serde(other)]
    Failed,
}

/// One end of a pipe, line by line.
pub struct Lines<P> {
    pipe: P,
    read: Vec<u8>,
}

impl<P: AsyncRead + AsyncWrite + Unpin> Lines<P> {
    pub fn new(pipe: P) -> Self {
        let read = Vec::new();
        Self { pipe, read }
    }

    /// The next line. None when there is none within this time, or when it is too long or not understood: nothing more is said then.
    pub async fn next<T: DeserializeOwned>(&mut self, within: Duration) -> Option<T> {
        self.next_until(Instant::now() + within).await
    }

    /// The same until then. A line that is there already is none any more after that.
    pub async fn next_until<T: DeserializeOwned>(&mut self, end: Instant) -> Option<T> {
        if Instant::now() >= end {
            return None;
        }
        let line = timeout_at(end, self.line()).await.ok()??;
        serde_json::from_slice(&line).ok()
    }

    async fn line(&mut self) -> Option<Vec<u8>> {
        loop {
            if let Some(end) = self.read.iter().position(|byte| *byte == b'\n') {
                let rest = self.read.split_off(end + 1);
                return Some(std::mem::replace(&mut self.read, rest));
            }
            let mut some = [0; 1024];
            let count = self.pipe.read(&mut some).await.ok()?;
            if count == 0 || self.read.len() + count > MOST {
                return None;
            }
            self.read.extend_from_slice(&some[..count]);
        }
    }

    /// None when it can't be said.
    pub async fn say(&mut self, what: &impl Serialize) -> Option<()> {
        let mut line = serde_json::to_vec(what).ok()?;
        line.push(b'\n');
        if line.len() > MOST {
            return None;
        }
        let said = timeout(TAKES, self.pipe.write_all(&line)).await;
        said.ok()?.ok()
    }

    /// Waits until the other side has closed it, as what it hasn't read yet is lost when this one does.
    pub async fn ended(&mut self, within: Duration) {
        let _ = timeout(within, async { while self.line().await.is_some() {} }).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    /// Reads it as this and writes it again.
    fn again<T: Serialize + DeserializeOwned>(value: &Value) -> Value {
        let read: T = serde_json::from_value(value.clone()).expect("understood");
        serde_json::to_value(read).expect("written")
    }

    #[test]
    fn each_message_is_read_and_written_as_it_is_recorded() {
        for line in include_str!("messages.jsonl").lines() {
            let all: Value = serde_json::from_str(line).expect("JSON");
            for (who, message) in all.as_object().expect("a message") {
                let same = match who.as_str() {
                    "hello" => again::<Hello>(message),
                    "to-sidegrid" => again::<Ask>(message),
                    "from-sidegrid" => again::<Answer>(message),
                    "to-rust-panel" => again::<AskThem>(message),
                    "from-rust-panel" => again::<TheirAnswer>(message),
                    who => panic!("nobody is {who}"),
                };
                assert_eq!(same, *message);
            }
        }
    }

    #[test]
    fn what_a_later_version_says_more_is_no_trouble() {
        let ask = |text| serde_json::from_str::<Ask>(text).expect("understood");
        assert_eq!(ask(r#"{"ask":"shown","more":1}"#), Ask::Shown);
        assert_eq!(ask(r#"{"ask":"dance","with":{}}"#), Ask::Unknown);
        let no: No = serde_json::from_str(r#""tired""#).expect("understood");
        assert_eq!(no, No::Failed);
    }

    #[tokio::test]
    async fn a_line_that_is_too_long_ends_it_and_two_at_once_are_two() {
        let within = Duration::from_secs(5);
        let (ours, mut theirs) = tokio::io::duplex(2 * MOST);
        let mut lines = Lines::new(ours);
        theirs.write_all(b"1\n2\n").await.expect("written");
        assert_eq!(lines.next::<u8>(within).await, Some(1));
        assert_eq!(lines.next::<u8>(within).await, Some(2));
        let long = vec![b' '; MOST + 1];
        theirs.write_all(&long).await.expect("written");
        theirs.write_all(b"3\n").await.expect("written");
        assert_eq!(lines.next::<u8>(within).await, None);
    }
}
