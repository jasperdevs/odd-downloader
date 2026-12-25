using OddDownloader.Engine.Media;
using OddDownloader.Engine.Queue;
using OddDownloader.Engine.Tools;
using OddDownloader.Engine.YtDlp;

namespace OddDownloader.Cli;

/// <summary>One line that changes while something happens. In a file or a pipe it stays silent.</summary>
internal sealed class Screen(bool quiet)
{
    private readonly bool _live = !quiet && !Console.IsErrorRedirected;
    private readonly Lock _lock = new();
    private int _length;

    public static string Name(Tool tool) => tool switch { Engine.Tools.Tool.YtDlp => "yt-dlp", Engine.Tools.Tool.Ffmpeg => "FFmpeg", _ => "Deno" };

    public void Tool(ToolProgress progress) => Write(progress.Unpacking
        ? $"Unpacking {Name(progress.Tool)}"
        : $"Getting {Name(progress.Tool)}  {Engine.Media.Sizes.Say(progress.Bytes)}{(progress.Total is { } total ? " of " + Engine.Media.Sizes.Say(total) : "")}");

    public void Job(string title, JobProgress progress, int number, int count)
    {
        var step = progress.Step switch
        {
            Step.Joining => "Joining",
            Step.MakingAudio => "Making the sound file",
            Step.WritingDetails => "Writing details",
            Step.Cutting => "Cutting",
            Step.Finishing => "Finishing",
            _ => progress.Share is { } share ? $"{share * 100,3:0} %" : Engine.Media.Sizes.Say(progress.Bytes),
        };
        var speed = progress.BytesPerSecond is { } bytes ? "  " + Engine.Media.Sizes.Say((long)bytes) + "/s" : "";
        var left = progress.SecondsLeft is { } seconds ? "  " + Times.Say(seconds) + " left" : "";
        Write($"{(count > 1 ? $"{number}/{count}  " : "")}{step}{speed}{left}  {title}");
    }

    public void Line(string text, bool keep = false)
    {
        if (quiet) return;
        if (keep) { Clear(); Console.Error.WriteLine(text); }
        else Write(text);
    }

    public void Clear()
    {
        lock (_lock)
        {
            if (_live && _length > 0) Console.Error.Write("\r" + new string(' ', _length) + "\r");
            _length = 0;
        }
    }

    private void Write(string text)
    {
        if (!_live) return;
        lock (_lock)
        {
            int width;
            try { width = Math.Max(20, Console.BufferWidth - 1); } catch (IOException) { width = 79; }
            if (text.Length > width) text = text[..width];
            Console.Error.Write("\r" + text.PadRight(Math.Min(_length, width)));
            _length = text.Length;
        }
    }
}
