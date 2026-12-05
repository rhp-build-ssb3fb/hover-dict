using System;
using System.Collections.Generic;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.IO;
using System.Linq;
using System.Threading;
using System.Threading.Tasks;
using System.Windows.Forms;

static class Program
{
    // Number and date formatting stays Latin and predictable on any Windows, including an
    // Arabic one, without the app ever depending on the machine's culture.
    static void PinCulture()
    {
        try
        {
            var inv = System.Globalization.CultureInfo.InvariantCulture;
            System.Globalization.CultureInfo.DefaultThreadCurrentCulture = inv;
            System.Globalization.CultureInfo.DefaultThreadCurrentUICulture = inv;
            System.Threading.Thread.CurrentThread.CurrentCulture = inv;
            System.Threading.Thread.CurrentThread.CurrentUICulture = inv;
        }
        catch { }
    }

    [STAThread]
    static void Main(string[] args)
    {
        string shot = null, dump = null, test = null, ph = null;
        for (int i = 0; i < args.Length; i++)
        {
            if (args[i] == "--screenshot" && i + 1 < args.Length) shot = args[++i];
            else if (args[i] == "--ui-dump" && i + 1 < args.Length) dump = args[++i];
            else if (args[i] == "--selftest" && i + 1 < args.Length) test = args[++i];
            else if (args[i] == "--phase" && i + 1 < args.Length) ph = args[++i];
        }
        PinCulture();
        if (test != null) { Environment.Exit(Selftest.Run(test)); return; }
        if (shot != null) { Environment.Exit(UiCheckRun.Go(shot, dump ?? (shot + ".png.txt"), ph)); return; }
        bool created;
        using (var mtx = new Mutex(true, "HoverDictSingleInstance", out created))
        {
            if (!created) return;
            Application.SetHighDpiMode(HighDpiMode.PerMonitorV2);
            Application.EnableVisualStyles();
            Application.Run(new App());
        }
    }
}

static class UiCheckRun
{
    // One phase per process: the runner sometimes kills the app while it draws, so each picture
    // gets its own short run and one death cannot cost the others.
    static string phase = "all";

    public static int Go(string png, string dump, string ph)
    {
        phase = string.IsNullOrEmpty(ph) ? "all" : ph;
        int rc = 1;
        var th = new System.Threading.Thread(() => { try { rc = Body(png, dump); } catch (Exception ex) { Diag.Step("body failed: " + ex); rc = 1; } }, 64 * 1024 * 1024);
        try { th.SetApartmentState(System.Threading.ApartmentState.STA); } catch { }
        th.Start();
        th.Join();
        return rc;
    }

    // What he does: open the app and type while the dictionaries are still loading, then type again
    // when everything is in. Every keystroke is timed to the first entry on screen and to the whole
    // list, and the worst gap in the message pump is recorded as the cursor stall.
    static int LiveSearchBody(string png, string dump)
    {
        try
        {
            Application.SetHighDpiMode(HighDpiMode.PerMonitorV2);
            Application.EnableVisualStyles();
            Application.SetCompatibleTextRenderingDefault(false);
        }
        catch { }
        var s = new Settings();
        Th.Set(s.Theme, s.CustomBg, s.CustomAccent);
        Diag.Path = dump;
        try { File.WriteAllText(dump, "uicheck: start phase=livesearch\r\n"); } catch { }
        var dirs = Environment.GetEnvironmentVariable("HOVERDICT_MDX_DIRS");
        if (!string.IsNullOrEmpty(dirs))
            s.DictFolders = dirs.Split(new[] { ';' }, StringSplitOptions.RemoveEmptyEntries).Where(Directory.Exists).ToList();
        Dicts.Roots = s.DictFolders;
        try { History.Load(); } catch { }
        // The loader on a background thread, the window on this one: exactly the app's own order.
        System.Threading.Tasks.Task.Run(() => { try { Dicts.Load(); } catch (Exception ex) { Diag.Step("livesearch: load threw " + ex.Message); } Dicts.Dirty = true; });
        var w = new MainWindow(s, () => { }, () => { }, r => { }, r => { }, d => { });
        w.StartPosition = FormStartPosition.Manual;
        w.Location = new Point(0, 0);
        w.Size = new Size(1044, 788);
        w.Show();
        for (int i = 0; i < 6; i++) { Application.DoEvents(); System.Threading.Thread.Sleep(20); }
        Diag.Step("livesearch: window up, busy=" + Dicts.Busy + " entries " + Dicts.Count);

        Func<string, string> typeOne = (q) =>
        {
            try { w.ClearQuery(); } catch { }
            for (int i = 0; i < 4; i++) { Application.DoEvents(); System.Threading.Thread.Sleep(10); }
            var sw = System.Diagnostics.Stopwatch.StartNew();
            w.TypeQuery(q);
            long first = -1, full = -1, worst = 0, prev = 0;
            while (sw.ElapsedMilliseconds < 8000)
            {
                Application.DoEvents();
                long now = sw.ElapsedMilliseconds;
                if (now - prev > worst) worst = now - prev;
                prev = now;
                if (first < 0 && w.Drawn > 0) first = now;
                if (w.SearchDone) { full = now; break; }
                System.Threading.Thread.Sleep(2);
            }
            return first + "|" + full + "|" + worst + "|" + w.Drawn + "|" + w.PendingCards;
        };
        foreach (var q in new[] { "c", "car", "carburetor" })
        {
            var r = typeOne(q).Split('|');
            Diag.Step("livesearch: loading busy=" + Dicts.Busy + " '" + q + "' first entry " + r[0] + " ms, list " + r[1]
                + " ms, worst pump gap " + r[2] + " ms, entries on screen " + r[3] + " of which loading " + r[4] + ", index " + Dicts.Count);
        }
        var tw = System.Diagnostics.Stopwatch.StartNew();
        while (Dicts.Busy && tw.ElapsedMilliseconds < 240000) { Application.DoEvents(); System.Threading.Thread.Sleep(50); }
        Diag.Step("livesearch: all dictionaries in at " + tw.ElapsedMilliseconds + " ms, index " + Dicts.Count + " entries");
        foreach (var q in new[] { "c", "car", "carburetor" })
        {
            var r = typeOne(q).Split('|');
            Diag.Step("livesearch: ready '" + q + "' first entry " + r[0] + " ms, list " + r[1]
                + " ms, worst pump gap " + r[2] + " ms, entries on screen " + r[3] + " of which loading " + r[4]);
        }
        try
        {
            var bmp = new Bitmap(w.Width, w.Height);
            w.DrawToBitmap(bmp, new Rectangle(0, 0, w.Width, w.Height));
            bmp.Save(png, System.Drawing.Imaging.ImageFormat.Png);
            Diag.Step("livesearch: shot saved");
        }
        catch (Exception ex) { Diag.Step("livesearch: shot failed " + ex.Message); }
        return 0;
    }

    static bool Want(string p) { return phase == "all" || phase == p; }

    // The startup the user feels: the window first, the dictionaries after it. Timed from process
    // start to the window being on screen, to the first search that returns anything, and to the
    // whole index being ready. The build runs it twice, once with no cache and once with one.
    static int StartupBody(string png, string dump)
    {
        var sw = System.Diagnostics.Stopwatch.StartNew();
        try
        {
            Application.SetHighDpiMode(HighDpiMode.PerMonitorV2);
            Application.EnableVisualStyles();
            Application.SetCompatibleTextRenderingDefault(false);
        }
        catch { }
        var s = new Settings();
        Th.Set(s.Theme, s.CustomBg, s.CustomAccent);
        Diag.Path = dump;
        try { File.WriteAllText(dump, "uicheck: start phase=startup\r\n"); } catch { }
        var dirs = Environment.GetEnvironmentVariable("HOVERDICT_MDX_DIRS");
        if (!string.IsNullOrEmpty(dirs))
            s.DictFolders = dirs.Split(new[] { ';' }, StringSplitOptions.RemoveEmptyEntries).Where(Directory.Exists).ToList();
        Dicts.Roots = s.DictFolders;
        Diag.Step("startup: folders " + string.Join(" ; ", s.DictFolders));
        var files = new List<string>();
        try { files = Dicts.Files(); } catch { }
        long bytes = 0;
        foreach (var f in files) { try { bytes += new FileInfo(f).Length; } catch { } }
        Diag.Step("startup: " + files.Count + " files, " + (bytes / 1048576) + " MB");
        try { History.Load(); } catch { }
        AppDomain.CurrentDomain.UnhandledException += (o, e) => Diag.Step("unhandled: " + e.ExceptionObject);
        Application.ThreadException += (o, e) => Diag.Step("thread-exception: " + e.Exception);

        // Exactly what the app does: dictionaries on a background thread, window on this one.
        System.Threading.Tasks.Task.Run(() => { try { Dicts.Load(); } catch (Exception ex) { Diag.Step("startup: load threw " + ex.Message); } Dicts.Dirty = true; });

        var w = new MainWindow(s, () => { }, () => { }, r => { }, r => { }, d => { });
        w.StartPosition = FormStartPosition.Manual;
        w.Location = new Point(0, 0);
        w.Size = new Size(1044, 788);
        try { w.CreateControl(); w.PerformLayout(); } catch (Exception ex) { Diag.Step("startup: layout failed " + ex.Message); }
        try { w.Show(); Application.DoEvents(); } catch (Exception ex) { Diag.Step("startup: show failed " + ex.Message); }
        Diag.Step("startup: window shown at " + sw.ElapsedMilliseconds + " ms (busy=" + Dicts.Busy + ")");

        long firstSearch = -1;
        long ready = -1;
        var t = System.Diagnostics.Stopwatch.StartNew();
        while (t.ElapsedMilliseconds < 240000)
        {
            Application.DoEvents();
            if (firstSearch < 0)
            {
                try
                {
                    var swq = System.Diagnostics.Stopwatch.StartNew();
                    var r = global::Lookup.Run("water", s, new[] { "water" }).GetAwaiter().GetResult();
                    if (r != null && (r.Offline.Count + r.Defs.Count) > 0)
                    {
                        firstSearch = sw.ElapsedMilliseconds;
                        Diag.Step("startup: first usable search at " + firstSearch + " ms ('water' returned "
                            + (r.Offline.Count + r.Defs.Count) + " entries in " + swq.ElapsedMilliseconds + " ms, index "
                            + Dicts.Count + " entries, busy=" + Dicts.Busy + ")");
                    }
                }
                catch (Exception ex) { Diag.Step("startup: search threw " + ex.Message); }
            }
            if (!Dicts.Busy) { ready = sw.ElapsedMilliseconds; break; }
            System.Threading.Thread.Sleep(100);
        }
        if (ready < 0) Diag.Step("startup: dictionaries were still loading when the wait ran out");
        else Diag.Step("startup: all dictionaries ready at " + ready + " ms, index " + Dicts.Count + " entries, cache used=" + Dicts.CacheUsed);

        try { global::Lookup.ClearCache(); } catch { }
        try
        {
            var swq = System.Diagnostics.Stopwatch.StartNew();
            var r = global::Lookup.Run("car", s, new[] { "car" }).GetAwaiter().GetResult();
            Diag.Step("startup: search on the ready index " + swq.ElapsedMilliseconds + " ms, " + (r == null ? 0 : r.Offline.Count) + " entries");
        }
        catch (Exception ex) { Diag.Step("startup: second search threw " + ex.Message); }
        try
        {
            w.ShotQuery("car");
            for (int i = 0; i < 20; i++) { Application.DoEvents(); System.Threading.Thread.Sleep(50); }
            var mb = new Bitmap(w.Width, w.Height);
            using (var g = Graphics.FromImage(mb)) g.Clear(Color.FromArgb(30, 33, 40));
            w.DrawToBitmap(mb, new Rectangle(0, 0, w.Width, w.Height));
            mb.Save(png, System.Drawing.Imaging.ImageFormat.Png);
            Diag.Step("startup: shot saved");
        }
        catch (Exception ex) { Diag.Step("startup: shot failed " + ex.Message); }
        return 0;
    }

    static int Body(string png, string dump)
    {
        if (Want("startup")) return StartupBody(png, dump);
        if (Want("livesearch")) return LiveSearchBody(png, dump);
        try
        {
            Application.SetHighDpiMode(HighDpiMode.PerMonitorV2);
            Application.EnableVisualStyles();
            Application.SetCompatibleTextRenderingDefault(false);
            var s = new Settings();
            Th.Set(s.Theme, s.CustomBg, s.CustomAccent);
            Dicts.Roots = s.DictFolders;
            Diag.Path = dump;
            try { File.WriteAllText(dump, "uicheck: start phase=" + phase + "\r\n"); } catch { }
            var swIndex = System.Diagnostics.Stopwatch.StartNew();
            try { Dicts.Load(); } catch (Exception ex) { Log.Err("uicheck-dicts", ex); }
            Diag.Step("perf: index load " + swIndex.ElapsedMilliseconds + " ms, entries " + Dicts.Count);
            try { History.Load(); } catch { }
            AppDomain.CurrentDomain.UnhandledException += (o, e) => Diag.Step("unhandled: " + e.ExceptionObject);
            Application.ThreadException += (o, e) => Diag.Step("thread-exception: " + e.Exception);
            if (Want("chrome"))
            {
                try
                {
                    var probe = new Form { Width = 420, Height = 220, Text = "probe", BackColor = Color.White };
                    probe.CreateControl();
                    for (int i = 0; i < 5; i++) { Application.DoEvents(); System.Threading.Thread.Sleep(30); }
                    var pbm = new Bitmap(probe.Width, probe.Height);
                    probe.DrawToBitmap(pbm, new Rectangle(0, 0, probe.Width, probe.Height));
                    pbm.Save(Path.Combine(Path.GetDirectoryName(png), "probe.png"), System.Drawing.Imaging.ImageFormat.Png);
                    Diag.Step("probe: window rendered ok");
                    probe.Hide();
                    probe.Dispose();
                }
                catch (Exception ex) { Diag.Step("probe failed: " + ex); }
            }
            Diag.Step("before window ctor");
            var w = new MainWindow(s, () => { }, () => { }, r => { }, r => { }, d => { });
            Diag.Step("window ctor returned");
            w.StartPosition = FormStartPosition.Manual;
            w.Location = new Point(0, 0);
            Diag.Step("setting size");
            w.Size = new Size(1044, 788);
            Diag.Step("size set");
            try { w.CreateControl(); w.PerformLayout(); } catch (Exception ex) { Diag.Step("create failed: " + ex.Message); }
            Diag.Step("laid out " + w.Width + "x" + w.Height);
            try { w.Show(); Application.DoEvents(); Diag.Step("shown visible"); } catch (Exception ex) { Diag.Step("show failed: " + ex.Message); }
            if (Want("chrome"))
            {
                try
                {
                    var cb0 = new Bitmap(w.Width, w.Height);
                    using (var g0 = Graphics.FromImage(cb0)) g0.Clear(Color.FromArgb(30, 33, 40));
                    w.DrawToBitmap(cb0, new Rectangle(0, 0, w.Width, w.Height));
                    cb0.Save(png, System.Drawing.Imaging.ImageFormat.Png);
                    Diag.Step("chrome shot saved");
                }
                catch (Exception ex) { Diag.Step("chrome shot failed: " + ex); }
                try { File.AppendAllText(dump, "TREE\r\n" + w.DumpTree() + "\r\n"); } catch { }
            }
            if (Want("results"))
            {
                for (int i = 0; i < 20; i++) { Application.DoEvents(); System.Threading.Thread.Sleep(40); }
                try { w.ShotResult(); } catch (Exception ex) { Diag.Step("shot threw: " + ex.Message); }
                for (int i = 0; i < 20; i++) { Application.DoEvents(); System.Threading.Thread.Sleep(40); }
                Diag.Step("query done");
                try
                {
                    var bmp = new Bitmap(w.Width, w.Height);
                    using (var g = Graphics.FromImage(bmp)) g.Clear(Color.FromArgb(30, 33, 40));
                    w.DrawToBitmap(bmp, new Rectangle(0, 0, w.Width, w.Height));
                    bmp.Save(png.Replace(".png", "-results.png"), System.Drawing.Imaging.ImageFormat.Png);
                    Diag.Step("results shot saved " + w.Width + "x" + w.Height);
                }
                catch (Exception ex) { Diag.Step("results shot failed: " + ex); }
            }
            if (Want("narrow"))
            {
                try
                {
                    w.Size = new Size(600, 788);
                    Application.DoEvents();
                    w.Size = new Size(600, 788);
                    try { w.ShotQuery("car"); w.ShotResult(); } catch (Exception ex) { Diag.Step("narrow search failed: " + ex.Message); }
                    for (int i = 0; i < 15; i++) { Application.DoEvents(); System.Threading.Thread.Sleep(40); }
                    var nb = new Bitmap(w.Width, w.Height);
                    using (var g2 = Graphics.FromImage(nb)) g2.Clear(Color.FromArgb(30, 33, 40));
                    w.DrawToBitmap(nb, new Rectangle(0, 0, w.Width, w.Height));
                    nb.Save(png.Replace(".png", "-600.png"), System.Drawing.Imaging.ImageFormat.Png);
                    Diag.Step("narrow shot saved " + w.Width + "x" + w.Height);
                }
                catch (Exception ex) { Diag.Step("narrow shot failed: " + ex.Message); }
            }
            if (Want("pages"))
            {
                try
                {
                    // The history page: a couple of real lookups so the picture shows the mark column.
                    History.Add("car"); History.Add("absolutism"); History.Add("car");
                    try
                    {
                        string lang = Vocab.LangOf("absolutism");
                        VocabStore.SetSaved("absolutism", lang, true);
                        VocabStore.SetState("absolutism", lang, VocabStore.ToLearn);
                    }
                    catch { }
                    w.ShotPage(1);
                    for (int i = 0; i < 15; i++) { Application.DoEvents(); System.Threading.Thread.Sleep(40); }
                    var hb = new Bitmap(w.Width, w.Height);
                    using (var g3 = Graphics.FromImage(hb)) g3.Clear(Color.FromArgb(30, 33, 40));
                    w.DrawToBitmap(hb, new Rectangle(0, 0, w.Width, w.Height));
                    hb.Save(png.Replace(".png", "-history.png"), System.Drawing.Imaging.ImageFormat.Png);
                    Diag.Step("history shot saved");
                    try { File.AppendAllText(dump, w.DumpHistory()); } catch { }
                    w.ShotPage(3);
                    for (int i = 0; i < 15; i++) { Application.DoEvents(); System.Threading.Thread.Sleep(40); }
                    var st2 = new Bitmap(w.Width, w.Height);
                    using (var g5 = Graphics.FromImage(st2)) g5.Clear(Color.FromArgb(30, 33, 40));
                    w.DrawToBitmap(st2, new Rectangle(0, 0, w.Width, w.Height));
                    st2.Save(png.Replace(".png", "-settings.png"), System.Drawing.Imaging.ImageFormat.Png);
                    Diag.Step("settings shot saved");
                    try { File.AppendAllText(dump, w.DumpSettings()); } catch { }
                }
                catch (Exception ex) { Diag.Step("pages shots failed: " + ex.Message); }
            }
            if (Want("mdx"))
            {
                try
                {
                    string file = Environment.GetEnvironmentVariable("HOVERDICT_MDX");
                    string word = Environment.GetEnvironmentVariable("HOVERDICT_WORD");
                    if (string.IsNullOrEmpty(word)) word = "absolutism";
                    if (!string.IsNullOrEmpty(file) && File.Exists(file))
                    {
                        var folder = Path.GetDirectoryName(file);
                        Dicts.Roots = new List<string> { folder };
                        try { Dicts.Load(); } catch (Exception ex) { Diag.Step("mdx load threw: " + ex.Message); }
                        Diag.Step("mdx loaded from " + folder);
                        foreach (var line in Dicts.ReportLines()) { try { File.AppendAllText(dump, "REPORT " + line + "\r\n"); } catch { } }
                        try { File.AppendAllText(dump, "MDX entries: " + Dicts.Count + "\r\n"); } catch { }
                        w.ShotQuery(word);
                        for (int i = 0; i < 25; i++) { Application.DoEvents(); System.Threading.Thread.Sleep(60); }
                        var mb = new Bitmap(w.Width, w.Height);
                        using (var g6 = Graphics.FromImage(mb)) g6.Clear(Color.FromArgb(30, 33, 40));
                        w.DrawToBitmap(mb, new Rectangle(0, 0, w.Width, w.Height));
                        mb.Save(png, System.Drawing.Imaging.ImageFormat.Png);
                        Diag.Step("mdx entry shot saved for " + word);
                        w.ShotPage(2);
                        for (int i = 0; i < 15; i++) { Application.DoEvents(); System.Threading.Thread.Sleep(50); }
                        var db = new Bitmap(w.Width, w.Height);
                        using (var g7 = Graphics.FromImage(db)) g7.Clear(Color.FromArgb(30, 33, 40));
                        w.DrawToBitmap(db, new Rectangle(0, 0, w.Width, w.Height));
                        db.Save(png.Replace(".png", "-dicts.png"), System.Drawing.Imaging.ImageFormat.Png);
                        Diag.Step("dictionary list shot saved");
                    }
                    else Diag.Step("mdx phase: no HOVERDICT_MDX file");
                }
                catch (Exception ex) { Diag.Step("mdx shot failed: " + ex.Message); }
            }
            if (Want("perf"))
            {
                try
                {
                    var swp = System.Diagnostics.Stopwatch.StartNew();
                    w.ShotQuery("car");
                    Diag.Step("perf: phase search 'car' " + swp.ElapsedMilliseconds + " ms");
                    swp.Restart();
                    w.ShotQuery("ca");
                    Diag.Step("perf: phase search 'ca' " + swp.ElapsedMilliseconds + " ms");
                    swp.Restart();
                    w.ShotQuery("absolute");
                    Diag.Step("perf: phase search 'absolute' " + swp.ElapsedMilliseconds + " ms");
                    swp.Restart();
                    var hv = System.Threading.Tasks.Task.Run(() => Lookup.Run("car", new Settings(),
                        new[] { "car", "the car", "a car", "car on a cable railway" })).GetAwaiter().GetResult();
                    Diag.Step("perf: phase hover-style lookup 'car' " + swp.ElapsedMilliseconds + " ms, entries " + hv.Offline.Count);
                    w.ShotQuery("car");
                    for (int i = 0; i < 15; i++) { Application.DoEvents(); System.Threading.Thread.Sleep(40); }
                    var pb = new Bitmap(w.Width, w.Height);
                    using (var g = Graphics.FromImage(pb)) g.Clear(Color.FromArgb(30, 33, 40));
                    w.DrawToBitmap(pb, new Rectangle(0, 0, w.Width, w.Height));
                    pb.Save(png, System.Drawing.Imaging.ImageFormat.Png);
                    Diag.Step("perf: shot saved");
                }
                catch (Exception ex) { Diag.Step("perf failed: " + ex.Message); }
            }
            if (Want("layout"))
            {
                var lb = new System.Text.StringBuilder();
                bool ok = true;
                foreach (int wid in new[] { 1044, 600, 320 })
                {
                    w.Size = new Size(wid, 700);
                    Application.DoEvents();
                    // The first set is clamped by the previous minimum size, so set it again.
                    w.Size = new Size(wid, 700);
                    for (int i = 0; i < 15; i++) { Application.DoEvents(); System.Threading.Thread.Sleep(40); }
                    if (wid <= 340)
                    {
                        try { w.ShotQuery("car"); w.ShotResult(); } catch (Exception ex) { lb.AppendLine("  search failed: " + ex.Message); }
                        for (int i = 0; i < 10; i++) { Application.DoEvents(); System.Threading.Thread.Sleep(40); }
                        try
                        {
                            var sb2 = new Bitmap(w.Width, w.Height);
                            using (var g3 = Graphics.FromImage(sb2)) g3.Clear(Color.FromArgb(30, 33, 40));
                            w.DrawToBitmap(sb2, new Rectangle(0, 0, w.Width, w.Height));
                            sb2.Save(png.Replace(".png", "-320.png"), System.Drawing.Imaging.ImageFormat.Png);
                            lb.AppendLine("  saved the " + wid + " shot");
                        }
                        catch (Exception ex) { lb.AppendLine("  " + wid + " shot failed: " + ex.Message); }
                    }
                    var order = w.BarOrder();
                    lb.AppendLine("width " + wid + " -> " + string.Join(" ", order.Select(kv => kv.Key + "@" + kv.Value)));
                    int last = int.MinValue; string lastn = "";
                    foreach (var kv in order)
                    {
                        if (kv.Value < last) { ok = false; lb.AppendLine("  FAIL: " + kv.Key + " sits above " + lastn); }
                        last = kv.Value; lastn = kv.Key;
                    }
                    if (wid <= 600 && order.Any(kv => kv.Key == "icons")) { ok = false; lb.AppendLine("  FAIL: the icon bar is still showing at " + wid); }
                    if (wid >= 1044 && !order.Any(kv => kv.Key == "icons")) { ok = false; lb.AppendLine("  FAIL: the icon bar is missing at " + wid); }
                    if (!order.Any(kv => kv.Key == "menu")) { ok = false; lb.AppendLine("  FAIL: the menu strip is missing at " + wid); }
                    if (wid <= 340)
                    {
                        if (!w.CompactLayout) { ok = false; lb.AppendLine("  FAIL: compact layout did not engage at " + wid); }
                        if (order.Any(kv => kv.Key == "bookmarks" || kv.Key == "tabs")) { ok = false; lb.AppendLine("  FAIL: a wide bar is still showing at " + wid); }
                    }
                    if (wid >= 1044 && w.CompactLayout) { ok = false; lb.AppendLine("  FAIL: compact layout is on at " + wid); }
                    lb.AppendLine("  compact=" + w.CompactLayout);
                }
                lb.AppendLine(ok ? "LAYOUT PASS" : "LAYOUT FAIL");
                try { File.AppendAllText(dump, lb.ToString()); } catch { }
                Diag.Step("layout check " + (ok ? "pass" : "fail"));
                if (!ok) return 1;
            }
            if (Want("icons"))
            {
                try
                {
                    var names = Icons.AllNames;
                    int cell = 150, rows = (names.Length + 3) / 4;
                    var sheet = new Bitmap(cell * 4, rows * 64 + 30);
                    using (var g4 = Graphics.FromImage(sheet))
                    {
                        g4.Clear(Color.FromArgb(32, 35, 42));
                        using (var f = new Font("Segoe UI", 8f))
                        using (var br = new SolidBrush(Color.FromArgb(200, 205, 215)))
                        {
                            for (int i = 0; i < names.Length; i++)
                            {
                                int x = (i % 4) * cell + 10, y = (i / 4) * 64 + 10;
                                var big = Icons.Get(names[i], 24);
                                var small = Icons.Get(names[i], 16);
                                g4.DrawImage(big, new Rectangle(x, y, 24, 24));
                                g4.DrawImage(small, new Rectangle(x + 34, y + 4, 16, 16));
                                g4.DrawString(names[i], f, br, x + 60, y + 4);
                            }
                        }
                    }
                    sheet.Save(png.Replace(".png", "-icons.png"), System.Drawing.Imaging.ImageFormat.Png);
                    Diag.Step("icon sheet saved " + names.Length + " icons at 16 and 24");
                }
                catch (Exception ex) { Diag.Step("icon sheet failed: " + ex.Message); }
            }
            if (Want("popup"))
            {
                try
                {
                    var pop = new Popup();
                    var r = new Result { Word = "car", Translation = "\u0633\u064A\u0627\u0631\u0629" };
                    r.Offline.Add(new Entry { Dict = "wiktionary", Head = "car", Text = "[noun] a road vehicle with four wheels\n\"he parked the car outside\"" });
                    r.Offline.Add(new Entry { Dict = "wordnet", Head = "car", Text = "[noun] a motor vehicle with four wheels" });
                    pop.Present(r, new Point(300, 300), true);
                    pop.Show();
                    for (int i = 0; i < 15; i++) { Application.DoEvents(); System.Threading.Thread.Sleep(40); }
                    var pb = new Bitmap(pop.Width, pop.Height);
                    pop.DrawToBitmap(pb, new Rectangle(0, 0, pop.Width, pop.Height));
                    pb.Save(png.Replace(".png", "-popup.png"), System.Drawing.Imaging.ImageFormat.Png);
                    Diag.Step("popup shot saved " + pop.Width + "x" + pop.Height);
                    // The same result in the meaning-only mode, so both modes are in the record.
                    var s3 = Settings.Load();
                    bool oldCompact = s3.PopupCompact;
                    s3.PopupCompact = true; s3.Save();
                    pop.Present(r, new Point(300, 300), false);
                    for (int i = 0; i < 10; i++) { Application.DoEvents(); System.Threading.Thread.Sleep(40); }
                    var pb2 = new Bitmap(pop.Width, pop.Height);
                    pop.DrawToBitmap(pb2, new Rectangle(0, 0, pop.Width, pop.Height));
                    pb2.Save(png.Replace(".png", "-popup-compact.png"), System.Drawing.Imaging.ImageFormat.Png);
                    s3.PopupCompact = oldCompact; s3.Save();
                    Diag.Step("compact popup shot saved");
                }
                catch (Exception ex) { Diag.Step("popup shot failed: " + ex.Message); }
            }
            if (Want("hover"))
            {
                // The hover the user does, minus the global hotkey: read the word under a screen
                // point, run the same lookup the popup runs, and show the popup that comes back.
                Popup pop2 = null;
                try
                {
                    w.ShotQuery("car");
                    for (int i = 0; i < 12; i++) { Application.DoEvents(); System.Threading.Thread.Sleep(40); }
                    var pts = new[] { new Point(40, 265), new Point(60, 265), new Point(120, 265), new Point(40, 300), new Point(300, 300) };
                    Ctx got = null;
                    var swCap = System.Diagnostics.Stopwatch.StartNew();
                    foreach (var pt in pts)
                    {
                        var swOne = System.Diagnostics.Stopwatch.StartNew();
                        try { got = Grab.WordAt(pt).GetAwaiter().GetResult(); }
                        catch (Exception ex) { Diag.Step("hover: capture threw at " + pt.X + "," + pt.Y + ": " + ex.Message); }
                        Diag.Step("hover: capture at " + pt.X + "," + pt.Y + " -> " + (got == null ? "nothing" : "'" + got.Word + "' line " + got.Line.Count + " idx " + got.Idx) + " in " + swOne.ElapsedMilliseconds + " ms");
                        if (got != null && !string.IsNullOrEmpty(got.Word)) break;
                    }
                    Diag.Step("hover: capture total " + swCap.ElapsedMilliseconds + " ms");
                    var hw = (got != null && !string.IsNullOrEmpty(Util.Clean(got.Word))) ? Util.Clean(got.Word) : "car";
                    var phrases = new List<string>();
                    if (got != null)
                    {
                        var toks = got.Line.Select(x => Util.Clean(x) ?? "").ToList();
                        for (int n = 3; n >= 2; n--)
                            for (int st = Math.Max(0, got.Idx - n + 1); st <= got.Idx && st + n <= toks.Count; st++)
                            {
                                var seg = toks.Skip(st).Take(n).ToList();
                                if (seg.Any(x => x.Length == 0)) continue;
                                phrases.Add(string.Join(" ", seg));
                            }
                    }
                    var swh = System.Diagnostics.Stopwatch.StartNew();
                    var hr = Lookup.Run(hw, s, phrases.ToArray()).GetAwaiter().GetResult();
                    Diag.Step("hover: lookup '" + hw + "' " + swh.ElapsedMilliseconds + " ms, entries " + hr.Offline.Count + ", phrases " + phrases.Count);
                    pop2 = new Popup();
                    var swPres = System.Diagnostics.Stopwatch.StartNew();
                    pop2.Present(hr, new Point(300, 300), true);
                    pop2.Show();
                    Application.DoEvents();
                    Diag.Step("hover: popup present+show " + swPres.ElapsedMilliseconds + " ms");
                    for (int i = 0; i < 15; i++) { Application.DoEvents(); System.Threading.Thread.Sleep(40); }
                    var hb = new Bitmap(pop2.Width, pop2.Height);
                    pop2.DrawToBitmap(hb, new Rectangle(0, 0, pop2.Width, pop2.Height));
                    hb.Save(png.Replace(".png", "-hover.png"), System.Drawing.Imaging.ImageFormat.Png);
                    Diag.Step("hover: popup " + pop2.Width + "x" + pop2.Height + " visible=" + pop2.Visible + " shot saved");
                }
                catch (Exception ex) { Diag.Step("hover phase failed: " + ex); }
                finally { try { if (pop2 != null) { pop2.Hide(); pop2.Dispose(); } } catch { } }
            }
            if (Want("hoverlive"))
            {
                // The whole hover, on the real app object: dwell, capture, lookup, card. The timings
                // come from the app's own log line, not from this harness's clock.
                App app = null;
                try
                {
                    try { w.Hide(); } catch { }
                    try { File.Delete(Log.FilePath); } catch { }
                    // The real app runs inside Application.Run, which installs this context. Without
                    // it the hover's continuations land on a pool thread and cannot touch the window.
                    try { System.Threading.SynchronizationContext.SetSynchronizationContext(new WindowsFormsSynchronizationContext()); } catch { }
                    app = new App();
                    var tw = System.Diagnostics.Stopwatch.StartNew();
                    while (Dicts.Busy && tw.ElapsedMilliseconds < 180000) { Application.DoEvents(); System.Threading.Thread.Sleep(50); }
                    Diag.Step("hoverlive: index ready after " + tw.ElapsedMilliseconds + " ms, entries " + Dicts.Count);
                    var mw = app.WinForCheck;
                    try { mw.StartPosition = FormStartPosition.Manual; mw.Location = new Point(0, 0); mw.Size = new Size(1044, 788); } catch { }
                    mw.ShowMain();
                    for (int i = 0; i < 20; i++) { Application.DoEvents(); System.Threading.Thread.Sleep(50); }
                    try { mw.ShotQuery("car"); } catch (Exception ex) { Diag.Step("hoverlive: query failed " + ex.Message); }
                    for (int i = 0; i < 25; i++) { Application.DoEvents(); System.Threading.Thread.Sleep(60); }
                    var pts = new[] { new Point(40, 265), new Point(60, 265), new Point(120, 265), new Point(40, 300), new Point(200, 300), new Point(300, 340), new Point(400, 265) };
                    Point hit = Point.Empty; string hw = null;
                    foreach (var pt in pts)
                    {
                        Ctx c = null;
                        try { c = Grab.WordAt(pt).GetAwaiter().GetResult(); } catch (Exception ex) { Diag.Step("hoverlive: probe threw at " + pt.X + "," + pt.Y + ": " + ex.Message); }
                        var word = c == null ? null : Util.Clean(c.Word);
                        Diag.Step("hoverlive: probe " + pt.X + "," + pt.Y + " -> " + (word ?? "nothing"));
                        if (!string.IsNullOrEmpty(word)) { hit = pt; hw = word; break; }
                    }
                    if (hw == null) Diag.Step("hoverlive: no word under the probes, hover not driven");
                    else
                    {
                        // Grab keeps the last read for two seconds, and the probe above just filled
                        // it: wait it out so this hover does the real capture.
                        for (int i = 0; i < 22; i++) { Application.DoEvents(); System.Threading.Thread.Sleep(100); }
                        var sw = System.Diagnostics.Stopwatch.StartNew();
                        var task = app.DoLookupCheck(hit);
                        while (!task.IsCompleted && sw.ElapsedMilliseconds < 45000) { Application.DoEvents(); System.Threading.Thread.Sleep(10); }
                        Diag.Step("hoverlive: hover for '" + hw + "' finished=" + task.IsCompleted + " in " + sw.ElapsedMilliseconds + " ms");
                        if (task.IsFaulted && task.Exception != null) Diag.Step("hoverlive: faulted " + task.Exception.GetBaseException().Message);
                        for (int i = 0; i < 12; i++) { Application.DoEvents(); System.Threading.Thread.Sleep(40); }
                        var p2 = app.PopForCheck;
                        Diag.Step("hoverlive: popup visible=" + p2.Visible + " " + p2.Width + "x" + p2.Height + " at " + p2.Bounds);
                        try
                        {
                            var hb2 = new Bitmap(Math.Max(1, p2.Width), Math.Max(1, p2.Height));
                            p2.DrawToBitmap(hb2, new Rectangle(0, 0, p2.Width, p2.Height));
                            hb2.Save(System.IO.Path.Combine(System.IO.Path.GetDirectoryName(png), "hoverlive-popup.png"), System.Drawing.Imaging.ImageFormat.Png);
                            Diag.Step("hoverlive: popup shot saved");
                        }
                        catch (Exception ex) { Diag.Step("hoverlive: shot failed " + ex.Message); }
                        string last = "";
                        try { foreach (var line in File.ReadAllLines(Log.FilePath)) if (line.Contains("timings:")) last = line; } catch (Exception ex) { Diag.Step("hoverlive: log read failed " + ex.Message); }
                        Diag.Step("hoverlive: app timings -> " + (last.Length == 0 ? "none written" : last));
                    }
                }
                catch (Exception ex) { Diag.Step("hoverlive failed: " + ex); }
                finally { try { if (app != null) app.PopForCheck.Hide(); } catch { } }
            }
            if (Want("searchtiming"))
            {
                // What he feels: the time from the keystroke to the first card on screen, and to the
                // whole list, for one letter, three letters and a full word, plus a backspace.
                try
                {
                    var tw = System.Diagnostics.Stopwatch.StartNew();
                    while (Dicts.Busy && tw.ElapsedMilliseconds < 180000) { Application.DoEvents(); System.Threading.Thread.Sleep(50); }
                    Diag.Step("searchtiming: index ready after " + tw.ElapsedMilliseconds + " ms, entries " + Dicts.Count + ", old path=" + MainWindow.OldSearch);
                    Func<string, string, string> time = (label, q) =>
                    {
                        try { w.ClearQuery(); } catch { }
                        for (int i = 0; i < 6; i++) { Application.DoEvents(); System.Threading.Thread.Sleep(10); }
                        var sw = System.Diagnostics.Stopwatch.StartNew();
                        w.TypeQuery(q);
                        long first = -1, full = -1;
                        while (sw.ElapsedMilliseconds < 8000)
                        {
                            Application.DoEvents();
                            if (first < 0 && w.Drawn > 0) first = sw.ElapsedMilliseconds;
                            if (w.SearchDone) { full = sw.ElapsedMilliseconds; break; }
                            System.Threading.Thread.Sleep(2);
                        }
                        long all = -1;
                        if (full >= 0)
                        {
                            var sw2 = System.Diagnostics.Stopwatch.StartNew();
                            int total = 0;
                            try { total = w.FillAll(); } catch { }
                            all = sw2.ElapsedMilliseconds;
                            Diag.Step("searchtiming: " + label + " '" + q + "' first card " + first + " ms, list ready " + full
                                + " ms, all " + total + " cards built in " + all + " ms more, app said first " + w.MsFirstCard + " ms");
                        }
                        else Diag.Step("searchtiming: " + label + " '" + q + "' never finished");
                        return first + "|" + full + "|" + all;
                    };
                    foreach (var q in new[] { "c", "car", "carburetor" }) time("typed", q);
                    // Backspace: the same word twice, the second time from memory.
                    time("repeat", "car");
                    try
                    {
                        var mb = new Bitmap(w.Width, w.Height);
                        w.DrawToBitmap(mb, new Rectangle(0, 0, w.Width, w.Height));
                        mb.Save(System.IO.Path.Combine(System.IO.Path.GetDirectoryName(png), "search-results.png"), System.Drawing.Imaging.ImageFormat.Png);
                        Diag.Step("searchtiming: shot saved, count line '" + w.CountLine + "'");
                    }
                    catch (Exception ex) { Diag.Step("searchtiming: shot failed " + ex.Message); }
                }
                catch (Exception ex) { Diag.Step("searchtiming failed: " + ex); }
            }
            if (Want("design"))
            {
                // One word with several senses, drawn by the app: the same picture in the plain
                // dictionary form and, with HOVERDICT_CARDS=1, in the old card form.
                try
                {
                    var tw = System.Diagnostics.Stopwatch.StartNew();
                    while (Dicts.Busy && tw.ElapsedMilliseconds < 180000) { Application.DoEvents(); System.Threading.Thread.Sleep(50); }
                    w.StartPosition = FormStartPosition.Manual;
                    w.Location = new Point(0, 0);
                    w.Size = new Size(1044, 788);
                    w.Show();
                    for (int i = 0; i < 10; i++) { Application.DoEvents(); System.Threading.Thread.Sleep(40); }
                    w.ShotQuery("car");
                    for (int i = 0; i < 20; i++) { Application.DoEvents(); System.Threading.Thread.Sleep(50); }
                    var db = new Bitmap(w.Width, w.Height);
                    w.DrawToBitmap(db, new Rectangle(0, 0, w.Width, w.Height));
                    db.Save(png, System.Drawing.Imaging.ImageFormat.Png);
                    Diag.Step("design: shot saved plain=" + ResultView.Plain + ", cards " + w.Drawn + ", count line '" + w.CountLine + "'");
                }
                catch (Exception ex) { Diag.Step("design failed: " + ex); }
            }
            var sb = new System.Text.StringBuilder();
            sb.AppendLine("HoverDict " + App.Ver + " ui-check phase=" + phase);
            sb.AppendLine("dictionary entries: " + Dicts.Count);
            sb.AppendLine("window: " + w.Width + "x" + w.Height);
            try { File.AppendAllText(dump, "\r\n" + sb.ToString()); } catch { }
            Diag.Step("phase done");
            return 0;
        }
        catch (Exception ex)
        {
            try { File.WriteAllText(dump, "ui-check failed: " + ex); } catch { }
            return 1;
        }
    }
}

class IconBtn : Button
{
    public Color Tint = Color.FromArgb(60, 66, 80);
    public string IconName;
    public bool Hot, Active;

    public IconBtn()
    {
        SetStyle(ControlStyles.UserPaint | ControlStyles.AllPaintingInWmPaint | ControlStyles.OptimizedDoubleBuffer | ControlStyles.ResizeRedraw, true);
        FlatStyle = FlatStyle.Flat;
        FlatAppearance.BorderSize = 0;
        TabStop = false;
        Font = new Font("Segoe UI Emoji", 9f);
        ForeColor = Color.White;
        Cursor = Cursors.Hand;
    }

    protected override void OnMouseEnter(EventArgs e) { Hot = true; Invalidate(); base.OnMouseEnter(e); }
    protected override void OnMouseLeave(EventArgs e) { Hot = false; Invalidate(); base.OnMouseLeave(e); }

    protected override void OnPaint(PaintEventArgs e)
    {
        var g = e.Graphics;
        g.SmoothingMode = SmoothingMode.AntiAlias;
        g.Clear(Parent != null ? Parent.BackColor : Th.Bg);
        var c = Active ? Th.Accent : Tint;
        if (Hot) c = Color.FromArgb(Math.Min(255, c.R + 30), Math.Min(255, c.G + 30), Math.Min(255, c.B + 30));
        var r = new Rectangle(1, 1, Math.Max(2, Width - 3), Math.Max(2, Height - 3));
        Image img = null;
        if (!string.IsNullOrEmpty(IconName)) { try { img = Icons.Get(IconName, 24); } catch { } }
        if (img != null)
        {
            g.InterpolationMode = InterpolationMode.HighQualityBicubic;
            g.DrawImage(img, r);
            if (Hot || Active) using (var hi = new SolidBrush(Color.FromArgb(40, 255, 255, 255))) using (var hp = RRect(r, 7)) g.FillPath(hi, hp);
            return;
        }
        using (var path = RRect(r, 7))
        using (var br = new SolidBrush(c))
            g.FillPath(br, path);
        TextRenderer.DrawText(g, Text, Font, r, Color.White, TextFormatFlags.HorizontalCenter | TextFormatFlags.VerticalCenter | TextFormatFlags.NoPadding);
    }

    static GraphicsPath RRect(Rectangle r, int rad)
    {
        var p = new GraphicsPath();
        int d = rad * 2;
        if (d > r.Width) d = r.Width;
        if (d > r.Height) d = r.Height;
        p.AddArc(r.X, r.Y, d, d, 180, 90);
        p.AddArc(r.Right - d, r.Y, d, d, 270, 90);
        p.AddArc(r.Right - d, r.Bottom - d, d, d, 0, 90);
        p.AddArc(r.X, r.Bottom - d, d, d, 90, 90);
        p.CloseFigure();
        return p;
    }
}

class Popup : Form
{
    // Hiding from the hover's continuation is the same hazard as presenting from it.
    public new void Hide()
    {
        if (InvokeRequired)
        {
            try { BeginInvoke((Action)delegate { Hide(); }); }
            catch (Exception ex) { Log.Note("popup", "hide from another thread failed: " + ex.Message); }
            return;
        }
        base.Hide();
    }

    const int W = 360;
    Dictionary<string, string> tr;
    public Point Anchor;
    public bool Pinned;
    public bool UserPinned;
    public Action OnOpenMain;
    public Result Cur;
    Settings cfg = new Settings();
    DateTime cfgAt = DateTime.MinValue;
    public Func<string, Task> OnSearch;
    public Action<double> OnZoom;
    public Action OnSpeak;
    public Action OnSave;
    public double Zoom = 1.0;
    readonly Panel head = new Panel();
    readonly TextBox box = new TextBox();
    readonly Label lblCount = new Label();
    readonly IconBtn bSave = new IconBtn();
    IconBtn bWand;
    readonly Button bSpecial = new Button();
    public Func<bool> HoverOn;
    public Action OnToggleHover;
    readonly Panel scroll = new Panel();
    readonly ToolTip tt = new ToolTip { InitialDelay = 250, AutoPopDelay = 8000 };
    readonly FlowLayoutPanel flow = new FlowLayoutPanel();
    static Color Bg { get { return Th.Bg; } }
    static Color HeadC { get { return Th.Head; } }
    static Color PosC { get { return Th.Pos; } }
    static Color TransC { get { return Th.Trans; } }
    static Color Dim { get { return Th.Dim; } }
    static Color TextC { get { return Th.ResText; } }

    protected override bool ShowWithoutActivation => true;
    protected override CreateParams CreateParams
    {
        get { var cp = base.CreateParams; cp.ExStyle |= 0x80 | 0x8; return cp; }
    }

    public Popup()
    {
        FormBorderStyle = FormBorderStyle.None;
        ShowInTaskbar = false;
        TopMost = true;
        StartPosition = FormStartPosition.Manual;
        BackColor = Bg;
        Padding = new Padding(12);
        head.Size = new Size(W, 108);
        box.Location = new Point(0, 0);
        box.Size = new Size(W - 36, 30);
        box.Font = new Font("Segoe UI", 12f);
        box.BackColor = Color.FromArgb(46, 50, 60);
        box.ForeColor = Color.White;
        box.BorderStyle = BorderStyle.FixedSingle;
        box.KeyDown += (o, e) =>
        {
            if (e.KeyCode == Keys.Enter) { e.SuppressKeyPress = true; Pinned = true; if (OnSearch != null) OnSearch(box.Text); }
            else if (e.KeyCode == Keys.Escape) { e.SuppressKeyPress = true; Hide(); }
        };
        head.Controls.Add(box);
        IBtn("\u2715", Col(206, 72, 72), W - 30, 0, (o, e) => Hide(), "Close (Esc)");
        lblCount.AutoSize = true;
        lblCount.Location = new Point(W - 150, 9);
        lblCount.ForeColor = Dim;
        lblCount.Font = new Font("Segoe UI Semibold", 10f);
        head.Controls.Add(lblCount);
        bSave.Tint = Col(212, 158, 44);
        bSave.IconName = "star";
        bSave.Location = new Point(W - 30, 36);
        bSave.Size = new Size(30, 28);
        bSave.Click += (o, e) => { if (OnSave != null) OnSave(); };
        tt.SetToolTip(bSave, "Save this word to your words list");
        head.Controls.Add(bSave);
        IBtn("\U0001F50A", Col(40, 128, 226), W - 64, 36, (o, e) => { if (OnSpeak != null) OnSpeak(); }, "Pronounce the word");
        bWand = IBtn("\u2728", Col(126, 92, 216), W - 98, 36, (o, e) => { if (OnToggleHover != null) OnToggleHover(); RefreshWand(); }, "Magic wand: turn hover translation on or off");
        IBtn("\U0001F4CC", Col(120, 100, 190), W - 132, 36, (o, e) => { UserPinned = !UserPinned; }, "Pin: keep this panel open");
        IBtn("\u2922", Col(34, 148, 138), W - 166, 36, (o, e) => { if (OnOpenMain != null) OnOpenMain(); }, "Open in the main window");
        IBtn("A+", Col(92, 104, 126), W - 200, 36, (o, e) => SetZoom(Zoom + 0.1), "Bigger text (Ctrl + wheel)");
        IBtn("A\u2212", Col(92, 104, 126), W - 234, 36, (o, e) => SetZoom(Zoom - 0.1), "Smaller text (Ctrl + wheel)");
        IBtn("\U0001F4CB", Col(52, 140, 128), W - 268, 36, (o, e) => { try { if (Cur != null && !string.IsNullOrEmpty(Cur.Word)) Clipboard.SetText(Cur.Word); } catch { } }, "Copy the word");
        IBtn("\U0001F4C4", Col(96, 116, 140), W - 302, 36, (o, e) => { try { var t = Plain(Cur); if (t != null) Clipboard.SetText(t); } catch { } }, "Copy the definition");
        IBtn("\u21C4", Col(70, 90, 120), W - 336, 36, (o, e) =>
        {
            try { var s2 = Settings.Load(); s2.PopupCompact = !cfg.PopupCompact; s2.Save(); } catch (Exception ex) { Log.Err("popup-mode", ex); }
            try { cfg = Settings.Load(); } catch { }
            if (Cur != null) Present(Cur, Anchor, false);
        }, "Popup mode: the whole entry, or the meaning only");
        foreach (Control hc in head.Controls)
        {
            var hb = hc as Button;
            if (hb == null) continue;
            string tip = hb.Text == "\u2715" ? "Close (Esc)" : hb.Text == "\u2605" ? "Save this word" : hb.Text == "\U0001F50A" ? "Pronounce the word" : hb.Text == "\U0001F4CC" ? "Pin: keep this panel open" : hb.Text == "\u2922" ? "Open in the main window" : hb.Text == "A+" ? "Bigger text (Ctrl +)" : hb.Text == "A\u2212" ? "Smaller text (Ctrl -)" : null;
            if (tip != null) tt.SetToolTip(hb, tip);
        }
        StateChip(bKnown, "Known", VocabStore.Known, 0, 86, "I know this word");
        StateChip(bLearn, "To learn", VocabStore.ToLearn, 90, 86, "Mark this word for review (Review later)");
        StateChip(bNever, "Don't learn", VocabStore.DontLearn, 180, 86, "Never show this word again");
        StateChip(bSpecial, "Special", VocabStore.Special, 270, 84, "Special word");
        flow.FlowDirection = FlowDirection.TopDown;
        flow.WrapContents = false;
        flow.AutoSize = true;
        flow.AutoSizeMode = AutoSizeMode.GrowAndShrink;
        flow.BackColor = Bg;
        scroll.AutoScroll = true;
        scroll.BackColor = Bg;
        scroll.Controls.Add(flow);
        Controls.Add(scroll);
        Controls.Add(head);
        head.Dock = DockStyle.Top;
        scroll.Dock = DockStyle.Fill;
        scroll.BringToFront();
        MouseWheel += OnWheel;
        scroll.MouseWheel += OnWheel;
        flow.MouseWheel += OnWheel;
        KeyPreview = true;
        KeyDown += (o, e) =>
        {
            if (e.KeyCode == Keys.Escape) Hide();
            else if (e.Control && e.KeyCode == Keys.C) { e.SuppressKeyPress = true; try { if (Cur != null && !string.IsNullOrEmpty(Cur.Word)) Clipboard.SetText(Cur.Word); } catch { } }
            else if (e.Control && (e.KeyCode == Keys.Oemplus || e.KeyCode == Keys.Add)) SetZoom(Zoom + 0.15);
            else if (e.Control && (e.KeyCode == Keys.OemMinus || e.KeyCode == Keys.Subtract)) SetZoom(Zoom - 0.15);
        };
    }

    void OnWheel(object o, MouseEventArgs e)
    {
        if ((ModifierKeys & Keys.Control) != 0) SetZoom(Zoom + (e.Delta > 0 ? 0.1 : -0.1));
    }

    void SetZoom(double z)
    {
        Zoom = Math.Max(0.6, Math.Min(2.6, z));
        if (OnZoom != null) OnZoom(Zoom);
        if (Cur != null) Present(Cur, Anchor, false);
    }

    static Color Col(int r, int g, int b) { return Color.FromArgb(r, g, b); }

    static string Plain(Result r)
    {
        if (r == null) return null;
        var sb = new System.Text.StringBuilder();
        if (!string.IsNullOrEmpty(r.Word)) sb.AppendLine(r.Word);
        if (!string.IsNullOrEmpty(r.Translation)) sb.AppendLine(r.Translation);
        foreach (var e in r.Offline.Take(4)) if (e != null && !string.IsNullOrEmpty(e.Text)) sb.AppendLine(e.Text);
        var t = sb.ToString().Trim();
        return t.Length == 0 ? null : t;
    }

    // The popup's buttons draw the same PNG set the main window uses.
    static string PopIcon(string glyph)
    {
        switch (glyph)
        {
            case "\u2715": return "close";
            case "\U0001F50A": return "speak";
            case "\u2728": return "wand";
            case "\U0001F4CC": return "pin";
            case "\u2922": return "openmain";
            case "A+": return "aplus";
            case "A\u2212": return "aminus";
            case "\U0001F4CB": return "copyword";
            case "\U0001F4C4": return "copydef";
            case "\u21C4": return "mode";
            case "\u2606": case "\u2605": return "star";
            default: return null;
        }
    }

    IconBtn IBtn(string glyph, Color tint, int x, int y, EventHandler click, string tip)
    {
        var b = new IconBtn();
        b.Text = glyph;
        b.IconName = PopIcon(glyph);
        b.Tint = tint;
        b.Location = new Point(x, y);
        b.Size = new Size(30, 28);
        b.Click += click;
        if (!string.IsNullOrEmpty(tip)) tt.SetToolTip(b, tip);
        head.Controls.Add(b);
        return b;
    }

    public void RefreshWand()
    {
        try { if (bWand != null) bWand.Active = HoverOn != null && HoverOn(); } catch { }
    }

    Button Btn(string t, int x, int y, EventHandler click, Button reuse = null)
    {
        var b = reuse ?? new Button();
        b.Text = t;
        b.Location = new Point(x, y);
        b.Size = new Size(30, 28);
        b.FlatStyle = FlatStyle.Flat;
        b.FlatAppearance.BorderSize = 0;
        b.BackColor = Color.FromArgb(46, 50, 60);
        b.ForeColor = Color.White;
        b.Font = new Font("Segoe UI Emoji", 9f);
        b.TabStop = false;
        b.Click += click;
        return b;
    }

    // The usable width inside the scroll panel: the client width less the vertical scrollbar.
    int Avail()
    {
        int cw = scroll != null && scroll.ClientSize.Width > 60 ? scroll.ClientSize.Width : W - 24;
        // A fixed allowance: the system scrollbar width reads as zero on the build machine,
        // which left the content a few pixels wider than the panel and brought the
        // horizontal scrollbar back.
        int bar = Math.Max(20, SystemInformation.VerticalScrollBarWidth);
        return Math.Max(120, cw - bar - 6);
    }

    // The definition text colour from the settings, when the user picked one.
    Color Body()
    {
        try { if (!string.IsNullOrEmpty(cfg.PopColor)) return ColorTranslator.FromHtml(cfg.PopColor); } catch { }
        return TextC;
    }

    static string FirstMeaning(string text)
    {
        foreach (var raw in (text ?? "").Split('\n'))
        {
            var ln = raw.Trim();
            if (ln.Length == 0 || ln[0] == '=' || ln[0] == '"') continue;
            if (ln[0] == '[' && ln.IndexOf(']') > 0) { ln = ln.Substring(ln.IndexOf(']') + 1).Trim(); if (ln.Length == 0) continue; }
            return ln;
        }
        return "";
    }

    Label Mk(string t, float size, Color c, FontStyle st = FontStyle.Regular, int indent = 0)
    {
        bool rtl = Util.MostlyArabic(t);
        string fam = string.IsNullOrEmpty(cfg.PopFont) ? "Segoe UI" : cfg.PopFont;
        double scale = cfg.PopFontScale <= 0.2 ? 1.0 : cfg.PopFontScale;
        var f = new Font(fam, (float)(size * Zoom * scale), st);
        int w = Math.Max(80, Avail() - indent);
        var sz = TextRenderer.MeasureText(t, f, new Size(w, 0), TextFormatFlags.WordBreak | (rtl ? TextFormatFlags.RightToLeft : 0));
        var l = new Label { Text = t, Font = f, ForeColor = c, AutoSize = false, Width = w, Height = sz.Height + 6, Margin = new Padding(indent, 0, 0, 2), BackColor = Bg };
        if (rtl) l.RightToLeft = RightToLeft.Yes;
        l.MouseWheel += OnWheel;
        return l;
    }

    static Label Sep(int w)
    {
        return new Label { AutoSize = false, Width = w, Height = 1, BackColor = Th.Sep, Margin = new Padding(0, 4, 0, 6) };
    }

    void AddTr(string key, int indent)
    {
        string t;
        if (tr != null && key != null && tr.TryGetValue(key, out t)) flow.Controls.Add(Mk(t, 11.5f, TransC, FontStyle.Regular, indent));
    }

    void AddLines(string text)
    {
        foreach (var raw in text.Split('\n'))
        {
            var ln = raw.Trim();
            if (ln.Length == 0) continue;
            if (ln[0] == '[' && ln.IndexOf(']') > 0)
            {
                int c = ln.IndexOf(']');
                flow.Controls.Add(Mk(ln.Substring(0, c + 1), 10.5f, PosC, FontStyle.Bold, 14));
                var rest = ln.Substring(c + 1).Trim();
                if (rest.Length > 0) { AddRun(rest, 12f, 24); AddTr(rest, 34); }
            }
            else if (ln[0] == '=') flow.Controls.Add(Mk(ln, 10.5f, Dim, FontStyle.Regular, 24));
            else if (ln[0] == '"') { flow.Controls.Add(Mk(ln, 10.5f, Dim, FontStyle.Italic, 24)); AddTr(ln, 34); }
            else AddRun(ln, 12f, 14);
        }
    }

    // One line, one label. Splitting a mixed line into a label per script run put every run on its
    // own row and left the brackets on the wrong side; the label lays the runs out itself, in the
    // order the line reads, once the base direction is right.
    void AddRun(string text, float size, int pad)
    {
        try { flow.Controls.Add(Mk(text, size, Util.MostlyArabic(text) ? TransC : Body(), FontStyle.Regular, pad)); }
        catch { }
    }

    readonly Button bKnown = new Button(), bLearn = new Button(), bNever = new Button();
    public Action OnStateChanged;

    void StateChip(Button b, string text, string state, int x, int w, string tip)
    {
        b.Text = text;
        b.Location = new Point(x, 68);
        b.Size = new Size(w, 28);
        b.FlatStyle = FlatStyle.Flat;
        b.BackColor = Th.Field;
        b.ForeColor = Th.UiText;
        b.FlatAppearance.BorderColor = Th.Sep;
        b.Font = new Font("Segoe UI", 8.5f);
        b.Click += (o, e) =>
        {
            if (Cur == null) return;
            var lang = Vocab.LangOf(Cur.Word);
            var now = VocabStore.StateOf(Cur.Word, lang);
            VocabStore.SetState(Cur.Word, lang, now == state ? "" : state);
            RefreshChips();
            if (OnStateChanged != null) OnStateChanged();
        };
        tt.SetToolTip(b, tip);
        head.Controls.Add(b);
    }

    public void RefreshChips()
    {
        try
        {
            string st = Cur == null ? "" : VocabStore.StateOf(Cur.Word);
            bool saved = Cur != null && VocabStore.IsSaved(Cur.Word);
            Mark(bKnown, st == VocabStore.Known);
            Mark(bLearn, st == VocabStore.ToLearn);
            Mark(bNever, st == VocabStore.DontLearn);
            Mark(bSpecial, st == VocabStore.Special);
            bSave.Text = saved ? "\u2605" : "\u2606";
            bSave.Active = saved;
        }
        catch { }
    }

    static void Mark(Button b, bool on)
    {
        if (b == null) return;
        b.BackColor = on ? Th.Accent : Th.Field;
        b.ForeColor = on ? Color.White : Th.UiText;
    }

    protected override void OnShown(EventArgs e)
    {
        base.OnShown(e);
        // The first render happens before the popup has its final size, so the labels are
        // measured again here against the real scroll panel width.
        try { if (Cur != null) { var r = Cur; Present(r, Anchor, false); } } catch (Exception ex) { Log.Err("popup-shown", ex); }
    }

    // The hover path is async, so Present can arrive from a pool thread: a control built there cannot
    // be parented to this form, and WinForms throws. Every present and every hide goes through the
    // form's own thread.
    public void Present(Result r, Point anchor, bool reposition = true)
    {
        if (InvokeRequired)
        {
            try { BeginInvoke((Action)delegate { Present(r, anchor, reposition); }); }
            catch (Exception ex) { Log.Note("popup", "present from another thread failed: " + ex.Message); }
            return;
        }
        Cur = r;
        Anchor = anchor;
        // Present runs on the hover path, so it must not read the settings file twice a hover.
        if ((DateTime.UtcNow - cfgAt).TotalSeconds > 5) { try { cfg = Settings.Load(); } catch { } cfgAt = DateTime.UtcNow; }
        tr = r.Tr;
        if (!box.Focused) box.Text = r.Word;
        RefreshChips();
        RefreshWand();
        int n = r.Offline.Count + (r.Translation != null ? 1 : 0) + r.Defs.Count;
        lblCount.Text = r.Loading ? "..." : n + (n == 1 ? " match" : " matches");
        try { lblCount.Location = new Point(Math.Max(0, W - 42 - lblCount.PreferredWidth), 9); } catch { }
        // A lookup is written to the history in both popup modes.
        if (!string.IsNullOrEmpty(r.Word) && n > 0) History.Add(r.Word);
        scroll.SuspendLayout();
        flow.SuspendLayout();
        foreach (Control c in flow.Controls.Cast<Control>().ToList()) { flow.Controls.Remove(c); c.Dispose(); }
        if (cfg.PopupCompact)
        {
            // Meaning only: the word, its sound and the Arabic line.
            var firstC = r.Offline.FirstOrDefault();
            string headC = !string.IsNullOrEmpty(r.Word) ? r.Word : (firstC != null ? firstC.Head : "");
            if (!string.IsNullOrEmpty(headC)) flow.Controls.Add(Mk(headC, 16f, HeadC, FontStyle.Bold));
            if (!string.IsNullOrEmpty(r.Phonetic)) flow.Controls.Add(Mk(r.Phonetic, 10.5f, Dim));
            if (!string.IsNullOrEmpty(r.Translation)) flow.Controls.Add(Mk(r.Translation, 15f, TransC, FontStyle.Regular, 14));
            else if (firstC != null)
            {
                var m = FirstMeaning(firstC.Text);
                if (m.Length > 0) flow.Controls.Add(Mk(m, 12f, Util.IsArabic(m) ? TransC : Body()));
            }
            FitToContent(reposition);
            return;
        }
        // The popup is a small dictionary entry, not a card: the word bold at the top, the senses
        // under it, three at most because the space is short, and nothing drawn around them.
        var model = ResultView.Models(r).FirstOrDefault();
        if (model != null)
        {
            var hrow = new FlowLayoutPanel
            {
                FlowDirection = FlowDirection.LeftToRight,
                WrapContents = true,
                AutoSize = true,
                AutoSizeMode = AutoSizeMode.GrowAndShrink,
                MaximumSize = new Size(Math.Max(140, Avail()), 0),
                BackColor = Bg,
                Margin = new Padding(0, 0, 0, 4)
            };
            hrow.Controls.Add(Mk(model.Head, 15.5f, HeadC, FontStyle.Bold, 0));
            var phon = !string.IsNullOrEmpty(model.Phonetic) ? model.Phonetic : (r.Phonetic ?? "");
            if (!string.IsNullOrEmpty(phon)) hrow.Controls.Add(Mk(phon, 10.5f, Dim, FontStyle.Regular, 0));
            var posw = string.Join(", ", model.Senses.Select(x => x.Pos).Where(x => !string.IsNullOrEmpty(x)).Distinct());
            if (posw.Length > 0) hrow.Controls.Add(Mk(posw, 10.5f, PosC, FontStyle.Bold, 0));
            flow.Controls.Add(hrow);
            if (model.Senses.Count == 0 && string.IsNullOrEmpty(model.HeadAr))
                flow.Controls.Add(Mk(Dicts.EmptyLine(), 10f, Dim, FontStyle.Italic, 2));
            // Arabic from an entry that gave no English sense: under the headword, before the list.
            if (!string.IsNullOrEmpty(model.HeadAr)) flow.Controls.Add(Mk(model.HeadAr, 14f, TransC, FontStyle.Regular, 20));
            int si = 0;
            foreach (var sen in model.Senses.Take(3))
            {
                si++;
                if (!string.IsNullOrEmpty(sen.Text)) flow.Controls.Add(Mk(si + ".\u200E  " + sen.Text, 12f, Body(), FontStyle.Regular, 0));
                foreach (var a in sen.Ar) flow.Controls.Add(Mk(a, 14f, TransC, FontStyle.Regular, 20));
                if (!string.IsNullOrEmpty(sen.Example)) flow.Controls.Add(Mk("\u201C" + sen.Example + "\u201D", 11f, Dim, FontStyle.Italic, 28));
            }
            if (model.Senses.Count > 3)
                flow.Controls.Add(Mk("+ " + (model.Senses.Count - 3) + " more in the main window", 10f, Dim, FontStyle.Regular, 0));
            var src = string.Join(" \u00B7 ", model.Sources.Where(x => !string.IsNullOrEmpty(x)).Distinct());
            if (src.Length > 0) flow.Controls.Add(Mk(src, 9f, Dim, FontStyle.Regular, 0));
        }
        else if (!string.IsNullOrEmpty(r.Phonetic)) flow.Controls.Add(Mk(r.Phonetic, 10.5f, Dim));
        if (r.Translation != null) flow.Controls.Add(Mk(r.Translation, 15f, TransC, FontStyle.Regular, 0));
        foreach (var d in r.Defs)
        {
            var line = (!string.IsNullOrEmpty(d.Pos) ? d.Pos + ".  " : "") + d.Text;
            flow.Controls.Add(Mk(line, 12f, Body(), FontStyle.Regular, 0));
            AddTr(d.Text, 20);
            if (!string.IsNullOrEmpty(d.Example)) flow.Controls.Add(Mk("\u201C" + d.Example + "\u201D", 11f, Dim, FontStyle.Italic, 28));
        }
        if (r.Examples.Count > 0)
        {
            flow.Controls.Add(Sep(Avail()));
            flow.Controls.Add(Mk("Examples", 10.5f, PosC, FontStyle.Bold));
            foreach (var ex in r.Examples)
            {
                flow.Controls.Add(Mk(ex[0], 10.5f, TextC, FontStyle.Regular, 8));
                flow.Controls.Add(Mk(ex[1], 11f, TransC, FontStyle.Regular, 8));
            }
        }
        if (n == 0 && !r.Loading) flow.Controls.Add(Mk("No result (offline). Check the connection or add a dictionary.", 10.5f, Dim));
        FitToContent(reposition);
    }

    // Size the window to what it actually shows: a short entry gets a short popup, and only a long
    // one reaches the 560 px limit and scrolls.
    void FitToContent(bool reposition)
    {
        flow.ResumeLayout(true);
        var pref = flow.GetPreferredSize(Size.Empty);
        int sh = Math.Min(pref.Height + 4, 560);
        scroll.ResumeLayout(true);
        ClientSize = new Size(W + 24 + (pref.Height + 4 > 560 ? 20 : 0), 102 + sh + 24);
        Region = new Region(Round(new Rectangle(0, 0, Width, Height), 12));
        if (reposition)
        {
            var wa = Screen.FromPoint(Anchor).WorkingArea;
            int x = Anchor.X + 16, y = Anchor.Y + 22;
            if (x + Width > wa.Right) x = Anchor.X - Width - 16;
            if (y + Height > wa.Bottom) y = Anchor.Y - Height - 16;
            x = Math.Max(wa.Left, x);
            y = Math.Max(wa.Top, y);
            Location = new Point(x, y);
        }
        if (!Visible) Show();
    }

    static GraphicsPath Round(Rectangle r, int rad)
    {
        var p = new GraphicsPath();
        int d = rad * 2;
        p.AddArc(r.X, r.Y, d, d, 180, 90);
        p.AddArc(r.Right - d, r.Y, d, d, 270, 90);
        p.AddArc(r.Right - d, r.Bottom - d, d, d, 0, 90);
        p.AddArc(r.X, r.Bottom - d, d, d, 90, 90);
        p.CloseFigure();
        return p;
    }

    public void MarkSaved() { RefreshChips(); }
}

class App : ApplicationContext
{
    public static string Ver { get { var v = typeof(App).Assembly.GetName().Version; return v == null ? "0.0.0" : v.Major + "." + v.Minor + "." + v.Build; } }
    readonly Settings S = Settings.Load();
    readonly NotifyIcon tray = new NotifyIcon();
    readonly Popup pop = new Popup();
    readonly System.Windows.Forms.Timer tick = new System.Windows.Forms.Timer();
    Point last;
    DateTime since = DateTime.UtcNow;
    bool fired;
    int gen;
    object voice;
    MainWindow win;
    readonly System.Windows.Forms.Timer aux = new System.Windows.Forms.Timer();
    readonly Random rnd = new Random();
    DateTime lastRem = DateTime.Now;
    string lastClip = "", remWord = "";
    bool clipInit;
    Windows.Media.Playback.MediaPlayer player;

    public static bool StartupOn()
    {
        try
        {
            using (var k = Microsoft.Win32.Registry.CurrentUser.OpenSubKey(@"Software\Microsoft\Windows\CurrentVersion\Run"))
                return k != null && k.GetValue("HoverDict") != null;
        }
        catch { return false; }
    }

    public static void SetStartup(bool on)
    {
        try
        {
            using (var k = Microsoft.Win32.Registry.CurrentUser.OpenSubKey(@"Software\Microsoft\Windows\CurrentVersion\Run", true))
            {
                if (k == null) return;
                if (on) k.SetValue("HoverDict", "\"" + Environment.ProcessPath + "\"");
                else k.DeleteValue("HoverDict", false);
            }
        }
        catch { }
    }

    [System.Runtime.InteropServices.DllImport("user32.dll")]
    static extern short GetAsyncKeyState(int vk);

    public App()
    {
        if (S.DictFolders == null) S.DictFolders = new List<string>();
        var oldPal = Th.Snapshot();
        Th.Set(S.Theme, S.CustomBg, S.CustomAccent);
        Th.Recolor(pop, oldPal, Th.Snapshot());
        Th.Changed += old =>
        {
            Th.Recolor(pop, old, Th.Snapshot());
            if (pop.Visible && pop.Cur != null) pop.Present(pop.Cur, pop.Anchor, false);
        };
        Dicts.Roots = S.DictFolders;
        System.Threading.Tasks.Task.Run(() => { Dicts.Load(); Dicts.Dirty = true; });
        History.Load();
        try { VocabStore.Load(); } catch { }
        pop.Zoom = S.Zoom;
        pop.OnZoom = z => { S.Zoom = z; S.Save(); };
        pop.OnSpeak = () => Speak(pop.Cur);
        pop.OnSave = () => SaveWord(pop.Cur);
        pop.OnStateChanged = () => { try { win.RefreshStates(); } catch { } };
        pop.HoverOn = () => S.Enabled;
        pop.OnToggleHover = () => { S.Enabled = !S.Enabled; S.Save(); Rebuild(); };
        pop.OnOpenMain = () => { if (pop.Cur != null) win.Lookup(pop.Cur.Word); };
        win = new MainWindow(S, () => Rebuild(), () => { Dicts.Load(); Rebuild(); }, Speak, SaveWord, z => pop.Zoom = z);
        win.OnExportCsv = () => ExportCsv();
        win.OnImportList = () => ImportList();
        win.OnDiagnostics = () => { try { new DiagForm(S).Show(); } catch (Exception ex) { Log.Err("diag", ex); } };
        win.OnPause = () => { pauseUntil = DateTime.UtcNow.AddMinutes(30); Rebuild(); try { win.RefreshStates(); } catch { } };
        win.OnPacks = () => { try { using (var pmx = new PackManager(() => { Dicts.Load(); Rebuild(); })) pmx.ShowDialog(win); } catch (Exception ex) { Log.Err("packs", ex); } };
        win.HoverToggle = () => { S.Enabled = !S.Enabled; S.Save(); Rebuild(); try { pop.RefreshWand(); } catch { } try { win.RefreshStates(); } catch { } };
        pop.OnSearch = async t =>
        {
            var w = (t ?? "").Trim();
            if (w.Length == 0) return;
            int my = ++gen;
            pop.Present(new Result { Word = w, Loading = true }, pop.Anchor, false);
            var r = await Lookup.Run(w, S, new[] { w });
            if (my == gen) { pop.Present(r, pop.Anchor, false); if (r.Offline.Count + r.Defs.Count > 0 || r.Translation != null) History.Add(w); }
        };
        var appIcon = AppIcon();
        tray.Icon = appIcon;
        try { win.Icon = appIcon; } catch { }
        tray.Text = "HoverDict v" + Ver;
        tray.Visible = true;
        tray.MouseClick += (o, e) => { if (e.Button == MouseButtons.Left) win.ShowMain(); };
        Rebuild();
        Log.Note("start", "v" + Ver + " hover enabled=" + S.Enabled + " trigger=" + S.Trigger + " dwell=" + S.DwellMs + " ocr=" + S.Ocr + " dicts=" + Dicts.Count);
        tick.Interval = 50;
        tick.Tick += (o, e) => Tick();
        tick.Start();
        aux.Interval = 700;
        aux.Tick += (o, e) => Aux();
        aux.Start();
        tray.BalloonTipClicked += (o, e) => { if (!string.IsNullOrEmpty(remWord)) win.Lookup(remWord); };
        win.ShowMain();
        tray.ShowBalloonTip(4000, "HoverDict v" + Ver, "Hold Ctrl and rest the mouse on a word. Right-click the tray icon for options.", ToolTipIcon.Info);
    }

    static Icon AppIcon()
    {
        try
        {
            using (var st = typeof(Program).Assembly.GetManifestResourceStream("icon.ico"))
                if (st != null) return new Icon(st);
        }
        catch { }
        try
        {
            var p = Application.ExecutablePath;
            if (!string.IsNullOrEmpty(p) && File.Exists(p))
            {
                var ic = Icon.ExtractAssociatedIcon(p);
                if (ic != null) return ic;
            }
        }
        catch { }
        return SystemIcons.Application;
    }

    void Aux()
    {
        try
        {
            if (S.ClipWatch && Clipboard.ContainsText())
            {
                var t = (Clipboard.GetText() ?? "").Trim();
                if (!clipInit) { clipInit = true; lastClip = t; }
                else if (t != lastClip)
                {
                    lastClip = t;
                    if (t.Length > 0 && t.Length <= 40 && t.Split(' ').Length <= 4 && t.IndexOf('\n') < 0 && t.IndexOf('\r') < 0 && !t.StartsWith("http", StringComparison.OrdinalIgnoreCase))
                    {
                        var _ = ClipLookup(Util.Clean(t) ?? t);
                    }
                }
            }
            if (S.ReminderMin > 0 && (DateTime.Now - lastRem).TotalMinutes >= S.ReminderMin) { lastRem = DateTime.Now; Remind(); }
        }
        catch { }
    }

    async Task ClipLookup(string w)
    {
        int my = ++gen;
        var p = Cursor.Position;
        pop.Pinned = false;
        pop.Present(new Result { Word = w, Loading = true }, p, !pop.UserPinned);
        var r = await Lookup.Run(w, S, new[] { w });
        if (my != gen) return;
        pop.Present(r, p, !pop.UserPinned);
        if (r.Offline.Count + r.Defs.Count > 0 || r.Translation != null) History.Add(w);
    }

    void Remind()
    {
        var sf = Path.Combine(Settings.Dir, "saved.tsv");
        if (!File.Exists(sf)) return;
        var ls = File.ReadAllLines(sf).Select(l => l.TrimStart('\uFEFF').Split('\t')).Where(x => x.Length >= 2 && x[0].Length > 0).ToList();
        if (ls.Count == 0) return;
        var pick = ls[rnd.Next(ls.Count)];
        remWord = pick[0];
        var mean = pick[1];
        if (mean.Length > 180) mean = mean.Substring(0, 180) + "...";
        tray.ShowBalloonTip(9000, "Word reminder: " + pick[0], mean, ToolTipIcon.Info);
    }

    void Backup()
    {
        try
        {
            var dst = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.DesktopDirectory), "HoverDict-backup-" + DateTime.Now.ToString("yyyyMMdd-HHmm") + ".zip");
            using (var z = System.IO.Compression.ZipFile.Open(dst, System.IO.Compression.ZipArchiveMode.Create))
                foreach (var n in new[] { "saved.tsv", "history.tsv", "settings.json" })
                {
                    var f = Path.Combine(Settings.Dir, n);
                    if (File.Exists(f)) System.IO.Compression.ZipFileExtensions.CreateEntryFromFile(z, f, n);
                }
            tray.ShowBalloonTip(5000, "Backup saved", dst, ToolTipIcon.Info);
        }
        catch (Exception ex) { MessageBox.Show("Backup failed: " + ex.Message); }
    }

    void Restore()
    {
        using (var dlg = new OpenFileDialog { Filter = "HoverDict backup (*.zip)|*.zip" })
        {
            if (dlg.ShowDialog() != DialogResult.OK) return;
            try
            {
                using (var z = System.IO.Compression.ZipFile.OpenRead(dlg.FileName))
                    foreach (var en in z.Entries)
                    {
                        if (en.FullName != "saved.tsv" && en.FullName != "history.tsv") continue;
                        System.IO.Compression.ZipFileExtensions.ExtractToFile(en, Path.Combine(Settings.Dir, en.FullName), true);
                    }
                History.Load();
                MessageBox.Show("Restored favourites and history.");
            }
            catch (Exception ex) { MessageBox.Show("Restore failed: " + ex.Message); }
        }
    }

    void FlashCapture()
    {
        try
        {
            if (!S.ShowCaptureBox) return;
            var r = Grab.LastRect;
            if (r.Width < 8 || r.Height < 8) return;
            ControlPaint.DrawReversibleFrame(r, Color.White, FrameStyle.Dashed);
            var t = new System.Windows.Forms.Timer { Interval = 600 };
            t.Tick += (o, e) => { t.Stop(); t.Dispose(); try { ControlPaint.DrawReversibleFrame(r, Color.White, FrameStyle.Dashed); } catch { } };
            t.Start();
        }
        catch { }
    }

    void ExportCsv()
    {
        try
        {
            var all = VocabStore.All();
            var d = new SaveFileDialog { Filter = "CSV file (*.csv)|*.csv", FileName = "hoverdict-saved-words.csv" };
            if (d.ShowDialog() != DialogResult.OK) return;
            var sb = new System.Text.StringBuilder();
            sb.AppendLine("word,state,definition,lang,added");
            foreach (var v in all)
            {
                var def = (v.Def ?? "").Replace("\"", "\"\"").Replace("\r", " ").Replace("\n", " ");
                sb.AppendLine("\"" + (v.Word ?? "").Replace("\"", "\"\"") + "\",\"" + (v.State ?? "") + "\",\"" + def + "\",\"" + (v.Lang ?? "") + "\"," + v.Added);
            }
            File.WriteAllText(d.FileName, sb.ToString(), new System.Text.UTF8Encoding(true));
            MessageBox.Show("Exported " + all.Count + " words.");
        }
        catch (Exception ex) { Log.Err("export", ex); MessageBox.Show("Export failed: " + ex.Message); }
    }

    void ImportList()
    {
        try
        {
            var d = new OpenFileDialog { Filter = "Word list (*.txt;*.csv)|*.txt;*.csv|All files (*.*)|*.*" };
            if (d.ShowDialog() != DialogResult.OK) return;
            int n = 0;
            foreach (var raw in File.ReadAllLines(d.FileName))
            {
                var w = raw.Trim();
                if (w.Length == 0) continue;
                if (w.IndexOf(',') > 0) w = w.Split(',')[0].Trim().Trim('"');
                if (w.Length < 2 || w.Length > 40) continue;
                if (VocabStore.IsSaved(w)) continue;
                VocabStore.SetSaved(w, null, true);
                n++;
            }
            MessageBox.Show("Added " + n + " words to the saved list.");
            if (win != null) win.RefreshStates();
        }
        catch (Exception ex) { Log.Err("import", ex); MessageBox.Show("Import failed: " + ex.Message); }
    }

    bool TriggerDown()
    {
        switch (S.Trigger)
        {
            case "ctrl": return (GetAsyncKeyState(0x11) & 0x8000) != 0;
            case "alt": return (GetAsyncKeyState(0x12) & 0x8000) != 0;
            case "shift": return (GetAsyncKeyState(0x10) & 0x8000) != 0;
            default: return true;
        }
    }

    static double Dist(Point a, Point b) { return Math.Sqrt((a.X - b.X) * (a.X - b.X) + (a.Y - b.Y) * (a.Y - b.Y)); }

    bool lastLmb;
    DateTime pauseUntil = DateTime.MinValue;
    bool lastHot;

    void Tick()
    {
        var p = Cursor.Position;
        bool hot = (GetAsyncKeyState(0x11) & 0x8000) != 0 && (GetAsyncKeyState(0x12) & 0x8000) != 0 && (GetAsyncKeyState(0x44) & 0x8000) != 0;
        bool hotNow = hot && !lastHot;
        lastHot = hot;
        bool lmb = (GetAsyncKeyState(0x01) & 0x8000) != 0;
        bool click = lmb && !lastLmb;
        lastLmb = lmb;
        if (Dicts.Dirty) { Dicts.Dirty = false; Rebuild(); }
        if (Dicts.Busy) win.ShowLoadProgress();
        if (!pop.Visible) { pop.Pinned = false; pop.UserPinned = false; }
        else if (!pop.UserPinned)
        {
            bool inside = pop.Bounds.Contains(p);
            if (S.PanelMode == "click") { if (click && !inside) pop.Hide(); }
            else if (S.PanelMode == "auto")
            {
                if (pop.ContainsFocus) pop.Pinned = true;
                if (!pop.Pinned && !inside && Dist(p, pop.Anchor) > 60) pop.Hide();
            }
        }
        if (!S.Enabled) return;
        if (DateTime.UtcNow < pauseUntil) return;
        if (hotNow) { fired = true; var _q = DoLookup(p); return; }
        if (Dist(p, last) > 3) { last = p; since = DateTime.UtcNow; fired = false; return; }
        if (fired) return;
        if (pop.Visible && pop.Bounds.Contains(p) && S.Trigger == "none") return;
        if (!TriggerDown()) return;
        if ((DateTime.UtcNow - since).TotalMilliseconds < S.DwellMs) return;
        fired = true;
        var _ = DoLookup(p);
    }

    async Task DoLookup(Point p)
    {
        int my = ++gen;
        Ctx c = null;
        var swH = System.Diagnostics.Stopwatch.StartNew();
        // Something on screen within a frame or two of the dwell: the word is filled in when the
        // capture returns, and the card when the lookup does.
        try { pop.Pinned = false; pop.Present(new Result { Word = "", Loading = true }, p, !pop.UserPinned); } catch (Exception ex) { Log.Err("hover-show", ex); }
        long msShow = swH.ElapsedMilliseconds;
        Log.Note("hover", "start enabled=" + S.Enabled + " trigger=" + S.Trigger + " ocr=" + S.Ocr + " at " + p.X + "," + p.Y + " entries=" + Dicts.Count + " busy=" + Dicts.Busy);
        try { Grab.Avoid = pop.Visible ? pop.Bounds : Rectangle.Empty; } catch { }
        try { if (S.Ocr) c = await Grab.WordAt(p); } catch (Exception ex) { Log.Err("capture", ex); }
        try { Grab.Avoid = Rectangle.Empty; } catch { }
        if (c == null && Dist(Cursor.Position, p) <= 4)
        {
            // one quiet retry: a repaint, scroll or video frame can make the first grab unreadable
            await Task.Delay(160);
            if (my != gen || Dist(Cursor.Position, p) > 4) return;
            try { Grab.Avoid = pop.Visible ? pop.Bounds : Rectangle.Empty; } catch { }
            try { if (S.Ocr) c = await Grab.WordAt(p); } catch (Exception ex) { Log.Err("capture", ex); }
            try { Grab.Avoid = Rectangle.Empty; } catch { }
        }
        long msCap = swH.ElapsedMilliseconds - msShow;
        if (c == null) { Log.Note("hover", "capture: nothing under " + p.X + "," + p.Y + " after " + msCap + " ms"); try { pop.Hide(); } catch { } FlashCapture(); return; }
        Log.Note("hover", "capture: '" + c.Word + "' line=" + c.Line.Count + " idx=" + c.Idx);
        var word = Util.Clean(c.Word);
        if (word == null || my != gen) return;
        var phrases = new List<string>();
        var toks = c.Line.Select(x => Util.Clean(x) ?? "").ToList();
        for (int n = 3; n >= 2; n--)
            for (int st = Math.Max(0, c.Idx - n + 1); st <= c.Idx && st + n <= toks.Count; st++)
            {
                var seg = toks.Skip(st).Take(n).ToList();
                if (seg.Any(x => x.Length == 0)) continue;
                phrases.Add(string.Join(" ", seg));
            }
        pop.Pinned = false;
        pop.Present(new Result { Word = word, Loading = true }, p, !pop.UserPinned);
        var swHover = System.Diagnostics.Stopwatch.StartNew();
        Result r;
        try { r = await Lookup.Run(word, S, phrases.ToArray()); }
        catch (Exception ex)
        {
            Log.Err("hover-lookup", ex);
            pop.Present(new Result { Word = word, Translation = "Hover lookup failed: " + ex.Message }, p, !pop.UserPinned);
            return;
        }
        long msHoverLook = swHover.ElapsedMilliseconds;
        Log.Note("hover", "lookup '" + word + "' " + msHoverLook + " ms, entries " + r.Offline.Count + ", defs " + r.Defs.Count + ", phrases " + phrases.Count);
        Log.Note("hover", "timings: shown " + msShow + " ms, capture " + msCap + " ms, lookup " + msHoverLook + " ms, filled " + swH.ElapsedMilliseconds + " ms");
        Log.Note("hover", "capture split: screen " + Grab.LastShotMs + " ms, prep " + Grab.LastPrepMs + " ms, ocr " + Grab.LastOcrMs
            + " ms, stopped after engine '" + Grab.LastOcrBreak + "'");
        if (my != gen) return;
        pop.Present(r, p, !pop.UserPinned);
        Diag.Step("perf: hover '" + word + "' lookup " + msHoverLook + " ms, present "
            + (swHover.ElapsedMilliseconds - msHoverLook) + " ms, entries " + r.Offline.Count);
        if (r.Offline.Count + r.Defs.Count > 0 || r.Translation != null) History.Add(word);
    }

    // The check harness drives the hover exactly as the tray does, so the numbers it reads are the
    // app's own stopwatches: shown, capture, lookup, filled.
    internal Task DoLookupCheck(Point p) { return DoLookup(p); }
    internal MainWindow WinForCheck { get { return win; } }
    internal Popup PopForCheck { get { return pop; } }

    public static List<string> VoiceNames()
    {
        var l = new List<string>();
        try
        {
            dynamic v = Activator.CreateInstance(Type.GetTypeFromProgID("SAPI.SpVoice"));
            var vs = v.GetVoices();
            int n = vs.Count;
            for (int i = 0; i < n; i++) l.Add((string)vs.Item(i).GetDescription());
        }
        catch { }
        return l;
    }

    string FindAudio(string w)
    {
        var dir = S.AudioFolder;
        if (string.IsNullOrWhiteSpace(dir) || !Directory.Exists(dir)) return null;
        if (w.IndexOfAny(Path.GetInvalidFileNameChars()) >= 0) return null;
        string[] exts = { ".mp3", ".wav", ".ogg", ".wma", ".m4a", ".flac" };
        foreach (var e in exts)
        {
            var f = Path.Combine(dir, w + e);
            if (File.Exists(f)) return f;
        }
        try
        {
            foreach (var f in Directory.EnumerateFiles(dir, w + ".*", new EnumerationOptions { RecurseSubdirectories = true, IgnoreInaccessible = true, MatchCasing = MatchCasing.CaseInsensitive }))
                if (exts.Contains(Path.GetExtension(f).ToLowerInvariant())) return f;
        }
        catch { }
        return null;
    }

    void PlayUri(Uri u)
    {
        if (player == null) player = new Windows.Media.Playback.MediaPlayer();
        player.Source = Windows.Media.Core.MediaSource.CreateFromUri(u);
        player.Play();
    }

    void Speak(Result r)
    {
        if (r == null || string.IsNullOrEmpty(r.Word)) return;
        var w = r.Word;
        try { var f = FindAudio(w); if (f != null) { PlayUri(new Uri(f)); return; } } catch { }
        try { if (!string.IsNullOrEmpty(r.Audio)) { PlayUri(new Uri(r.Audio)); return; } } catch { }
        if (!string.IsNullOrWhiteSpace(S.TtsCommand))
        {
            try
            {
                var safe = new string(w.Where(ch => char.IsLetterOrDigit(ch) || ch == ' ' || ch == '\'' || ch == '-').ToArray());
                var psi = new System.Diagnostics.ProcessStartInfo("cmd.exe", "/c " + S.TtsCommand.Replace("{word}", safe)) { CreateNoWindow = true, UseShellExecute = false };
                System.Diagnostics.Process.Start(psi);
                return;
            }
            catch { }
        }
        try
        {
            if (voice == null) voice = Activator.CreateInstance(Type.GetTypeFromProgID("SAPI.SpVoice"));
            dynamic v = voice;
            if (!string.IsNullOrEmpty(S.Voice))
            {
                var vs = v.GetVoices();
                int n = vs.Count;
                for (int i = 0; i < n; i++)
                    if ((string)vs.Item(i).GetDescription() == S.Voice) { v.Voice = vs.Item(i); break; }
            }
            v.Rate = Math.Max(-10, Math.Min(10, S.SpeechRate));
            v.Speak(w, 3);
        }
        catch { }
    }

    void SaveWord(Result r)
    {
        if (r == null) return;
        try
        {
            Directory.CreateDirectory(Settings.Dir);
            string meaning = r.Translation ?? (r.Offline.Count > 0 ? r.Offline[0].Text : (r.Defs.Count > 0 ? r.Defs[0].Text : ""));
            meaning = (meaning ?? "").Replace("\n", " ");
            var sf = Path.Combine(Settings.Dir, "saved.tsv");
            bool have = VocabStore.IsSaved(r.Word) || (File.Exists(sf) && File.ReadLines(sf).Any(l => l.TrimStart('\uFEFF').Split('\t')[0].Equals(r.Word, StringComparison.OrdinalIgnoreCase)));
            VocabStore.SetSaved(r.Word, Vocab.LangOf(r.Word), !have, meaning);
            try
            {
                if (have)
                {
                    if (File.Exists(sf))
                    {
                        var keep = File.ReadLines(sf).Where(l => !l.TrimStart('\uFEFF').Split('\t')[0].Equals(r.Word, StringComparison.OrdinalIgnoreCase)).ToList();
                        File.WriteAllLines(sf, keep, new System.Text.UTF8Encoding(true));
                    }
                }
                else
                {
                    File.AppendAllText(sf, r.Word + "\t" + meaning + "\t" + DateTime.Now.ToString("yyyy-MM-dd") + "\r\n", new System.Text.UTF8Encoding(true));
                }
            }
            catch { }
            pop.MarkSaved();
            try { win.RefreshStates(); } catch { }
        }
        catch { }
    }

    ToolStripMenuItem Radio(string text, bool on, Action act)
    {
        var it = new ToolStripMenuItem(text) { Checked = on };
        it.Click += (o, e) => { act(); S.Save(); Rebuild(); };
        return it;
    }

    void Rebuild()
    {
        var m = new ContextMenuStrip();
        var ver = new ToolStripMenuItem("HoverDict v" + Ver) { Enabled = false };
        m.Items.Add(ver);
        var openMain = new ToolStripMenuItem("Open HoverDict", null, (o, e) => win.ShowMain());
        openMain.Font = new Font(openMain.Font, FontStyle.Bold);
        m.Items.Add(openMain);
        m.Items.Add(Radio("Enabled", S.Enabled, () => S.Enabled = !S.Enabled));
        if (DateTime.UtcNow < pauseUntil)
        {
            var res = new ToolStripMenuItem("Hover paused - resume now");
            res.Click += (o, e) => { pauseUntil = DateTime.MinValue; Rebuild(); };
            m.Items.Add(res);
        }
        else
        {
            var pause = new ToolStripMenuItem("Pause hover");
            pause.DropDownItems.Add(new ToolStripMenuItem("10 minutes", null, (o, e) => { pauseUntil = DateTime.UtcNow.AddMinutes(10); Rebuild(); }));
            pause.DropDownItems.Add(new ToolStripMenuItem("30 minutes", null, (o, e) => { pauseUntil = DateTime.UtcNow.AddMinutes(30); Rebuild(); }));
            pause.DropDownItems.Add(new ToolStripMenuItem("1 hour", null, (o, e) => { pauseUntil = DateTime.UtcNow.AddHours(1); Rebuild(); }));
            m.Items.Add(pause);
        }
        var trig = new ToolStripMenuItem("Trigger key");
        trig.DropDownItems.Add(Radio("Hold Ctrl", S.Trigger == "ctrl", () => S.Trigger = "ctrl"));
        trig.DropDownItems.Add(Radio("Hold Alt", S.Trigger == "alt", () => S.Trigger = "alt"));
        trig.DropDownItems.Add(Radio("Hold Shift", S.Trigger == "shift", () => S.Trigger = "shift"));
        trig.DropDownItems.Add(Radio("Hover only (no key)", S.Trigger == "none", () => S.Trigger = "none"));
        m.Items.Add(trig);
        var lang = new ToolStripMenuItem("Translate to");
        foreach (var kv in new[] { new[] { "ar", "Arabic" }, new[] { "en", "English" }, new[] { "fr", "French" }, new[] { "es", "Spanish" }, new[] { "de", "German" }, new[] { "tr", "Turkish" }, new[] { "ru", "Russian" } })
        {
            var code = kv[0];
            lang.DropDownItems.Add(Radio(kv[1], S.Target == code, () => S.Target = code));
        }
        m.Items.Add(lang);
        var dw = new ToolStripMenuItem("Hover delay");
        foreach (var ms in new[] { 250, 450, 700, 1000 }) { var v = ms; dw.DropDownItems.Add(Radio(v + " ms", S.DwellMs == v, () => S.DwellMs = v)); }
        m.Items.Add(dw);
        m.Items.Add(Radio("Use online sources (optional)", S.Online, () => S.Online = !S.Online));
        m.Items.Add(Radio("Compact window", S.Compact, () => { S.Compact = !S.Compact; win.RefreshMode(); }));
        m.Items.Add(new ToolStripSeparator());
        var open = new ToolStripMenuItem("Open dictionaries folder");
        open.Click += (o, e) => { Dicts.Load(); Directory.CreateDirectory(Dicts.DirPath); System.Diagnostics.Process.Start("explorer.exe", Dicts.DirPath); };
        m.Items.Add(open);
        var reload = new ToolStripMenuItem("Reload dictionaries (" + Dicts.Count + " entries)");
        reload.Click += (o, e) => { Dicts.Load(); Rebuild(); };
        m.Items.Add(reload);
        var saved = new ToolStripMenuItem("Open saved words");
        saved.Click += (o, e) =>
        {
            var f = Path.Combine(Settings.Dir, "saved.tsv");
            if (File.Exists(f)) System.Diagnostics.Process.Start(new System.Diagnostics.ProcessStartInfo(f) { UseShellExecute = true });
        };
        m.Items.Add(saved);
        var exp = new ToolStripMenuItem("Export saved words to CSV...");
        exp.Click += (o, e) => ExportCsv();
        m.Items.Add(exp);
        var imp = new ToolStripMenuItem("Import a word list...");
        imp.Click += (o, e) => ImportList();
        m.Items.Add(imp);
        var clr = new ToolStripMenuItem("Clear lookup history");
        clr.Click += (o, e) =>
        {
            if (MessageBox.Show("Clear the lookup history?", "HoverDict", MessageBoxButtons.YesNo) == DialogResult.Yes)
            {
                History.Clear();
                if (win != null) win.RefreshStates();
                Rebuild();
            }
        };
        m.Items.Add(clr);
        var diag = new ToolStripMenuItem("Diagnostics...");
        diag.Click += (o, e) => { try { var f = new DiagForm(S); f.Show(); } catch (Exception ex) { Log.Err("diagnostics", ex); } };
        m.Items.Add(diag);
        m.Items.Add(Radio("Look up copied text (clipboard popup)", S.ClipWatch, () => { S.ClipWatch = !S.ClipWatch; clipInit = false; }));
        var rem = new ToolStripMenuItem("Word reminder (from favourites)");
        foreach (var mins in new[] { 0, 30, 60, 120, 240 })
        {
            var mv = mins;
            rem.DropDownItems.Add(Radio(mv == 0 ? "Off" : mv < 60 ? mv + " minutes" : (mv / 60) + " hour(s)", S.ReminderMin == mv, () => { S.ReminderMin = mv; lastRem = DateTime.Now; }));
        }
        m.Items.Add(rem);
        var bk = new ToolStripMenuItem("Back up favourites and history to Desktop (zip)");
        bk.Click += (o, e) => Backup();
        m.Items.Add(bk);
        var rs = new ToolStripMenuItem("Restore favourites and history from backup...");
        rs.Click += (o, e) => Restore();
        m.Items.Add(rs);
        m.Items.Add(new ToolStripSeparator());
        var run = Microsoft.Win32.Registry.CurrentUser.OpenSubKey(@"Software\Microsoft\Windows\CurrentVersion\Run", true);
        bool on = run != null && run.GetValue("HoverDict") != null;
        var startup = new ToolStripMenuItem("Start with Windows") { Checked = on };
        startup.Click += (o, e) =>
        {
            try
            {
                if (on) run.DeleteValue("HoverDict", false);
                else run.SetValue("HoverDict", "\"" + Environment.ProcessPath + "\"");
            }
            catch { }
            Rebuild();
        };
        m.Items.Add(startup);
        var about = new ToolStripMenuItem("About");
        about.Click += (o, e) => MessageBox.Show("HoverDict v" + Ver + "\r\nHover translate dictionary. Works offline.\r\n\r\nData and licences:\r\n- Wiktionary data via kaikki.org, Arabic and English editions (CC BY-SA 4.0)\r\n- Tatoeba sentence pairs, contributors (CC BY 2.0 FR)\r\n- Arabic WordNet via Open Multilingual Wordnet (CC BY-SA 3.0)\r\n- CMU Pronouncing Dictionary (BSD, Carnegie Mellon University)\r\n- WordNet 3.0, Princeton University (WordNet licence)\r\n- Optional online: dictionaryapi.dev, MyMemory, Tatoeba (CC BY 2.0 FR)\r\n\r\nData folder: " + Settings.Dir, "About HoverDict");
        m.Items.Add(about);
        var exit = new ToolStripMenuItem("Exit");
        exit.Click += (o, e) => { tray.Visible = false; Application.Exit(); };
        m.Items.Add(exit);
        tray.ContextMenuStrip = m;
        try
        {
            var st = !S.Enabled ? "hover off" : (DateTime.UtcNow < pauseUntil ? "paused" : "hover on");
            var tip = "HoverDict v" + Ver + " - " + st + " - " + Dicts.Count + " entries";
            tray.Text = tip.Length > 63 ? tip.Substring(0, 63) : tip;
        }
        catch { }
    }
}

class DiagForm : Form
{
    readonly Settings S;
    readonly TextBox txt = new TextBox();
    readonly CheckBox cb = new CheckBox();
    string extra = "";

    public DiagForm(Settings s)
    {
        S = s;
        Text = "HoverDict diagnostics";
        Size = new Size(720, 560);
        StartPosition = FormStartPosition.CenterScreen;
        BackColor = Color.FromArgb(30, 33, 40);
        ForeColor = Color.White;
        Font = new Font("Segoe UI", 10f);
        txt.Multiline = true;
        txt.ReadOnly = true;
        txt.ScrollBars = ScrollBars.Vertical;
        txt.Dock = DockStyle.Fill;
        txt.BackColor = Color.FromArgb(24, 26, 32);
        txt.ForeColor = Color.White;
        txt.BorderStyle = BorderStyle.None;
        txt.Font = new Font("Consolas", 10f);
        var bar = new Panel { Dock = DockStyle.Bottom, Height = 84, BackColor = Color.FromArgb(38, 42, 51) };
        cb.Text = "Show the capture area when nothing is read";
        cb.Location = new Point(10, 8);
        cb.Size = new Size(420, 24);
        cb.ForeColor = Color.White;
        cb.Checked = S.ShowCaptureBox;
        cb.CheckedChanged += (o, e) => { S.ShowCaptureBox = cb.Checked; S.Save(); };
        bar.Controls.Add(cb);
        bar.Controls.Add(Mk("Test capture now", 10, (o, e) => Test()));
        bar.Controls.Add(Mk("Copy report", 160, (o, e) => { try { Clipboard.SetText(txt.Text); } catch { } }));
        bar.Controls.Add(Mk("Open log", 310, (o, e) => Open(Log.FilePath)));
        bar.Controls.Add(Mk("Open data folder", 460, (o, e) => Open(Settings.Dir)));
        Controls.Add(txt);
        Controls.Add(bar);
        Fill();
    }

    static Button Mk(string t, int x, EventHandler h)
    {
        var b = new Button { Text = t, Location = new Point(x, 42), Size = new Size(142, 30), FlatStyle = FlatStyle.Flat, ForeColor = Color.White, BackColor = Color.FromArgb(52, 120, 246) };
        b.FlatAppearance.BorderSize = 0;
        b.Click += h;
        return b;
    }

    static void Open(string p)
    {
        try
        {
            if (!File.Exists(p)) { MessageBox.Show("Nothing there yet:\r\n" + p); return; }
            System.Diagnostics.Process.Start(new System.Diagnostics.ProcessStartInfo(p) { UseShellExecute = true });
        }
        catch { }
    }

    async void Test()
    {
        try
        {
            var p = Cursor.Position;
            extra += "\r\n--- test capture at " + p.X + "," + p.Y + " ---\r\n";
            txt.Text = Report() + extra;
            var c = await Grab.WordAt(p);
            extra += c == null
                ? "nothing read (area " + Grab.LastRect.Width + "x" + Grab.LastRect.Height + ")\r\n"
                : "word: " + c.Word + "\r\nline: " + string.Join(" ", c.Line) + "\r\n";
            txt.Text = Report() + extra;
        }
        catch (Exception ex)
        {
            extra += "test failed: " + ex.Message + "\r\n";
            txt.Text = Report() + extra;
        }
    }

    string Report()
    {
        var sb = new System.Text.StringBuilder();
        var langs = Grab.EngineLangs();
        sb.AppendLine("HoverDict v" + App.Ver);
        sb.AppendLine("Screen text reader languages: " + (langs.Count == 0 ? "(none installed - Windows language pack missing)" : string.Join(", ", langs)));
        sb.AppendLine("Dictionary entries: " + Dicts.Count);
        sb.AppendLine("Saved words: " + VocabStore.All().Count);
        sb.AppendLine("Hover: " + (S.Enabled ? "on" : "off") + ", trigger " + S.Trigger + ", delay " + S.DwellMs + " ms, OCR " + (S.Ocr ? "on" : "off"));
        sb.AppendLine("Last capture: " + (Grab.LastAt == DateTime.MinValue ? "none yet" : Grab.LastAt.ToString("HH:mm:ss") + "  word \"" + Grab.LastWord + "\"  area " + Grab.LastRect.Width + "x" + Grab.LastRect.Height));
        sb.AppendLine("Last line read: " + (string.IsNullOrEmpty(Grab.LastText) ? "-" : Grab.LastText));
        sb.AppendLine("Settings: " + Path.Combine(Settings.Dir, "settings.json"));
        sb.AppendLine("Log: " + Log.FilePath + (string.IsNullOrEmpty(Log.Last) ? "" : "   last: " + Log.Last));
        return sb.ToString();
    }

    void Fill() { txt.Text = Report(); }
}
