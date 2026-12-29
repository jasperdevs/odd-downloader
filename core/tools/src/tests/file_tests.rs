use crate::made_up::TemporaryFolder;
use crate::{Error, Stop, app_folders, safe_file};
use std::fs;
use std::path::{Path, PathBuf};

#[test]
fn never_replaces_a_file() {
    let folder = TemporaryFolder::new();
    let target = folder.path().join("target");
    fs::create_dir_all(&target).unwrap();
    fs::write(target.join("Film.mp4"), "mine").unwrap();
    for i in 2..=3 {
        let from = folder.path().join(format!("work{i}"));
        fs::write(&from, format!("new{i}")).unwrap();
        let to = safe_file::move_into_place(&from, &target, "Film", ".mp4", &Stop::new()).unwrap();
        assert_eq!(target.join(format!("Film ({i}).mp4")), to);
        assert!(!from.exists());
    }
    assert_eq!("mine", fs::read_to_string(target.join("Film.mp4")).unwrap());
}

#[test]
fn writes_and_replaces_its_own_files() {
    let folder = TemporaryFolder::new();
    let path = folder.path().join("deep").join("state.json");
    safe_file::write_text(&path, "1").unwrap();
    safe_file::write_text(&path, "2").unwrap();
    assert_eq!("2", fs::read_to_string(&path).unwrap());
    assert_eq!(1, fs::read_dir(path.parent().unwrap()).unwrap().count());
}

#[test]
fn a_long_name_gets_its_number_between_whole_characters() {
    let folder = TemporaryFolder::new();
    for letter in ["a", "é", "日", "👨‍👩‍👧‍👦"] {
        let name = letter.repeat(1 + 184 / letter.len());
        let from = folder.path().join("work");
        fs::create_dir_all(folder.path().join(format!("{name}.mp4"))).unwrap();
        fs::write(&from, "").unwrap();
        let to = safe_file::move_into_place(&from, folder.path(), &name, ".mp4", &Stop::new()).unwrap();
        let to = to.file_name().unwrap().to_str().unwrap();
        assert!(to.len() <= 188 + 4, "{to}");
        assert_eq!("", to.strip_suffix("… (2).mp4").unwrap().replace(letter, ""));
    }
}

#[test]
fn a_folder_that_was_chosen_has_to_be_a_whole_path() {
    let folder = TemporaryFolder::new();
    let whole = if cfg!(windows) { "D:\\Films" } else { "/films" };
    let chosen = |settings: &str| {
        fs::write(folder.path().join("settings.json"), settings).unwrap();
        app_folders::chosen_in(folder.path())
    };
    assert_eq!(None, app_folders::chosen_in(&folder.path().join("nothing")));
    assert_eq!(Some(PathBuf::from(whole)), chosen(&serde_json::json!({ "folder": whole }).to_string()));
    for none in ["{}", "[]", "{", r#"{"folder":null}"#, r#"{"folder":3}"#, r#"{"folder":""}"#, r#"{"folder":"films"}"#]
    {
        assert_eq!(None, chosen(none), "{none}");
    }
}

#[test]
fn the_data_can_be_moved() {
    let here = std::env::current_dir().unwrap();
    assert_eq!(here.join("b"), app_folders::find_data(Some("a/../b".into())));
    let usual = app_folders::find_data(None);
    assert_eq!(usual, app_folders::find_data(Some("  ".into())));
    assert!(usual.ends_with(if cfg!(windows) { "OddDownloaderData" } else { "OddDownloader" }));
}

#[test]
fn reads_where_linux_keeps_downloads() {
    let read = |text: &str| app_folders::named_downloads(text, "/home/me");
    assert_eq!(Some("/home/me/Get".into()), read("# a\nXDG_DOWNLOAD_DIR=\"$HOME/Get\"\n"));
    assert_eq!(None, read("XDG_DOWNLOAD_DIR=\"$HOME/\"\n"));
    assert_eq!(None, read("XDG_MUSIC_DIR=\"$HOME/Music\"\n"));
}

#[test]
fn nothing_is_left_of_a_move_that_was_stopped() {
    let folder = TemporaryFolder::new();
    let from = folder.path().join("work");
    fs::write(&from, "new").unwrap();
    let stop = Stop::new();
    stop.stop();
    // On one disk there is nothing to stop.
    assert!(safe_file::move_into_place(&from, folder.path(), "Film", ".mp4", &stop).is_ok());
    let missing = safe_file::move_into_place(Path::new("nothing"), folder.path(), "Film", ".mp4", &Stop::new());
    assert!(matches!(missing, Err(Error::Io(_))));
    assert_eq!(1, fs::read_dir(folder.path()).unwrap().count());
}
