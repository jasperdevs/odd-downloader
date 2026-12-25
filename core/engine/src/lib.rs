//! What OddDownloader does itself, apart from its windows. A function reads its question in the order in which C#
//! wrote it, and gives an answer. See core/README.md in odd-suite.
#![forbid(unsafe_code)]

mod json;
mod media;

use json::Object;
use media::Media;
use odd_border::{Answer, Ask, Call, Kind, Result, Trouble, engine};

engine! { read_media }

/// What yt-dlp says about a link, with only what the app needs from it. MediaInfo.cs reads it in this order.
fn read_media(ask: &mut Ask, _: &Call) -> Result<Answer> {
    let wrong = |what: String| Trouble::new(Kind::Damaged, what);
    let media: Object<Media> = json::read(ask.text()?).map_err(|error| wrong(error.to_string()))?;
    Ok(media.0.ok_or_else(|| wrong("Not an object.".into()))?.answer())
}

#[cfg(test)]
mod tests {
    use super::*;
    use odd_border::Signal;

    fn run(json: &str) -> Result<Vec<u8>> {
        let question = Answer::new().text(json).into_bytes();
        read_media(&mut Ask::new(&question), &Call::new(&Signal::default(), |_| true)).map(Answer::into_bytes)
    }

    #[test]
    fn a_video_and_a_list() {
        let bytes = run(r#"{"id":"1","title":"Film","webpage_url":"https://a.example/1","duration":null}"#).unwrap();
        let mut answer = Ask::new(&bytes);
        assert!(!answer.yes().unwrap());
        for text in ["1", "https://a.example/1", "", "Film", "", ""] {
            assert_eq!(answer.text().unwrap(), text);
        }
        let bytes = run(r#"{"_type":"playlist","title":"All","entries":[null,{"_type":"url","url":"x"}]}"#).unwrap();
        assert!(Ask::new(&bytes).yes().unwrap());
    }

    /// The tests in C# compare the results with those of the code that was there before. Here it is about nonsense.
    #[test]
    fn nonsense_is_a_trouble_and_no_crash() {
        for json in ["", "{", "[]", "12", "null", r#""text""#, r#"{"formats":[{"height":1}"#, r#"{"a":NaN}"#] {
            assert_eq!(run(json).err().unwrap().kind, Kind::Damaged, "{json}");
        }
        let deep = r#"{"_type":"playlist","entries":["#.repeat(100_000);
        assert_eq!(run(&(deep + "null" + &"]}".repeat(100_000))).err().unwrap().kind, Kind::Damaged);
        for json in ["{}", r#"{"formats":7,"entries":"x","chapters":[1],"thumbnails":[null]}"#] {
            assert!(run(json).is_ok());
        }
    }
}
