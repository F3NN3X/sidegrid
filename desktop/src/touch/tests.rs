//! Nothing here reaches a device, a driver or an administrator. The script is run by a PowerShell of this user, with a stand-in for each
//! command in it that does or reads anything: those only write down what they were asked. Before that it is read by PowerShell's own
//! parser, and one with a command that has no stand-in isn't run.
use super::*;
use sidegrid_touch::{Found, NotOpen, Reports};
use std::process::Command;

struct Made(Vec<Found>);

impl Touchscreens for Made {
    fn all(&self) -> Result<Vec<Found>, String> {
        Ok(self.0.clone())
    }

    fn open(&self, _: &str) -> Result<Box<dyn Reports>, NotOpen> {
        panic!("nothing is opened to give it back")
    }
}

fn one(port: &str, usb: &str, is_ready: bool) -> Found {
    Found {
        port: port.into(),
        title: Some("'; Remove-Item C:\\ #".into()),
        usb: usb.into(),
        driver: None,
        is_ready,
        is_part: false,
    }
}

#[test]
fn only_the_two_numbers_of_a_touchscreen_that_is_there_get_to_the_script() {
    let all = Made(vec![
        one("a", "222A:0001", true),
        one("b", "1234:ABCD", false),
        one("c", "5555:0001", true),
        one("d", "5555:0001", false),
    ]);
    let never = |usb: &str| give_back(&all, usb, None, |_| panic!("{usb} was run"));
    for wrong in [
        "",
        ":",
        "222A",
        "222A:1",
        "222A:0001 ",
        "+22A:0001",
        "222A:0001'; calc '",
        "222A:0001:0001",
        "２２２Ａ:0001",
        // No touchscreen, or two of a kind.
        "046D:C52B",
        "5555:0001",
    ] {
        assert!(never(wrong).is_err(), "{wrong}");
    }
    assert_eq!(never("1234:abcd"), Ok("none"));
    let part = Made(vec![Found {
        is_part: true,
        ..one("a", "1234:ABCD", false)
    }]);
    let goes_on = |_: &str| Ok(Ended::GoesOn);
    assert_eq!(give_back(&part, "1234:ABCD", None, goes_on), Ok("goes-on"));

    let mut given = String::new();
    let run = |text: &str| {
        given = text.to_string();
        Ok(Ended::No)
    };
    // Settings has it done only for what is known to be a touchscreen.
    let known = |usb: &str| BTreeSet::from([usb.to_string()]);
    let other = known("5555:0001");
    let refused = give_back(&all, "222A:0001", Some(&other), |_| panic!("it was run"));
    assert!(refused.is_err());
    let own = known("222A:0001");
    assert_eq!(give_back(&all, "222a:0001", Some(&own), run), Ok("no"));
    let (front, code) = given.rsplit_once(' ').expect("a command");
    assert_eq!(
        front,
        "-NoProfile -NonInteractive -ExecutionPolicy Bypass -EncodedCommand"
    );
    let bytes = STANDARD.decode(code).expect("base64");
    let units = bytes
        .chunks(2)
        .map(|two| u16::from_le_bytes([two[0], two[1]]));
    let text = String::from_utf16(&units.collect::<Vec<_>>()).expect("text");
    assert!(text.ends_with("\n} -Vendor '222A' -Product '0001'"));
    assert_eq!(
        text,
        format!("& {{\n{}\n}} -Vendor '222A' -Product '0001'", short(SCRIPT))
    );
    // cmd has the shortest end of all that such a line could go through.
    assert!(given.len() < 8000, "{}", given.len());

    let ends = |code| give_back(&all, "222A:0001", None, |_| Ok(Ended::With(code)));
    assert_eq!(ends(0), Ok("done"));
    assert!(ends(3).is_err() && ends(1).is_err() && ends(u32::MAX).is_err());
    // What a debug build has in the place of what starts it.
    let asks = Asks::new().expect("nobody asks");
    assert!(Asks::new().is_none());
    assert!(admin::run(&given, 0, asks).is_err());
    assert!(Asks::new().is_some());
}

/// The line that starts pnputil, and what stands there in a test.
const STARTS: &str = "function Invoke-PnpUtil { & \"$([Environment]::SystemDirectory)\\pnputil.exe\" @args | Out-Null; $LASTEXITCODE }";
const ASKED: &str = "function Invoke-PnpUtil { [Console]::WriteLine(\"pnputil $args\"); Invoke-Made $args[0] $args[1] }";

/// What the PC has: a touchscreen with these parts, others that are nearly it, the drivers there are, and certificates. What pnputil is
/// asked for is done to that.
const PC: &str = r#"
$others = @{
  'USB\VID_222A&PID_00011\5&2' = @('WinUSB', 'oem8.inf')
  'USB\VID_046D&PID_C52B\5&3' = @('WinUSB', 'oem8.inf')
  'HID\VID_222A&PID_0001\5&4' = @('WinUSB', 'oem8.inf')
}
function Get-Inf($provider, $ids) { "[Version]`r`nProvider = `"$provider`" `r`n[Strings]`r`nDeviceID = `"$ids`"" }
$files['oem8.inf'] = Get-Inf 'libwdi' 'VID_046D&PID_C52B'
function Invoke-Made($what, $of) {
  if ("$what $of" -like $fails) { return 5 }
  if ($what -eq '/remove-device') { $gone[$of] = $devices[$of]; $devices.Remove($of) }
  if ($what -eq '/delete-driver') { $files.Remove($of) }
  if ($what -eq '/scan-devices' -and -not $isAway) {
    foreach ($id in @($gone.Keys)) { $devices[$id] = $again }
  }
  if ("$what $of" -like $later) { 3010 } else { 0 }
}
function Get-PnpDevice([switch]$PresentOnly) { @($devices.Keys) + @($others.Keys) | Sort-Object | ForEach-Object { [pscustomobject]@{ InstanceId = $_ } } }
function Get-PnpDeviceProperty($InstanceId, $KeyName) {
  $one = if ($devices[$InstanceId]) { $devices[$InstanceId] } else { $others[$InstanceId] }
  [pscustomobject]@{ Data = $one[[int]($KeyName -eq 'DEVPKEY_Device_DriverInfPath')] }
}
function Get-Content([switch]$Raw, $LiteralPath) { $files[(Split-Path -Leaf $LiteralPath)] }
function Get-ChildItem($LiteralPath, $Filter) {
  if ($Filter) { return @($files.Keys) | Sort-Object | ForEach-Object { [pscustomobject]@{ Name = $_ } } }
  'CN=USB\VID_222A&PID_0001 (libwdi autogenerated)', 'CN=USB\VID_222A&PID_0002 (libwdi autogenerated)', 'CN=Example Root' |
    ForEach-Object { [pscustomobject]@{ Subject = $_; PSPath = "$LiteralPath\$_" } }
}
function Remove-Item($LiteralPath) { [Console]::WriteLine("remove $LiteralPath"); if ($stuck) { throw 'stuck' } }
function Start-Sleep($Seconds) { }
$gone = @{}
"#;

/// Commands that change and read nothing of a PC.
const PLAIN: [&str; 3] = ["ForEach-Object", "Where-Object", "Sort-Object"];
const STOOD_IN: [&str; 11] = [
    "Invoke-PnpUtil",
    "Get-PnpDevice",
    "Get-PnpDeviceProperty",
    "Get-Content",
    "Get-ChildItem",
    "Remove-Item",
    "Start-Sleep",
    // The script's own.
    "Get-Said",
    "Get-Part",
    "Get-Package",
    "Invoke-Made",
];

/// Has this user's PowerShell run this. Its output, and what it ended with.
fn powershell(command: &str) -> (String, i32) {
    let bytes: Vec<u8> = command.encode_utf16().flat_map(u16::to_le_bytes).collect();
    let done = Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-EncodedCommand"])
        .arg(STANDARD.encode(bytes))
        .output()
        .expect("PowerShell");
    let said = String::from_utf8_lossy(&done.stdout).replace("\r\n", "\n");
    (said, done.status.code().expect("a code"))
}

fn script() -> String {
    let script = SCRIPT.replace("\r\n", "\n");
    assert_eq!(script.matches(STARTS).count(), 1, "what starts pnputil");
    short(&script.replace(STARTS, ASKED))
}

/// PowerShell's parser finds nothing wrong, and every command in it is one of those above. Nothing of it is run for that.
fn is_known(script: &str) {
    let text = STANDARD.encode(script);
    let (said, code) = powershell(&format!(
        "$text = [Text.Encoding]::UTF8.GetString([Convert]::FromBase64String('{text}'))
        $wrong = $null
        $all = [Management.Automation.Language.Parser]::ParseInput($text, [ref]$null, [ref]$wrong)
        $wrong | ForEach-Object {{ \"wrong: $_\" }}
        $all.FindAll({{ $args[0] -is [Management.Automation.Language.CommandAst] }}, $true) |
          ForEach-Object {{ \"$($_.GetCommandName())\" }} | Sort-Object -Unique"
    ));
    assert_eq!(code, 0, "{said}");
    let commands: Vec<_> = said.lines().collect();
    assert!(commands.contains(&"Invoke-PnpUtil"), "{said}");
    for command in commands {
        let is_one = PLAIN.contains(&command) || STOOD_IN.contains(&command);
        assert!(is_one, "{command:?} has no stand-in");
    }
}

/// What the script asks for with these parts and drivers, each on a line of its own, and what it ends with.
fn run(script: &str, made: &str, numbers: &str) -> (String, i32) {
    powershell(&format!(
        "$fails = $later = 'none'; $stuck = $isAway = $false; $again = @('HidUsb', 'input.inf'); $files = @{{}}; $devices = @{{}}
        {PC}
        $all = 'USB\\VID_222A&PID_0001\\5&1'; $first = 'USB\\VID_222A&PID_0001&MI_00\\6&1'; $second = 'USB\\VID_222A&PID_0001&MI_01\\6&2'
        $zadig = Get-Inf 'libwdi' 'VID_222A&PID_0001'; $part = Get-Inf 'libwdi' 'VID_222a&PID_0001&MI_00'
        $two = Get-Inf 'libwdi' 'VID_222A&PID_0001 VID_046D&PID_C52B'; $maker = Get-Inf 'Example' 'VID_222A&PID_0001'
        {made}
        & {{\n{script}\n}} {numbers}"
    ))
}

#[test]
fn the_script_changes_that_device_and_no_other_and_says_done_only_when_it_is() {
    let script = script();
    is_known(&script);
    const IT: &str = "-Vendor '222A' -Product '0001'";
    const ONE: &str = "$devices[$all] = @('WinUSB', 'oem7.inf'); $files['oem7.inf'] = $zadig;";
    const COMPOSITE: &str = "$devices[$all] = @('usbccgp', 'usb.inf'); $devices[$first] = @('WinUSB', 'oem7.inf'); $files['oem7.inf'] = $part;";
    let device = "pnputil /remove-device USB\\VID_222A&PID_0001";
    let remove = format!("{device}\\5&1\n");
    let remove_part = format!("{device}&MI_00\\6&1\n");
    let delete = |inf: u8| format!("pnputil /delete-driver oem{inf}.inf /uninstall /force\n");
    let scan = "pnputil /scan-devices\n";
    let root =
        "remove Cert:\\LocalMachine\\Root\\CN=USB\\VID_222A&PID_0001 (libwdi autogenerated)\n";
    let certificates = format!("{root}{}", root.replace("Root", "TrustedPublisher"));
    let driver = format!("{remove}{}{scan}", delete(7));
    let part = format!("{remove_part}{}{scan}", delete(7));
    let done = format!("{driver}{certificates}");
    let part_done = format!("{part}{certificates}");
    let both = format!("{remove}{}{}{scan}{certificates}", delete(6), delete(7));
    let cases: Vec<(&str, String, &str, String, i32)> = vec![
        ("done", ONE.into(), IT, done.clone(), 0),
        // One that no part has now goes too, or Windows would take it next.
        (
            "two packages",
            format!("{ONE} $files['oem6.inf'] = $part"),
            IT,
            both,
            0,
        ),
        (
            "restart",
            format!("{ONE} $later = '/remove*'"),
            IT,
            done,
            10,
        ),
        (
            "stays",
            format!("{ONE} $fails = '/delete*'"),
            IT,
            driver.clone(),
            1,
        ),
        (
            "has it again",
            format!("{ONE} $again = @('WinUSB', 'oem7.inf')"),
            IT,
            driver.clone(),
            1,
        ),
        (
            "not back",
            format!("{ONE} $isAway = $true"),
            IT,
            format!("{driver}{certificates}"),
            5,
        ),
        (
            "certificate",
            format!("{ONE} $stuck = $true"),
            IT,
            format!("{driver}{root}"),
            4,
        ),
        ("a part", COMPOSITE.into(), IT, part_done.clone(), 0),
        // The device itself is there all the time.
        (
            "a part not back",
            format!("{COMPOSITE} $isAway = $true"),
            IT,
            part_done.clone(),
            5,
        ),
        (
            "a part beside Windows' own",
            format!("{COMPOSITE} $devices[$second] = @('WinUSB', 'winusb.inf')"),
            IT,
            part_done,
            0,
        ),
        (
            "a part beside one for others",
            format!(
                "{COMPOSITE} $devices[$second] = @('WinUSB', 'oem5.inf'); $files['oem5.inf'] = $two"
            ),
            IT,
            part,
            3,
        ),
        (
            "then one for others",
            format!("{ONE} $files['oem5.inf'] = $two; $again = @('WinUSB', 'oem5.inf')"),
            IT,
            driver,
            3,
        ),
        (
            "for two",
            format!("{ONE} $files['oem7.inf'] = $two"),
            IT,
            String::new(),
            3,
        ),
        (
            "another maker's",
            format!("{ONE} $files['oem7.inf'] = $maker"),
            IT,
            String::new(),
            3,
        ),
        (
            "Windows' own",
            format!("{ONE} $devices[$all] = @('WinUSB', 'winusb.inf')"),
            IT,
            String::new(),
            3,
        ),
        (
            "Windows has it",
            format!("{ONE} $devices[$all] = $again"),
            IT,
            String::new(),
            2,
        ),
        (
            "not there",
            ONE.into(),
            "-Vendor '222A' -Product '0002'",
            String::new(),
            2,
        ),
        (
            "a pattern",
            ONE.into(),
            "-Vendor '222A' -Product '....'",
            String::new(),
            1,
        ),
        (
            "a line more",
            ONE.into(),
            "-Vendor '222A' -Product \"0001`n\"",
            String::new(),
            1,
        ),
        ("one number", ONE.into(), "-Vendor '222A'", String::new(), 1),
    ];
    // Each has a PowerShell of its own, some at once.
    for some in cases.chunks(5) {
        std::thread::scope(|scope| {
            for (what, made, numbers, said, code) in some {
                let script = &script;
                scope.spawn(move || {
                    assert_eq!(run(script, made, numbers), (said.clone(), *code), "{what}");
                });
            }
        });
    }
}
