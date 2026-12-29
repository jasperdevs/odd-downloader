//! What a job is, and how it stands in the file of the list.

use odd_base::choices::DownloadChoice;
use odd_base::job::{Job, make_key};
use odd_base::{Moment, json};

#[test]
fn the_name_of_a_file_is_not_enough_to_know_it() {
    let key = |site, id, link| make_key(site, id, link, None, &DownloadChoice::default());
    let master = |folder| key("", "master", folder);
    assert_ne!(master("https://a.example/1/master.m3u8"), master("https://a.example/2/master.m3u8"));
    assert_eq!(key("Vimeo", "1", "https://vimeo.com/1"), key("Vimeo", "1", "https://player.vimeo.com/1"));
}

#[test]
fn a_file_of_an_older_version_gets_the_defaults() {
    let job: Job =
        serde_json::from_str(r#"{"id":"1","link":"https://a.example/","folder":"x","choice":{"part":{"start":2}}}"#)
            .unwrap();
    assert_eq!(job.title, "");
    assert!(job.files.is_empty());
    assert!(job.choice.part.as_ref().unwrap().chapters.is_empty());
    assert!(!job.key().is_empty());
}

#[test]
fn a_job_is_written_as_dot_net_writes_it() {
    let text = JOB.trim();
    let job: Job = serde_json::from_str(text).unwrap();
    assert_eq!(json::to_string(&job).unwrap(), text);
}

/// Written by the C# engine.
const JOB: &str = r#"
{"id":"1","link":"https://a.example/1","mediaId":"m","site":"Site","title":"Gr\u00F6\u00DFe \u0026 \u003Cb\u003E\u002B\u0027\u0022\u0060 \uD83C\uDFAC","seconds":1E-07,"choice":{"audioOnly":false,"maxHeight":720,"anyCodec":false,"audio":"Opus","audioRate":96,"video":"Mkv","sponsors":"Mark","more":["--retries","5"],"soundLanguage":"","onlySubtitles":false,"part":{"start":1.5,"end":1E+20,"chapters":["\u00E9"]}},"startAt":"2026-12-25T12:00:00.12+01:00","live":false,"stopped":false,"note":"","expectedBytes":5,"listTitle":"","folder":"C:\\x y","state":"Failed","failure":"NoNetwork","remedy":"TryAgain","failureDetail":"","files":["C:\\\u00E9.mp4"],"addedAt":"2026-12-25T12:00:00+00:00"}
"#;

#[test]
fn numbers_are_written_as_dot_net_writes_them() {
    for (number, expected) in [
        (1e-5, "1E-05"),
        (0.0001, "0.0001"),
        (1e16, "10000000000000000"),
        (123_456_789_012_345_680.0, "1.2345678901234568E+17"),
        (223_653_262_116_674.12, "223653262116674.12"),
        (-0.0, "-0"),
        (1.0, "1"),
    ] {
        assert_eq!(json::to_string(&number).unwrap(), expected);
    }
}

#[test]
fn a_time_stays_what_it_was() {
    for text in ["0001-01-01T00:00:00+00:00", "2024-02-29T23:59:59.9999999-11:30", "2026-12-25T12:00:00.12+01:00"] {
        assert_eq!(Moment::read(text).unwrap().to_string(), text);
    }
    assert_eq!(Moment::read("2026-12-25T12:00:00Z"), Moment::read("2026-12-25T13:00:00+01:00"));
    for text in ["2026-02-29", "2026-12-25 12:00:00Z", "2026-12-25T24:00:00Z", "2026-12-25T12:00:00-14:30"] {
        assert_eq!(Moment::read(text), None, "{text}");
    }
}
