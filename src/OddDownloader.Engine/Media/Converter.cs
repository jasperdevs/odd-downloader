using System.Globalization;
using System.Text.Json;
using OddDownloader.Engine.YtDlp;

namespace OddDownloader.Engine.Media;

/// <summary>What ffprobe says is in a file.</summary>
public sealed record FileParts
{
    public string Video { get; init; } = "";
    public string Audio { get; init; } = "";
    public int? Size { get; init; }
    public double? Seconds { get; init; }

    /// <summary>The place of the cover among the pictures, or null.</summary>
    public int? Cover { get; init; }

    /// <summary>The place of the film among the pictures: a cover can come first.</summary>
    public int Film { get; init; }

    /// <summary>The places of subtitles that are text. Those that are pictures fit into few files.</summary>
    public IReadOnlyList<int> Subtitles { get; init; } = [];

    public static FileParts Parse(string json)
    {
        using var document = JsonDocument.Parse(json);
        var parts = new FileParts();
        var (pictures, subtitles, texts) = (0, 0, new List<int>());
        if (document.RootElement.TryGetProperty("streams", out var streams))
            foreach (var stream in streams.EnumerateArray())
            {
                string codec = MediaInfo.Text(stream, "codec_name"), type = MediaInfo.Text(stream, "codec_type");
                switch (type)
                {
                    case "video":
                        var isCover = stream.TryGetProperty("disposition", out var how) && MediaInfo.Number(how, "attached_pic") == 1;
                        if (isCover) parts = parts with { Cover = parts.Cover ?? pictures };
                        else if (parts.Video.Length == 0)
                            parts = parts with
                            {
                                Video = codec, Film = pictures,
                                Size = MediaInfo.Number(stream, "width") is > 0 and var width && MediaInfo.Number(stream, "height") is > 0 and var height ? ChoiceMaker.NameOf((int)width, (int)height) : null,
                            };
                        pictures++;
                        break;
                    case "audio" when parts.Audio.Length == 0:
                        parts = parts with { Audio = codec };
                        break;
                    case "subtitle":
                        if (codec is "subrip" or "ass" or "ssa" or "mov_text" or "webvtt" or "text") texts.Add(subtitles);
                        subtitles++;
                        break;
                }
            }
        double? seconds = document.RootElement.TryGetProperty("format", out var format)
            && double.TryParse(MediaInfo.Text(format, "duration"), NumberStyles.Float, CultureInfo.InvariantCulture, out var length) && length > 0 ? length : null;
        return parts with { Seconds = seconds, Subtitles = texts };
    }
}

/// <summary>
/// Gives a file that is here another form, with FFmpeg. What fits into the new form is taken as it is, which takes a
/// moment and loses nothing. Only the rest is made anew.
/// </summary>
public static class Converter
{
    public const string ProgressMark = "out_time_us=";

    /// <summary>A file that only says it is a video must not send FFmpeg to the web.</summary>
    private static readonly string[] OnlyFiles = ["-protocol_whitelist", "file,pipe,crypto,data"];

    public static List<string> Probe(string file) =>
        ["-v", "error", .. OnlyFiles, "-show_entries", "stream=codec_type,codec_name,width,height:stream_disposition=attached_pic:format=duration", "-of", "json", "-i", file];

    /// <summary>The FFmpeg for Windows on ARM can't make VP9. AV1 fits into WebM as well.</summary>
    internal static bool HasVp9 { get; set; } = !(OperatingSystem.IsWindows() && System.Runtime.InteropServices.RuntimeInformation.OSArchitecture == System.Runtime.InteropServices.Architecture.Arm64);

    /// <param name="everywhere">The new file has to play on old devices too. Else it only has to be of the right kind.</param>
    public static List<string> Arguments(string from, string to, FileParts parts, DownloadChoice choice, bool everywhere)
    {
        List<string> args = ["-hide_banner", "-nostdin", "-y", "-v", "error", "-nostats", "-progress", "pipe:1", .. OnlyFiles, "-i", from, "-map_metadata", "0", "-map_chapters", "0"];
        if (choice.AudioOnly)
        {
            var kind = choice.Audio;
            args.AddRange(["-map", "0:a:0"]);
            args.AddRange(kind switch
            {
                AudioKind.Mp3 => parts.Audio == "mp3" ? ["-c:a", "copy"] : choice.AudioRate is { } rate ? ["-c:a", "libmp3lame", "-b:a", Rate(rate)] : ["-c:a", "libmp3lame", "-q:a", "0"],
                AudioKind.M4a => parts.Audio is "aac" or "alac" ? ["-c:a", "copy"] : ["-c:a", "aac", "-b:a", Rate(choice.AudioRate ?? 192)],
                AudioKind.Opus => parts.Audio == "opus" ? ["-c:a", "copy"] : ["-c:a", "libopus", "-b:a", Rate(choice.AudioRate ?? 160)],
                AudioKind.Flac => ["-c:a", "flac"],
                AudioKind.Wav => ["-c:a", "pcm_s16le"],
                _ => ["-c:a", "copy"],
            });
            if (parts.Cover is { } cover && kind is AudioKind.Mp3 or AudioKind.M4a or AudioKind.Flac)
                args.AddRange(["-map", Place("0:v:", cover), "-c:v", "copy", "-disposition:v:0", "attached_pic"]);
            if (kind == AudioKind.Mp3) args.AddRange(["-id3v2_version", "3"]);
        }
        else
        {
            args.AddRange(["-map", Place("0:v:", parts.Film), "-map", "0:a:0?"]);
            args.AddRange(choice.Video switch
            {
                VideoKind.Mkv => ["-c:v:0", "copy"],
                VideoKind.WebM => parts.Video is "vp8" or "vp9" or "av1" ? ["-c:v:0", "copy"] : !HasVp9 ? ["-c:v:0", "libsvtav1", "-crf", "32", "-preset", "8", "-pix_fmt", "yuv420p"] : ["-c:v:0", "libvpx-vp9", "-crf", "31", "-b:v", "0", "-row-mt", "1", "-deadline", "good", "-cpu-used", "4", "-pix_fmt", "yuv420p"],
                _ => parts.Video == "h264" || !everywhere && parts.Video is "hevc" or "av1" or "vp9"
                    ? ["-c:v:0", "copy"] : ["-c:v:0", "libx264", "-crf", "20", "-preset", "fast", "-pix_fmt", "yuv420p", "-vf", "pad=ceil(iw/2)*2:ceil(ih/2)*2"],
            });
            args.AddRange(choice.Video switch
            {
                VideoKind.Mkv => ["-c:a", "copy"],
                VideoKind.WebM => parts.Audio is "opus" or "vorbis" or "" ? ["-c:a", "copy"] : ["-c:a", "libopus", "-b:a", "160k"],
                _ => parts.Audio is "aac" or "mp3" or "" || !everywhere && parts.Audio is "opus" or "ac3" or "eac3" or "alac" or "flac" ? ["-c:a", "copy"] : ["-c:a", "aac", "-b:a", "192k"],
            });
            foreach (var subtitle in parts.Subtitles) args.AddRange(["-map", Place("0:s:", subtitle)]);
            if (parts.Subtitles.Count > 0) args.AddRange(["-c:s", choice.Video switch { VideoKind.Mkv => "srt", VideoKind.WebM => "webvtt", _ => "mov_text" }]);
            if (choice.Video == VideoKind.Mp4)
            {
                if (parts.Cover is { } cover) args.AddRange(["-map", Place("0:v:", cover), "-c:v:1", "copy", "-disposition:v:1", "attached_pic"]);
                args.AddRange(["-movflags", "+faststart"]);
            }
        }
        args.Add(to);
        return args;
    }

    /// <summary>True when the film itself has to be made anew, which takes long.</summary>
    public static bool IsSlow(IReadOnlyList<string> arguments) => arguments.Contains("libx264") || arguments.Contains("libvpx-vp9") || arguments.Contains("libsvtav1");

    /// <summary>How many seconds of the film are done, from one line that FFmpeg writes, or null.</summary>
    public static double? Done(string line) => line.StartsWith(ProgressMark, StringComparison.Ordinal)
        && long.TryParse(line.AsSpan(ProgressMark.Length), NumberStyles.AllowLeadingSign, CultureInfo.InvariantCulture, out var microseconds) && microseconds >= 0 ? microseconds / 1e6 : null;

    /// <summary>What is in a file. Throws an IOException when it is not a video or a sound.</summary>
    public static async Task<FileParts> LookAsync(IProgramRunner runner, string ffmpeg, string file, CancellationToken stop)
    {
        var probe = Path.Combine(Path.GetDirectoryName(ffmpeg) ?? "", OperatingSystem.IsWindows() ? "ffprobe.exe" : "ffprobe");
        var known = await runner.RunAsync(probe, Probe(file), null, stop).ConfigureAwait(false);
        if (known.ExitCode != 0) throw new IOException(known.Errors.LastOrDefault() ?? "This is not a video or a sound.");
        try { return FileParts.Parse(string.Join('\n', known.Output)); }
        catch (JsonException e) { throw new IOException("This is not a video or a sound.", e); }
    }

    /// <summary>Makes the new file, and throws an IOException with what FFmpeg said when that did not work.</summary>
    /// <param name="ffmpeg">The program. ffprobe is beside it.</param>
    /// <param name="report">How much is done, from 0 to 1, or null when nobody knows.</param>
    public static async Task<FileParts> RunAsync(IProgramRunner runner, string ffmpeg, string from, string to, DownloadChoice choice, bool everywhere, Action<double?>? report, CancellationToken stop)
    {
        var parts = await LookAsync(runner, ffmpeg, from, stop).ConfigureAwait(false);
        if (choice.AudioOnly ? parts.Audio.Length == 0 : parts.Video.Length == 0) throw new IOException(choice.AudioOnly ? "There is no sound in this file." : "There is no picture in this file.");

        report?.Invoke(null);
        var made = await runner.RunAsync(ffmpeg, Arguments(from, to, parts, choice, everywhere),
            line => { if (Done(line) is { } done && parts.Seconds is { } all) report?.Invoke(Math.Clamp(done / all, 0, 0.99)); }, stop, keepOutput: false).ConfigureAwait(false);
        return made.ExitCode == 0 && File.Exists(to) ? parts : throw new IOException(made.Errors.LastOrDefault(line => line.Trim().Length > 0) ?? "FFmpeg ended without a file.");
    }

    private static string Rate(int kilobits) => kilobits.ToString(CultureInfo.InvariantCulture) + "k";
    private static string Place(string kind, int number) => kind + number.ToString(CultureInfo.InvariantCulture);
}
