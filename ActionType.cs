namespace Orbital
{
    public enum ActionType
    {
        Replace,
        
        Copy,
        
        Popup,
        
        Browser,
        
        DirectCopy,
        
        Cut,
        
        Paste,

        SimulateKey,

        SelectAll
    }

    public static class ActionTypeExtensions
    {
        public static bool TryFromString(string? value, out ActionType actionType)
        {
            switch (value?.Trim())
            {
                case "Replace":
                    actionType = ActionType.Replace;
                    return true;
                case "Copy":
                    actionType = ActionType.Copy;
                    return true;
                case "Popup":
                    actionType = ActionType.Popup;
                    return true;
                case "Browser":
                    actionType = ActionType.Browser;
                    return true;
                case "DirectCopy":
                    actionType = ActionType.DirectCopy;
                    return true;
                case "Cut":
                    actionType = ActionType.Cut;
                    return true;
                case "Paste":
                    actionType = ActionType.Paste;
                    return true;
                case "SimulateKey":
                    actionType = ActionType.SimulateKey;
                    return true;
                case "SelectAll":
                    actionType = ActionType.SelectAll;
                    return true;
                default:
                    actionType = ActionType.Popup;
                    return false;
            }
        }

        public static bool RequiresLlm(this ActionType actionType)
        {
            return actionType switch
            {
                ActionType.Replace => true,
                ActionType.Copy => true,
                ActionType.Popup => true,
                _ => false
            };
        }

        public static ActionType FromString(string? value)
        {
            return TryFromString(value, out ActionType actionType)
                ? actionType
                : ActionType.Popup;
        }

        public static string ToSerializedString(this ActionType actionType)
        {
            return actionType.ToString();
        }
    }
}
