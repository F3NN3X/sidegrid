//! What a site may not do, in the engine that it runs in. It reaches nothing of Sidegrid and as little of the PC as can be: whatever would
//! ask, open, save or start something is turned down, as somebody at a display couldn't answer a question of Windows' anyway.
#![allow(unsafe_code)]
// The calls of WebView2 itself, on the thread of the windows.
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use tauri::Url;
use webview2_com::Microsoft::Web::WebView2::Win32::{
    COREWEBVIEW2_PERMISSION_STATE_DENY, COREWEBVIEW2_SERVER_CERTIFICATE_ERROR_ACTION_CANCEL,
    ICoreWebView2, ICoreWebView2_4, ICoreWebView2_5, ICoreWebView2_10, ICoreWebView2_11,
    ICoreWebView2_14, ICoreWebView2_18, ICoreWebView2_25, ICoreWebView2_27,
    ICoreWebView2NavigationStartingEventArgs, ICoreWebView2PermissionRequestedEventArgs3,
    ICoreWebView2Settings3, ICoreWebView2Settings4, ICoreWebView2Settings5, ICoreWebView2Settings6,
};
use webview2_com::{
    BasicAuthenticationRequestedEventHandler, ClientCertificateRequestedEventHandler,
    ContextMenuRequestedEventHandler, DownloadStartingEventHandler,
    LaunchingExternalUriSchemeEventHandler, NavigationStartingEventHandler,
    NewWindowRequestedEventHandler, PermissionRequestedEventHandler, SaveAsUIShowingEventHandler,
    ScreenCaptureStartingEventHandler, ServerCertificateErrorDetectedEventHandler, take_pwstr,
};
use windows_core::{Interface, PWSTR, Result, w};

/// Where a site may go.
#[derive(Debug, Clone, Default)]
pub struct Rules {
    /// The origins on the user's own network that the settings list. The server never gives one of its own.
    pub pages: Vec<String>,
    /// Where the server is.
    pub port: u16,
}

impl Rules {
    /// Whether the site may go to this address: by https, or where the settings say. Never to the server, by whatever name.
    fn may_go(&self, address: &str) -> bool {
        let Ok(url) = Url::parse(address) else {
            return false;
        };
        let is_named = !url.username().is_empty() || url.password().is_some();
        let is_listed = self.pages.contains(&url.origin().ascii_serialization());
        let is_ours = url.port_or_known_default() == Some(self.port);
        !is_named && (is_listed || url.scheme() == "https" && !is_ours)
    }

    /// The same for a frame in it, which can also have what the site itself made.
    fn may_frame(&self, address: &str) -> bool {
        let made = ["about:blank", "about:srcdoc", "blob:https:", "data:"];
        made.iter().any(|front| address.starts_with(front)) || self.may_go(address)
    }
}

/// What was turned down last, for the card to say.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Refused {
    Window,
    Download,
    Program,
    Address,
}

/// In every page and frame before its own scripts: what would open a window of Windows'.
const SCRIPT: windows_core::PCWSTR = w!(r#"(() => {
  const off = (on, name, does) => on && name in on && Object.defineProperty(on, name, { value: does });
  const no = () => Promise.reject(new DOMException("Not allowed", "NotAllowedError"));
  off(window, "print", () => {});
  for (const name of ["showOpenFilePicker", "showSaveFilePicker", "showDirectoryPicker"]) off(window, name, no);
  const isFile = (one) => one instanceof HTMLInputElement && one.type === "file";
  addEventListener("click", (event) => isFile(event.composedPath()[0]) && event.preventDefault(), true);
})()"#);

/// Turns down all of that from here on, before the site is loaded. Any of it that can't be set is an error, and then the site isn't shown.
pub fn set(
    core: &ICoreWebView2,
    rules: &Rc<RefCell<Rules>>,
    refused: &Rc<Cell<Option<Refused>>>,
) -> Result<()> {
    let mut token = 0;
    let says = |why: Refused| {
        let refused = Rc::clone(refused);
        move || refused.set(Some(why))
    };
    let goes = |is_frame: bool| {
        let (rules, says) = (Rc::clone(rules), says(Refused::Address));
        move |args: Option<ICoreWebView2NavigationStartingEventArgs>| {
            let Some(args) = args else { return Ok(()) };
            let mut address = PWSTR::null();
            // SAFETY: the arguments are the engine's own, for the length of this call, and the text is ours to give back.
            unsafe { args.Uri(&mut address)? };
            let address = take_pwstr(address);
            let rules = rules.borrow();
            let may = if is_frame {
                rules.may_frame(&address)
            } else {
                rules.may_go(&address)
            };
            if may {
                return Ok(());
            }
            if !is_frame {
                says();
            }
            // SAFETY: as above.
            unsafe { args.SetCancel(true) }
        }
    };
    let (page, frame) = (goes(false), goes(true));
    let (window, download, program) = (
        says(Refused::Window),
        says(Refused::Download),
        says(Refused::Program),
    );
    // SAFETY: the engine is alive, holds the handlers itself, and gives each its own arguments for the length of a call. The number
    // outlives all of these.
    unsafe {
        let settings = core.Settings()?;
        settings.SetIsWebMessageEnabled(false)?;
        settings.SetAreHostObjectsAllowed(false)?;
        settings.SetAreDevToolsEnabled(false)?;
        settings.SetAreDefaultContextMenusEnabled(false)?;
        settings.SetAreDefaultScriptDialogsEnabled(false)?;
        settings.SetIsStatusBarEnabled(false)?;
        settings.SetIsZoomControlEnabled(false)?;
        let keys = settings.cast::<ICoreWebView2Settings3>()?;
        keys.SetAreBrowserAcceleratorKeysEnabled(false)?;
        let fills = settings.cast::<ICoreWebView2Settings4>()?;
        fills.SetIsPasswordAutosaveEnabled(false)?;
        fills.SetIsGeneralAutofillEnabled(false)?;
        let pinch = settings.cast::<ICoreWebView2Settings5>()?;
        pinch.SetIsPinchZoomEnabled(false)?;
        let swipe = settings.cast::<ICoreWebView2Settings6>()?;
        swipe.SetIsSwipeNavigationEnabled(false)?;

        let own = NavigationStartingEventHandler::create(Box::new(move |_, args| page(args)));
        core.add_NavigationStarting(&own, &mut token)?;
        let own = NavigationStartingEventHandler::create(Box::new(move |_, args| frame(args)));
        core.add_FrameNavigationStarting(&own, &mut token)?;
        let own = PermissionRequestedEventHandler::create(Box::new(|_, args| {
            let Some(args) = args else { return Ok(()) };
            // Another day the site asks again, and hears the same: nothing of it stays with the sign-ins.
            args.cast::<ICoreWebView2PermissionRequestedEventArgs3>()?
                .SetSavesInProfile(false)?;
            args.SetState(COREWEBVIEW2_PERMISSION_STATE_DENY)
        }));
        core.add_PermissionRequested(&own, &mut token)?;
        let own = NewWindowRequestedEventHandler::create(Box::new(move |_, args| {
            window();
            args.map_or(Ok(()), |args| args.SetHandled(true))
        }));
        core.add_NewWindowRequested(&own, &mut token)?;
        let own = DownloadStartingEventHandler::create(Box::new(move |_, args| {
            download();
            let Some(args) = args else { return Ok(()) };
            args.SetHandled(true)?;
            args.SetCancel(true)
        }));
        core.cast::<ICoreWebView2_4>()?
            .add_DownloadStarting(&own, &mut token)?;
        let own = ClientCertificateRequestedEventHandler::create(Box::new(|_, args| {
            args.map_or(Ok(()), |args| args.SetCancel(true))
        }));
        core.cast::<ICoreWebView2_5>()?
            .add_ClientCertificateRequested(&own, &mut token)?;
        let own = BasicAuthenticationRequestedEventHandler::create(Box::new(|_, args| {
            args.map_or(Ok(()), |args| args.SetCancel(true))
        }));
        core.cast::<ICoreWebView2_10>()?
            .add_BasicAuthenticationRequested(&own, &mut token)?;
        let own = ContextMenuRequestedEventHandler::create(Box::new(|_, args| {
            args.map_or(Ok(()), |args| args.SetHandled(true))
        }));
        core.cast::<ICoreWebView2_11>()?
            .add_ContextMenuRequested(&own, &mut token)?;
        let own = ServerCertificateErrorDetectedEventHandler::create(Box::new(|_, args| {
            let cancel = COREWEBVIEW2_SERVER_CERTIFICATE_ERROR_ACTION_CANCEL;
            args.map_or(Ok(()), |args| args.SetAction(cancel))
        }));
        core.cast::<ICoreWebView2_14>()?
            .add_ServerCertificateErrorDetected(&own, &mut token)?;
        let own = LaunchingExternalUriSchemeEventHandler::create(Box::new(move |_, args| {
            program();
            args.map_or(Ok(()), |args| args.SetCancel(true))
        }));
        core.cast::<ICoreWebView2_18>()?
            .add_LaunchingExternalUriScheme(&own, &mut token)?;
        let own = SaveAsUIShowingEventHandler::create(Box::new(|_, args| {
            args.map_or(Ok(()), |args| args.SetCancel(true))
        }));
        core.cast::<ICoreWebView2_25>()?
            .add_SaveAsUIShowing(&own, &mut token)?;
        let own = ScreenCaptureStartingEventHandler::create(Box::new(|_, args| {
            args.map_or(Ok(()), |args| args.SetCancel(true))
        }));
        core.cast::<ICoreWebView2_27>()?
            .add_ScreenCaptureStarting(&own, &mut token)?;
        core.AddScriptToExecuteOnDocumentCreated(SCRIPT, None)?;
        // Whatever still opens the list of files, such as a label of a field, opens nothing.
        core.CallDevToolsProtocolMethod(
            w!("Page.setInterceptFileChooserDialog"),
            w!(r#"{"enabled":true}"#),
            None,
        )
    }
}

#[test]
fn a_site_goes_nowhere_but_the_internet_and_what_is_listed() {
    let rules = Rules {
        pages: vec!["http://nas.lan:8080".into()],
        port: 3922,
    };
    for address in [
        "https://example.com/a?b#c",
        "https://login.example.org:8443/",
        "http://nas.lan:8080/x",
    ] {
        assert!(rules.may_go(address), "{address}");
        assert!(rules.may_frame(address), "{address}");
    }
    for address in [
        "http://example.com/",
        "http://nas.lan/",
        "http://localhost:3922/",
        "https://localhost:3922/",
        "http://127.0.0.1:3922/studio/",
        "https://me.example.com:3922/",
        "http://studio.localhost:3922/",
        "https://me:secret@example.com/",
        "file:///C:/Windows/win.ini",
        "javascript:alert(1)",
        "edge://settings",
        "spotify:track:1",
        "",
    ] {
        assert!(!rules.may_go(address), "{address}");
        assert!(!rules.may_frame(address), "{address}");
    }
    for address in ["about:blank", "about:srcdoc", "blob:https://example.com/1"] {
        assert!(
            rules.may_frame(address) && !rules.may_go(address),
            "{address}"
        );
    }
}
