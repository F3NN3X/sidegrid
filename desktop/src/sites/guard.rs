//! What a site may not do, in the engine that it runs in. It reaches nothing of Sidegrid and as little of the PC as can be: whatever would
//! ask, open, save or start something is turned down, as somebody at a display couldn't answer a question of Windows' anyway.
#![allow(unsafe_code)]
// The calls of WebView2 itself, on the thread of the windows.
use super::client::Client;
use super::notes::Notes;
use super::trip::{self, Trip, Way};
use serde_json::Value;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use tauri::Url;
use webview2_com::Microsoft::Web::WebView2::Win32::{
    COREWEBVIEW2_PERMISSION_STATE_DENY, COREWEBVIEW2_SERVER_CERTIFICATE_ERROR_ACTION_CANCEL,
    ICoreWebView2, ICoreWebView2_2, ICoreWebView2_4, ICoreWebView2_5, ICoreWebView2_10,
    ICoreWebView2_11, ICoreWebView2_14, ICoreWebView2_18, ICoreWebView2_25, ICoreWebView2_27,
    ICoreWebView2NavigationStartingEventArgs, ICoreWebView2NewWindowRequestedEventHandler,
    ICoreWebView2PermissionRequestedEventArgs3, ICoreWebView2Settings2, ICoreWebView2Settings3,
    ICoreWebView2Settings4, ICoreWebView2Settings5, ICoreWebView2Settings6,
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
    /// The origins that the user allowed: the page stays on those sites, as all of them share the sign-ins, and whoever is at the display
    /// could follow a link into any account. None: it goes where it likes, as while the user signs in.
    pub sites: Option<Vec<String>>,
}

/// What makes two addresses the same site. By https it is the part of the name that somebody owns, such as example.co.uk. A name that is
/// nobody's, a number, and all that goes by http are only the same as themselves.
pub fn site_of(url: &Url) -> String {
    owned(url).unwrap_or_else(|| url.origin().ascii_serialization())
}

/// The part of its name that somebody owns, when all of that is one site.
pub fn owned(url: &Url) -> Option<String> {
    let name = url.domain().map(|name| name.trim_end_matches('.'));
    let name = name.filter(|_| url.scheme() == "https")?;
    psl::domain_str(name).map(str::to_owned)
}

/// Whether a window to sign in may go to an empty page: only as it begins. Later whoever opened it could send it there and write into it
/// what looks like the site that was there.
#[derive(Default)]
struct Begins {
    is_over: Cell<bool>,
}

impl Begins {
    /// Hears of each address that it goes to, and whether that one may be.
    fn may(&self, address: &str, is_allowed: bool) -> bool {
        if is_allowed {
            self.is_over.set(true);
        }
        is_allowed || address == EMPTY && !self.is_over.get()
    }
}

/// A page with nothing in it.
pub const EMPTY: &str = "about:blank";

impl Rules {
    /// Whether anything of this address may be loaded: by https, or where the settings say. Never of the server, by whatever name.
    fn may_load(&self, url: &Url) -> bool {
        let is_named = !url.username().is_empty() || url.password().is_some();
        let is_listed = self.pages.contains(&url.origin().ascii_serialization());
        let is_ours = url.port_or_known_default() == Some(self.port);
        !is_named && (is_listed || url.scheme() == "https" && !is_ours)
    }

    /// The same of an address that can be anything.
    pub fn may_load_text(&self, address: &str) -> bool {
        Url::parse(address).is_ok_and(|url| self.may_load(&url))
    }

    /// Whether the page itself may go to this address.
    pub fn may_go(&self, address: &str) -> bool {
        Url::parse(address).is_ok_and(|url| {
            let is_same =
                |site: &String| Url::parse(site).is_ok_and(|site| site_of(&site) == site_of(&url));
            let is_allowed = self
                .sites
                .as_ref()
                .is_none_or(|all| all.iter().any(is_same));
            is_allowed && self.may_load(&url)
        })
    }

    /// Whether the user still allows a card with this address, wherever that card is.
    pub fn may_stay(&self, address: &str) -> bool {
        let origin = |address: &str| Url::parse(address).ok().map(|url| url.origin());
        let is_same = |site: &String| origin(site).is_some_and(|own| Some(own) == origin(address));
        self.may_go(address)
            && self
                .sites
                .as_ref()
                .is_some_and(|all| all.iter().any(is_same))
    }

    /// Whether a frame in it may: anywhere, and to what the site itself made.
    fn may_frame(&self, address: &str) -> bool {
        let made = ["about:blank", "about:srcdoc", "blob:https:", "data:"];
        made.iter().any(|front| address.starts_with(front)) || self.may_load_text(address)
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
    /// The page where the user signs in to this site.
    SignIn,
}

/// What was turned down, for whoever asks.
#[derive(Default)]
pub struct Turned {
    pub told: Cell<Option<Refused>>,
    /// The page wanted to go to an address, and was told no.
    pub away: Cell<bool>,
    /// All of that, and what failed by itself, for the log.
    pub notes: Notes,
    /// To where its sign-in is renewed, and back.
    pub trip: Trip,
}

/// What a window to sign in may have, and a card may not.
pub struct More {
    /// What happens when the site wants another window, which can begin empty.
    pub opens: ICoreWebView2NewWindowRequestedEventHandler,
}

/// In every page and frame before its own scripts: what would open a window of Windows'. A site hears what a browser says when its user
/// doesn't want it, or that there is no such thing. HAS_KEYS: only a key of Windows' or on a stick may be asked for, and no other sign-in.
const SCRIPT: &str = r#"(() => {
  const off = (on, name, does) => on && name in on && Object.defineProperty(on, name, { value: does });
  const wrong = () => new DOMException("Not allowed", "NotAllowedError");
  const no = () => Promise.reject(wrong());
  off(window, "print", () => {});
  for (const name of ["showOpenFilePicker", "showSaveFilePicker", "showDirectoryPicker"]) off(window, name, no);
  for (const name of ["share", "canShare"]) delete Navigator.prototype[name];
  const keys = window.CredentialsContainer?.prototype;
  for (const name of ["create", "get"]) {
    const own = keys?.[name];
    off(keys, name, function (how) {
      const { publicKey, signal, mediation } = how ?? {};
      return HAS_KEYS && publicKey ? own.call(this, { publicKey, signal, mediation }) : no();
    });
  }
  const isFile = (one) => one instanceof HTMLInputElement && one.type === "file";
  const opens = (one) => isFile(one) || (one instanceof HTMLLabelElement && isFile(one.control));
  const { click } = HTMLElement.prototype;
  off(HTMLElement.prototype, "click", function () { if (!opens(this)) click.call(this); });
  const { showPicker } = HTMLInputElement.prototype;
  off(HTMLInputElement.prototype, "showPicker", function () { if (isFile(this)) throw wrong(); showPicker.call(this); });
  addEventListener("click", (event) => isFile(event.composedPath()[0]) && event.preventDefault(), true);
})()"#;

/// A method of the engine's debugging protocol, and what it is told.
type Told = (HSTRING, HSTRING);

/// What the engine itself is told, for whatever finds a way around the script: a list of files opens nothing, and a key of Windows' or on a
/// stick is asked of nobody. A frame of another site has to be told apart, and we hear of those by the third. The last isn't for a window to sign in.
const TOLD: [(&str, &str); 4] = [
    ("Page.enable", "{}"),
    ("Page.setInterceptFileChooserDialog", r#"{"enabled":true}"#),
    (
        "Target.setAutoAttach",
        r#"{"autoAttach":true,"waitForDebuggerOnStart":false,"flatten":true}"#,
    ),
    ("WebAuthn.enable", "{}"),
];

/// Tells it one after the other. The first error ends that.
fn tell(
    core: ICoreWebView2,
    mut all: std::vec::IntoIter<Told>,
    done: impl FnOnce(Result<()>) + 'static,
) {
    let Some((method, with)) = all.next() else {
        return done(Ok(()));
    };
    let next = core.clone();
    let told = Rc::new(Cell::new(Some(done)));
    let own = Rc::clone(&told);
    let handler = CallDevToolsProtocolMethodCompletedHandler::create(Box::new(move |how, _| {
        if let Some(done) = own.take() {
            match how {
                Ok(()) => tell(next, all, done),
                Err(e) => done(Err(e)),
            }
        }
        Ok(())
    }));
    // SAFETY: the engine is alive and holds the handler itself, and copies the texts.
    let asked = unsafe { core.CallDevToolsProtocolMethod(&method, &with, &handler) };
    if let Err(e) = asked
        && let Some(done) = told.take()
    {
        done(Err(e));
    }
}

/// The same for each frame that has an engine of its own, as those of another site have.
fn tell_frames(core: &ICoreWebView2, all: Vec<Told>) -> Result<()> {
    let own = core.cast::<ICoreWebView2_11>()?;
    let came = DevToolsProtocolEventReceivedEventHandler::create(Box::new(move |_, args| {
        let Some(args) = args else { return Ok(()) };
        let mut what = PWSTR::null();
        // SAFETY: the arguments are the engine's own, for the length of this call, and the text is ours to give back.
        unsafe { args.ParameterObjectAsJson(&mut what)? };
        let what: Value = serde_json::from_str(&take_pwstr(what)).unwrap_or_default();
        // What a page runs beside itself has to say the same of the device.
        let kind = what["targetInfo"]["type"].as_str().unwrap_or_default();
        if ["iframe", "worker"].contains(&kind)
            && let Some(session) = what["sessionId"].as_str()
        {
            let session = HSTRING::from(session);
            for (method, with) in &all {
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

/// A text that the engine writes to where it is told.
fn text(gives: impl FnOnce(*mut PWSTR) -> Result<()>) -> Result<String> {
    let mut text = PWSTR::null();
    gives(&mut text)?;
    Ok(take_pwstr(text))
}

/// Notes the requests that fail, of the page and of the frames in it.
fn hear_failures(core: &ICoreWebView2, turned: &Rc<Turned>) -> Result<()> {
    let turned = Rc::clone(turned);
    let came = DevToolsProtocolEventReceivedEventHandler::create(Box::new(move |_, args| {
        let Some(args) = args else { return Ok(()) };
        // SAFETY: the arguments are the engine's own, for the length of this call.
        let what = text(|to| unsafe { args.ParameterObjectAsJson(to) })?;
        turned
            .notes
            .failed(&serde_json::from_str(&what).unwrap_or_default());
        Ok(())
    }));
    let mut token = 0;
    // SAFETY: the engine is alive and holds the handler itself, and the number outlives the call.
    unsafe {
        core.GetDevToolsProtocolEventReceiver(w!("Log.entryAdded"))?
            .add_DevToolsProtocolEventReceived(&came, &mut token)
    }
}

/// How the page of a card comes to go to this address.
fn way(
    core: Option<&ICoreWebView2>,
    args: &ICoreWebView2NavigationStartingEventArgs,
    to: &str,
) -> Result<Way> {
    let (mut is_sent, mut is_pressed) = Default::default();
    let mut id = 0;
    let core = core.ok_or_else(windows_core::Error::empty)?;
    // SAFETY: the engine is alive, the arguments are its own for the length of this call, and the numbers outlive the calls.
    unsafe {
        args.IsRedirected(&mut is_sent)?;
        args.IsUserInitiated(&mut is_pressed)?;
        args.NavigationId(&mut id)?;
    }
    Ok(Way {
        to: to.into(),
        // SAFETY: as above.
        open: text(|own| unsafe { core.Source(own) })?,
        id,
        is_sent: windows_core::BOOL::as_bool(is_sent),
        is_pressed: windows_core::BOOL::as_bool(is_pressed),
    })
}

/// Turns down all of that, before the site is loaded: `done` hears when it is, and only then it may be. Any of it that can't be set is an
/// error, here or there, and then the site isn't shown.
/// `client`: what the site is told that it is on. `more`: it is a window to sign in. There the user can use a key of Windows' or on a stick.
pub fn set(
    core: &ICoreWebView2,
    rules: &Rc<RefCell<Option<Rules>>>,
    turned: &Rc<Turned>,
    client: &Client,
    more: Option<More>,
    done: impl FnOnce(Result<()>) + 'static,
) -> Result<()> {
    let mut token = 0;
    let is_sign_in = more.is_some();
    let says = |why: Refused| {
        let turned = Rc::clone(turned);
        move || {
            turned.told.set(Some(why));
            turned.away.set(false);
        }
    };
    let goes = |is_frame: bool| {
        let rules = Rc::clone(rules);
        let begins = Begins::default();
        let notes = Rc::clone(turned);
        move |core: Option<ICoreWebView2>,
              args: Option<ICoreWebView2NavigationStartingEventArgs>| {
            let Some(args) = args else { return Ok(()) };
            let mut address = PWSTR::null();
            // Whatever goes wrong after the first of these, it stays where it is.
            // SAFETY: the arguments are the engine's own, for the length of this call, and the text is ours to give back.
            unsafe {
                args.SetCancel(true)?;
                args.Uri(&mut address)?;
            }
            let address = take_pwstr(address);
            let is_allowed = may(rules.borrow().as_ref(), &address, is_frame);
            let is_window = is_sign_in && !is_frame;
            let mut kind = if is_frame { "frame" } else { "page" };
            let mut why = Refused::Address;
            // The page of a card.
            if !is_sign_in && !is_frame {
                let (way, trip) = (way(core.as_ref(), &args, &address)?, &notes.trip);
                let rules = rules.borrow();
                if is_allowed {
                    trip.goes(&way);
                } else if trip.may(trip::SERVICES, rules.as_ref(), &way) {
                    notes.notes.renews(&address);
                    // SAFETY: as above.
                    return unsafe { args.SetCancel(false) };
                } else if trip.is_to_sign_in(trip::SERVICES, rules.as_ref(), &way) {
                    why = Refused::SignIn;
                }
                if !is_allowed {
                    trip.refused(&way);
                }
                kind = match (way.is_sent, way.is_pressed) {
                    (true, _) => "page (sent on)",
                    (false, true) => "page (pressed)",
                    (false, false) => "page (by itself)",
                };
            }
            if is_allowed && !is_window || is_window && begins.may(&address, is_allowed) {
                // SAFETY: as above.
                return unsafe { args.SetCancel(false) };
            }
            notes.notes.stopped(kind, &address);
            if !is_frame {
                notes.told.set(Some(why));
                notes.away.set(true);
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
    // An address that the engine doesn't tell is none, and changes nothing of what is turned down.
    let notes = |kind: &'static str| {
        let turned = Rc::clone(turned);
        move |address: Result<String>| {
            turned.notes.stopped(kind, &address.unwrap_or_default());
        }
    };
    let (asks, opens, saves, starts) = (
        notes("permission"),
        notes("window"),
        notes("download"),
        notes("program"),
    );
    let (faulty, password, signs) = (
        notes("certificate"),
        notes("password"),
        notes("client certificate"),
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
        // Also for the frames in it and what it runs beside itself, which are told nothing below.
        let mut version = PWSTR::null();
        core.cast::<ICoreWebView2_2>()?
            .Environment()?
            .BrowserVersionString(&mut version)?;
        let version = take_pwstr(version);
        if let Some(agent) = client.agent(&version) {
            settings
                .cast::<ICoreWebView2Settings2>()?
                .SetUserAgent(&HSTRING::from(agent))?;
        }

        let own = NavigationStartingEventHandler::create(Box::new(page));
        core.add_NavigationStarting(&own, &mut token)?;
        let own = NavigationStartingEventHandler::create(Box::new(frame));
        core.add_FrameNavigationStarting(&own, &mut token)?;
        let own = PermissionRequestedEventHandler::create(Box::new(move |_, args| {
            let Some(args) = args else { return Ok(()) };
            args.SetState(COREWEBVIEW2_PERMISSION_STATE_DENY)?;
            asks(text(|to| args.Uri(to)));
            // Another day the site asks again, and hears the same: nothing of it stays with the sign-ins.
            args.cast::<ICoreWebView2PermissionRequestedEventArgs3>()?
                .SetSavesInProfile(false)
        }));
        core.add_PermissionRequested(&own, &mut token)?;
        let own = more.map(|more| more.opens).unwrap_or_else(|| {
            NewWindowRequestedEventHandler::create(Box::new(move |_, args| {
                let turned_down = args.map_or(Ok(()), |args| {
                    args.SetHandled(true)?;
                    opens(text(|to| args.Uri(to)));
                    Ok(())
                });
                window();
                turned_down
            }))
        });
        core.add_NewWindowRequested(&own, &mut token)?;
        let own = DownloadStartingEventHandler::create(Box::new(move |_, args| {
            let turned_down = args.map_or(Ok(()), |args| {
                args.SetCancel(true)?;
                args.SetHandled(true)?;
                saves(text(|to| args.DownloadOperation()?.Uri(to)));
                Ok(())
            });
            download();
            turned_down
        }));
        core.cast::<ICoreWebView2_4>()?
            .add_DownloadStarting(&own, &mut token)?;
        let own = ClientCertificateRequestedEventHandler::create(Box::new(move |_, args| {
            args.map_or(Ok(()), |args| {
                args.SetCancel(true)?;
                signs(text(|to| args.Host(to)).map(|host| format!("https://{host}")));
                Ok(())
            })
        }));
        core.cast::<ICoreWebView2_5>()?
            .add_ClientCertificateRequested(&own, &mut token)?;
        let own = BasicAuthenticationRequestedEventHandler::create(Box::new(move |_, args| {
            args.map_or(Ok(()), |args| {
                args.SetCancel(true)?;
                password(text(|to| args.Uri(to)));
                Ok(())
            })
        }));
        core.cast::<ICoreWebView2_10>()?
            .add_BasicAuthenticationRequested(&own, &mut token)?;
        let own = ContextMenuRequestedEventHandler::create(Box::new(|_, args| {
            args.map_or(Ok(()), |args| args.SetHandled(true))
        }));
        core.cast::<ICoreWebView2_11>()?
            .add_ContextMenuRequested(&own, &mut token)?;
        let own = ServerCertificateErrorDetectedEventHandler::create(Box::new(move |_, args| {
            let cancel = COREWEBVIEW2_SERVER_CERTIFICATE_ERROR_ACTION_CANCEL;
            args.map_or(Ok(()), |args| {
                args.SetAction(cancel)?;
                faulty(text(|to| args.RequestUri(to)));
                Ok(())
            })
        }));
        core.cast::<ICoreWebView2_14>()?
            .add_ServerCertificateErrorDetected(&own, &mut token)?;
        let own = LaunchingExternalUriSchemeEventHandler::create(Box::new(move |_, args| {
            let turned_down = args.map_or(Ok(()), |args| {
                args.SetCancel(true)?;
                starts(text(|to| args.Uri(to)));
                Ok(())
            });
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
        let own = if is_sign_in { &TOLD[..3] } else { &TOLD[..] };
        let own = own
            .iter()
            .map(|(method, with)| ((*method).into(), (*with).into()));
        let more = client.calls(&version).into_iter();
        let more = more.map(|(method, with)| (method.into(), with.to_string().into()));
        let all: Vec<Told> = own.chain(more).collect();
        let hears = hear_failures(core, turned);
        // Only told of what fails, so it costs nothing while all is well. A site is shown without it too.
        let logs: Option<Told> = hears.is_ok().then(|| ("Log.enable".into(), "{}".into()));
        if let Some((method, with)) = &logs {
            let _ = core.CallDevToolsProtocolMethod(method, with, None);
        }
        tell_frames(core, all.iter().cloned().chain(logs).collect())?;
        let own = core.clone();
        let added =
            AddScriptToExecuteOnDocumentCreatedCompletedHandler::create(Box::new(move |how, _| {
                match how {
                    Ok(()) => tell(own, all.into_iter(), done),
                    Err(e) => done(Err(e)),
                }
                Ok(())
            }));
        let script = SCRIPT.replace("HAS_KEYS", if is_sign_in { "true" } else { "false" });
        core.AddScriptToExecuteOnDocumentCreated(&HSTRING::from(script), &added)
    }
}

#[test]
fn a_site_goes_nowhere_but_the_internet_and_what_is_listed() {
    let rules = Rules {
        pages: vec!["http://nas.lan:8080".into()],
        port: 3922,
        sites: None,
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

#[test]
fn a_window_to_sign_in_is_empty_only_before_its_first_page() {
    let begins = Begins::default();
    assert!(begins.may(EMPTY, false) && begins.may(EMPTY, false));
    assert!(!begins.may("http://evil.example/", false));
    assert!(begins.may(EMPTY, false), "it went nowhere yet");
    assert!(begins.may("https://login.example/", true));
    assert!(!begins.may(EMPTY, false), "somebody could write into it");
    assert!(!begins.may("about:srcdoc", false));
    assert!(begins.may("https://other.example/", true) && !begins.may(EMPTY, false));
}

#[test]
fn what_is_allowed_with_an_address_is_named() {
    let of = |address: &str| owned(&Url::parse(address).expect("one"));
    for (address, all) in [
        ("https://calendar.google.com/x", Some("google.com")),
        ("https://photos.home.lan", Some("home.lan")),
        ("https://www.example.co.uk", Some("example.co.uk")),
        ("http://photos.home.lan", None),
        ("https://192.168.1.9:8443", None),
        ("https://nas", None),
    ] {
        assert_eq!(of(address).as_deref(), all, "{address}");
    }
}

#[test]
fn a_page_that_keeps_somebody_signed_in_stays_on_the_sites_that_are_allowed() {
    let sites = [
        "https://music.example.com",
        "https://shop.example.co.uk",
        "https://me.github.io",
        "https://192.168.1.9",
        "http://nas.lan:8080",
    ];
    let rules = Rules {
        pages: vec!["http://nas.lan:8080".into(), "http://other.lan".into()],
        port: 3922,
        sites: Some(sites.map(String::from).into()),
    };
    for address in [
        "https://music.example.com/a",
        "https://accounts.example.com/sign-in",
        "https://example.com:8443/",
        "https://www.example.co.uk/",
        "https://me.github.io/x",
        "https://192.168.1.9/",
        "http://nas.lan:8080/x",
    ] {
        assert!(rules.may_go(address), "{address}");
    }
    for address in [
        "https://example.org/",
        "https://example.com.evil.example/",
        "https://evil-example.com/",
        "https://other.co.uk/",
        "https://you.github.io/",
        "https://github.io/",
        "https://192.168.1.8/",
        "http://music.example.com/",
        "http://other.lan/",
        "https://music.example.com:3922/",
        "about:blank",
    ] {
        assert!(!rules.may_go(address), "{address}");
    }
    assert!(
        rules.may_frame("https://example.org/"),
        "a frame in it is free"
    );
}
