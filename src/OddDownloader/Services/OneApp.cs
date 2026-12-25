using System.IO;
using System.IO.Pipes;
using System.Text;
using OddDownloader.Engine.Queue;

namespace OddDownloader.Services;

/// <summary>Only one OddDownloader runs at a time. A second one hands its links over and ends.</summary>
internal sealed class OneApp : IDisposable
{
    private const int MostText = 256 * 1024;
    private static string Name => WindowLine.Name;

    private readonly Mutex _mutex;
    private readonly CancellationTokenSource _stop = new();

    private OneApp(Mutex mutex) => _mutex = mutex;

    /// <summary>Null when another one runs, which then has the links.</summary>
    public static OneApp? Start(string[] args)
    {
        var mutex = new Mutex(false, WindowLine.MutexName, out bool isFirst);
        if (isFirst)
            return new OneApp(mutex);
        mutex.Dispose();
        try
        {
            using var pipe = new NamedPipeClientStream(".", Name, PipeDirection.Out, PipeOptions.CurrentUserOnly);
            pipe.Connect(3000);
            AppSystem.LetOthersComeToFront();
            var text = Encoding.UTF8.GetBytes(string.Join('\n', args));
            pipe.Write(text, 0, Math.Min(text.Length, MostText));
        }
        catch (Exception e) when (e is IOException or TimeoutException or UnauthorizedAccessException)
        {
            Log.Write("WARN", "start", "The OddDownloader that is running did not answer.", e);
        }

        return null;
    }

    /// <summary>Answers the command line, on any thread.</summary>
    public void Answer(Func<QueueRequest, QueueAnswer> answer) => _ = Task.Run(() => WindowLine.ListenAsync(answer, _stop.Token));

    /// <summary>Calls back on any thread with what a second one was started with.</summary>
    public void Listen(Action<string> called) => _ = Task.Run(async () =>
    {
        while (!_stop.IsCancellationRequested)
        {
            try
            {
                using var pipe = new NamedPipeServerStream(Name, PipeDirection.In, 1, PipeTransmissionMode.Byte, PipeOptions.Asynchronous | PipeOptions.CurrentUserOnly);
                await pipe.WaitForConnectionAsync(_stop.Token).ConfigureAwait(false);
                using var limit = CancellationTokenSource.CreateLinkedTokenSource(_stop.Token);
                limit.CancelAfter(5000);
                using var all = new MemoryStream();
                var part = new byte[8192];
                for (int read; all.Length < MostText && (read = await pipe.ReadAsync(part, limit.Token).ConfigureAwait(false)) > 0;)
                    all.Write(part, 0, read);
                called(Encoding.UTF8.GetString(all.ToArray()));
            }
            catch (OperationCanceledException) { }
            catch (Exception e) when (e is IOException or UnauthorizedAccessException)
            {
                Log.Write("WARN", "start", "Could not listen for a second start.", e);
                await Task.Delay(2000).ConfigureAwait(false);
            }
        }
    });

    public void Dispose()
    {
        _stop.Cancel();
        _mutex.Dispose();
    }
}
