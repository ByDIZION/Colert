use colert_core::catalog::{Base, Catalog};
use colert_core::compiler::{CodeError, Compiler};
use colert_core::download::direct_url;
use colert_core::drafts::Drafts;
use colert_core::source::{valid_id, Header, Kind, Mod};
use colert_core::store::{Source, Store};
use std::fs;

fn text(id: &str, version: &str) -> String {
    format!(
        "/*colert\nid = \"{id}\"\nname = \"Battery Live\"\nversion = \"{version}\"\nkind = \"plugin\"\n\
         summary = \"Заряд мышей\"\nauthor = \"dizion\"\nlicense = \"MIT\"\ntags = [\"батарея\"]\nlibs = [\"hid\"]\n\
         description = \"\"\"\nПодробно\n\"\"\"\n*/\n\
         BOOL ColertStart() {{ return TRUE; }}\nvoid ColertStop() {{}}\n"
    )
}

fn sample(version: &str) -> Mod {
    Mod::from_bytes(text("demo", version).as_bytes()).unwrap()
}

fn install(store: &mut Store, m: &Mod, source: Source) -> colert_core::store::Installed {
    let dir = store.stage(&m.header.id).unwrap();
    fs::write(dir.join("main.cpp"), m.text.as_bytes()).unwrap();
    fs::write(dir.join("main.dll"), "dll").unwrap();
    store.commit(m, &dir, source).unwrap()
}

#[test]
fn reads_header() {
    let h = sample("1.2").header;
    assert_eq!((h.id.as_str(), h.version.to_string().as_str(), h.kind), ("demo", "1.2.0", Kind::Plugin));
    assert_eq!((h.tags.len(), h.description.as_str(), h.libs.len()), (1, "Подробно", 1));
    assert!(Header::parse(&text("demo", "1").replace('\n', "\r\n")).is_ok(), "переводы строк Windows");

    let good = text("demo", "1.0.0");
    for (from, to) in [
        ("id = \"demo\"", "id = \"../x\""),
        ("id = \"demo\"", "id = \"con\""),
        ("\"plugin\"", "\"game\""),
        ("\"1.0.0\"", "\"новая\""),
        ("\"Battery Live\"", "\"\""),
        ("\"hid\"", "\"../evil\""),
        ("\"hid\"", "\"-o x\""),
        ("tags", "tagz"),
        ("ColertStart", "Start"),
        ("/*colert", "/*"),
    ] {
        assert!(Mod::from_bytes(good.replacen(from, to, 1).as_bytes()).is_err(), "{to}");
    }
    let linked = good.replacen("tags", "icon = \"https://imgur.com/AbC\"\nphotos = [\"https://github.com/a/b/blob/main/1.png\"]\ntags", 1);
    let h = Header::parse(&linked).unwrap();
    assert_eq!(h.icon, "https://i.imgur.com/AbC.png");
    assert_eq!(h.photos, ["https://raw.githubusercontent.com/a/b/main/1.png"]);
    for bad in ["http://i.imgur.com/1.png", "https://evil.example/1.png", "https://imgur.com/a/album", "file:///c:/1.png"] {
        assert!(colert_core::download::image_url(bad).is_err(), "{bad}");
    }
    assert!(valid_id("battery-live") && !valid_id("Con") && !valid_id("-a") && !valid_id("com1"));
}

#[test]
fn reads_translations() {
    let code = text("demo", "1.0.0").replacen("*/\n", "*/\n/*colert-en\nname = \"Live battery\"\nsummary = \"Mouse charge\"\n*/\n", 1);
    let h = Header::parse(&code).unwrap();
    assert_eq!((h.words("en").summary.as_str(), h.words("en").description.as_str()), ("Mouse charge", "Подробно"));
    assert_eq!(h.words("ru").name, "Battery Live");
    assert!(sample("1").header.translations.is_empty());
    assert!(Header::parse(&code.replace("colert-en", "colert-E")).is_err());
}

#[test]
fn reads_text_files() {
    let bare = text("demo", "1.0.0").replace("name = \"Battery Live\"\n", "").replace("summary = \"Заряд мышей\"\n", "");
    let ru: &[u8] = "\u{feff}name = \"Батарея\"\r\nsummary = \"Заряд\"\r\n".as_bytes();
    let near = |name: &str| match name {
        "ru.toml" => Some(ru.to_vec()),
        "eng.toml" => Some(b"name = \"Battery\"".to_vec()),
        _ => None,
    };
    let m = Mod::with_files(bare.as_bytes(), near).unwrap();
    assert_eq!((m.header.words("ru").name, m.header.words("en").name, m.header.words("en").summary), ("Батарея".into(), "Battery".into(), "Заряд".into()));
    assert!(Mod::from_bytes(bare.as_bytes()).is_err(), "без названия нельзя");

    let home = tempfile::tempdir().unwrap();
    let mut store = Store::open(home.path()).unwrap();
    install(&mut store, &m, Source::Catalog);
    assert_eq!(store.list()[0].header.words("en").name, "Battery", "тексты сохраняются вместе с кодом");
}

#[test]
fn installs_updates_and_removes() {
    let home = tempfile::tempdir().unwrap();
    let mut store = Store::open(home.path()).unwrap();
    install(&mut store, &sample("1.0.0"), Source::Catalog);
    store.set_enabled("demo", false).unwrap();
    fs::create_dir_all(store.data_dir("demo")).unwrap();
    let new = install(&mut store, &sample("1.1.0"), Source::Draft);
    assert_eq!(new.header.version.to_string(), "1.1.0");
    assert!(!new.record.enabled, "обновление не включает выключенный мод");

    let mut store = Store::open(home.path()).unwrap();
    assert_eq!(store.list().len(), 1);
    store.remove("demo").unwrap();
    assert!(store.list().is_empty() && !store.data_dir("demo").exists(), "не осталось ничего");
    fs::create_dir_all(store.data_dir("old")).unwrap();
    let store = Store::open(home.path()).unwrap();
    assert!(!store.data_dir("old").exists(), "остатки убираются при запуске");
}

#[test]
fn recovers_interrupted_update() {
    let home = tempfile::tempdir().unwrap();
    let mut store = Store::open(home.path()).unwrap();
    install(&mut store, &sample("1.0.0"), Source::Catalog);
    fs::rename(home.path().join("installed/demo"), home.path().join("staging/demo.old")).unwrap();
    assert_eq!(Store::open(home.path()).unwrap().list().len(), 1);
}

#[test]
fn catalog_searches_checks_hash_and_survives_offline() {
    let dir = tempfile::tempdir().unwrap();
    let m = sample("1.0.0");
    fs::create_dir_all(dir.path().join("plugins/demo")).unwrap();
    let file = dir.path().join("plugins/demo/main.cpp");
    fs::write(&file, m.text.as_bytes()).unwrap();
    let json = serde_json::json!({"format": 3, "items": [{
        "id": "demo", "name": "Battery Live", "version": "1.0.0", "kind": "plugin", "summary": "Заряд мышей",
        "author": "dizion", "license": "MIT", "tags": ["батарея"], "sha256": m.sha256, "translations": {"en": {"summary": "Mouse charge"}},
        "photos": [{"file": "1.png", "sha256": colert_core::sha256(b"photo")}]}]});
    fs::write(dir.path().join("index.json"), json.to_string()).unwrap();
    let cache = dir.path().join("cache.json");
    let base = Base::Dir(dir.path().into());
    assert!(Catalog::load(base.clone(), Kind::Utility, &cache).is_err(), "плагину не место среди утилит");
    let catalog = Catalog::load(base.clone(), Kind::Plugin, &cache).unwrap();
    for (query, count) in [("", 1), ("БАТАРЕЯ", 1), ("battery мыш", 1), ("dizion", 1), ("экран", 0)] {
        assert_eq!(catalog.search(query).len(), count, "{query}");
    }
    let entry = catalog.find("demo").unwrap();
    assert!(catalog.vouches_for(&catalog.fetch(entry).unwrap()));
    fs::create_dir(dir.path().join("plugins/demo/photos")).unwrap();
    let (photo, shots) = (dir.path().join("plugins/demo/photos/1.png"), dir.path().join("cache"));
    fs::write(&photo, "fake").unwrap();
    assert!(catalog.fetch_photo(entry, &entry.photos[0], &shots).is_err());
    fs::write(&photo, "photo").unwrap();
    assert_eq!(catalog.fetch_photo(entry, &entry.photos[0], &shots).unwrap(), b"photo");
    fs::remove_file(&photo).unwrap();
    assert!(catalog.fetch_photo(entry, &entry.photos[0], &shots).is_ok(), "второй раз берём с диска");
    fs::write(&file, text("demo", "1.0.0") + "// подмена").unwrap();
    assert!(catalog.fetch(entry).is_err());
    fs::remove_file(dir.path().join("index.json")).unwrap();
    assert!(Catalog::load(base.clone(), Kind::Plugin, &cache).is_err());
    assert_eq!(Catalog::from_cache(base, Kind::Plugin, &cache).unwrap().index.items.len(), 1);
}

#[test]
fn reads_changes() {
    let all = colert_core::changes::parse("\n1.1.0 (29.12.2026)\n- a\n\u{2022} b\n\n1.0.0\nc\n");
    assert_eq!((all.len(), all[0].note.as_str(), all[1].lines.as_slice()), (2, "29.12.2026", ["c".to_owned()].as_slice()));
    assert_eq!(all[0].lines, ["a", "b"]);
    assert!(colert_core::changes::parse("text").is_empty());
}

#[test]
fn understands_links() {
    let raw = "https://raw.githubusercontent.com/a/b/main/mods/x.cpp";
    assert_eq!(direct_url("github.com/a/b/blob/main/mods/x.cpp").unwrap(), raw);
    assert_eq!(direct_url(" https://site.ru/x.cpp ").unwrap(), "https://site.ru/x.cpp");
    for bad in ["https://github.com/a/b", "http://site.ru/x", "file:///c:/x", "https://u:p@site.ru/x", "привет", ""] {
        assert!(direct_url(bad).is_err(), "{bad}");
    }
    let base = Base::Web("https://raw.githubusercontent.com/me/colert-utilities/HEAD/".into());
    assert_eq!(Base::github("me", Kind::Utility), base);
}

/// Скачивает компилятор (97 МБ), поэтому запускается отдельно: cargo test -- --ignored
#[test]
#[ignore]
fn compiles_templates_and_catalog() {
    let home = std::env::var_os("COLERT_TEST_HOME").map(std::path::PathBuf::from).unwrap_or(std::env::temp_dir().join("colert-test"));
    let compiler = Compiler::new(&home);
    let drafts = Drafts::new(&home.join(format!("d{}", std::process::id())));
    let out = tempfile::tempdir().unwrap();
    for (id, kind, en) in [
        ("my-plugin", Kind::Plugin, false),
        ("my-utility", Kind::Utility, false),
        ("en-plugin", Kind::Plugin, true),
        ("en-utility", Kind::Utility, true),
    ] {
        drafts.create(id, kind, en).unwrap();
        let m = Mod::open(&drafts.path(id)).unwrap();
        assert_eq!((m.header.id.as_str(), m.header.kind), (id, kind));
        let log = compiler.build(&m, &out.path().join(id), &|s| println!("{s}")).unwrap();
        assert_eq!(log, "", "шаблон собирается без предупреждений");
    }
    assert!(drafts.create("my-plugin", Kind::Plugin, false).is_err());

    let broken = text("demo", "1").replace("return TRUE", "return oops");
    let error = compiler.build(&Mod::from_bytes(broken.as_bytes()).unwrap(), &out.path().join("bad"), &|_| {}).unwrap_err();
    let CodeError(log) = error.downcast_ref().unwrap();
    assert!(log.contains("main.cpp:15:") && log.contains("oops"), "{log}");

    let log = run_on_windows(&out.path().join("my-plugin/main.dll"), 3);
    if let Some(log) = log {
        assert!(log.contains("Плагин запущен") && log.contains("Плагин остановлен"), "{log}");
    }

    // Заодно можно проверить весь раздел каталога.
    let Some(repositories) = std::env::var_os("COLERT_REPOSITORY") else { return };
    for dir in std::env::split_paths(&repositories).flat_map(|r| fs::read_dir(r).unwrap()) {
        let file = dir.unwrap().path().join("main.cpp");
        if file.exists() {
            let m = Mod::open(&file).unwrap();
            compiler.build(&m, &out.path().join(&m.header.id), &|s| println!("{}: {s}", m.header.id)).unwrap();
            let log = run_on_windows(&out.path().join(&m.header.id).join("main.dll"), 15);
            println!("{}: запуск и остановка {log:?}", m.header.id);
        }
    }
}

/// Запускает собранное настоящим colert.exe (путь в COLERT_EXE), ждёт и останавливает. Возвращает вывод.
fn run_on_windows(dll: &std::path::Path, seconds: u64) -> Option<String> {
    let exe = std::env::var_os("COLERT_EXE")?;
    let path = dll.with_extension("log");
    let mut child = std::process::Command::new(exe)
        .arg("--run")
        .arg(dll)
        .stdin(std::process::Stdio::piped())
        .stderr(fs::File::create(&path).unwrap())
        .spawn()
        .unwrap();
    std::thread::sleep(std::time::Duration::from_secs(seconds));
    let log = || fs::read_to_string(&path).unwrap();
    assert!(child.try_wait().unwrap().is_none(), "завершилось само: {}", log());
    drop(child.stdin.take());
    let stopping = std::time::Instant::now();
    assert!(child.wait().unwrap().success(), "код ошибки при остановке: {}", log());
    assert!(stopping.elapsed().as_secs() < 12, "останавливается слишком долго");
    Some(log())
}

#[cfg(unix)]
mod running {
    use colert_core::supervisor::{Launch, Status, Supervisor};
    use std::fs;
    use std::time::{Duration, Instant};

    fn wait(what: &str, mut ok: impl FnMut() -> bool) {
        let end = Instant::now() + Duration::from_secs(10);
        while !ok() {
            assert!(Instant::now() < end, "не дождались: {what}");
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    fn run(script: &str) -> (tempfile::TempDir, Supervisor, std::path::PathBuf) {
        let home = tempfile::tempdir().unwrap();
        let data = home.path().join("data");
        let supervisor = Supervisor::new(|| {});
        let args = vec!["-c".into(), script.into()];
        supervisor.start(Launch { id: "demo".into(), program: "/bin/sh".into(), args, data: data.clone() }).unwrap();
        (home, supervisor, data)
    }

    #[test]
    fn closing_stdin_stops_politely() {
        let (_home, s, data) = run("echo $COLERT_ID\ncat >/dev/null\necho bye > \"$COLERT_DATA_DIR/bye\"\n");
        wait("запуск", || fs::read_to_string(data.join("output.log")).is_ok_and(|t| t == "demo\n"));
        assert_eq!(s.status("demo"), Status::Running);
        s.stop("demo");
        assert!(data.join("bye").exists());
        assert_eq!(s.status("demo"), Status::Stopped);
    }

    #[test]
    fn kills_stubborn_plugin() {
        let (_home, s, _) = run("exec sleep 100\n");
        let start = Instant::now();
        s.stop("demo");
        assert!((2..6).contains(&start.elapsed().as_secs()));
    }

    #[test]
    fn gives_up_on_crash_loop() {
        let (_home, s, data) = run("echo x >> \"$COLERT_DATA_DIR/n\"\nexit 1\n");
        wait("отказ", || matches!(s.status("demo"), Status::Failed(_)));
        assert_eq!(fs::read_to_string(data.join("n")).unwrap().lines().count(), 4);
    }

    #[test]
    fn normal_exit_is_not_restarted() {
        let (_home, s, _) = run("exit 0\n");
        wait("завершение", || s.status("demo") == Status::Stopped);
    }
}
