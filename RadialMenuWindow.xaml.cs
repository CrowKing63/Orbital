using System;
using System.Threading.Tasks;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Media;
using Point = System.Windows.Point;
using Rect = System.Windows.Rect;

namespace Orbital
{
    public partial class RadialMenuWindow : Window
    {
        private static readonly System.Windows.Media.FontFamily _iconFont = new System.Windows.Media.FontFamily("Segoe MDL2 Assets");
        private static readonly System.Windows.Media.FontFamily _emojiFont = new System.Windows.Media.FontFamily("Segoe UI Emoji");

        private static System.Windows.Media.FontFamily ResolveIconFont(string icon)
        {
            foreach (char c in icon)
                if (c >= '\uE000' && c <= '\uF8FF') return _iconFont;
            return _emojiFont;
        }

        private ActionExecutorService? _actionExecutor;

        public RadialMenuWindow(ActionExecutorService? actionExecutor)
        {
            InitializeComponent();
            _actionExecutor = actionExecutor;
        }

        public void UpdateActionExecutor(ActionExecutorService? executor)
        {
            _actionExecutor = executor;
        }

        private void PopulateBarButtons(bool isEditable, bool hasText)
        {
            ButtonPanel.Children.Clear();

            var actions = SettingsManager.CurrentSettings?.Actions;
            if (actions == null || actions.Count == 0) return;

            bool firstVisible = true;

            foreach (var action in actions)
            {
                bool requiresWrite = action.ActionType == ActionType.Paste       ||
                                     action.ActionType == ActionType.Cut         ||
                                     action.ActionType == ActionType.SimulateKey ||
                                     action.ActionType == ActionType.Replace;
                if (requiresWrite && !isEditable)
                    continue;

                if (!firstVisible)
                {
                    ButtonPanel.Children.Add(new Border
                    {
                        Width = 1,
                        Height = 18,
                        Background = new SolidColorBrush(System.Windows.Media.Color.FromArgb(0x28, 0x70, 0x80, 0xFF)),
                        VerticalAlignment = VerticalAlignment.Center,
                        IsHitTestVisible = false
                    });
                }

                object content;
                bool showIcon = !string.IsNullOrEmpty(action.Icon)
                    && action.DisplayMode != ButtonDisplayMode.TextOnly;
                bool showText = action.DisplayMode != ButtonDisplayMode.IconOnly;

                if (showIcon && showText)
                {
                    var stack = new StackPanel { Orientation = System.Windows.Controls.Orientation.Horizontal };
                    stack.Children.Add(new TextBlock
                    {
                        Text = action.Icon,
                        FontFamily = ResolveIconFont(action.Icon),
                        FontSize = 14,
                        VerticalAlignment = VerticalAlignment.Center,
                        Margin = new Thickness(0, 0, 8, 0)
                    });
                    stack.Children.Add(new TextBlock
                    {
                        Text = action.Name,
                        VerticalAlignment = VerticalAlignment.Center
                    });
                    content = stack;
                }
                else if (showIcon)
                {
                    content = new TextBlock
                    {
                        Text = action.Icon,
                        FontFamily = ResolveIconFont(action.Icon),
                        FontSize = 16,
                        VerticalAlignment = VerticalAlignment.Center
                    };
                }
                else
                {
                    content = action.Name;
                }

                if (action.IsSelectionRequired && !hasText)
                    continue;

                var btn = new Button
                {
                    Content = content,
                    Tag = action,
                    Style = (Style)FindResource("BarButtonStyle"),
                    IsEnabled = true,
                    Opacity = 1.0
                };

                btn.Click += ActionButton_Click;
                ButtonPanel.Children.Add(btn);
                firstVisible = false;
            }
        }

        public void ShowAtCursor(int mouseX, int mouseY, bool isEditable = true, bool hasText = false)
        {
            PopulateBarButtons(isEditable, hasText);

            Opacity = 0;
            Left = -9999;
            Top = -9999;
            Show();
            UpdateLayout();

            PresentationSource? source = PresentationSource.FromVisual(this);
            double dpiX = source?.CompositionTarget?.TransformFromDevice.M11 ?? 1.0;
            double dpiY = source?.CompositionTarget?.TransformFromDevice.M22 ?? 1.0;

            double cursorX = mouseX * dpiX;
            double cursorY = mouseY * dpiY;

            double left = cursorX - ActualWidth / 2;
            double top  = cursorY - ActualHeight - 8;

            var screen = System.Windows.Forms.Screen.FromPoint(new System.Drawing.Point(mouseX, mouseY));
            double workAreaLeft = screen.WorkingArea.Left * dpiX;
            double workAreaTop = screen.WorkingArea.Top * dpiY;
            double workAreaRight = screen.WorkingArea.Right * dpiX;

            left = Math.Max(workAreaLeft + 4, Math.Min(left, workAreaRight - ActualWidth - 4));
            if (top < workAreaTop + 4)
                top = cursorY + 8;

            Left = left;
            Top = top;
            Opacity = 1;
            SoundHelper.PlayPopupSound();
        }

        private async void ActionButton_Click(object sender, RoutedEventArgs e)
        {
            if (sender is not Button { Tag: ActionProfile action }) return;

            Hide();

            if (action.ActionType == ActionType.SelectAll)
            {
                await Task.Run(async () =>
                {
                    await System.Threading.Tasks.Task.Delay(100);
                    ClipboardHelper.SimulateSelectAll();
                    await System.Threading.Tasks.Task.Delay(150);
                    var pos = System.Windows.Forms.Cursor.Position;
                    Dispatcher.Invoke(() => ShowAtCursor(pos.X, pos.Y, isEditable: true, hasText: true));
                });
                return;
            }

            bool isLlmAction = action.ActionType.RequiresLlm();
            if (isLlmAction && (_actionExecutor == null || !_actionExecutor.HasLlmService))
            {
                MessageBox.Show(
                    Loc.Get("Str_ApiKeyNotConfiguredDetail"),
                    Loc.Get("Str_AppTitle"), MessageBoxButton.OK, MessageBoxImage.Information);
                return;
            }

            try
            {
                if (_actionExecutor != null)
                {
                    PresentationSource? source = PresentationSource.FromVisual(this);
                    double toDeviceX = source?.CompositionTarget?.TransformToDevice.M11 ?? 1.0;
                    double toDeviceY = source?.CompositionTarget?.TransformToDevice.M22 ?? 1.0;
                    Rect actionBarBounds = new(
                        Left * toDeviceX,
                        Top * toDeviceY,
                        ActualWidth * toDeviceX,
                        ActualHeight * toDeviceY);

                    await Task.Run(async () =>
                    {
                        string text = string.Empty;
                        if (action.IsSelectionRequired)
                        {
                            await System.Threading.Tasks.Task.Delay(120);
                            text = ClipboardHelper.GetSelectedText();
                            if (string.IsNullOrWhiteSpace(text))
                                return;
                        }
                        await _actionExecutor.ExecuteAsync(action, text, actionBarBounds);
                    });
                }
            }
            catch (Exception ex)
            {
                Dispatcher.Invoke(() =>
                {
                    var cursor = System.Windows.Forms.Cursor.Position;
                    var anchors = new PopupAnchorContext(new Point(cursor.X, cursor.Y), null, null);
                    var tooltip = new ResultTooltipWindow(string.Format(Loc.Get("Str_ErrorOccurred"), ex.Message), anchors);
                    tooltip.Show();
                });
            }
        }

        private void PillBorder_MouseDown(object sender, MouseButtonEventArgs e)
        {
            DependencyObject? source = e.OriginalSource as DependencyObject;
            while (source != null)
            {
                if (source is Button) return;
                source = VisualTreeHelper.GetParent(source);
            }
            Hide();
        }

        private async void Window_Deactivated(object sender, EventArgs e)
        {
            await System.Threading.Tasks.Task.Delay(100);
            if (!IsActive)
                Hide();
        }
    }
}
