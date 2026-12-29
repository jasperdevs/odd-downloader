//! The few choices a person sees, made from the formats of a site.

use crate::media_info::{MediaFormat, MediaInfo};
use crate::named::named;
use crate::{Named, text};
use serde::de::value::MapAccessDeserializer;
use serde::de::{MapAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize};
use std::cmp::Reverse;
use std::marker::PhantomData;

named! {
    pub enum AudioKind { #[default] Mp3, M4a, Original, Opus, Flac, Wav }
}

named! {
    /// The kind of file a video comes in.
    pub enum VideoKind { #[default] Mp4, Mkv, WebM }
}

named! {
    /// Where somebody praises a product in a video, as the people of SponsorBlock have marked it. `More` also takes out
    /// intros, endings, and people who talk about their own things.
    pub enum SponsorParts { #[default] Keep, Mark, Remove, More }
}

/// For a field that C# lets be null: then it is the default.
pub(crate) fn or_default<'de, D: Deserializer<'de>, T: Deserialize<'de> + Default>(from: D) -> Result<T, D::Error> {
    Ok(Option::deserialize(from)?.unwrap_or_default())
}

/// Reads only an object. Serde would also take a list of the values.
pub(crate) fn object<'de, D: Deserializer<'de>, T: Deserialize<'de>>(from: D) -> Result<T, D::Error> {
    struct Object<T>(PhantomData<T>);
    impl<'de, T: Deserialize<'de>> Visitor<'de> for Object<T> {
        type Value = T;
        fn expecting(&self, to: &mut std::fmt::Formatter) -> std::fmt::Result {
            to.write_str("an object")
        }
        fn visit_map<A: MapAccess<'de>>(self, all: A) -> Result<T, A::Error> {
            T::deserialize(MapAccessDeserializer::new(all))
        }
    }
    from.deserialize_map(Object(PhantomData))
}

fn maybe_part<'de, D: Deserializer<'de>>(from: D) -> Result<Option<PartChoice>, D::Error> {
    #[derive(Deserialize)]
    struct Part(#[serde(deserialize_with = "object")] PartChoice);
    Ok(Option::<Part>::deserialize(from)?.map(|part| part.0))
}

/// What to get from a link. Saved with a download, so that it can go on after a restart.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct DownloadChoice {
    pub audio_only: bool,
    /// The largest picture wanted, as its shorter side, or None for the best there is.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_height: Option<i32>,
    /// Without a `max_height`: the largest picture, also when only newer devices can play it.
    pub any_codec: bool,
    pub audio: AudioKind,
    /// Kilobits per second for MP3, M4A and Opus, or None for the best.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub audio_rate: Option<i32>,
    pub video: VideoKind,
    pub sponsors: SponsorParts,
    /// More options for yt-dlp. Only those that `passed_on` lets through.
    #[serde(deserialize_with = "or_default")]
    pub more: Vec<String>,
    /// A short code such as "es", or empty for the original. When the site does not have it, the original comes.
    #[serde(deserialize_with = "or_default")]
    pub sound_language: String,
    /// The words as .srt files, and no video.
    pub only_subtitles: bool,
    /// Only this part, or None for all of it.
    #[serde(skip_serializing_if = "Option::is_none", deserialize_with = "maybe_part")]
    pub part: Option<PartChoice>,
}

/// A part of a video: from one time to another, or whole chapters.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PartChoice {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub start: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub end: Option<f64>,
    #[serde(deserialize_with = "or_default")]
    pub chapters: Vec<String>,
}

impl PartChoice {
    pub fn is_empty(&self) -> bool {
        self.start.is_none() && self.end.is_none() && self.chapters.is_empty()
    }
}

/// One line of the quality list: a choice, and what is known about the file it gives.
#[derive(Debug, Clone, PartialEq)]
pub struct Offer {
    pub choice: DownloadChoice,
    pub height: Option<i32>,
    /// What sites and people call this size: 1920 x 800 is "1080p" too.
    pub name: Option<i32>,
    pub frames_per_second: Option<i32>,
    pub codec: &'static str,
    pub bytes: Option<i64>,
    pub size_is_guess: bool,
    /// False when the file may not play on older phones, televisions and editors.
    pub plays_everywhere: bool,
    pub hdr: bool,
}

impl Default for Offer {
    fn default() -> Self {
        Self {
            choice: DownloadChoice::default(),
            height: None,
            name: None,
            frames_per_second: None,
            codec: "",
            bytes: None,
            size_is_guess: false,
            plays_everywhere: true,
            hdr: false,
        }
    }
}

/// For a list, where nobody knows yet what each video offers.
pub const USUAL_HEIGHTS: [i32; 6] = [2160, 1440, 1080, 720, 480, 360];

/// How good the sound can be asked to be. More than 320 there is not.
pub const USUAL_RATES: [i32; 5] = [320, 256, 192, 128, 96];

/// A picture that plays everywhere has to be this large to be taken instead of a larger one that does not.
pub const LEAST_GOOD: i32 = 700;

/// Whether a rate means something for this kind. The others keep every bit.
pub fn has_rate(kind: AudioKind) -> bool {
    matches!(kind, AudioKind::Mp3 | AudioKind::M4a | AudioKind::Opus)
}

/// With its dot. Empty when only the site knows.
pub fn extension(choice: &DownloadChoice) -> String {
    let name = match choice {
        DownloadChoice { only_subtitles: true, .. } => "srt",
        DownloadChoice { audio_only: true, audio: AudioKind::Original, .. } => return String::new(),
        DownloadChoice { audio_only: true, audio, .. } => audio.name(),
        DownloadChoice { video, .. } => video.name(),
    };
    format!(".{}", name.to_ascii_lowercase())
}

/// The first of those that have the most.
fn best<'a, K: PartialOrd>(
    all: impl Iterator<Item = &'a MediaFormat>,
    key: impl Fn(&MediaFormat) -> K,
) -> Option<&'a MediaFormat> {
    all.map(|one| (key(one), one)).reduce(|best, one| if one.0 > best.0 { one } else { best }).map(|(_, one)| one)
}

/// The picture sizes that really exist for this video, tallest first.
pub fn video_offers(info: &MediaInfo) -> Vec<Offer> {
    let mut offers = Vec::new();
    if info.is_list || info.formats.is_empty() {
        return offers;
    }

    let all = || info.formats.iter();
    let audio = best_audio(&info.formats, true);
    // Without sound on its own, a silent picture cannot be given any: yt-dlp takes a file that has both.
    let any_goes = all().any(|f| f.has_audio() && !f.has_video()) || !all().any(|f| f.has_audio() && f.has_video());
    let formats = || all().filter(|f| f.has_video() && (any_goes || f.has_audio()));
    let mut heights: Vec<i32> = formats().filter_map(MediaFormat::size).filter(|size| *size > 0).collect();
    heights.sort_unstable_by_key(|height| Reverse(*height));
    heights.dedup();

    for height in heights {
        // The file yt-dlp takes for this height with the sorting OddDownloader asks for: most frames first, then H.264
        // before the newer codecs, then the bigger file.
        let same = formats().filter(|f| f.size() == Some(height));
        let Some(video) = best(same, |f| {
            let frames = f.frames_per_second.unwrap_or(0.0).round_ties_even();
            (frames, f.plays_everywhere(), f.bytes.unwrap_or(0), f.bitrate.unwrap_or(0.0))
        }) else {
            continue;
        };

        let mut bytes = size_of(video, info.seconds);
        let mut guess = video.size_is_guess;
        if let (Some(picture), false, Some(audio)) = (bytes, video.has_audio(), audio) {
            let sound = size_of(audio, info.seconds);
            guess |= sound.is_some() && audio.size_is_guess;
            bytes = sound.map(|sound| picture.wrapping_add(sound));
        }

        offers.push(Offer {
            choice: DownloadChoice { max_height: Some(height), ..Default::default() },
            height: Some(height),
            name: name_of(video.width, video.height),
            frames_per_second: video.frames_per_second.filter(|f| *f > 0.0).map(|f| f.round_ties_even() as i32),
            codec: video.video_codec_name(),
            bytes,
            size_is_guess: guess || bytes.is_none(),
            plays_everywhere: plays_everywhere(video),
            hdr: video.hdr,
        });
    }

    // A site with one file and no word about its size still has a video to offer.
    if offers.is_empty()
        && let Some(only) = best(all().filter(|f| f.has_video()), |f| f.bitrate.unwrap_or(0.0))
    {
        offers.push(Offer {
            codec: only.video_codec_name(),
            bytes: size_of(only, info.seconds),
            size_is_guess: true,
            plays_everywhere: plays_everywhere(only),
            ..Offer::default()
        });
    }
    offers
}

/// The usual size with the same width, for a wide film, and else its shorter side.
pub fn name_of(width: Option<i32>, height: Option<i32>) -> Option<i32> {
    let (Some(width @ 1..), Some(tall @ 1..)) = (width, height) else { return height };
    let side = width.min(tall);
    let wide = if width > tall { (f64::from(width.wrapping_mul(9)) / 16.0).round_ties_even() as i32 } else { 0 };
    let size = side.max(wide);
    let usual = USUAL_HEIGHTS.into_iter().chain([240, 144]);
    Some(usual.into_iter().find(|usual| f64::from((usual - size).abs()) <= f64::from(*usual) * 0.02).unwrap_or(side))
}

/// MP3, M4A and the sound as the site has it.
pub fn audio_offers(info: &MediaInfo) -> Vec<Offer> {
    let offer = |audio, codec, bytes, size_is_guess| Offer {
        choice: DownloadChoice { audio_only: true, audio, ..Default::default() },
        codec,
        bytes,
        size_is_guess,
        ..Offer::default()
    };
    if info.is_list {
        return AudioKind::ALL.iter().map(|kind| offer(*kind, "", None, true)).collect();
    }
    if !info.formats.is_empty() && !info.formats.iter().any(MediaFormat::has_audio) {
        return Vec::new();
    }

    let seconds = info.seconds.filter(|seconds| *seconds > 0.0);
    let rated = |rate: i32| seconds.map(|seconds| (seconds * f64::from(rate) * 125.0) as i64);
    let alone = |format: Option<&MediaFormat>| size_of(format.filter(|f| !f.has_video())?, info.seconds);
    let original = best_audio(&info.formats, false);
    let aac = best_audio(&info.formats, true);
    vec![
        // MP3 is made here at the best quality setting, which comes to about 230 kbit/s for music.
        offer(AudioKind::Mp3, "MP3", seconds.map(|seconds| (seconds * 230_000.0 / 8.0) as i64), true),
        offer(
            AudioKind::M4a,
            "M4A",
            alone(aac),
            aac.is_none_or(|aac| aac.size_is_guess || aac.has_video() || !is_aac(aac)),
        ),
        offer(
            AudioKind::Original,
            original.map_or("", audio_name),
            alone(original),
            original.is_none_or(|original| original.size_is_guess || original.has_video()),
        ),
        offer(AudioKind::Opus, "Opus", rated(140), true),
        // Both keep all of it. A CD has 1411 kbit/s, and FLAC makes a bit more than half of that.
        offer(AudioKind::Flac, "FLAC", rated(850), true),
        offer(AudioKind::Wav, "WAV", rated(1536), true),
    ]
}

/// The offer to show first: the tallest one that plays everywhere, up to the height asked for.
pub fn suggested(offers: &[Offer], wanted_height: Option<i32>, any_codec: bool) -> Option<&Offer> {
    if any_codec && wanted_height.is_none() {
        return offers.first();
    }
    let limit = wanted_height.unwrap_or(i32::MAX);
    let mut fits = offers.iter().filter(|offer| offer.height.unwrap_or(0) <= limit);
    let first = fits.clone().next();
    fits.find(|offer| offer.plays_everywhere).or(first).or(offers.last())
}

/// What `yt_dlp_args` makes yt-dlp take for this choice, for the size to expect.
pub fn expected<'a>(offers: &'a [Offer], choice: &DownloadChoice) -> Option<&'a Offer> {
    if let Some(most) = choice.max_height {
        // When all are larger than what was asked for, yt-dlp takes the smallest of them.
        let fits = |offer: &&Offer| offer.height.is_none() || offer.name.or(offer.height) <= Some(most);
        return offers.iter().find(fits).or(offers.last());
    }
    let good = |offer: &&Offer| offer.plays_everywhere && offer.height >= Some(LEAST_GOOD);
    let plain = !choice.any_codec && choice.video != VideoKind::WebM;
    plain.then(|| offers.iter().find(good)).flatten().or(offers.first())
}

/// What the sound comes to with this choice, or None when nobody knows.
pub fn audio_bytes(info: &MediaInfo, choice: &DownloadChoice) -> Option<i64> {
    match (choice.audio_rate, info.seconds) {
        (Some(rate), Some(seconds)) if has_rate(choice.audio) && seconds > 0.0 => {
            Some((seconds * f64::from(rate) * 125.0) as i64)
        }
        _ => audio_offers(info).into_iter().find(|offer| offer.choice.audio == choice.audio)?.bytes,
    }
}

/// How much of the file a part is, for the size shown next to it.
pub fn part_share(info: &MediaInfo, part: Option<&PartChoice>) -> f64 {
    let (Some(part), Some(total)) = (part.filter(|part| !part.is_empty()), info.seconds.filter(|all| *all > 0.0))
    else {
        return 1.0;
    };
    let wanted = if part.chapters.is_empty() {
        part.end.map_or(total, |end| end.min(total)) - part.start.unwrap_or(0.0).max(0.0)
    } else {
        info.chapters.iter().filter(|c| part.chapters.contains(&c.title)).map(|c| c.end - c.start).sum()
    };
    if wanted <= 0.0 { 1.0 } else { (wanted / total).clamp(0.0, 1.0) }
}

fn best_audio(formats: &[MediaFormat], prefer_aac: bool) -> Option<&MediaFormat> {
    let sound = || formats.iter().filter(|f| f.has_audio());
    let alone = sound().any(|f| !f.has_video());
    best(sound().filter(|f| !alone || !f.has_video()), |f| {
        (f.language, prefer_aac && is_aac(f), f.bytes.unwrap_or(0), f.bitrate.unwrap_or(0.0))
    })
}

/// When the site does not say what is inside, the kind of file tells the most.
fn plays_everywhere(format: &MediaFormat) -> bool {
    format.plays_everywhere()
        || format.video_codec_name().is_empty() && matches!(&*format.extension, "mp4" | "m4v" | "")
}

fn is_aac(format: &MediaFormat) -> bool {
    text::starts_with(&format.audio_codec, "mp4a") || text::starts_with(&format.audio_codec, "aac")
}

fn audio_name(format: &MediaFormat) -> &'static str {
    const NAMES: [(&str, &str); 8] = [
        ("opus", "Opus"),
        ("mp4a", "AAC"),
        ("aac", "AAC"),
        ("mp3", "MP3"),
        ("vorbis", "Vorbis"),
        ("flac", "FLAC"),
        ("ac-3", "Dolby"),
        ("ec-3", "Dolby"),
    ];
    NAMES.iter().find(|(start, _)| text::starts_with(&format.audio_codec, start)).map_or("", |(_, name)| name)
}

fn size_of(format: &MediaFormat, seconds: Option<f64>) -> Option<i64> {
    let bitrate = format.bitrate.filter(|rate| *rate > 0.0);
    let guess = || Some((bitrate? * 1000.0 / 8.0 * seconds.filter(|seconds| *seconds > 0.0)?) as i64);
    format.bytes.filter(|bytes| *bytes > 0).or_else(guess)
}
