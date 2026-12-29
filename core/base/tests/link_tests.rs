use odd_base::links;

#[test]
fn finds_the_link() {
    for (text, link) in [
        ("https://example.com/watch?v=1&t=2", "https://example.com/watch?v=1&t=2"),
        ("  look: https://example.com/a. Nice!", "https://example.com/a"),
        ("(https://example.com/Film_(2008))", "https://example.com/Film_(2008)"),
        ("<https://example.com/a>", "https://example.com/a"),
        ("example.com/video/1", "https://example.com/video/1"),
        ("HTTPS://EXAMPLE.com/A", "https://example.com/A"),
        ("https://пример.рф/видео", "https://пример.рф/%D0%B2%D0%B8%D0%B4%D0%B5%D0%BE"),
        ("See https://a.example/Rubik's_Cube.mp4", "https://a.example/Rubik's_Cube.mp4"),
        ("<a href='https://a.example/1'>x</a>", "https://a.example/1"),
        ("It's 'https://a.example/2'.", "https://a.example/2"),
    ] {
        assert_eq!(links::find(text), [link], "{text}");
    }
}

#[test]
fn refuses_what_is_no_link() {
    for text in [
        "",
        "hello there",
        "--exec calc.exe",
        "-U",
        "ytsearch:cats",
        "file:///C:/Windows/win.ini",
        "C:\\Users\\me\\video.mp4",
        "javascript:alert(1)",
        "https://user:secret@example.com/",
        "https://",
    ] {
        assert!(links::find(text).is_empty(), "{text}");
    }
}

#[test]
fn spaces_in_the_name_of_a_file_belong_to_it() {
    for (text, expected) in [
        ("https://files.example/a/first try.mp4", "https://files.example/a/first%20try.mp4"),
        (
            " https://files.example/My film 2.mkv \r\nhttps://b.example/x",
            "https://files.example/My%20film%202.mkv|https://b.example/x",
        ),
        ("https://a.example/x and https://b.example/y.mp4", "https://a.example/x|https://b.example/y.mp4"),
        ("https://a.example/watch?v=1 look at this.mp4", "https://a.example/watch?v=1"),
    ] {
        assert_eq!(links::find(text).join("|"), expected);
    }
}

#[test]
fn takes_many_and_each_once() {
    let text = "https://a.example/1\r\nhttps://a.example/2, https://a.example/1\thttps://b.example/3";
    assert_eq!(links::find(text), ["https://a.example/1", "https://a.example/2", "https://b.example/3"]);
}

#[test]
fn stops_at_the_most() {
    let text: Vec<String> = (0..2000).map(|i| format!("https://a.example/{i}")).collect();
    assert_eq!(links::find(&text.join("\n")).len(), links::MOST);
}

#[test]
fn knows_a_video_that_was_opened_from_a_list() {
    for (link, expected) in [
        ("https://www.youtube.com/watch?v=abc&list=PL1", true),
        ("https://youtu.be/abc?list=PL1", true),
        ("https://www.youtube.com/playlist?list=PL1", false),
        ("https://www.youtube.com/watch?v=abc", false),
    ] {
        assert_eq!(links::is_video_in_list(link), expected, "{link}");
    }
}

#[test]
fn knows_where_java_script_is_needed() {
    for (link, expected) in [
        ("https://m.youtube.com/watch?v=1", true),
        ("https://notyoutube.com/watch", false),
        ("https://youtube.com.example.org/", false),
    ] {
        assert_eq!(links::needs_java_script(link), expected, "{link}");
    }
}

/// What the C# engine made of them.
#[test]
fn writes_an_address_as_dot_net_does() {
    for (text, expected) in [
        ("https://0x7f.1/", "https://127.0.0.1/"),
        ("http:\\\\a.example/b\\../c?d\\e", "http://a.example/c?d%5Ce"),
        ("https://a.example:443/%41%7e%2f%zz", "https://a.example/A~%2f%25zz"),
        ("https://_ÄB.c/", "https://_äb.c/"),
        ("https://[1:2:3:4:5:6:7::]/", "https://[1:2:3:4:5:6:7:0]/"),
        ("https://[::1/64].../a", "https://[::1]/a"),
        ("https://[::1]@", "https://[::1]/@"),
    ] {
        assert_eq!(links::try_clean(text).as_deref(), Some(expected), "{text}");
    }
    for text in ["https://[:::1]/", "https://[1::2::3]/", "https://[::1/129]/", "https://a@"] {
        assert_eq!(links::try_clean(text), None, "{text}");
    }
}
