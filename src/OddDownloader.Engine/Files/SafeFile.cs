namespace OddDownloader.Engine.Files;

public static class SafeFile
{
    /// <summary>Writes next to the file and then takes its place, so that a crash leaves the old one whole.</summary>
    public static void WriteText(string path, string text)
    {
        Directory.CreateDirectory(Path.GetDirectoryName(path)!);
        var temporary = path + "." + Guid.NewGuid().ToString("N")[..8] + ".tmp";
        try
        {
            using (var stream = new FileStream(temporary, FileMode.CreateNew, FileAccess.Write, FileShare.None))
            {
                using (var writer = new StreamWriter(stream, new System.Text.UTF8Encoding(false), leaveOpen: true)) writer.Write(text);
                stream.Flush(flushToDisk: true);
            }
            for (var turn = 1; ; turn++)
            {
                try { File.Move(temporary, path, overwrite: true); return; }
                catch (Exception e) when (turn < 5 && e is IOException or UnauthorizedAccessException && turn < 5) { Thread.Sleep(30 * turn); }
            }
        }
        finally { try { File.Delete(temporary); } catch (Exception e) when (e is IOException or UnauthorizedAccessException) { } }
    }

    /// <summary>
    /// Moves a finished file to its place without ever replacing one that is there: "Name.mp4" becomes "Name (2).mp4".
    /// To another disk it is copied under a temporary name first. Returns where it went.
    /// </summary>
    public static string MoveIntoPlace(string from, string folder, string name, string extension, CancellationToken stop = default)
    {
        Directory.CreateDirectory(folder);
        var source = from;
        string? copy = null;
        try
        {
            if (!SameDisk(from, folder))
            {
                copy = Path.Combine(folder, "." + Guid.NewGuid().ToString("N")[..12] + ".part");
                using (var input = new FileStream(from, FileMode.Open, FileAccess.Read, FileShare.Read, 1 << 20))
                using (var output = new FileStream(copy, FileMode.CreateNew, FileAccess.Write, FileShare.None, 1 << 20))
                {
                    var buffer = new byte[1 << 20];
                    for (int read; (read = input.Read(buffer)) > 0;)
                    {
                        stop.ThrowIfCancellationRequested();
                        output.Write(buffer, 0, read);
                    }
                    output.Flush(flushToDisk: true);
                }
                source = copy;
            }

            for (var number = 1; number < 10000; number++)
            {
                var path = Path.Combine(folder, (number == 1 ? name : FileNames.WithNumber(name, number)) + extension);
                if (File.Exists(path) || Directory.Exists(path)) continue;
                try
                {
                    File.Move(source, path, overwrite: false);
                    if (copy is not null) { copy = null; try { File.Delete(from); } catch (IOException) { } }
                    return path;
                }
                // Somebody else took the name in this very moment.
                catch (IOException) when (File.Exists(path)) { }
            }
            throw new IOException("No free name for " + name);
        }
        finally { if (copy is not null) try { File.Delete(copy); } catch (Exception e) when (e is IOException or UnauthorizedAccessException) { } }
    }

    private static bool SameDisk(string file, string folder)
    {
        if (OperatingSystem.IsWindows())
            return string.Equals(Path.GetPathRoot(Path.GetFullPath(file)), Path.GetPathRoot(Path.GetFullPath(folder)), StringComparison.OrdinalIgnoreCase);
        try
        {
            static string Mount(string path) => DriveInfo.GetDrives().Select(d => d.Name).Where(n => path.StartsWith(n, StringComparison.Ordinal)).OrderByDescending(n => n.Length).FirstOrDefault() ?? "/";
            return Mount(Path.GetFullPath(file)) == Mount(Path.GetFullPath(folder) + "/");
        }
        catch (Exception e) when (e is IOException or UnauthorizedAccessException) { return false; }
    }
}
