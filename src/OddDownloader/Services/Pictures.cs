using System.IO;
using System.Net.Http;
using System.Security.Cryptography;
using System.Text;
using System.Windows.Media.Imaging;

namespace OddDownloader.Services;

/// <summary>The small pictures of videos. Kept in a folder of the app, because their addresses do not last.</summary>
public sealed class Pictures(string folder)
{
    private const int MostBytes = 6 * 1024 * 1024, MostFiles = 400;
    private readonly HttpClient _http = MakeClient();
    private readonly SemaphoreSlim _few = new(4, 4);

    private static HttpClient MakeClient()
    {
        var client = new HttpClient(new SocketsHttpHandler { AllowAutoRedirect = true, MaxAutomaticRedirections = 4, UseCookies = false, PooledConnectionIdleTimeout = TimeSpan.FromSeconds(20) }) { Timeout = TimeSpan.FromSeconds(20) };
        client.DefaultRequestHeaders.UserAgent.ParseAdd("Mozilla/5.0");
        return client;
    }

    /// <summary>The picture in about this width, or null when there is none that can be shown.</summary>
    public async Task<BitmapSource?> GetAsync(string? address, int width)
    {
        if (address is null || !Uri.TryCreate(AsJpeg(address), UriKind.Absolute, out var uri) || uri.Scheme is not ("https" or "http"))
            return null;
        var file = Path.Combine(folder, Convert.ToHexStringLower(SHA256.HashData(Encoding.UTF8.GetBytes(uri.AbsoluteUri)))[..32]);
        await _few.WaitAsync().ConfigureAwait(false);
        try
        {
            byte[] bytes;
            if (File.Exists(file))
                bytes = await File.ReadAllBytesAsync(file).ConfigureAwait(false);
            else
            {
                bytes = await LoadAsync(uri).ConfigureAwait(false);
                Directory.CreateDirectory(folder);
                await File.WriteAllBytesAsync(file, bytes).ConfigureAwait(false);
            }

            return Decode(bytes, width);
        }
        catch (Exception e) when (e is not OutOfMemoryException)
        {
            // Of any kind: the decoders of the systems throw many. A video without a picture is fine.
            Log.Write("INFO", "picture", e.GetType().Name, null);
            return null;
        }
        finally { _few.Release(); }
    }

    private async Task<byte[]> LoadAsync(Uri uri)
    {
        using var response = await _http.GetAsync(uri, HttpCompletionOption.ResponseHeadersRead).ConfigureAwait(false);
        response.EnsureSuccessStatusCode();
        await using var from = await response.Content.ReadAsStreamAsync().ConfigureAwait(false);
        using var to = new MemoryStream();
        var part = new byte[32 * 1024];
        for (int read; (read = await from.ReadAsync(part).ConfigureAwait(false)) > 0;)
        {
            if (to.Length + read > MostBytes)
                throw new InvalidDataException("The picture is too large.");
            to.Write(part, 0, read);
        }

        return to.ToArray();
    }

    private static BitmapImage Decode(byte[] bytes, int width)
    {
        var picture = new BitmapImage();
        picture.BeginInit();
        picture.CacheOption = BitmapCacheOption.OnLoad;
        picture.DecodePixelWidth = width;
        picture.StreamSource = new MemoryStream(bytes);
        picture.EndInit();
        picture.Freeze();
        return picture;
    }

    /// <summary>YouTube names the WebP first. The same picture is there as a JPEG, which every Windows can show.</summary>
    internal static string AsJpeg(string address) =>
        address.Contains(".ytimg.com/vi_webp/", StringComparison.Ordinal) ? address.Replace("/vi_webp/", "/vi/", StringComparison.Ordinal).Replace(".webp", ".jpg", StringComparison.Ordinal) : address;

    /// <summary>Removes the oldest ones.</summary>
    public void CleanUp()
    {
        try
        {
            if (!Directory.Exists(folder))
                return;
            foreach (var old in new DirectoryInfo(folder).GetFiles().OrderByDescending(f => f.LastWriteTimeUtc).Skip(MostFiles))
                old.Delete();
        }
        catch (Exception e) when (e is IOException or UnauthorizedAccessException) { }
    }
}
