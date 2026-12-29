use crate::proxy::{Environment, from_list, from_mac, is_passed};
use crate::runner::Lines;
use crate::{Stop, clock};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use url::Url;

#[test]
fn a_stop_reaches_everything_below_it() {
    let (stop, count) = (Stop::new(), Arc::new(AtomicUsize::new(0)));
    let add = |stop: &Stop| {
        let count = count.clone();
        stop.on_stop(move || _ = count.fetch_add(1, Ordering::SeqCst))
    };
    let child = stop.child();
    let other = stop.child();
    let (_kept, _of_child) = (add(&stop), add(&child));
    drop(add(&stop));
    other.stop();
    assert!(!stop.is_stopped() && !child.is_stopped());
    stop.stop();
    stop.stop();
    assert!(child.is_stopped() && child.check().is_err() && stop.child().is_stopped());
    assert_eq!(2, count.load(Ordering::SeqCst));
    // Too late, so at once.
    drop(add(&child));
    assert_eq!(3, count.load(Ordering::SeqCst));
}

#[test]
fn waiting_ends_with_the_time_or_the_stop() {
    let stop = Stop::new();
    assert!(!stop.wait(Duration::from_millis(5)));
    let limited = stop.within(Duration::from_millis(20));
    let start = Instant::now();
    assert!(limited.wait(Duration::from_secs(20)));
    assert!(!stop.is_stopped());
    let same = stop.clone();
    std::thread::spawn(move || same.stop());
    assert!(stop.wait(Duration::from_secs(20)));
    assert!(start.elapsed() < Duration::from_secs(10));
}

#[test]
fn times_are_written_as_in_csharp() {
    let time = |seconds, ticks: u32| UNIX_EPOCH + Duration::new(seconds, ticks * 100);
    for (time, text) in [
        (time(0, 0), "1970-01-01T00:00:00+00:00"),
        (time(1_798_535_101, 1_234_567), "2026-12-29T09:05:01.1234567+00:00"),
        (time(1_709_210_096, 5_000_000), "2024-02-29T12:34:56.5+00:00"),
        (time(1_772_323_200, 0), "2026-03-01T00:00:00+00:00"),
    ] {
        assert_eq!(text, clock::write(time));
        assert_eq!(Some(time), clock::read(text));
    }
    assert_eq!(Some(time(1_772_323_200, 0)), clock::read("2026-03-01T02:30:00+02:30"));
    assert_eq!(Some(time(1_772_323_200, 0)), clock::read("2026-03-01T00:00:00Z"));
    for wrong in
        ["", "2026", "2026-02-30T00:00:00Z", "2026-03-01T24:00:00Z", "2026-03-01T00:00:00.Z", "日本語のタイトルです"]
    {
        assert_eq!(None::<SystemTime>, clock::read(wrong), "{wrong}");
    }
}

#[test]
fn lines_end_as_in_csharp_wherever_the_pieces_are_cut() {
    let said = "one\r\ntwo\rthree\n\nfünf 🎬\r\r\nlast".as_bytes();
    for size in 1..=said.len() {
        let (mut lines, mut found) = (Lines::default(), Vec::new());
        let mut add = |line: &str| found.push(line.to_owned());
        said.chunks(size).for_each(|piece| lines.add(piece, &mut add));
        lines.end(&mut add);
        assert_eq!(["one", "two", "three", "", "fünf 🎬", "", "last"][..], found, "{size}");
    }
}

fn url(address: &str) -> Url {
    Url::parse(address).unwrap()
}

#[test]
fn takes_the_proxy_of_the_environment() {
    let read = |set: &'static [(&str, &str)]| {
        Environment::read(move |name| set.iter().find(|(n, _)| *n == name).map(|(_, v)| (*v).to_owned()))
    };
    assert!(read(&[("no_proxy", "a.example")]).is_none());
    let one = read(&[("HTTPS_PROXY", "p:1"), ("all_proxy", "socks5://q:2"), ("no_proxy", "a.example, .b.example")]);
    let one = one.unwrap();
    assert_eq!(Some("http://p:1"), one.proxy(&url("https://c.example/")).as_deref());
    assert_eq!(Some("socks5://q:2"), one.proxy(&url("http://c.example/")).as_deref());
    for direct in ["https://a.example/", "https://b.example/", "https://x.b.example/"] {
        assert_eq!(None, one.proxy(&url(direct)), "{direct}");
    }
    assert!(one.proxy(&url("https://x.a.example/")).is_some());
    // Only for the other kind of address: then this one goes the direct way.
    assert_eq!(None, read(&[("http_proxy", "p:1")]).unwrap().proxy(&url("https://c.example/")));
}

#[test]
fn takes_the_proxy_of_the_system() {
    assert_eq!(Some("http://p:80"), from_list("p:80", "https").as_deref());
    assert_eq!(Some("http://b:2"), from_list("http=a:1;https=b:2", "https").as_deref());
    assert_eq!(None, from_list("http=a:1", "https"));
    let passed = |address: &str| is_passed("*.Example.com;10.*;<local>".split(';'), &url(address));
    assert!(passed("https://a.example.com/") && passed("http://10.0.0.7/") && passed("http://printer/"));
    assert!(passed("http://127.0.0.1:80/") && passed("http://[::1]/"));
    assert!(!passed("https://example.com/") && !passed("https://github.com/"));

    let told = "<dictionary> {\n  ExceptionsList : <array> {\n    0 : *.local\n  }\n  HTTPEnable : 0\n  HTTPSEnable : 1\n  HTTPSPort : 8080\n  HTTPSProxy : p.example\n}\n";
    assert_eq!(Some("http://p.example:8080"), from_mac(told, &url("https://github.com/")).as_deref());
    assert_eq!(None, from_mac(told, &url("https://mac.local/")));
    assert_eq!(None, from_mac(told, &url("http://github.com/")));
}
