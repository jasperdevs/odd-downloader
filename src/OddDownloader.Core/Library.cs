using System.Runtime.CompilerServices;
using System.Runtime.InteropServices;

namespace OddDownloader.Engine;

internal static class Library
{
    /// <summary>
    /// Takes the engine beside the app by its whole path. .NET would look for what the engine needs of Windows itself,
    /// such as userenv.dll, only beside the app too, and not find it there.
    /// </summary>
#pragma warning disable CA2255 // Nobody else uses this library, and it has to come before the first question.
    [ModuleInitializer]
#pragma warning restore CA2255
    internal static void Find() => NativeLibrary.SetDllImportResolver(typeof(Rust).Assembly, static (name, _, _) =>
    {
        var file = OperatingSystem.IsWindows() ? name + ".dll" : OperatingSystem.IsMacOS() ? $"lib{name}.dylib" : $"lib{name}.so";
        return NativeLibrary.TryLoad(Path.Combine(AppContext.BaseDirectory, file), out var library) ? library : 0;
    });
}
