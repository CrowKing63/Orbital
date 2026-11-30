using System;
using System.Runtime.InteropServices;
using System.Threading;
using System.Windows;
using System.Windows.Automation;
using System.Windows.Automation.Text;

namespace Orbital
{
    public static class ClipboardHelper
    {
        [StructLayout(LayoutKind.Sequential)]
        struct INPUT
        {
            public uint type;
            public InputUnion U;
            public static readonly int Size = Marshal.SizeOf(typeof(INPUT));
        }

        [StructLayout(LayoutKind.Explicit)]
        struct InputUnion
        {
            [FieldOffset(0)]
            public MOUSEINPUT mi;
            [FieldOffset(0)]
            public KEYBDINPUT ki;
            [FieldOffset(0)]
            public HARDWAREINPUT hi;
        }

        [StructLayout(LayoutKind.Sequential)]
        struct KEYBDINPUT
        {
            public ushort wVk;
            public ushort wScan;
            public uint dwFlags;
            public uint time;
            public IntPtr dwExtraInfo;
        }

        [StructLayout(LayoutKind.Sequential)]
        struct MOUSEINPUT
        {
            public int dx;
            public int dy;
            public uint mouseData;
            public uint dwFlags;
            public uint time;
            public IntPtr dwExtraInfo;
        }

        [StructLayout(LayoutKind.Sequential)]
        struct HARDWAREINPUT
        {
            public uint uMsg;
            public ushort wParamL;
            public ushort wParamH;
        }

        private const int INPUT_KEYBOARD = 1;
        private const uint KEYEVENTF_KEYUP = 0x0002;
        private const ushort VK_LCONTROL = 0xA2;
        private const ushort VK_A = 0x41;
        private const ushort VK_C = 0x43;
        private const ushort VK_V = 0x56;
        private const ushort VK_DELETE = 0x2E;
        private const ushort VK_RETURN = 0x0D;
        private const ushort VK_SPACE  = 0x20;
        private const ushort VK_BACK   = 0x08;
        private const ushort VK_ESCAPE = 0x1B;
        private const ushort VK_TAB    = 0x09;
        private const uint WM_INPUT = 0x00FF;
        
        public static readonly IntPtr ORBITAL_EXTRA_INFO = (IntPtr)0x4F524254;

        [DllImport("user32.dll")]
        static extern uint SendInput(uint nInputs, INPUT[] pInputs, int cbSize);

        private static readonly object _clipboardLock = new object();

        public static string GetSelectedText()
        {
            string text = GetSelectedTextViaUIA();
            if (!string.IsNullOrEmpty(text))
                return text;

            return GetSelectedTextViaClipboard();
        }

        private static string GetSelectedTextViaUIA()
        {
            try
            {
                AutomationElement? element = AutomationElement.FocusedElement;
                if (element == null)
                    return string.Empty;

                TextPattern? textPattern = null;

                if (element.TryGetCurrentPattern(TextPattern.Pattern, out object? patternObj) &&
                    patternObj is TextPattern tp)
                {
                    textPattern = tp;
                }

                if (textPattern == null)
                {
                    AutomationElement? parent = TreeWalker.ControlViewWalker.GetParent(element);
                    if (parent != null &&
                        parent.TryGetCurrentPattern(TextPattern.Pattern, out patternObj) &&
                        patternObj is TextPattern tp2)
                    {
                        textPattern = tp2;
                        element = parent;
                    }
                }

                if (textPattern == null)
                    return string.Empty;

                TextPatternRange[] selection = textPattern.GetSelection();
                if (selection == null || selection.Length == 0)
                    return string.Empty;

                TextPatternRange range = selection[0];
                if (range.CompareEndpoints(TextPatternRangeEndpoint.Start, range, TextPatternRangeEndpoint.End) == 0)
                    return string.Empty;

                string selectedText = range.GetText(-1);
                return selectedText ?? string.Empty;
            }
            catch
            {
                return string.Empty;
            }
        }

        private static string GetSelectedTextViaClipboard()
        {
            lock (_clipboardLock)
            {
                IDataObject? backup = null;
                RetryAction(() => Application.Current.Dispatcher.Invoke(() =>
                {
                    backup = Clipboard.GetDataObject();
                    Clipboard.Clear();
                }));

                SimulateKeyStroke(VK_LCONTROL, VK_C);

                const int maxWaitMs = 200;
                const int pollIntervalMs = 10;
                int elapsed = 0;
                while (elapsed < maxWaitMs)
                {
                    Thread.Sleep(pollIntervalMs);
                    elapsed += pollIntervalMs;
                    bool hasText = RetryFunc(() => Application.Current.Dispatcher.Invoke(() => Clipboard.ContainsText()), false);
                    if (hasText) break;
                }

                string selectedText = RetryFunc(() => Application.Current.Dispatcher.Invoke(() =>
                {
                    string text = string.Empty;
                    if (Clipboard.ContainsText())
                        text = Clipboard.GetText();
                    if (backup != null)
                        Clipboard.SetDataObject(backup, true);
                    return text;
                }), string.Empty);

                return selectedText;
            }
        }

        private static bool ReplaceSelectedTextViaUIA(string newText)
        {
            try
            {
                AutomationElement? element = AutomationElement.FocusedElement;
                if (element == null)
                    return false;

                TextPattern? textPattern = null;

                if (element.TryGetCurrentPattern(TextPattern.Pattern, out object? patternObj) && patternObj is TextPattern tp)
                {
                    textPattern = tp;
                }

                if (textPattern == null)
                {
                    AutomationElement? parent = TreeWalker.ControlViewWalker.GetParent(element);
                    if (parent != null && parent.TryGetCurrentPattern(TextPattern.Pattern, out patternObj) && patternObj is TextPattern tp2)
                    {
                        textPattern = tp2;
                        element = parent;
                    }
                }

                if (textPattern == null)
                    return false;

                TextPatternRange[] selection = textPattern.GetSelection();
                if (selection == null || selection.Length == 0)
                    return false;

                TextPatternRange selectedRange = selection[0];
                if (selectedRange.CompareEndpoints(TextPatternRangeEndpoint.Start, selectedRange, TextPatternRangeEndpoint.End) == 0)
                    return false;

                dynamic dynRange = selectedRange;
                dynRange.Replace(newText, false);

                return true;
            }
            catch
            {
                return false;
            }
        }

        private static void ReplaceSelectedTextViaClipboard(string newText)
        {
            lock (_clipboardLock)
            {
                IDataObject? backup = null;
                RetryAction(() => Application.Current.Dispatcher.Invoke(() => 
                {
                    backup = Clipboard.GetDataObject();
                    Clipboard.SetText(newText);
                }));

                Thread.Sleep(50);

                SimulateKeyStroke(VK_LCONTROL, VK_V);

                Thread.Sleep(150);

                if (backup != null)
                {
                    RetryAction(() => Application.Current.Dispatcher.Invoke(() =>
                    {
                        Clipboard.SetDataObject(backup, true);
                    }));
                }
            }
        }

        public static void ReplaceSelectedText(string newText)
        {
            if (ReplaceSelectedTextViaUIA(newText))
                return;
            ReplaceSelectedTextViaClipboard(newText);
        }

        public static void DeleteSelectedText()
        {
            lock (_clipboardLock)
            {
                Thread.Sleep(50);

                INPUT[] inputs = new INPUT[2];

                inputs[0].type = INPUT_KEYBOARD;
                inputs[0].U.ki.wVk = VK_DELETE;
                inputs[0].U.ki.dwExtraInfo = ORBITAL_EXTRA_INFO;

                inputs[1].type = INPUT_KEYBOARD;
                inputs[1].U.ki.wVk = VK_DELETE;
                inputs[1].U.ki.dwFlags = KEYEVENTF_KEYUP;
                inputs[1].U.ki.dwExtraInfo = ORBITAL_EXTRA_INFO;

                SendInput((uint)inputs.Length, inputs, INPUT.Size);
            }
        }

        public static bool SimulateKey(string keyName)
        {
            ushort vk = keyName.Trim().ToLowerInvariant() switch
            {
                "delete"    => VK_DELETE,
                "backspace" => VK_BACK,
                "enter"     => VK_RETURN,
                "return"    => VK_RETURN,
                "space"     => VK_SPACE,
                "escape"    => VK_ESCAPE,
                "esc"       => VK_ESCAPE,
                "tab"       => VK_TAB,
                _           => 0
            };
            if (vk == 0) return false;

            lock (_clipboardLock)
            {
                Thread.Sleep(50);
                INPUT[] inputs = new INPUT[2];
                inputs[0].type = INPUT_KEYBOARD;
                inputs[0].U.ki.wVk = vk;
                inputs[0].U.ki.dwExtraInfo = ORBITAL_EXTRA_INFO;

                inputs[1].type = INPUT_KEYBOARD;
                inputs[1].U.ki.wVk = vk;
                inputs[1].U.ki.dwFlags = KEYEVENTF_KEYUP;
                inputs[1].U.ki.dwExtraInfo = ORBITAL_EXTRA_INFO;

                SendInput((uint)inputs.Length, inputs, INPUT.Size);
            }
            return true;
        }

        public static void SimulatePaste()
        {
            lock (_clipboardLock)
            {
                Thread.Sleep(50);
                SimulateKeyStroke(VK_LCONTROL, VK_V);
            }
        }

        public static void SimulateSelectAll()
        {
            lock (_clipboardLock)
            {
                Thread.Sleep(50);
                SimulateKeyStroke(VK_LCONTROL, VK_A);
            }
        }

        public static void CopyToClipboard(string text)
        {
            lock (_clipboardLock)
            {
                RetryAction(() => Application.Current.Dispatcher.Invoke(() => Clipboard.SetText(text)));
            }
        }

        private static void RetryAction(Action action, int maxRetries = 10)
        {
            for (int i = 0; i <= maxRetries; i++)
            {
                try { action(); return; }
                catch (Exception ex) when (i < maxRetries && IsClipboardException(ex))
                {
                    int delay = Math.Min(10 * (1 << i), 500);
                    Thread.Sleep(delay);
                }
            }
        }

        private static T RetryFunc<T>(Func<T> func, T fallback, int maxRetries = 10)
        {
            for (int i = 0; i <= maxRetries; i++)
            {
                try { return func(); }
                catch (Exception ex) when (i < maxRetries && IsClipboardException(ex))
                {
                    int delay = Math.Min(10 * (1 << i), 500);
                    Thread.Sleep(delay);
                }
            }
            return fallback;
        }

        private static bool IsClipboardException(Exception ex)
        {
            if (ex is ExternalException) return true;
            if (ex.InnerException is ExternalException) return true;
            return false;
        }

        private static void SimulateKeyStroke(ushort modifier, ushort key)
        {
            INPUT[] inputs = new INPUT[4];

            inputs[0].type = INPUT_KEYBOARD;
            inputs[0].U.ki.wVk = modifier;
            inputs[0].U.ki.dwExtraInfo = ORBITAL_EXTRA_INFO;

            inputs[1].type = INPUT_KEYBOARD;
            inputs[1].U.ki.wVk = key;
            inputs[1].U.ki.dwExtraInfo = ORBITAL_EXTRA_INFO;

            inputs[2].type = INPUT_KEYBOARD;
            inputs[2].U.ki.wVk = key;
            inputs[2].U.ki.dwFlags = KEYEVENTF_KEYUP;
            inputs[2].U.ki.dwExtraInfo = ORBITAL_EXTRA_INFO;

            inputs[3].type = INPUT_KEYBOARD;
            inputs[3].U.ki.wVk = modifier;
            inputs[3].U.ki.dwFlags = KEYEVENTF_KEYUP;
            inputs[3].U.ki.dwExtraInfo = ORBITAL_EXTRA_INFO;

            SendInput((uint)inputs.Length, inputs, INPUT.Size);
        }
    }
}
