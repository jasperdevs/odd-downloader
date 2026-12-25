using System.Globalization;
using OddDownloader.Engine.Links;
using OddDownloader.Engine.Media;

namespace OddDownloader.Cli;

internal enum Command { Help, Version, Download, Info, Update, GoBack }

/// <summary>What was typed. Throws <see cref="FormatException"/> with a sentence for the person when it makes no sense.</summary>
internal sealed record CommandLine
{
    public Command Command { get; init; }
    public List<string> Links { get; init; } = [];
    public DownloadChoice Choice { get; init; } = new();
    public string? Folder { get; init; }
    public string? Items { get; init; }
    public bool WholeList { get; init; }
    public bool Json { get; init; }
    public bool Quiet { get; init; }
    public bool Again { get; init; }
    public long? SpeedLimit { get; init; }
    public int? AtOnce { get; init; }
    public string? Browser { get; init; }
    public IReadOnlyList<string> Subtitles { get; init; } = [];

    public const string Help = """
        Usage: odd-downloader <link> [more links] [options]

          -a, --audio [mp3|m4a|original]  Only the sound. MP3 if you do not say.
          -q, --quality <height>          At most this height, such as 1080 or 720.
          -f, --folder <folder>           Where the files go. Your Downloads folder if you do not say.
              --list                      The whole list, for a link to a video in a list.
              --items <numbers>           Only these of a list, such as 1-5,8.
              --from <time> --to <time>   Only this part, such as --from 1:20 --to 2:05.
              --chapter <title>           Only this chapter. Can be used several times.
              --subtitles <languages>     Put subtitles into the file, such as en,de.
              --speed <limit>             At most this fast for each download, such as 2M or 500K.
              --at-once <number>          How many downloads run at the same time. 2 if you do not say.
              --sign-in <browser>         Let yt-dlp read your sign-ins from this browser.
              --again                     Download it even if the file is already there.
              --quiet                     Only write the names of the finished files.

          odd-downloader info <link> [--json]   Say what there is, and download nothing.
          odd-downloader update                 Get the newest yt-dlp, FFmpeg and Deno.
          odd-downloader go-back                Go back to the yt-dlp before this one.

        Please download only what you have the right to.
        """;

    public static CommandLine Read(IReadOnlyList<string> words)
    {
        if (words.Count == 0) return new CommandLine { Command = Command.Help };
        var command = Command.Download;
        var at = 0;
        switch (words[0])
        {
            case "help" or "-h" or "--help" or "/?": return new CommandLine { Command = Command.Help };
            case "version" or "--version": return new CommandLine { Command = Command.Version };
            case "update": return new CommandLine { Command = Command.Update };
            case "go-back": return new CommandLine { Command = Command.GoBack };
            case "info": command = Command.Info; at = 1; break;
        }

        var line = new CommandLine { Command = command };
        double? from = null, to = null;
        var chapters = new List<string>();
        var audio = false;
        var kind = AudioKind.Mp3;
        int? height = null;

        string Next(string option) => at + 1 < words.Count ? words[++at] : throw new FormatException($"{option} needs something after it.");

        for (; at < words.Count; at++)
        {
            var word = words[at];
            switch (word)
            {
                case "-h" or "--help": return new CommandLine { Command = Command.Help };
                case "-a" or "--audio":
                    audio = true;
                    if (at + 1 < words.Count && AudioFrom(words[at + 1]) is { } said) { kind = said; at++; }
                    break;
                case "-q" or "--quality":
                    var text = Next(word);
                    if (!int.TryParse(text.TrimEnd('p', 'P'), NumberStyles.None, CultureInfo.InvariantCulture, out var number) || number is < 100 or > 10000)
                        throw new FormatException($"\"{text}\" is not a height such as 1080.");
                    height = number;
                    break;
                case "-f" or "--folder": line = line with { Folder = Next(word) }; break;
                case "--list": line = line with { WholeList = true }; break;
                case "--items": line = line with { Items = Next(word), WholeList = true }; ItemNumbers(line.Items!); break;
                case "--from": from = Times.Read(words.ElementAtOrDefault(at + 1)) ?? throw new FormatException("--from needs a time such as 1:20."); at++; break;
                case "--to": to = Times.Read(words.ElementAtOrDefault(at + 1)) ?? throw new FormatException("--to needs a time such as 2:05."); at++; break;
                case "--chapter": chapters.Add(Next(word)); break;
                case "--subtitles": line = line with { Subtitles = Next(word).Split(',', StringSplitOptions.RemoveEmptyEntries | StringSplitOptions.TrimEntries) }; break;
                case "--speed": line = line with { SpeedLimit = Speed(Next(word)) }; break;
                case "--at-once":
                    if (!int.TryParse(Next(word), NumberStyles.None, CultureInfo.InvariantCulture, out var many) || many is < 1 or > 10) throw new FormatException("--at-once needs a number from 1 to 10.");
                    line = line with { AtOnce = many };
                    break;
                case "--sign-in":
                    var browser = Next(word).ToLowerInvariant();
                    if (!Engine.YtDlp.YtDlpSetup.Browsers.Contains(browser)) throw new FormatException("--sign-in needs one of: " + string.Join(", ", Engine.YtDlp.YtDlpSetup.Browsers));
                    line = line with { Browser = browser };
                    break;
                case "--again": line = line with { Again = true }; break;
                case "--json": line = line with { Json = true }; break;
                case "--quiet": line = line with { Quiet = true }; break;
                default:
                    if (word.StartsWith('-')) throw new FormatException($"There is no option {word}. Try --help.");
                    var found = LinkReader.Find(word);
                    if (found.Count == 0) throw new FormatException($"\"{word}\" is not a link.");
                    line.Links.AddRange(found);
                    break;
            }
        }

        if (line.Links.Count == 0) throw new FormatException("There is no link. Try --help.");
        if (chapters.Count > 0 && (from ?? to) is not null) throw new FormatException("Use either times or chapters, not both.");
        if (from is not null && to is not null && to <= from) throw new FormatException("--to has to be later than --from.");
        var part = new PartChoice { Start = from, End = to, Chapters = chapters };
        return line with { Choice = new DownloadChoice { AudioOnly = audio, Audio = kind, MaxHeight = height, Part = part.IsEmpty ? null : part } };
    }

    /// <summary>"1-3,7" as numbers.</summary>
    public static HashSet<int> ItemNumbers(string text)
    {
        var numbers = new HashSet<int>();
        foreach (var piece in text.Split(',', StringSplitOptions.RemoveEmptyEntries | StringSplitOptions.TrimEntries))
        {
            var ends = piece.Split('-');
            if (ends.Length > 2 || !int.TryParse(ends[0], NumberStyles.None, CultureInfo.InvariantCulture, out var first)
                || !int.TryParse(ends[^1], NumberStyles.None, CultureInfo.InvariantCulture, out var last) || first < 1 || last < first || last > 100000)
                throw new FormatException($"\"{text}\" is not a list of numbers such as 1-5,8.");
            for (var i = first; i <= last; i++) numbers.Add(i);
        }
        return numbers.Count > 0 ? numbers : throw new FormatException("--items needs numbers such as 1-5,8.");
    }

    private static AudioKind? AudioFrom(string word) => word.ToLowerInvariant() switch
    {
        "mp3" => AudioKind.Mp3,
        "m4a" => AudioKind.M4a,
        "original" => AudioKind.Original,
        _ => null,
    };

    private static long Speed(string text)
    {
        var factor = char.ToUpperInvariant(text.Length > 0 ? text[^1] : ' ') switch { 'K' => 1000, 'M' => 1_000_000, 'G' => 1_000_000_000, _ => 1 };
        var number = factor == 1 ? text : text[..^1];
        return double.TryParse(number, NumberStyles.AllowDecimalPoint, CultureInfo.InvariantCulture, out var value) && value * factor is >= 1000 and < 1e12
            ? (long)(value * factor) : throw new FormatException($"\"{text}\" is not a speed such as 2M or 500K.");
    }
}
