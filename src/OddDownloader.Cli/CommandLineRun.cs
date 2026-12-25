using System.IO;
using OddDownloader.Engine;
using OddDownloader.Engine.Queue;

namespace OddDownloader.Cli;

/// <summary>
/// The folder of one running command line, which no other one touches while it runs. The first gets "1", one that is
/// started next to it "2". What was half done when one was ended by force goes when its folder is used again.
/// </summary>
internal sealed class CommandLineRun : IDisposable
{
    private readonly FileStream _lock;

    private CommandLineRun(string folder, FileStream @lock) => (Folder, _lock) = (folder, @lock);

    public string Folder { get; }

    private static string Root => Path.Combine(AppFolders.Data, "command-line");

    public static IReadOnlyList<string> All => Directory.Exists(Root) ? Directory.GetDirectories(Root) : [];

    public static CommandLineRun Start(string? root = null)
    {
        for (var number = 1; ; number++)
        {
            var folder = Path.Combine(root ?? Root, number.ToString(System.Globalization.CultureInfo.InvariantCulture));
            Directory.CreateDirectory(folder);
            // The system lets go of it when the program ends, however it ends.
            try { return new CommandLineRun(folder, new FileStream(Path.Combine(folder, "running"), FileMode.OpenOrCreate, FileAccess.ReadWrite, FileShare.None)); }
            catch (IOException) when (number < 100) { }
        }
    }

    public static void Forget(string folder) => DownloadQueue.ForgetDone(folder);

    public void Dispose() => _lock.Dispose();
}
