using System;
using System.Globalization;
using System.IO;
using System.Linq;
using System.Threading;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Media;
using System.Windows.Media.Imaging;
using System.Windows.Threading;

namespace Hesper
{
    /// tests\installer\run.ps1 compiles this into an installer that never shows a window.
    static class Tests
    {
        static int bad;

        static void Check(bool good, string what) { if (!good) { bad++; } Console.WriteLine((good ? "ok  " : "BAD ") + what); }

        [STAThread]
        static int Main(string[] args)
        {
            Console.OutputEncoding = new System.Text.UTF8Encoding(false);
            if (args[0] == "run") { Work.Run(said => { if (!said.StartsWith("unpack ") || said.EndsWith("0")) Console.WriteLine(said); }, string.Join(" ", args.Skip(1))); return 0; }
            // Through the pipe, like the half with administrator rights, but without them.
            if (args[0] == "--work") { Work.Serve(args[1]); return 0; }
            if (args[0] == "pipe") return Pipe();
            // The whole program, for an invisible desktop, where the graphics card draws nothing.
            if (args[0] == "window") { RenderOptions.ProcessRenderMode = System.Windows.Interop.RenderMode.SoftwareOnly; return Program.Main(new string[0]); }
            Link.Motion = false;
            new Application();
            foreach (string key in Words.Keys)
                foreach (string l in Words.Languages) if (Words.Say(key, l).Trim() == "") Check(false, l + " has no words for " + key);
            foreach (string family in new[] { "Hanken Grotesk", "IBM Plex Sans Arabic Medium" })
                Check(Fonts.GetFontFamilies(new Uri("pack://application:,,,/"), "./fonts/").Any(f => f.Source.EndsWith("#" + family)), "the font " + family);
            string side = Work.IsHost ? "host" : "client";
            foreach (string l in Words.Languages)
                foreach (bool dark in new[] { true, false })
                {
                    string name = side + "-" + l + (dark ? "-dark-" : "-light-");
                    var i = new Installer(l, dark, false);
                    Shot(i, args[1], name + "start");
                    Shot(new Installer(l, dark, true), args[1], name + "update");
                    foreach (string said in new[] { "ask", "unpack 60", "engine", "app", "ok", "restart", "refused", "fail Hesper is open. Close it, then try again.",
                        "fail Not enough free space: 12 MB.", "fail The engine is installed but does not start. Restart the PC.", "fail This Hesper folder is incomplete: LICENSE is missing.",
                        "fail The engine could not be installed (code 1603). Details: C:\\Users\\someone with a long name\\AppData\\Local\\Temp\\hesper-engine-install.log" })
                    {
                        if (!Work.IsHost && (said == "ask" || said == "engine")) continue;
                        i.Hear(said);
                        Shot(i, args[1], name + (said.StartsWith("fail ") ? "fail-" + Work.Reason(said.Substring(5)) : said.Split(' ')[0]));
                    }
                    ((Button)i.Window.FindName("More")).RaiseEvent(new RoutedEventArgs(System.Windows.Controls.Primitives.ButtonBase.ClickEvent));
                    Shot(i, args[1], name + "fail-details");
                    i.Legal(true);
                    var lines = ((ListBox)i.Window.FindName("Lines")).Items.Cast<string>().ToList();
                    if (!lines.Any(x => x.Contains("SIL OPEN FONT LICENSE")) || !lines.Any(x => x.Contains("THIRD-PARTY") || x.Contains("Apache"))) Check(false, "a licence text is missing");
                    Shot(i, args[1], name + "licences");
                }
            Console.WriteLine(bad + " bad");
            return bad == 0 ? 0 : 1;
        }

        static int Pipe()
        {
            string name = Guid.NewGuid().ToString("N");
            var heard = new System.Collections.Generic.List<string>();
            using (var line = new System.IO.Pipes.NamedPipeServerStream("hesper-setup-" + name, System.IO.Pipes.PipeDirection.In))
            {
                var child = System.Diagnostics.Process.Start(new System.Diagnostics.ProcessStartInfo(System.Reflection.Assembly.GetExecutingAssembly().Location, "--work " + name) { UseShellExecute = false });
                line.WaitForConnection();
                using (var r = new StreamReader(line)) for (string s; (s = r.ReadLine()) != null;) heard.Add(s);
                child.WaitForExit();
            }
            Console.WriteLine(string.Join(" | ", heard.Where(s => !s.StartsWith("unpack "))));
            return heard.Count(s => s.StartsWith("unpack ")) > 3 && heard.Skip(heard.Count - 3).SequenceEqual(new[] { "engine", "app", "restart" }) ? 0 : 1;
        }

        static Rect Place(Installer i, string name)
        {
            var e = (FrameworkElement)i.Window.FindName(name);
            return e.ActualWidth == 0 || !Seen(e) ? Rect.Empty : e.TransformToAncestor(i.Root).TransformBounds(new Rect(e.RenderSize));
        }

        static bool Seen(FrameworkElement e)
        {
            for (DependencyObject o = e; o != null; o = VisualTreeHelper.GetParent(o)) if (o is UIElement && ((UIElement)o).Visibility != Visibility.Visible) return false;
            return true;
        }

        static void Shot(Installer i, string folder, string name)
        {
            i.Root.Measure(new Size(880, 560));
            i.Root.Arrange(new Rect(0, 0, 880, 560));
            i.Root.UpdateLayout();
            Dispatcher.CurrentDispatcher.Invoke((Action)(() => { }), DispatcherPriority.Background);
            i.Root.UpdateLayout();
            Rect say = Place(i, "Say"), acts = Place(i, "Acts"), note = Place(i, "Note"), foot = Place(i, "Foot"), all = new Rect(0, 0, 880, 560);
            string wrong = "";
            foreach (string n in new[] { "Head", "Text", "Go", "Other", "Note", "Foot", "Source", "LegalText", "Languages" })
            {
                Rect r = Place(i, n);
                if (r != Rect.Empty && !all.Contains(r)) wrong += " " + n + " outside";
            }
            if (say != Rect.Empty && note != Rect.Empty && note.Height > 0 && say.Bottom > note.Top) wrong += " text over note";
            if (say != Rect.Empty && foot != Rect.Empty && foot.Height > 0 && say.Bottom > foot.Top + 1) wrong += " text over foot";
            if (say != Rect.Empty && acts != Rect.Empty && say.Bottom > acts.Top && acts.IntersectsWith(say)) wrong += " text over buttons";
            Check(wrong == "", name + wrong);
            var picture = new RenderTargetBitmap(1320, 840, 144, 144, PixelFormats.Pbgra32);
            picture.Render(i.Root);
            var png = new PngBitmapEncoder();
            png.Frames.Add(BitmapFrame.Create(picture));
            using (var f = File.Create(Path.Combine(folder, name + ".png"))) png.Save(f);
        }
    }
}
