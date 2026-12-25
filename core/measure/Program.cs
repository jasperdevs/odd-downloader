// Reads the same answers with the old reader in C# and the new one in Rust. See measure.csproj for how to run it.
using System.Diagnostics;
using System.Text.Json.Nodes;
using OddDownloader.Engine.Media;
using OddDownloader.Tests;

var small = File.ReadAllText(Path.Combine(AppContext.BaseDirectory, "youtube.json"));
// A video of today has a lot more formats than the recorded one, which was made short.
var node = JsonNode.Parse(small)!;
var formats = node["formats"]!.AsArray();
foreach (var format in formats.Select(f => f!.ToJsonString()).ToArray())
    for (var i = 0; i < 55; i++) formats.Add(JsonNode.Parse(format));
var video = node.ToJsonString();
var entry = """{"_type":"url","ie_key":"Youtube","id":"abcdefghijk","url":"https://www.youtube.com/watch?v=abcdefghijk","title":"A film with a name of the usual length \u00fc","description":null,"duration":212.0,"channel":"Somebody","uploader":"Somebody","thumbnails":[{"url":"https://i.example/1.jpg?a=1","height":94,"width":168},{"url":"https://i.example/2.jpg?a=1","height":188,"width":336}],"live_status":null,"view_count":12345}""";
var list = """{"_type":"playlist","id":"x","title":"All","entries":[""" + string.Join(", ", Enumerable.Repeat(entry, 5000)) + "]}";

Func<string, MediaInfo> read = args is ["old"] ? OldReader.Parse : MediaInfo.Parse;
foreach (var (name, json) in new[] { ("video", video), ("list of 5,000", list) })
{
    var first = Stopwatch.StartNew();
    read(json);
    first.Stop();
    var all = Enumerable.Range(0, 201).Select(_ => { var watch = Stopwatch.StartNew(); read(json); return watch.Elapsed.TotalMilliseconds; }).Order().ToArray();
    Console.WriteLine($"{(args is ["old"] ? "C#" : "Rust"),-5}{name,-14}{json.Length / 1000,6} KB   first {first.Elapsed.TotalMilliseconds,6:0.0} ms   then {all[100],6:0.00} ms   best {all[0],6:0.00} ms");
}
