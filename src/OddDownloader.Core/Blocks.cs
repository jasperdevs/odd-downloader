using OddDownloader.Engine.Media;
using OddDownloader.Engine.Queue;
using OddDownloader.Engine.YtDlp;

namespace OddDownloader.Engine;

/// <summary>The things of the queue as blocks, in the same order as in core/engine/src/data.rs.</summary>
internal static class Blocks
{
    public static Ask Maybe<T>(this Ask ask, T? value, Func<Ask, T, Ask> put) where T : struct => value is { } there ? put(ask.Yes(true), there) : ask.Yes(false);
    public static Ask Maybe<T>(this Ask ask, T? value, Func<Ask, T, Ask> put) where T : class => value is not null ? put(ask.Yes(true), value) : ask.Yes(false);
    public static Ask Maybe(this Ask ask, long? number) => number is { } there ? ask.Yes(true).Number(there) : ask.Yes(false);
    public static Ask Maybe(this Ask ask, double? number) => number is { } there ? ask.Yes(true).Decimal(there) : ask.Yes(false);
    public static Ask Maybe(this Ask ask, string? text) => text is null ? ask.Yes(false) : ask.Yes(true).Text(text);
    public static Ask Maybe(this Ask ask, DateTimeOffset? at) => at is { } there ? ask.Yes(true).Put(there) : ask.Yes(false);
    public static Ask Put(this Ask ask, DateTimeOffset at) => ask.Number(at.UtcTicks).Number((long)at.Offset.TotalMinutes);
    public static Ask Texts(this Ask ask, IReadOnlyCollection<string> texts) => ask.List(texts, static (ask, text) => ask.Text(text));

    public static T? Maybe<T>(this ref Answer answer, Read<T> read) where T : struct => answer.Yes() ? read(ref answer) : null;
    public static T? MaybeThing<T>(this ref Answer answer, Read<T> read) where T : class => answer.Yes() ? read(ref answer) : null;
    public static int Small(this ref Answer answer) => checked((int)answer.Number());
    public static int? MaybeSmall(this ref Answer answer) => answer.Yes() ? answer.Small() : null;
    public static long? MaybeNumber(this ref Answer answer) => answer.Yes() ? answer.Number() : null;
    public static double? MaybeDecimal(this ref Answer answer) => answer.Yes() ? answer.Decimal() : null;
    public static string? MaybeText(this ref Answer answer) => answer.Yes() ? answer.Text() : null;
    public static DateTimeOffset? MaybeTime(this ref Answer answer) => answer.Yes() ? answer.Time() : null;
    public static string[] Texts(this ref Answer answer) => answer.List(static (ref Answer a) => a.Text());

    public static DateTimeOffset Time(this ref Answer answer)
    {
        var (ticks, offset) = (answer.Number(), TimeSpan.FromMinutes(answer.Number()));
        return new DateTimeOffset(ticks, TimeSpan.Zero).ToOffset(offset);
    }

    public static Ask Put(this Ask ask, DownloadChoice choice) => ask
        .Yes(choice.AudioOnly).Maybe(choice.MaxHeight).Yes(choice.AnyCodec).Number((long)choice.Audio).Maybe(choice.AudioRate)
        .Number((long)choice.Video).Number((long)choice.Sponsors).Texts(choice.More).Text(choice.SoundLanguage).Yes(choice.OnlySubtitles)
        .Maybe(choice.Part, Put);

    public static Ask Put(this Ask ask, PartChoice part) => ask.Maybe(part.Start).Maybe(part.End).Texts(part.Chapters);

    public static DownloadChoice Choice(ref Answer a) => new()
    {
        AudioOnly = a.Yes(), MaxHeight = a.MaybeSmall(), AnyCodec = a.Yes(), Audio = (AudioKind)a.Number(), AudioRate = a.MaybeSmall(),
        Video = (VideoKind)a.Number(), Sponsors = (SponsorParts)a.Number(), More = a.Texts(), SoundLanguage = a.Text(), OnlySubtitles = a.Yes(),
        Part = a.MaybeThing(static (ref Answer a) => new PartChoice { Start = a.MaybeDecimal(), End = a.MaybeDecimal(), Chapters = a.Texts() }),
    };

    public static Ask Put(this Ask ask, Job job) => ask
        .Text(job.Id).Text(job.Link).Maybe(job.ListItem).Text(job.MediaId).Text(job.Site).Text(job.Title).Maybe(job.Picture).Maybe(job.Seconds)
        .Put(job.Choice).Maybe(job.Source).Maybe(job.StartAt).Yes(job.Live).Yes(job.Stopped).Maybe(job.Came).Maybe(job.Height).Text(job.Note)
        .Maybe(job.Pick).Maybe(job.ExpectedBytes).Text(job.ListTitle).Maybe(job.ListNumber).Maybe(job.ListCount).Text(job.Folder)
        .Number((long)job.State).Maybe((long?)job.Failure).Number((long)job.Remedy).Text(job.FailureDetail).Texts(job.Files)
        .Maybe((DateTimeOffset?)job.AddedAt).Maybe(job.EndedAt);

    public static Job Job(ref Answer a) => new()
    {
        Id = a.Text(), Link = a.Text(), ListItem = a.MaybeSmall(), MediaId = a.Text(), Site = a.Text(), Title = a.Text(), Picture = a.MaybeText(), Seconds = a.MaybeDecimal(),
        Choice = Choice(ref a), Source = a.MaybeText(), StartAt = a.MaybeTime(), Live = a.Yes(), Stopped = a.Yes(), Came = a.MaybeDecimal(), Height = a.MaybeSmall(), Note = a.Text(),
        Pick = a.MaybeSmall(), ExpectedBytes = a.MaybeNumber(), ListTitle = a.Text(), ListNumber = a.MaybeSmall(), ListCount = a.MaybeSmall(), Folder = a.Text(),
        State = (JobState)a.Number(), Failure = (FailureKind?)a.MaybeNumber(), Remedy = (Remedy)a.Number(), FailureDetail = a.Text(), Files = a.Texts(),
        AddedAt = a.MaybeTime() ?? default, EndedAt = a.MaybeTime(),
    };

    public static Job[] Jobs(ref Answer a) => a.List(Job);

    public static JobProgress Progress(ref Answer a) => new((Step)a.Number(), a.MaybeDecimal(), a.Number(), a.MaybeDecimal(), a.MaybeDecimal(), a.Text()) { Recorded = a.MaybeDecimal() };

    public static Failure Failure(ref Answer a) => new((FailureKind)a.Number(), (Remedy)a.Number(), a.Text());

    public static MediaInfo Info(ref Answer a) => new()
    {
        Id = a.Text(), Title = a.Text(), Link = a.Text(), Site = a.Text(), Uploader = a.Text(), Picture = a.MaybeText(), Seconds = a.MaybeDecimal(),
        Live = (LiveState)a.Number(), IsList = a.Yes(), ListTitle = a.Text(),
        Entries = a.List(static (ref Answer a) => new MediaEntry
        {
            Number = a.Small(), ListItem = a.MaybeSmall(), IsList = a.Yes(), Id = a.Text(), Title = a.Text(), Link = a.Text(), Site = a.Text(), Uploader = a.Text(),
            Picture = a.MaybeText(), Seconds = a.MaybeDecimal(), Live = (LiveState)a.Number(),
        }),
        Formats = a.List(static (ref Answer a) => new MediaFormat(a.Yes(), a.Yes())),
        Chapters = a.List(static (ref Answer a) => new Chapter(a.Text(), a.Decimal(), a.Decimal())),
        SubtitleLanguages = a.Texts(), HasAutomaticSubtitles = a.Yes(), Kept = new Kept(a.Number(), "info_forget"),
    };

    public static Offer Offer(ref Answer a) => new()
    {
        Choice = Choice(ref a), Height = a.MaybeSmall(), Name = a.MaybeSmall(), FramesPerSecond = a.MaybeSmall(), Codec = a.Text(), Bytes = a.MaybeNumber(),
        SizeIsGuess = a.Yes(), PlaysEverywhere = a.Yes(), Hdr = a.Yes(),
    };

    public static Followed Followed(ref Answer a) => new()
    {
        Id = a.Text(), Link = a.Text(), Title = a.Text(), Choice = Choice(ref a), Folder = a.Text(), LookedAt = a.MaybeTime(), Problem = (FailureKind?)a.MaybeNumber(),
    };

    public static Ask Put(this Ask ask, OpenLink link) => ask
        .Text(link.Link).Maybe(link.Choice, Put).Maybe(link.StartAt).Yes(link.WholeList).Yes(link.Together).Yes(link.Draft)
        .Maybe(link.Problem, static (ask, problem) => ask.Number((long)problem.Kind).Number((long)problem.Remedy).Text(problem.Detail));

    public static OpenLink OpenLink(ref Answer a) => new()
    {
        Link = a.Text(), Choice = a.MaybeThing(Choice), StartAt = a.MaybeTime(), WholeList = a.Yes(), Together = a.Yes(), Draft = a.Yes(), Problem = a.MaybeThing(Failure),
    };
}
