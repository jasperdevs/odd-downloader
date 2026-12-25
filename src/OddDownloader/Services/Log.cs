using System.IO;
using OddDownloader.Engine;

namespace OddDownloader.Services;

/// <summary>A small text file for finding out what went wrong. No links and no titles are written to it.</summary>
internal static class Log
{
    private const long MostBytes = 512 * 1024;
    private static readonly Lock Gate = new();

    public static string File { get; } = Path.Combine(AppFolders.Data, "log.txt");

    public static void Write(string level, string context, string message, Exception? exception)
    {
        try
        {
            lock (Gate)
            {
                Directory.CreateDirectory(Path.GetDirectoryName(File)!);
                if (new FileInfo(File) is { Exists: true, Length: > MostBytes })
                    System.IO.File.Move(File, File + ".old", overwrite: true);
                System.IO.File.AppendAllText(File, $"{DateTime.UtcNow:u} {level} {context}: {message}{Describe(exception)}{Environment.NewLine}");
            }
        }
        catch (Exception e) when (e is IOException or UnauthorizedAccessException) { }
    }

    /// <summary>What kind of problem and where in the program. Not its message, which can hold a path with a title and a name.</summary>
    internal static string Describe(Exception? exception)
    {
        var text = new System.Text.StringBuilder();
        for (; exception is not null; exception = exception.InnerException)
            text.Append(Environment.NewLine).Append(exception.GetType().FullName).Append($" 0x{exception.HResult:X8}").Append(Environment.NewLine).Append(exception.StackTrace);
        return text.ToString();
    }
}
