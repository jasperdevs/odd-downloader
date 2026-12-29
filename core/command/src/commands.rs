use crate::getting::{self, Getting};
use crate::teller::with_teller;
use crate::{World, the_app, the_list};
use odd_base::failure_words::sentence;
use odd_commands::{Command, CommandLine, Error, Opt, Run, Terminal};
use odd_queue::{FetchError, queue_control};
use odd_settings::as_command::PROGRAM;
use std::sync::Arc;

const AUDIO: Opt = Opt::new("--audio mp3|m4a|opus|flac|wav|original", "only the sound");
const AUDIO_QUALITY: Opt = Opt::new("--audio-quality NUMBER", "kilobits per second, such as 192. Without it, the best");
const FORMAT: Opt = Opt::new("--format mp4|mkv|webm", "what kind of video file. MP4 plays everywhere");
const SPONSORS: Opt = Opt::new(
    "--sponsors keep|mark|remove|more",
    "the parts that SponsorBlock knows. more also takes out intros and endings",
);
const AUDIO_LANGUAGE: Opt =
    Opt::new("--audio-language CODE", "the sound in this language when there is one, such as es");
const ONLY_SUBTITLES: Opt = Opt::new("--only-subtitles", "the words as .srt files, and no video");
const NAMES: Opt = Opt::new("--names PATTERN", "how to name the files, such as \"{author} - {title}\"");
const AT: Opt = Opt::new("--at TIME", "start at this time of the day, such as 23:30");
const USE_PRESET: Opt = Opt::new("--preset NAME", "the choices that you have saved under this name");
const QUALITY: Opt = Opt::new("--quality HEIGHT", "at most this size, such as 720. best is the largest there is");
const NAME: Opt = Opt::new("--name TEXT", "name the file yourself, when it is a single video");
const ITEMS: Opt = Opt::new("--items NUMBERS", "which videos of a playlist, such as 1-5,8");
const PLAYLIST: Opt = Opt::new("--playlist", "all of the playlist, when the link is one video in it");
const FROM: Opt = Opt::new("--from TIME", "start here, such as 1:20");
const TO: Opt = Opt::new("--to TIME", "end here, such as 2:05");
const CHAPTER: Opt = Opt::new("--chapter NAME...", "only this chapter. It can be given more than once");
const SUBTITLES: Opt = Opt::new("--subtitles LANGUAGES", "put these in, such as en,de");
const SPEED: Opt = Opt::new("--speed SIZE", "at most so much each second, such as 2MB");
const AT_ONCE: Opt = Opt::new("--at-once NUMBER", "how many downloads at the same time, 1 to 10");
const SIGN_IN: Opt = Opt::new("--sign-in BROWSER", "show the site your sign-ins from this browser, such as firefox");
const PLAIN: Opt = Opt::new("--plain", "leave out the details, the chapters, and the cover");
const AGAIN: Opt = Opt::new("--again", "also what you have already");
const LINKS: Opt = Opt::FILES_FROM.about("take the links from this file. - reads a pipe");
const JSON: Opt = Opt::JSON;
const QUIET: Opt = Opt::QUIET;

/// All commands with their options. The help, the completions, and docs/COMMANDS.md are made from this list.
/// `passed_on` are options for yt-dlp.
pub fn commands(world: &Arc<World>, passed_on: Vec<String>) -> CommandLine {
    // Those that start with a link. Only the first one passes options on, and gets something.
    type Work = fn(&Getting) -> Result<(), Error>;
    let with_link = |work: Work| {
        let world = world.clone();
        move |run: &Run| with_teller(run, |teller| work(&Getting::new(run, &world, &[], false, teller)?))
    };
    let with_world = |work: fn(&Run, &World) -> Result<(), Error>| {
        let world = world.clone();
        move |run: &Run| work(run, &world)
    };
    let with_list = |what: &'static str| {
        let world = world.clone();
        move |run: &Run| the_list::change(run, &world, what)
    };
    let (of_get, of_clear) = (world.clone(), world.clone());

    let all = [
        Command::new("get LINK...", "Downloads videos, playlists, or only their sound.", move |run| {
            with_teller(run, |teller| Getting::new(run, &of_get, &passed_on, true, teller)?.get())
        })
        .options([
            AUDIO,
            AUDIO_QUALITY,
            QUALITY,
            FORMAT,
            USE_PRESET,
            Opt::OUTPUT,
            NAME,
            NAMES,
            ITEMS,
            PLAYLIST,
            FROM,
            TO,
            CHAPTER,
            SUBTITLES,
            ONLY_SUBTITLES,
            AUDIO_LANGUAGE,
            SPONSORS,
            AT,
            SPEED,
            AT_ONCE,
            SIGN_IN,
            PLAIN,
            AGAIN,
            LINKS,
            Opt::DRY_RUN,
            Opt::YES,
            JSON,
            QUIET,
        ])
        .examples([
            "https://media.w3.org/2010/05/sintel/trailer.mp4",
            "https://media.w3.org/2010/05/sintel/trailer.mp4 --audio mp3",
            "https://media.w3.org/2010/05/sintel/trailer.mp4 --from 0:40",
            "get --files-from links.txt -o Videos --quiet",
            "cat links.txt | odddownloader - --json",
        ])
        .also(&["download"]),
        Command::new(
            "info LINK...",
            "Shows what a link leads to: sizes, chapters, and subtitles.",
            with_link(|getting| getting.info()),
        )
        .options([PLAYLIST, SIGN_IN, LINKS, JSON, QUIET])
        .examples([
            "info https://media.w3.org/2010/05/sintel/trailer.mp4",
            "info https://media.w3.org/2010/05/sintel/trailer.mp4 --json",
        ]),
        Command::new(
            "search WORDS...",
            "Looks for videos by words, and shows their links.",
            with_link(|getting| getting.search()),
        )
        .options([
            Opt::new("--on youtube|soundcloud", "where to look"),
            Opt::new("--most NUMBER", "how many to show, 1 to 100. Without it, 10"),
            JSON,
            QUIET,
        ])
        .examples(["search elephants dream", "search open film --most 3 --json"])
        .takes_dashes(),
        Command::new(
            "convert FILE...",
            "Makes another kind of file from videos and sounds you have.",
            with_world(getting::convert),
        )
        .options([
            Opt::new("--to mp4|mkv|webm|mp3|m4a|opus|flac|wav", "what it becomes"),
            AUDIO_QUALITY,
            Opt::OUTPUT.about("the folder for the new files. Without it, beside the old ones"),
            JSON,
            QUIET,
        ])
        .examples(["convert holiday.mkv --to mp4", "convert *.mp4 --to mp3 -o Music"]),
        Command::new("queue", "Shows the list of the window.", with_list(queue_control::SHOW))
            .options([JSON, QUIET])
            .examples(["queue", "queue --json"])
            .also(&["list"]),
        Command::new(
            "add LINK...",
            "Puts videos into the list of the window, which gets them when it is open.",
            with_link(|getting| getting.add()),
        )
        .options([
            AUDIO,
            AUDIO_QUALITY,
            QUALITY,
            FORMAT,
            USE_PRESET,
            ITEMS,
            PLAYLIST,
            FROM,
            TO,
            CHAPTER,
            ONLY_SUBTITLES,
            AUDIO_LANGUAGE,
            SPONSORS,
            AT,
            AGAIN,
            SIGN_IN,
            LINKS,
            Opt::OUTPUT,
            JSON,
            QUIET,
        ])
        .examples(["add https://media.w3.org/2010/05/sintel/trailer.mp4 --audio mp3"]),
        Command::new(
            "pause [NUMBER...]",
            "Pauses these downloads in the list of the window, or all of them.",
            with_list(queue_control::PAUSE),
        )
        .options([JSON, QUIET])
        .examples(["pause", "pause 2"]),
        Command::new(
            "resume [NUMBER...]",
            "Goes on with them. With a number it also tries again what did not work.",
            with_list(queue_control::RESUME),
        )
        .options([JSON, QUIET])
        .examples(["resume", "resume 2"])
        .also(&["retry"]),
        Command::new("first NUMBER...", "Puts a download at the front of the list.", with_list(queue_control::FIRST))
            .options([JSON, QUIET])
            .examples(["first 4"]),
        Command::new(
            "remove NUMBER...",
            "Takes downloads off the list. Finished files stay.",
            with_list(queue_control::REMOVE),
        )
        .options([Opt::YES, Opt::DRY_RUN, JSON, QUIET])
        .examples(["remove 3", "remove 3 4 --yes"]),
        Command::new("clear", "Takes what is finished off the list. The files stay.", move |run| {
            let what = if run.has("--failed") { queue_control::CLEAR_FAILED } else { queue_control::CLEAR };
            the_list::change(run, &of_clear, what)
        })
        .options([Opt::new("--failed", "what did not work instead"), JSON, QUIET])
        .examples(["clear", "clear --failed"]),
        Command::new(
            "follow [LINK...]",
            "Gets what is new in a playlist or a channel from now on, and shows what you follow.",
            with_link(|getting| getting.follow()),
        )
        .options([
            Opt::new("--now", "look for new videos now"),
            AUDIO,
            AUDIO_QUALITY,
            QUALITY,
            FORMAT,
            USE_PRESET,
            Opt::OUTPUT,
            SIGN_IN,
            JSON,
            QUIET,
        ])
        .examples(["follow", "follow https://example.com/channel --audio mp3", "follow --now"]),
        Command::new("unfollow NUMBER...", "Stops to follow. The files stay.", with_world(getting::unfollow))
            .options([QUIET])
            .examples(["unfollow 2"]),
        Command::new("forget", "Forgets what was downloaded before. The files stay.", with_world(the_list::forget))
            .options([QUIET])
            .examples(["forget"]),
        Command::new(
            "presets [NAME]",
            "Shows your presets, or takes the choices of one for the window.",
            with_world(the_app::presets),
        )
        .options([
            Opt::new("--save", "keep the choices of the window under this name"),
            Opt::new("--remove", "take this one away"),
            JSON,
            QUIET,
        ])
        .examples([
            "presets",
            "presets Podcast --save",
            "https://media.w3.org/2010/05/sintel/trailer.mp4 --preset Podcast",
        ]),
        Command::new(
            "settings [NAME] [VALUE]",
            "Shows all settings, shows one, or changes one.",
            with_world(the_app::settings),
        )
        .takes_dashes()
        .options([Opt::YES, JSON, QUIET])
        .examples(["settings", "settings at-once 3", "settings folder default"]),
        Command::new("open [LINK...]", "Opens the window, with these links in it.", the_app::open)
            .examples(["open", "open https://media.w3.org/2010/05/sintel/trailer.mp4"]),
        Command::new("update", "Gets the newest OddDownloader and the newest helpers.", with_world(the_app::update))
            .options([Opt::new("--check", "only say whether there is something newer"), JSON, QUIET])
            .examples(["update", "update --check"]),
        Command::new("helpers", "Shows the helpers and their versions.", with_world(the_app::helpers))
            .options([JSON, QUIET])
            .examples(["helpers"]),
        Command::new(
            "go-back [HELPER]",
            "Goes back to the version before this one: yt-dlp, ffmpeg, or deno.",
            with_world(the_app::go_back),
        )
        .options([JSON, QUIET])
        .examples(["go-back", "go-back ffmpeg"]),
        Command::new("log", "Shows what went wrong lately, without links and titles.", with_world(the_app::log))
            .examples(["log"]),
    ];
    CommandLine::new(PROGRAM, "downloads videos and sound from the web.", all)
        .usual("get")
        .version(env!("CARGO_PKG_VERSION"))
        .explain(explain)
        .stops_with(is_stop)
}

/// Runs what was typed, and gives the exit code.
pub fn run_in(world: &Arc<World>, typed: &[String], terminal: &Terminal) -> u8 {
    let program = commands(world, Vec::new());
    // Behind "--" are options for yt-dlp. Links never begin with a "-".
    if let Some(cut @ 1..) = typed.iter().position(|word| word == "--")
        && typed.get(cut + 1).is_some_and(|next| next.starts_with('-'))
        && program.commands().iter().all(|command| command.name() == "get" || !command.is(&typed[0]))
    {
        return commands(world, typed[cut + 1..].to_vec()).run_in(&typed[..cut], terminal);
    }
    program.run_in(typed, terminal)
}

type Problem<'a> = &'a (dyn std::error::Error + 'static);

fn explain(e: Problem) -> Option<String> {
    match e.downcast_ref::<FetchError>() {
        Some(FetchError::Failed(failure)) => Some(sentence(failure.kind)),
        Some(FetchError::Other(e)) => the_app::explain(e),
        Some(FetchError::Stopped) => None,
        None => the_app::explain(e.downcast_ref()?),
    }
}

fn is_stop(e: Problem) -> bool {
    e.downcast_ref::<FetchError>().is_some_and(FetchError::is_stopped)
        || e.downcast_ref::<odd_tools::Error>().is_some_and(odd_tools::Error::is_stopped)
}

/// Whether a command ended because somebody pressed Ctrl+C.
pub(crate) fn was_stopped(e: &Error) -> bool {
    matches!(e, Error::Stopped) || matches!(e, Error::Other(e) if is_stop(&**e))
}
