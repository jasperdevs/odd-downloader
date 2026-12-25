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
                System.IO.File.AppendAllText(File, $"{DateTime.UtcNow:u} {level} {context}: {message}{(exception is null ? "" : Environment.NewLine + exception)}{Environment.NewLine}");
            }
        }
        catch (Exception e) when (e is IOException or UnauthorizedAccessException) { }
    }
}
