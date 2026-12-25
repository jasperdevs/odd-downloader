using System.IO;
using System.IO.Pipes;
using System.Security.Cryptography;
using System.Text;
using System.Text.Json;
using OddDownloader.Engine;
using OddDownloader.Engine.Queue;

namespace OddDownloader.Services;

/// <summary>
/// Between the command line and a window that is open. The window has the list and the settings in its memory, so it has
/// to change them itself. Only the same person on the same computer can use it.
/// </summary>
internal static class WindowLine
{
    private const int MostBytes = 32 * 1024 * 1024;

    /// <summary>The same for all programs that use the same data. On Linux and macOS a name without "Global" is only for one terminal.</summary>
    public static string Name { get; } = "OddDownloader-" + Convert.ToHexStringLower(SHA256.HashData(Encoding.UTF8.GetBytes(Environment.UserName + "|" + AppFolders.Data)))[..16];
    public static string MutexName { get; } = (OperatingSystem.IsWindows() ? "" : "Global\\") + Name;
    private static string PipeName => Name + "-ask";

    public static bool IsOpen
    {
        get
        {
            if (!Mutex.TryOpenExisting(MutexName, out var mutex)) return false;
            mutex.Dispose();
            return true;
        }
    }

    /// <summary>Asks the window. Null when none is open. Throws an IOException when it does not answer.</summary>
    public static async Task<QueueAnswer?> AskAsync(QueueRequest request, CancellationToken stop)
    {
        if (!IsOpen) return null;
        using var limit = CancellationTokenSource.CreateLinkedTokenSource(stop);
        limit.CancelAfter(TimeSpan.FromSeconds(10));
        try
        {
            using var pipe = new NamedPipeClientStream(".", PipeName, PipeDirection.InOut, PipeOptions.Asynchronous | PipeOptions.CurrentUserOnly);
            await pipe.ConnectAsync(limit.Token).ConfigureAwait(false);
            await WriteAsync(pipe, JsonSerializer.SerializeToUtf8Bytes(request, QueueControlJson.Default.QueueRequest), limit.Token).ConfigureAwait(false);
            return JsonSerializer.Deserialize(await ReadAsync(pipe, limit.Token).ConfigureAwait(false), QueueControlJson.Default.QueueAnswer)!;
        }
        catch (Exception e) when (e is JsonException or UnauthorizedAccessException or IOException || (e is OperationCanceledException && !stop.IsCancellationRequested))
        {
            throw new IOException("The window of OddDownloader is open, but does not answer. Close it, then try again.", e);
        }
    }

    /// <summary>Answers until it is stopped. <paramref name="answer"/> is called on any thread.</summary>
    public static async Task ListenAsync(Func<QueueRequest, QueueAnswer> answer, CancellationToken stop)
    {
        static NamedPipeServerStream Open() => new(PipeName, PipeDirection.InOut, NamedPipeServerStream.MaxAllowedServerInstances, PipeTransmissionMode.Byte, PipeOptions.Asynchronous | PipeOptions.CurrentUserOnly);
        NamedPipeServerStream? next = null;
        while (!stop.IsCancellationRequested)
        {
            try
            {
                using var pipe = next ?? Open();
                next = null;
                await pipe.WaitForConnectionAsync(stop).ConfigureAwait(false);
                // Before this one is over, so that a second command right after the first always finds somebody.
                next = Open();
                using var limit = CancellationTokenSource.CreateLinkedTokenSource(stop);
                limit.CancelAfter(TimeSpan.FromSeconds(10));
                var request = JsonSerializer.Deserialize(await ReadAsync(pipe, limit.Token).ConfigureAwait(false), QueueControlJson.Default.QueueRequest)!;
                await WriteAsync(pipe, JsonSerializer.SerializeToUtf8Bytes(answer(request), QueueControlJson.Default.QueueAnswer), limit.Token).ConfigureAwait(false);
                // The other side closes when it has read all of it. Closing first could cut it off.
                _ = await pipe.ReadAsync(new byte[1], limit.Token).ConfigureAwait(false);
            }
            catch (OperationCanceledException) { }
            catch (Exception e) when (e is IOException or UnauthorizedAccessException or JsonException)
            {
                Log.Write("WARN", "command line", "Something asked and was not understood.", e);
                await Task.Delay(500, CancellationToken.None).ConfigureAwait(false);
            }
        }
        next?.Dispose();
    }

    private static async Task WriteAsync(Stream to, byte[] bytes, CancellationToken stop)
    {
        await to.WriteAsync(BitConverter.GetBytes(bytes.Length), stop).ConfigureAwait(false);
        await to.WriteAsync(bytes, stop).ConfigureAwait(false);
        await to.FlushAsync(stop).ConfigureAwait(false);
    }

    private static async Task<byte[]> ReadAsync(Stream from, CancellationToken stop)
    {
        var length = new byte[4];
        await from.ReadExactlyAsync(length, stop).ConfigureAwait(false);
        var bytes = BitConverter.ToInt32(length);
        if (bytes is < 0 or > MostBytes) throw new IOException("Too long.");
        var all = new byte[bytes];
        await from.ReadExactlyAsync(all, stop).ConfigureAwait(false);
        return all;
    }
}
