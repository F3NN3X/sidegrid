//! What a site may not do, in the engine that it runs in. It reaches nothing of Sidegrid and as little of the PC as can be: whatever would
//! ask, open, save or start something is turned down, as somebody at a display couldn't answer a question of Windows' anyway.
#![allow(unsafe_code)]
// The calls of WebView2 itself, on the thread of the windows.
use serde_json::Value;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use tauri::Url;
use webview2_com::Microsoft::Web::WebView2::Win32::{
    COREWEBVIEW2_PERMISSION_STATE_DENY, COREWEBVIEW2_SERVER_CERTIFICATE_ERROR_ACTION_CANCEL,
    ICoreWebView2, ICoreWebView2_4, ICoreWebView2_5, ICoreWebView2_10, ICoreWebView2_11,
    ICoreWebView2_14, ICoreWebView2_18, ICoreWebView2_25, ICoreWebView2_27,
    ICoreWebView2NavigationStartingEventArgs, ICoreWebView2NewWindowRequestedEventHandler,
    ICoreWebView2PermissionRequestedEventArgs3, ICoreWebView2Settings3, ICoreWebView2Settings4,
    ICoreWebView2Settings5, ICoreWebView2Settings6,
};
use webview2_com::{
    AddScriptToExecuteOnDocumentCreatedCompletedHandler, BasicAuthenticationRequestedEventHandler,
    CallDevToolsProtocolMethodCompletedHandler, ClientCertificateRequestedEventHandler,
    ContextMenuRequestedEventHandler, DevToolsProtocolEventReceivedEventHandler,
    DownloadStartingEventHandler, LaunchingExternalUriSchemeEventHandler,
    NavigationStartingEventHandler, NewWindowRequestedEventHandler,
    PermissionRequestedEventHandler, SaveAsUIShowingEventHandler,
    ScreenCaptureStartingEventHandler, ServerCertificateErrorDetectedEventHandler, take_pwstr,
};
use windows_core::{HSTRING, Interface, PWSTR, Result, w};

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
    pub fn may_go(&self, address: &str) -> bool {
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

/// Nowhere, until the server has said what holds.
fn may(rules: Option<&Rules>, address: &str, is_frame: bool) -> bool {
    rules.is_some_and(|rules| {
        if is_frame {
            rules.may_frame(address)
        } else {
            rules.may_go(address)
        }
    })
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

/// In every page and frame before its own scripts: what would open a window of Windows'. A site hears what a browser says when its user
/// doesn't want it, or that there is no such thing.
const SCRIPT: windows_core::PCWSTR = w!(r#"(() => {
  const off = (on, name, does) => on && name in on && Object.defineProperty(on, name, { value: does });
  const wrong = () => new DOMException("Not allowed", "NotAllowedError");
  const no = () => Promise.reject(wrong());
  off(window, "print", () => {});
  for (const name of ["showOpenFilePicker", "showSaveFilePicker", "showDirectoryPicker"]) off(window, name, no);
  for (const name of ["share", "canShare"]) delete Navigator.prototype[name];
  for (const name of ["create", "get"]) off(window.CredentialsContainer?.prototype, name, no);
  const isFile = (one) => one instanceof HTMLInputElement && one.type === "file";
  const opens = (one) => isFile(one) || (one instanceof HTMLLabelElement && isFile(one.control));
  const { click } = HTMLElement.prototype;
  off(HTMLElement.prototype, "click", function () { if (!opens(this)) click.call(this); });
  const { showPicker } = HTMLInputElement.prototype;
  off(HTMLInputElement.prototype, "showPicker", function () { if (isFile(this)) throw wrong(); showPicker.call(this); });
  addEventListener("click", (event) => isFile(event.composedPath()[0]) && event.preventDefault(), true);
})()"#);

/// What the engine itself is told, for whatever finds a way around the script: a list of files opens nothing, and a key of Windows' or on a
/// stick is asked of nobody. A frame of another site has to be told apart, and the last one is how we hear of those.
const TOLD: [(windows_core::PCWSTR, windows_core::PCWSTR); 4] = [
    (w!("Page.enable"), w!("{}")),
    (
        w!("Page.setInterceptFileChooserDialog"),
        w!(r#"{"enabled":true}"#),
    ),
    (w!("WebAuthn.enable"), w!("{}")),
    (
        w!("Target.setAutoAttach"),
        w!(r#"{"autoAttach":true,"waitForDebuggerOnStart":false,"flatten":true}"#),
    ),
];

/// Tells it one after the other. The first error ends that.
fn tell(core: ICoreWebView2, step: usize, done: impl FnOnce(Result<()>) + 'static) {
    let Some((method, with)) = TOLD.get(step) else {
        return done(Ok(()));
    };
    let next = core.clone();
    let told = Rc::new(Cell::new(Some(done)));
    let own = Rc::clone(&told);
    let handler = CallDevToolsProtocolMethodCompletedHandler::create(Box::new(move |how, _| {
        if let Some(done) = own.take() {
            match how {
                Ok(()) => tell(next, step + 1, done),
                Err(e) => done(Err(e)),
            }
        }
        Ok(())
    }));
    // SAFETY: the engine is alive and holds the handler itself, and the texts are there for as long as the program.
    let asked = unsafe { core.CallDevToolsProtocolMethod(*method, *with, &handler) };
    if let Err(e) = asked
        && let Some(done) = told.take()
    {
        done(Err(e));
    }
}

/// The same for each frame that has an engine of its own, as those of another site have.
fn tell_frames(core: &ICoreWebView2) -> Result<()> {
    let own = core.cast::<ICoreWebView2_11>()?;
    let came = DevToolsProtocolEventReceivedEventHandler::create(Box::new(move |_, args| {
        let Some(args) = args else { return Ok(()) };
        let mut what = PWSTR::null();
        // SAFETY: the arguments are the engine's own, for the length of this call, and the text is ours to give back.
        unsafe { args.ParameterObjectAsJson(&mut what)? };
        let what: Value = serde_json::from_str(&take_pwstr(what)).unwrap_or_default();
        if what["targetInfo"]["type"] == "iframe"
            && let Some(session) = what["sessionId"].as_str()
        {
            let session = HSTRING::from(session);
            for (method, with) in TOLD {
                // One that has gone again only gives an error. The script is in each of them however this ends.
                // SAFETY: the engine is alive, and copies the texts.
                let _ = unsafe {
                    own.CallDevToolsProtocolMethodForSession(&session, method, with, None)
                };
            }
        }
        Ok(())
    }));
    let mut token = 0;
    // SAFETY: the engine is alive and holds the handler itself, and the number outlives the call.
    unsafe {
        core.GetDevToolsProtocolEventReceiver(w!("Target.attachedToTarget"))?
            .add_DevToolsProtocolEventReceived(&came, &mut token)
    }
}

/// Turns down all of that, before the site is loaded: `done` hears when it is, and only then it may be. Any of it that can't be set is an
/// error, here or there, and then the site isn't shown.
/// `opens`: what happens when the site wants another window, where it may have one, which can begin empty. None: it gets none.
pub fn set(
    core: &ICoreWebView2,
    rules: &Rc<RefCell<Option<Rules>>>,
    refused: &Rc<Cell<Option<Refused>>>,
    opens: Option<ICoreWebView2NewWindowRequestedEventHandler>,
    done: impl FnOnce(Result<()>) + 'static,
) -> Result<()> {
    let mut token = 0;
    let may_be_empty = opens.is_some();
    let says = |why: Refused| {
        let refused = Rc::clone(refused);
        move || refused.set(Some(why))
    };
    let goes = |is_frame: bool| {
        let (rules, says) = (Rc::clone(rules), says(Refused::Address));
        move |args: Option<ICoreWebView2NavigationStartingEventArgs>| {
            let Some(args) = args else { return Ok(()) };
            let mut address = PWSTR::null();
            // Whatever goes wrong after the first of these, it stays where it is.
            // SAFETY: the arguments are the engine's own, for the length of this call, and the text is ours to give back.
            unsafe {
                args.SetCancel(true)?;
                args.Uri(&mut address)?;
            }
            let address = take_pwstr(address);
            let may = may(rules.borrow().as_ref(), &address, is_frame)
                || (may_be_empty && address == "about:blank");
            if may {
                // SAFETY: as above.
                return unsafe { args.SetCancel(false) };
            }
            if !is_frame {
                says();
            }
            Ok(())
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
            args.SetState(COREWEBVIEW2_PERMISSION_STATE_DENY)?;
            // Another day the site asks again, and hears the same: nothing of it stays with the sign-ins.
            args.cast::<ICoreWebView2PermissionRequestedEventArgs3>()?
                .SetSavesInProfile(false)
        }));
        core.add_PermissionRequested(&own, &mut token)?;
        let own = opens.unwrap_or_else(|| {
            NewWindowRequestedEventHandler::create(Box::new(move |_, args| {
                let turned_down = args.map_or(Ok(()), |args| args.SetHandled(true));
                window();
                turned_down
            }))
        });
        core.add_NewWindowRequested(&own, &mut token)?;
        let own = DownloadStartingEventHandler::create(Box::new(move |_, args| {
            let turned_down = args.map_or(Ok(()), |args| {
                args.SetCancel(true)?;
                args.SetHandled(true)
            });
            download();
            turned_down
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
            let turned_down = args.map_or(Ok(()), |args| args.SetCancel(true));
            program();
            turned_down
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
        tell_frames(core)?;
        let own = core.clone();
        let added =
            AddScriptToExecuteOnDocumentCreatedCompletedHandler::create(Box::new(move |how, _| {
                match how {
                    Ok(()) => tell(own, 0, done),
                    Err(e) => done(Err(e)),
                }
                Ok(())
            }));
        core.AddScriptToExecuteOnDocumentCreated(SCRIPT, &added)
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
        // The devices at home reach the server by https too, at the same port and by any name of this PC.
        "https://studio-pc.local:3922/",
        "https://192.168.1.5:3922/",
        "https://[fd00::5]:3922/",
        "http://studio-pc.local:3922/",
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
    assert!(may(Some(&rules), "https://example.com/", false));
    for address in [
        "https://example.com/",
        "https://localhost:3922/",
        "about:blank",
    ] {
        assert!(
            !may(None, address, false) && !may(None, address, true),
            "{address}"
        );
    }
    for address in ["about:blank", "about:srcdoc", "blob:https://example.com/1"] {
        assert!(
            rules.may_frame(address) && !rules.may_go(address),
            "{address}"
        );
    }
}
