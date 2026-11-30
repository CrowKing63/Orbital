using System.Windows;

namespace Orbital
{
    public static class Loc
    {
        public static string Get(string key)
        {
            try
            {
                if (Application.Current?.TryFindResource(key) is string value)
                    return value;
            }
            catch {  }

            return key;
        }
    }
}
