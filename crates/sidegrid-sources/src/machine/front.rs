//! Which program is in front: the one whose window has the focus. Only what the program is called is kept, and never what its window says.
use tokio::sync::watch;

/// What has the focus now, as far as it matters here.
#[derive(Debug, Clone, PartialEq)]
pub enum Focus {
    Program(String),
    /// Nothing but the desktop: no program is in front.
    Desktop,
    /// A window of ours, such as a display that is touched, or what Windows shows for a moment: the taskbar, Start, the switcher.
    /// `is_open`: the window that was in front before is still there, and not made small.
    Passing {
        is_open: bool,
    },
}

/// What is in front after `last`: what only passes, or is ours, leaves the one before in its place.
pub fn after(last: Option<String>, focus: Focus) -> Option<String> {
    match focus {
        Focus::Program(name) => Some(name),
        Focus::Passing { is_open: true } => last,
        Focus::Passing { is_open: false } | Focus::Desktop => None,
    }
}

/// The program in front for as long as this is kept: Windows says by itself when it is another one.
pub struct Front {
    pub now: watch::Receiver<Option<String>>,
    /// Ends the listening when it goes.
    pub guard: Box<dyn Send + Sync>,
}

/// Comes back when another program is in front, or when nobody says so any more. Never, while nobody is asked.
pub async fn moved(front: &mut Option<Front>) {
    match front {
        Some(front) => drop(front.now.changed().await),
        None => std::future::pending().await,
    }
}

#[test]
fn a_touch_on_a_display_leaves_the_program_in_front_and_the_desktop_does_not() {
    let editor = || Some("Editor".to_string());
    assert_eq!(after(None, Focus::Program("Editor".into())), editor());
    assert_eq!(after(editor(), Focus::Passing { is_open: true }), editor());
    assert_eq!(after(editor(), Focus::Passing { is_open: false }), None);
    assert_eq!(after(editor(), Focus::Desktop), None);
}
