using System;
using System.Diagnostics;
using System.IO;
using System.IO.Compression;
using System.IO.Pipes;
using System.Reflection;
using System.Security.Principal;
using System.Text;

namespace Hesper
{
    /// The package inside this program, a normal Hesper package in one zip.
    static class Package
    {
        static Stream Open()
        {
            Stream s = Assembly.GetExecutingAssembly().GetManifestResourceStream("package.zip");
            if (s == null) throw new InvalidDataException("There is no package in this program.");
            return s;
        }

        // Everything lies in one folder. Windows PowerShell writes \ where the zip format wants /.
        static string Inside(ZipArchiveEntry entry)
        {
            string name = entry.FullName.Replace('\\', '/');
            return name.Substring(name.IndexOf('/') + 1);
        }

        public static bool Has(string name)
        {
            using (var zip = new ZipArchive(Open()))
                foreach (var e in zip.Entries) if (Inside(e) == name) return true;
            return false;
        }

        public static string Text(string name)
        {
            using (var zip = new ZipArchive(Open()))
                foreach (var e in zip.Entries)
                    if (Inside(e) == name) using (var r = new StreamReader(e.Open(), Encoding.UTF8)) return r.ReadToEnd();
            return "";
        }

        public static void Save(string name, string target)
        {
            using (var zip = new ZipArchive(Open()))
                foreach (var e in zip.Entries)
                    if (Inside(e) == name) using (var from = e.Open()) using (var to = File.Create(target)) from.CopyTo(to);
        }

        public static void Unpack(string folder, Action<double> progress)
        {
            string root = Path.GetFullPath(folder) + "\\";
            using (var zip = new ZipArchive(Open()))
            {
                long all = 1, done = 0;
                foreach (var e in zip.Entries) all += e.Length;
                var space = new DriveInfo(Path.GetPathRoot(root)).AvailableFreeSpace;
                if (space < 3 * all) throw new IOException("Not enough free space: " + space / 1000000 + " MB.");
                var buffer = new byte[1 << 17];
                foreach (var e in zip.Entries)
                {
                    string name = Inside(e);
                    if (name == "" || name.EndsWith("/")) continue;
                    string target = Path.GetFullPath(Path.Combine(root, name));
                    if (!target.StartsWith(root, StringComparison.OrdinalIgnoreCase)) throw new InvalidDataException("A file lies outside the package.");
                    Directory.CreateDirectory(Path.GetDirectoryName(target));
                    using (var from = e.Open()) using (var to = File.Create(target))
                        for (int n; (n = from.Read(buffer, 0, buffer.Length)) > 0;)
                        {
                            to.Write(buffer, 0, n);
                            done += n;
                            progress((double)done / all);
                        }
                }
            }
        }
    }

    /// Unpacks the package and runs its install.ps1. It says "unpack 0.5", "engine", "app", and at the end "ok",
    /// "restart" or "fail" with the reason.
    static class Work
    {
        public static readonly bool IsHost = Package.Has("hesper-host.exe");

        public static bool IsAdministrator
        {
            get { using (var me = WindowsIdentity.GetCurrent()) return new WindowsPrincipal(me).IsInRole(WindowsBuiltInRole.Administrator); }
        }

        static string Folder()
        {
            // What runs with administrator rights waits where only administrators can write.
            // An account's own temporary folder is enough for the app, which needs no such rights.
            return IsHost && IsAdministrator
                ? Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ProgramFiles), "EOSIA", "Hesper Setup")
                : Path.Combine(Path.GetTempPath(), "Hesper Setup " + Guid.NewGuid().ToString("N"));
        }

        static void Clear(string folder)
        {
            for (int i = 0; Directory.Exists(folder); i++)
            {
                try { Directory.Delete(folder, true); }
                catch (Exception) { if (i == 5) throw; System.Threading.Thread.Sleep(500); }
            }
        }

        public static void Run(Action<string> tell, string more)
        {
            string folder = Folder();
            try
            {
                Clear(folder);
                Directory.CreateDirectory(folder);
                int last = -1;
                Package.Unpack(folder, p =>
                {
                    int now = (int)(p * 100);
                    if (now != last) tell("unpack " + (last = now));
                });
                if (!IsHost) tell("app");   // On the PC the script says it, after the engine
                tell(Install(Path.Combine(folder, "install.ps1"), more, tell));
            }
            catch (InvalidDataException e) { tell("fail There is no package: " + OneLine(e.Message)); }
            catch (Exception e) { tell("fail " + OneLine(e.Message)); }
            finally { try { Clear(folder); } catch (Exception) { } }
        }

        static string OneLine(string text) { return text.Replace("\r", "").Trim().Replace("\n", " "); }

        static string Install(string script, string more, Action<string> tell)
        {
            string system = Environment.GetFolderPath(Environment.SpecialFolder.System);
            var start = new ProcessStartInfo(Path.Combine(system, @"WindowsPowerShell\v1.0\powershell.exe"))
            {
                Arguments = "-NoProfile -NonInteractive -ExecutionPolicy Bypass -Command \"[Console]::OutputEncoding = [Text.Encoding]::UTF8; "
                    + "try { & $env:HESPER_INSTALL " + more + " } catch { [Console]::Error.WriteLine($_.Exception.Message); exit 1 }; exit 0\"",
                UseShellExecute = false, CreateNoWindow = true, WorkingDirectory = system,
                RedirectStandardOutput = true, RedirectStandardError = true,
                StandardOutputEncoding = Encoding.UTF8, StandardErrorEncoding = Encoding.UTF8
            };
            start.EnvironmentVariables["HESPER_INSTALL"] = script;
            // Windows' own modules only, not what an account added for itself.
            start.EnvironmentVariables["PSModulePath"] = Path.Combine(system, @"WindowsPowerShell\v1.0\Modules");
            bool restart = false;
            using (var child = new Process { StartInfo = start })
            {
                child.OutputDataReceived += (s, e) =>
                {
                    if (e.Data == null) return;
                    if (e.Data.StartsWith("Installing the engine")) tell("engine");
                    if (e.Data.StartsWith("Adding the Hesper app")) tell("app");
                    if (e.Data.Contains("needs a restart")) restart = true;
                };
                child.Start();
                child.BeginOutputReadLine();
                string why = child.StandardError.ReadToEnd();
                child.WaitForExit();
                if (child.ExitCode != 0) return "fail " + OneLine(why);
            }
            return restart ? "restart" : "ok";
        }

        /// The half with administrator rights. It only talks; it takes no orders.
        public static void Serve(string pipe)
        {
            Guid name;
            if (!Guid.TryParseExact(pipe, "N", out name)) return;
            using (var line = new NamedPipeClientStream(".", "hesper-setup-" + pipe, PipeDirection.Out, PipeOptions.None, TokenImpersonationLevel.Identification))
            {
                line.Connect(15000);
                var writer = new StreamWriter(line, new UTF8Encoding(false)) { AutoFlush = true };
                // The window can close or crash; an installation that began is still finished.
                Run(said => { try { lock (writer) writer.WriteLine(said); } catch (IOException) { } }, "");
            }
        }

        /// Starts the installation for the window: with its own process when administrator rights are needed.
        public static void Start(Action<string> tell)
        {
            if (!IsHost || IsAdministrator) { Run(tell, ""); return; }
            string name = Guid.NewGuid().ToString("N"), end = null;
            using (var line = new NamedPipeServerStream("hesper-setup-" + name, PipeDirection.In, 1, PipeTransmissionMode.Byte, PipeOptions.Asynchronous))
            {
                tell("ask");
                Process worker;
                try
                {
                    worker = Process.Start(new ProcessStartInfo(Assembly.GetExecutingAssembly().Location, "--work " + name) { Verb = "runas", UseShellExecute = true });
                }
                catch (System.ComponentModel.Win32Exception e) { tell(e.NativeErrorCode == 1223 ? "refused" : "fail " + OneLine(e.Message)); return; }
                var joined = line.BeginWaitForConnection(null, null);
                if (!joined.AsyncWaitHandle.WaitOne(30000)) { tell("fail The installation did not start."); return; }
                line.EndWaitForConnection(joined);
                using (var reader = new StreamReader(line, Encoding.UTF8))
                    for (string said; (said = reader.ReadLine()) != null;)
                    {
                        if (said == "ok" || said == "restart" || said.StartsWith("fail")) end = said;
                        else tell(said);
                    }
                if (worker != null) worker.WaitForExit(15000);
            }
            tell(end ?? "fail The installation stopped halfway.");
        }

        /// Which sentence explains a failure.
        public static string Reason(string why)
        {
            if (why.StartsWith("Hesper is open")) return "open";
            if (why.StartsWith("Not enough free space") || why.Contains("0x80070070")) return "space";
            if (why.StartsWith("The engine is installed but does not start")) return "engine";
            if (why.Contains("folder is incomplete") || why.StartsWith("There is no package") || why.StartsWith("A file lies outside")) return "damaged";
            return "fail";
        }
    }
}
