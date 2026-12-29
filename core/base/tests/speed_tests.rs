use odd_base::media_info::MediaInfo;
use std::time::{Duration, Instant};

/// Only our own work. There is much room here for slow machines.
#[test]
fn a_channel_with_5000_videos_is_read_at_once() {
    let entry = |i: usize| {
        let picture =
            |n: usize| format!(r#"{{"url":"https://i.example/{i}/{n}.jpg","height":{},"width":{}}}"#, 94 * n, 168 * n);
        format!(
            r#"{{"_type":"url","ie_key":"T","id":"id{i}","url":"https://a.example/watch?v={i}","title":"A film with a title of the usual length, number {i}","duration":{i},"thumbnails":[{},{}],"view_count":5,"description":"{}"}}"#,
            picture(1),
            picture(2),
            "d".repeat(200)
        )
    };
    let entries = (0..5000).map(entry).collect::<Vec<_>>().join(",");
    let channel = format!(
        r#"{{"_type":"playlist","id":"l","title":"All","extractor_key":"T","webpage_url":"https://a.example/l","entries":[{entries}]}}"#
    );
    let start = Instant::now();
    assert_eq!(MediaInfo::parse(&channel).unwrap().entries.len(), 5000);
    assert!(start.elapsed() < Duration::from_secs(1), "{:?}", start.elapsed());
}
