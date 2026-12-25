using System.Globalization;
using OddDownloader.Engine.Links;
using OddDownloader.Engine.Media;

namespace OddDownloader.Cli;

internal enum Command { Help, Version, Download, Info, Update, GoBack, Forget, Open }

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

    /// <summary>No cover, details or chapters in the file.</summary>
    public bool Plain { get; init; }

    /// <summary>The name of the file, for a single video.</summary>
    public string? Name { get; init; }

    /// <summary>A file with links, or "-" for what comes through a pipe.</summary>
    public string? LinksFrom { get; init; }
    public long? SpeedLimit { get; init; }
    public int? AtOnce { get; init; }
    public string? Browser { get; init; }
    public IReadOnlyList<string> Subtitles { get; init; } = [];

    public const string Help = """
        Usage: odd-downloader <link> [more links] [options]

          -a, --audio [mp3|m4a|original]  Only the sound. MP3 if you do not say.
          -q, --quality <size>            At most this size, such as 1080 or 720. Or "best", which may need a newer player.
          -f, --folder <folder>           Where the files go. The folder of the app if you do not say.
              --name <name>               What to call the file, for a single video.
              --links <file>              Take the links from a file, or from a pipe with "-".
              --list                      The whole list, for a link to a video in a list.
              --items <numbers>           Only these of a list, such as 1-5,8.
              --from <time> --to <time>   Only this part, such as --from 1:20 --to 2:05.
              --chapter <title>           Only this chapter. Can be used several times.
              --subtitles <languages>     Put subtitles into the file, such as en,de.
              --speed <limit>             At most this fast for each download, such as 2M or 500K.
              --at-once <number>          How many downloads run at the same time. 2 if you do not say.
              --sign-in <browser>         Let yt-dlp read your sign-ins from this browser.
              --plain                     No cover, details, or chapters in the file.
              --again                     Download it even if the file is already there.
              --quiet                     Only write where the finished files are.
              --json                      Write a line of JSON for each finished or missing video.

          odd-downloader info <link> [--json]   Say what there is, and download nothing.
          odd-downloader open [link]            Open the window, with this link in it.
          odd-downloader update                 Get the newest yt-dlp, FFmpeg, and Deno.
          odd-downloader go-back                Go back to the yt-dlp before this one.
          odd-downloader forget                 Forget what was downloaded before. The files stay.
          odd-downloader version                Say which versions these are.

        It ends with 0 when everything is there, 1 when something is missing, 2 when the command
        makes no sense, and 130 when it was stopped.

        Download only what you have the right to.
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
            case "forget": return new CommandLine { Command = Command.Forget };
            case "open": return new CommandLine { Command = Command.Open, Links = [.. words.Skip(1).SelectMany(w => LinkReader.Find(w) is { Count: > 0 } some ? some : throw new FormatException($"\"{w}\" is not a link."))] };
            case "info": command = Command.Info; at = 1; break;
        }

        var line = new CommandLine { Command = command };
        double? from = null, to = null;
        var chapters = new List<string>();
        var audio = false;
        var kind = AudioKind.Mp3;
        int? height = null;
        var best = false;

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
                    (height, best) = (null, text.Equals("best", StringComparison.OrdinalIgnoreCase));
                    if (best) break;
                    if (!int.TryParse(text.TrimEnd('p', 'P'), NumberStyles.None, CultureInfo.InvariantCulture, out var number) || number is < 100 or > 10000)
                        throw new FormatException($"\"{text}\" is not a size such as 1080, or \"best\".");
                    height = number;
                    break;
                case "-f" or "--folder":
                    var folder = Next(word);
                    if (string.IsNullOrWhiteSpace(folder)) throw new FormatException("--folder needs the name of a folder.");
                    line = line with { Folder = folder };
                    break;
                case "--name":
                    var name = Next(word);
                    if (string.IsNullOrWhiteSpace(name)) throw new FormatException("--name needs a name.");
                    line = line with { Name = name };
                    break;
                case "--links": line = line with { LinksFrom = Next(word) }; break;
                case "-": line = line with { LinksFrom = "-" }; break;
                case "--plain": line = line with { Plain = true }; break;
                case "--list": line = line with { WholeList = true }; break;
                case "--items": line = line with { Items = Next(word), WholeList = true }; ItemNumbers.Read(line.Items!); break;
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

        if (line.Links.Count == 0 && line.LinksFrom is null) throw new FormatException("There is no link. Try --help.");
        if (chapters.Count > 0 && (from ?? to) is not null) throw new FormatException("Use either times or chapters, not both.");
        if (from is not null && to is not null && to <= from) throw new FormatException("--to has to be later than --from.");
        var part = new PartChoice { Start = from, End = to, Chapters = chapters };
        return line with { Choice = new DownloadChoice { AudioOnly = audio, Audio = kind, MaxHeight = height, AnyCodec = best, Part = part.IsEmpty ? null : part } };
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
