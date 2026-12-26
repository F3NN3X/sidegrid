//! Made-up shops, in a folder of their own. Nothing here looks at the shops of the PC it runs on.
use super::*;
use std::fs;

struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let root =
            std::env::temp_dir().join(format!("sidegrid-games-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).expect("a folder");
        Self(root)
    }

    fn write(&self, name: &str, text: &str) {
        let path = self.0.join(name);
        fs::create_dir_all(path.parent().expect("a folder")).expect("made");
        fs::write(path, text).expect("written");
    }

    fn games(&self, shop: Shop) -> Vec<Game> {
        Places::in_folder(&self.0).games(shop, &Value::Null)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn manifest(app: u32, name: &str, more: &str) -> String {
    format!(
        "\"AppState\"\n{{\n\t\"appid\"\t\t\"{app}\"\n\t\"name\"\t\t\"{name}\"\n\t\"StateFlags\"\t\t\"4\"\n\t\"installdir\"\t\t\"Folder {app}\"\n{more}}}\n"
    )
}

#[test]
fn steam_has_its_games_in_several_folders_and_a_damaged_one_is_one_less() {
    let folder = Folder::new("steam");
    let second = folder.0.join("second drive");
    let list = format!(
        "\"libraryfolders\"\n{{\n\"0\" {{ \"path\" \"{}\" }}\n\"1\" {{ \"path\" \"{}\" }}\n\"2\" {{ \"path\" \"relative\" }} }}",
        folder
            .0
            .join("steam")
            .to_string_lossy()
            .replace('\\', "\\\\"),
        second.to_string_lossy().replace('\\', "\\\\"),
    );
    folder.write("steam/steamapps/libraryfolders.vdf", &list);
    let own = |name: &str, text: &str| {
        folder.write(&format!("steam/steamapps/appmanifest_{name}.acf"), text)
    };
    own(
        "1",
        &manifest(
            1,
            "Tin \\\"Rockets\\\"",
            "\"SizeOnDisk\" \"5000\"\n\"LastPlayed\" \"1700000000\"\n",
        ),
    );
    own("2", &manifest(2, "Cut off", "").replace('}', ""));
    own("3", &manifest(3, "Coming", "").replace("\"4\"", "\"1026\""));
    own(
        "4",
        &manifest(
            4,
            "Much",
            "\"SizeOnDisk\" \"99999999999999999999999\"\n\"LastPlayed\" \"99999999999\"\n",
        ),
    );
    own("5", "\u{0}\u{1}{{{{");
    own("228980", &manifest(228_980, "What others need", ""));
    folder.write(
        "second drive/steamapps/appmanifest_7.acf",
        &manifest(7, "Low Orbit", ""),
    );
    folder.write(
        "steam/userdata/12345/config/localconfig.vdf",
        "\"UserLocalConfigStore\" { \"Software\" { \"Valve\" { \"Steam\" { \"apps\" {
            \"7\" { \"LastPlayed\" \"1710000000\" \"Playtime\" \"90\" } \"1\" { \"Playtime\" \"99999999999\" } } } } } }",
    );
    let cache = "steam/appcache/librarycache";
    folder.write(&format!("{cache}/1_library_600x900.jpg"), "flat");
    folder.write(&format!("{cache}/7/0a1b/library_capsule.jpg"), "deeper");
    folder.write(&format!("{cache}/7/library_hero.jpg"), "beside");

    let all = folder.games(Shop::Steam);
    let names: Vec<_> = all
        .iter()
        .map(|game| (game.id.as_str(), game.name.as_str()))
        .collect();
    assert_eq!(
        names,
        [
            ("steam-1", "Tin \"Rockets\""),
            ("steam-4", "Much"),
            ("steam-7", "Low Orbit")
        ]
    );
    let [first, much, last] = &all[..] else {
        unreachable!()
    };
    assert_eq!(
        (first.size, first.played, first.seconds),
        (Some(5000), Some(1_700_000_000_000), None)
    );
    assert_eq!(
        (much.size, much.played),
        (None, None),
        "numbers have an end"
    );
    assert_eq!(
        (last.played, last.seconds),
        (Some(1_710_000_000_000), Some(5400))
    );
    assert_eq!(
        last.start,
        Some(Start::Address("steam://rungameid/7".into()))
    );
    assert_eq!(
        last.folder,
        Some(second.join("steamapps").join("common").join("Folder 7"))
    );
    let file = |picture: &Option<Picture>| match picture {
        Some(Picture::File(path, _)) => fs::read_to_string(path).expect("there"),
        _ => String::new(),
    };
    assert_eq!(
        [&first.cover, &last.cover, &last.wide].map(file),
        ["flat", "deeper", "beside"]
    );
}

#[test]
fn epic_says_what_is_a_game_and_nothing_in_its_address_is_taken_as_it_comes() {
    let folder = Folder::new("epic");
    let item = |file: &str, change: Value| {
        let mut one = json!({
            "DisplayName": "Harbour Lights", "AppName": "Wren_1", "CatalogNamespace": "ab12", "CatalogItemId": "cd34",
            "InstallLocation": "D:\\Games\\Harbour", "InstallSize": 700, "AppCategories": ["public", "games", "applications"],
        });
        one.as_object_mut()
            .expect("one")
            .extend(change.as_object().cloned().expect("a change"));
        folder.write(&format!("epic/{file}.item"), &one.to_string());
    };
    item("a", json!({}));
    item(
        "b",
        json!({ "AppName": "More", "MainGameAppName": "Wren_1" }),
    );
    item(
        "c",
        json!({ "AppName": "Tool", "AppCategories": ["public", "software"] }),
    );
    item(
        "d",
        json!({ "AppName": "Half", "bIsIncompleteInstall": true }),
    );
    item(
        "e",
        json!({ "AppName": "x?action=other&y", "DisplayName": "Odd" }),
    );
    folder.write("epic/f.item", "{ \"DisplayName\": ");
    let all = folder.games(Shop::Epic);
    let starts: Vec<_> = all
        .iter()
        .map(|game| (game.id.as_str(), game.start.clone()))
        .collect();
    let address = "com.epicgames.launcher://apps/ab12%3Acd34%3AWren_1?action=launch&silent=true";
    assert_eq!(
        starts,
        [
            ("epic-wren-1", Some(Start::Address(address.into()))),
            ("epic-x-action-other-y", None)
        ]
    );
    assert_eq!(all[0].size, Some(700));
}

#[test]
fn a_package_is_a_game_when_it_says_so() {
    let folder = Folder::new("xbox");
    let family = "Maker.Meadow_8wekyb3d8bbwe";
    let config = "<?xml version=\"1.0\"?><Game configVersion=\"1\"><ShellVisuals DefaultDisplayName=\"Meadow &amp; Keeper\"
        Square480x480Logo='art\\large.png' SplashScreenImage=\"..\\..\\elsewhere.png\" /></Game>";
    folder.write(&format!("xbox/{family}/MicrosoftGame.config"), config);
    let package = "<Package><Applications><Application Id=\"Game\" Executable=\"a.exe\"></Application></Applications></Package>";
    folder.write(&format!("xbox/{family}/AppxManifest.xml"), package);
    folder.write(&format!("xbox/{family}/art/large.png"), "large");
    folder.write("elsewhere.png", "no");
    folder.write("xbox/Maker.Reader_8wekyb3d8bbwe/AppxManifest.xml", package);
    let all = folder.games(Shop::Xbox);
    assert_eq!(all.len(), 1);
    assert_eq!(all[0].name, "Meadow & Keeper");
    let start = format!("shell:AppsFolder\\{family}!Game");
    assert_eq!(all[0].start, Some(Start::Address(start)));
    assert!(
        all[0].cover.is_some() && all[0].wide.is_none(),
        "a picture is in the folder of the game"
    );
    for (family, id) in [
        ("Maker.Meadow", "Game"),
        (family, "a b"),
        (family, ""),
        ("a\\b_8wekyb3d8bbwe", "Game"),
    ] {
        assert_eq!(xbox::app(family, id), None, "{family} {id}");
    }
}

#[test]
fn files_are_read_again_only_when_they_change() {
    let folder = Folder::new("again");
    folder.write("steam/steamapps/appmanifest_1.acf", &manifest(1, "One", ""));
    let mut shelf = Shelf::new(Places::in_folder(&folder.0));
    let own = json!([{ "id": "a", "title": "Mine", "program": "mine-1", "picture": "mine/a.webp" }, { "id": "b" }]);
    assert_eq!(shelf.look(&own).games.len(), 2);
    // Another one in its memory stays there until a file is another.
    shelf.steam.1[0].name = "As it was read".into();
    assert_eq!(shelf.look(&own).games[0].name, "As it was read");
    folder.write(
        "steam/steamapps/appmanifest_22.acf",
        &manifest(22, "Two", ""),
    );
    let names: Vec<_> = shelf
        .look(&own)
        .games
        .into_iter()
        .map(|game| game.name)
        .collect();
    assert_eq!(names, ["Mine", "One", "Two"]);

    let places = Places::in_folder(&folder.0);
    let find = |id: &str| find_in(&places, id, &own).and_then(|game| game.start);
    assert_eq!(find("own-a"), Some(Start::Program("mine-1".into())));
    assert_eq!(
        find("steam-22"),
        Some(Start::Address("steam://rungameid/22".into()))
    );
    for id in [
        "steam-23",
        "steam-22&x",
        "steam",
        "",
        "own-steam-22",
        "epic-22",
    ] {
        assert_eq!(find(id), None, "{id}");
    }
}

#[test]
fn a_game_runs_when_a_file_in_its_folder_does() {
    let files = ["c:\\games\\one\\bin\\one.exe", "c:\\games\\one two\\x.exe"];
    let files = files.map(str::to_string).into_iter().collect();
    let folders = [
        ("a", "C:/Games/One/"),
        ("b", "C:\\Games\\On"),
        ("c", "C:\\"),
        ("d", "C:\\Games\\One Two"),
    ];
    let folders = folders.iter().map(|(id, path)| (*id, Path::new(*path)));
    let mut runs: Vec<_> = running::those(folders, &files).into_iter().collect();
    runs.sort();
    assert_eq!(runs, ["a", "d"]);
}

#[tokio::test]
async fn it_publishes_what_the_source_file_declares() {
    let folder = Folder::new("source");
    folder.write("steam/steamapps/appmanifest_1.acf", &manifest(1, "One", ""));
    folder.write(
        "steam/appcache/librarycache/1/library_600x900.jpg",
        "a picture",
    );
    let host = Arc::new(crate::Recorder::new());
    struct Made(PathBuf);
    impl Source for Made {
        fn id(&self) -> &'static str {
            "games"
        }
        fn declares(&self) -> &'static [&'static str] {
            &["games"]
        }
        fn run<'a>(&'a self, context: &'a Context) -> Run<'a> {
            Box::pin(async move {
                serve(context, Places::in_folder(&self.0)).await;
                Ok(())
            })
        }
    }
    let running = crate::start(Arc::new(Made(folder.0.clone())), host.clone());
    let began = Instant::now();
    while host.values().len() < 3 {
        assert!(
            began.elapsed() < Duration::from_secs(20),
            "{:?}",
            host.log()
        );
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    running.stop().await;
    let values = host.values();
    assert_eq!(values["games.last"], "steam-1");
    assert_eq!(values["games"][0]["cover"], "/pictures/games.steam-1.cover");
    assert_eq!(
        values["games.shops"],
        json!([{ "id": "steam", "name": "Steam", "count": 1 }])
    );
    assert_eq!(host.log(), Vec::<String>::new());
}
