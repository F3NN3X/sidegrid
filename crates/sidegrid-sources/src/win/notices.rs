//! Windows' own listener of notifications (`UserNotificationListener`). It is asked for its status, and for whether its event can
//! be registered, and for the list only when the source has been allowed and has apps chosen. It never asks Windows for access.
use super::media::wait;
use crate::notices::{Access, Listener};
use crate::reading::Notice;
use std::sync::Mutex;
use std::time::Duration;
use windows::Foundation::TypedEventHandler;
use windows::UI::Notifications::Management::{
    UserNotificationListener, UserNotificationListenerAccessStatus,
};
use windows::UI::Notifications::{KnownNotificationBindings, NotificationKinds};

const CALL_LIMIT: Duration = Duration::from_secs(5);
/// 100 ns ticks from 1601 (a WinRT DateTime) to 1970.
const EPOCH_TICKS: i64 = 116_444_736_000_000_000;

#[derive(Default)]
pub struct System {
    /// The event's registration, taken off when this goes.
    token: Mutex<Option<i64>>,
}

impl Drop for System {
    fn drop(&mut self) {
        self.unwatch();
    }
}

impl Listener for System {
    fn access(&self) -> Access {
        let status = UserNotificationListener::Current().and_then(|l| l.GetAccessStatus());
        match status {
            Ok(UserNotificationListenerAccessStatus::Allowed) => Access::Allowed,
            _ => Access::NotAllowed,
        }
    }

    fn unwatch(&self) {
        let token = self.token.lock().ok().and_then(|mut t| t.take());
        if let (Some(token), Ok(listener)) = (token, UserNotificationListener::Current()) {
            let _ = listener.RemoveNotificationChanged(token);
        }
    }

    fn watch(&self, wake: Box<dyn Fn() + Send + Sync>) -> bool {
        // Never two at once: one that is there is taken off first.
        self.unwatch();
        let Ok(listener) = UserNotificationListener::Current() else {
            return false;
        };
        let handler = TypedEventHandler::new(move |_, _| {
            wake();
            Ok(())
        });
        match listener.NotificationChanged(&handler) {
            Ok(token) => {
                if let Ok(mut kept) = self.token.lock() {
                    *kept = Some(token);
                }
                true
            }
            Err(_) => false,
        }
    }

    fn list(&self, apps: &[String]) -> Option<Vec<Notice>> {
        let listener = UserNotificationListener::Current().ok()?;
        let all = wait(
            listener.GetNotificationsAsync(NotificationKinds::Toast),
            CALL_LIMIT,
            None,
        )?;
        let mut out = Vec::new();
        for n in all {
            let app = n
                .AppInfo()
                .and_then(|a| a.DisplayInfo())
                .and_then(|d| d.DisplayName())
                .map(|name| name.to_string_lossy())
                .unwrap_or_default();
            // What a notification says is read only when it is of an app that was chosen.
            let mut texts: Vec<String> = Vec::new();
            if apps.contains(&app.to_lowercase())
                && let Ok(binding) = n
                    .Notification()
                    .and_then(|n| n.Visual())
                    .and_then(|v| v.GetBinding(&KnownNotificationBindings::ToastGeneric()?))
            {
                for element in binding.GetTextElements().into_iter().flatten() {
                    texts.push(
                        element
                            .Text()
                            .map(|t| t.to_string_lossy())
                            .unwrap_or_default(),
                    );
                }
            }
            let mut texts = texts.into_iter();
            out.push(Notice {
                id: n.Id().ok()?.to_string(),
                app,
                title: texts.next().unwrap_or_default(),
                text: texts.collect::<Vec<_>>().join("\n"),
                at: n
                    .CreationTime()
                    .map_or(0, |t| (t.universal_time - EPOCH_TICKS) / 10_000),
            });
        }
        Some(out)
    }
}
