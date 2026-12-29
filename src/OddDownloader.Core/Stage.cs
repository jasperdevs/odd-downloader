using System.Collections.Concurrent;
using System.ComponentModel;
using OddDownloader.Engine.Tools;
using OddDownloader.Engine.YtDlp;

namespace OddDownloader.Engine;

/// <summary>Lets a test play the web and the programs: the engine asks here instead of the real ones. See core/engine/src/stage.rs.</summary>
internal sealed class Stage(Kept host, IWeb? web, IProgramRunner? runner)
{
    private readonly ConcurrentDictionary<long, CancellationTokenSource> _running = new();

    public void Open() => _ = Rust.RunAsync("stage", new Ask().Kept(host), Hear);

    private void Hear(ref Answer ask)
    {
        var (number, kind) = (ask.Number(), ask.Number());
        if (kind == 0)
        {
            if (_running.TryGetValue(number, out var stopped)) Task.Run(stopped.Cancel);
            return;
        }
        var stop = _running[number] = new CancellationTokenSource();
        Func<Task> play;
        if (kind == 4)
        {
            var (program, arguments, keepOutput) = (ask.Path(), ask.Texts(), ask.Yes());
            play = async () =>
            {
                var result = await runner!.RunAsync(program, arguments, line => Say(number, 0, to => to.Text(line)), stop.Token, keepOutput).ConfigureAwait(false);
                Done(number, result.ExitCode, result.Output, result.Errors);
            };
        }
        else
        {
            var (address, path) = (ask.Text(), kind == 3 ? ask.Path() : "");
            play = async () =>
            {
                if (kind == 1) Done(number, 0, [await web!.RedirectAsync(address, stop.Token).ConfigureAwait(false)], []);
                else if (kind == 2) Done(number, 0, [], [], await web!.BytesAsync(address, stop.Token).ConfigureAwait(false));
                else
                {
                    await web!.SaveAsync(address, path, (bytes, total) => Say(number, 1, to => to.Number(bytes).Maybe(total)), stop.Token).ConfigureAwait(false);
                    Done(number, 0, [], []);
                }
            };
        }
        _ = Task.Run(async () =>
        {
            try { await play().ConfigureAwait(false); }
            catch (Exception e)
            {
                Say(number, 3, to => to.Number(e switch { OperationCanceledException => 0, HttpRequestException => 1, ToolException => 2, Win32Exception => 3, _ => 4 }).Text(e.Message));
            }
            finally { _running.TryRemove(number, out _); }
        });
    }

    private void Done(long number, int code, IReadOnlyList<string> lines, IReadOnlyList<string> errors, byte[]? bytes = null) =>
        Say(number, 2, to => to.Number(code).Texts(lines).Texts(errors).Bytes(bytes));

    private void Say(long number, int word, Func<Ask, Ask> write) => Rust.Run("stage_answer", write(new Ask().Kept(host).Number(number).Number(word)));
}
