using Newtonsoft.Json.Linq;

namespace Orbital;

internal static class UpdateChecker
{
    internal static bool IsNewerVersion(string candidate, string current)
    {
        if (!System.Version.TryParse(candidate, out var c)) return false;
        if (!System.Version.TryParse(current, out var cur)) return false;
        return c > cur;
    }

    internal static string? FindSetupAssetUrl(JObject release, string version)
    {
        var assets = release["assets"] as JArray;
        if (assets == null) return null;

        string target = $"Orbital-{version}-Setup.exe";
        foreach (var asset in assets)
        {
            if ((string?)asset["name"] == target)
                return (string?)asset["browser_download_url"];
        }
        return null;
    }
}
