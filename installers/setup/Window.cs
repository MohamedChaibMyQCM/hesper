using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Globalization;
using System.IO;
using System.Linq;
using System.Reflection;
using System.Runtime.InteropServices;
using System.Threading;
using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;
using System.Windows.Interop;
using System.Windows.Markup;
using System.Windows.Media;
using System.Windows.Media.Animation;
using System.Windows.Media.Imaging;
using Path = System.Windows.Shapes.Path;
using Shape = System.Windows.Shapes.Shape;
using System.Windows.Shell;
using System.Windows.Threading;
using System.Xml;
using IoPath = System.IO.Path;

namespace Hesper
{
    class Installer
    {
        public readonly Window Window;
        public readonly FrameworkElement Root;
        readonly Link link = new Link();
        readonly bool host = Work.IsHost, update;
        readonly string version = Package.Text("VERSION").Trim();
        public string Language { get; private set; }
        string state = "start", detail = "", kind = "";   // start, work, done, restart, fail
        bool dark, showing, details;

        T Find<T>(string name) where T : class { return (T)Window.FindName(name); }
        string Say(string key) { return Words.Say(key, Language); }

        public Installer(string language, bool dark, bool update)
        {
            Language = Words.Languages.Contains(language) ? language : "en";
            this.update = update;
            this.dark = dark;
            using (Stream s = Assembly.GetExecutingAssembly().GetManifestResourceStream("Window.xaml")) Window = (Window)XamlReader.Load(s);
            Root = Find<FrameworkElement>("Root");
            WindowChrome.SetWindowChrome(Window, new WindowChrome { CaptionHeight = 84, ResizeBorderThickness = new Thickness(0), GlassFrameThickness = new Thickness(0, 0, 0, 1), UseAeroCaptionButtons = false });
            foreach (string b in new[] { "Back", "Small", "Shut", "Languages" }) WindowChrome.SetIsHitTestVisibleInChrome(Find<UIElement>(b), true);
            Find<Grid>("Hero").Children.Add(link);
            link.SetResourceReference(Link.StemProperty, "Stem");
            link.SetResourceReference(Link.DimProperty, "Dim");
            Window.TaskbarItemInfo = new TaskbarItemInfo();

            foreach (string l in Words.Languages)
            {
                string mine = l;
                var b = new Button { Content = Words.Names[l], Tag = l, Style = (Style)Window.FindResource("Quiet") };
                b.Click += (s, e) => { Language = mine; Show(); };
                Find<StackPanel>("Languages").Children.Add(b);
            }
            Find<Button>("Go").Click += (s, e) => Next();
            Find<Button>("Other").Click += (s, e) => Window.Close();
            Find<Button>("Shut").Click += (s, e) => Window.Close();
            Find<Button>("Small").Click += (s, e) => Window.WindowState = WindowState.Minimized;
            Find<Button>("Licences").Click += (s, e) => Legal(true);
            Find<Button>("Back").Click += (s, e) => Legal(false);
            Find<Button>("Source").Click += (s, e) => SaveSource();
            Find<Button>("More").Click += (s, e) => { details = !details; Show(); };
            Window.PreviewKeyDown += (s, e) =>
            {
                if (e.Key != System.Windows.Input.Key.Escape) return;
                if (showing) Legal(false); else Window.Close();
            };
            // Stopping halfway could leave half an installation.
            Window.Closing += (s, e) => { if (state == "work") e.Cancel = true; };
            Window.SourceInitialized += (s, e) =>
            {
                Corners();
                double room = Math.Min(SystemParameters.WorkArea.Width * 0.96 / 880, SystemParameters.WorkArea.Height * 0.96 / 560);
                if (room < 1) Root.LayoutTransform = new ScaleTransform(room, room);
            };
            Window.Loaded += (s, e) =>
            {
                Find<Button>("Go").Focus();
                if (!Link.Motion) return;
                link.Move(Link.WideProperty, 0, 0);
                link.Move(Link.WideProperty, 1, 1.1);
            };
            Theme();
            Show();
        }

        [DllImport("dwmapi.dll"), DefaultDllImportSearchPaths(DllImportSearchPath.System32)]
        static extern int DwmSetWindowAttribute(IntPtr window, int what, ref int value, int size);

        void Corners()
        {
            IntPtr me = new WindowInteropHelper(Window).Handle;
            int on = dark ? 1 : 0, round = 2;
            DwmSetWindowAttribute(me, 20, ref on, 4);
            DwmSetWindowAttribute(me, 33, ref round, 4);   // Windows 11
        }

        void Theme()
        {
            var colors = new Dictionary<string, string[]>
            {
                { "Night", new[] { "#07080E", "#F4F3F8" } }, { "Lift", new[] { "#1B1D2E", "#E8E6F0" } }, { "Text", new[] { "#F1F2F6", "#131736" } }, { "Soft", new[] { "#A3A8BA", "#55597A" } },
                { "Stem", new[] { "#ECEEF6", "#131736" } }, { "OnStem", new[] { "#07080E", "#FFFFFF" } }, { "Dim", new[] { "#2B2E42", "#CFCFDC" } },
            };
            foreach (var c in colors) Window.Resources[c.Key] = new SolidColorBrush((Color)ColorConverter.ConvertFromString(c.Value[dark ? 0 : 1]));
            if (SystemParameters.HighContrast)
            {
                foreach (string k in new[] { "Text", "Soft", "Stem" }) Window.Resources[k] = SystemColors.WindowTextBrush;
                foreach (string k in new[] { "Night", "OnStem", "Lift" }) Window.Resources[k] = SystemColors.WindowBrush;
                Window.Resources["Dim"] = SystemColors.GrayTextBrush;
            }
            // The logo itself, never drawn anew.
            var picture = new XmlDocument { XmlResolver = null };
            using (Stream s = Assembly.GetExecutingAssembly().GetManifestResourceStream(dark ? "logo-light.svg" : "logo-navy.svg")) picture.Load(s);
            var canvas = new Canvas { Width = 3002, Height = 902 };
            foreach (XmlNode node in picture.DocumentElement.ChildNodes)
            {
                Shape shape;
                double x = 0;
                if (node.Name == "path")
                {
                    shape = new Path { Data = Geometry.Parse(node.Attributes["d"].Value) };
                    shape.SetResourceReference(Shape.FillProperty, "Stem");
                    if (node.Attributes["transform"] != null) x = double.Parse(node.Attributes["transform"].Value.Replace("translate(", "").TrimEnd(')'), CultureInfo.InvariantCulture);
                }
                else if (node.Name == "circle")
                {
                    Func<string, double> n = a => double.Parse(node.Attributes[a].Value, CultureInfo.InvariantCulture);
                    double r = n("r");
                    shape = new Path { Data = new EllipseGeometry(new Point(n("cx"), n("cy")), r, r), Fill = new LinearGradientBrush(Color.FromRgb(0xF4, 0x72, 0xB6), Color.FromRgb(0xFB, 0x92, 0x3C), 45) };
                }
                else continue;
                Canvas.SetLeft(shape, x);
                Canvas.SetTop(shape, 697);
                canvas.Children.Add(shape);
            }
            Find<Viewbox>("Logo").Child = canvas;
        }

        /// Puts the words and the light of the present state on the page.
        public void Show()
        {
            string side = host ? "host" : "client";
            bool working = state == "work", start = state == "start";
            Window.Title = Say("title");
            Window.Language = XmlLanguage.GetLanguage(Language);
            Root.FlowDirection = Language == "ar" ? FlowDirection.RightToLeft : FlowDirection.LeftToRight;
            Window.FontFamily = new FontFamily(new Uri("pack://application:,,,/"), "./fonts/#Hanken Grotesk, ./fonts/#IBM Plex Sans Arabic Medium, Segoe UI");
            AutomationProperties.SetName(Window, Window.Title);
            AutomationProperties.SetName(Find<Button>("Shut"), Say("close"));
            AutomationProperties.SetName(Find<Button>("Small"), Say("minimize"));
            foreach (Button b in Find<StackPanel>("Languages").Children) b.Visibility = (string)b.Tag != Language && !working ? Visibility.Visible : Visibility.Collapsed;

            string head = start ? (update ? "update" : side) + ".head" : state == "work" ? "work.head" : state == "done" ? "done.head" : state == "restart" ? "restart.head" : "fail.head";
            string text = start ? (update ? "update" : side) + ".text" : working ? "work." + kind : state == "done" ? side + ".done" : state == "restart" ? "restart" : kind;
            Find<TextBlock>("Head").Text = Say(head);
            Find<TextBlock>("Text").Text = Say(text);
            Find<TextBlock>("Note").Text = start ? Say(side + ".note") : "";
            Find<TextBlock>("Version").Text = string.Format(Say("version"), version);
            Find<TextBlock>("Version").Visibility = Find<Button>("Licences").Visibility = start ? Visibility.Visible : Visibility.Collapsed;
            Find<Button>("Licences").Content = Say("licences");
            var go = Find<Button>("Go");
            go.Visibility = working ? Visibility.Collapsed : Visibility.Visible;
            go.Content = Say(start ? (update ? "update" : "install") : state == "done" ? "run" : state == "restart" ? "close" : "again");
            var other = Find<Button>("Other");
            other.Visibility = state == "done" || state == "fail" ? Visibility.Visible : Visibility.Collapsed;
            other.Content = Say("close");
            Find<Button>("Shut").IsEnabled = !working;
            Find<Button>("More").Visibility = state == "fail" && detail != "" ? Visibility.Visible : Visibility.Collapsed;
            Find<Button>("More").Content = Say("details");
            Find<ScrollViewer>("Why").Visibility = state == "fail" && details ? Visibility.Visible : Visibility.Collapsed;
            Find<TextBox>("WhyText").Text = detail;
            Find<TextBlock>("BackText").Text = Say("licences");
            AutomationProperties.SetName(Find<Button>("Back"), Say("back"));
            Find<TextBlock>("LegalText").Text = Say("licences.text");
            Find<Button>("Source").Content = Say("source");
        }

        public void Next()
        {
            if (state == "start" || state == "fail") Begin();
            else if (state == "done") { Open(); Window.Close(); }
            else Window.Close();
        }

        void Begin()
        {
            details = false;
            Hear(host && !Work.IsAdministrator ? "ask" : "unpack 0");
            var worker = new Thread(() => Work.Start(said => Window.Dispatcher.BeginInvoke((Action)(() => Hear(said)))));
            worker.IsBackground = false;
            worker.Start();
        }

        /// What the working half says.
        public void Hear(string said)
        {
            string[] part = said.Split(new[] { ' ' }, 2);
            string before = state + kind;
            var bar = Window.TaskbarItemInfo;
            double fill = 0;
            switch (part[0])
            {
                case "ask": state = "work"; kind = "ask"; break;
                case "unpack": state = "work"; kind = "unpack"; fill = double.Parse(part[1], CultureInfo.InvariantCulture) / 100 * (host ? 0.3 : 0.6); break;
                case "engine": state = "work"; kind = "engine"; fill = 0.3; break;
                case "app": state = "work"; kind = "app"; fill = host ? 0.85 : 0.6; break;
                case "ok": state = "done"; kind = ""; fill = 1; break;
                case "restart": state = "restart"; kind = ""; fill = 1; break;
                case "refused": state = "fail"; kind = "refused"; detail = ""; break;
                default: state = "fail"; detail = part.Length > 1 ? part[1] : ""; kind = Work.Reason(detail); break;
            }
            bool working = state == "work", good = state == "done" || state == "restart";
            link.Move(Link.FillProperty, fill, kind == "unpack" ? 0.25 : 0.9);
            if (before != state + kind)
            {
                link.Breathe(working);
                link.Move(Link.ReachProperty, working ? 1 : 0, 0.9);
                link.Move(Link.DotProperty, good ? 1 : 0, good ? 0.8 : 0.3, good);
                Show();
                if (Link.Motion) Find<FrameworkElement>("Say").BeginAnimation(UIElement.OpacityProperty, new DoubleAnimation(0, 1, TimeSpan.FromSeconds(0.35)));
                if (!working) { Find<Button>("Go").Focus(); if (Window.IsVisible) Window.Activate(); }
            }
            bar.ProgressState = !working ? (state == "fail" ? TaskbarItemProgressState.Error : TaskbarItemProgressState.None) : fill == 0 ? TaskbarItemProgressState.Indeterminate : TaskbarItemProgressState.Normal;
            bar.ProgressValue = state == "fail" ? 1 : fill;
        }

        void Open()
        {
            string menu = host ? Environment.GetFolderPath(Environment.SpecialFolder.CommonPrograms) : Environment.GetFolderPath(Environment.SpecialFolder.Programs);
            // Through Explorer, so that Hesper never gets the administrator rights this window may have.
            string explorer = IoPath.Combine(Environment.GetFolderPath(Environment.SpecialFolder.Windows), "explorer.exe");
            try { Process.Start(explorer, "\"" + IoPath.Combine(menu, host ? "Hesper.lnk" : "Hesper Client.lnk") + "\""); } catch (System.ComponentModel.Win32Exception) { }
        }

        public void Legal(bool on)
        {
            showing = on;
            var lines = Find<ListBox>("Lines");
            if (on && lines.ItemsSource == null)
                lines.ItemsSource = new[] { "LICENSE", "NOTICE.md", "THIRD-PARTY.txt" }.Select(Package.Text).Concat(new[] { FontLicence() }).SelectMany(t => (t.Replace("\r", "") + "\n\n").Split('\n')).ToList();
            Find<UIElement>("Legal").Visibility = Find<UIElement>("Back").Visibility = on ? Visibility.Visible : Visibility.Collapsed;
            Find<UIElement>("Page").Visibility = Find<UIElement>("Logo").Visibility = on ? Visibility.Collapsed : Visibility.Visible;
            Find<Button>(on ? "Back" : "Licences").Focus();
        }

        static string FontLicence()
        {
            using (var r = new StreamReader(Assembly.GetExecutingAssembly().GetManifestResourceStream("OFL.txt"))) return "Letters in this installer\n\n" + r.ReadToEnd();
        }

        void SaveSource()
        {
            var ask = new Microsoft.Win32.SaveFileDialog { FileName = "Hesper " + version + " source.zip", Filter = "zip|*.zip" };
            if (ask.ShowDialog(Window) != true) return;
            try { Package.Save("source.zip", ask.FileName); }
            catch (Exception e) { if (!(e is IOException || e is UnauthorizedAccessException)) throw; MessageBox.Show(Window, e.Message, Window.Title); }
        }

        public static bool AlreadyHere()
        {
            return Work.IsHost
                ? File.Exists(IoPath.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ProgramFiles), @"EOSIA\Hesper\hesper.exe"))
                : File.Exists(IoPath.Combine(Environment.GetEnvironmentVariable("LOCALAPPDATA") ?? "", @"Programs\EOSIA\Hesper Client\HesperClient.exe"));
        }

        public static bool WindowsIsDark()
        {
            using (var key = Microsoft.Win32.Registry.CurrentUser.OpenSubKey(@"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"))
                return key != null && (key.GetValue("AppsUseLightTheme") as int? ?? 1) == 0;
        }
    }

    static class Program
    {
        [STAThread]
        internal static int Main(string[] args)
        {
            if (args.Length == 2 && args[0] == "--work") { Work.Serve(args[1]); return 0; }
            bool first;
            using (new Mutex(true, "EOSIA Hesper Setup " + (Work.IsHost ? "PC" : "app"), out first))
            {
                if (!first) return 0;
                var app = new Application();
                var me = new Installer(CultureInfo.CurrentUICulture.TwoLetterISOLanguageName, Installer.WindowsIsDark(), Installer.AlreadyHere());
                app.Run(me.Window);
            }
            return 0;
        }
    }
}
