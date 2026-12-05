using System;
using System.Collections.Generic;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.Drawing.Imaging;
using System.IO;
using System.Linq;
using System.Net;
using System.Net.Http;
using System.Text;
using System.Text.Json;
using System.Xml;
using System.Xml.Linq;
using System.Threading.Tasks;
using System.Windows.Forms;
using Windows.Globalization;
using Windows.Graphics.Imaging;
using Windows.Media.Ocr;
using Windows.Storage.Streams;

public class Settings
{
    public bool Enabled { get; set; } = true;
    public string Trigger { get; set; } = "ctrl";
    public int Schema { get; set; } = 0;
    public int DwellMs { get; set; } = 450;
    public string Target { get; set; } = "ar";
    public bool Ocr { get; set; } = true;
    public bool Online { get; set; } = false;
    public string PanelMode { get; set; } = "auto";
    public bool TranslateSentences { get; set; } = false;
    public double Zoom { get; set; } = 1.0;
    public List<string> DictFolders { get; set; } = new List<string>();
    public bool Compact { get; set; } = false;
    public bool PopupCompact { get; set; } = false;
    public string PopFont { get; set; } = "Segoe UI";
    public double PopFontScale { get; set; } = 1.0;
    public string PopColor { get; set; } = "";
    public bool AutoSpeak { get; set; } = true;
    public string Theme { get; set; } = "dark";
    public string CustomBg { get; set; } = "#1E2128";
    public string CustomAccent { get; set; } = "#3478F6";
    public string Voice { get; set; } = "";
    public int SpeechRate { get; set; } = 0;
    public int ReminderMin { get; set; } = 0;
    public bool ClipWatch { get; set; } = false;
    public string AudioFolder { get; set; } = "";
    public string TtsCommand { get; set; } = "";
    public bool ShowCaptureBox { get; set; } = false;
    public List<string> Pins { get; set; } = new List<string>();
    public List<string> RecentPaths { get; set; } = new List<string>();
    public int WinX { get; set; } = int.MinValue;
    public int WinY { get; set; } = int.MinValue;
    public int WinW { get; set; } = 0;
    public int WinH { get; set; } = 0;
    public Settings Offline() { var s = (Settings)MemberwiseClone(); s.Online = false; s.TranslateSentences = false; return s; }

    public static string Dir => Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData), "HoverDict");

    public static Settings Load()
    {
        try
        {
            var p = Path.Combine(Dir, "settings.json");
            if (File.Exists(p))
            {
                var s = JsonSerializer.Deserialize<Settings>(File.ReadAllText(p)) ?? new Settings();
                if (s.Schema < 2) { if (s.Trigger == "none") s.Trigger = "ctrl"; s.Schema = 2; }
                return s;
            }
        }
        catch { }
        return new Settings { Schema = 2 };
    }

    public void Save()
    {
        try
        {
            Directory.CreateDirectory(Dir);
            File.WriteAllText(Path.Combine(Dir, "settings.json"), JsonSerializer.Serialize(this, new JsonSerializerOptions { WriteIndented = true }));
        }
        catch { }
    }
}

public static class Th
{
    public static string Name = "dark";
    public static Color Bg, Side, Field, Tool, Dim, UiText, Sep, Card, Head, Pos, Trans, ResText;
    public static readonly Color Accent = Color.FromArgb(52, 120, 246);
    public static event Action<Color[]> Changed;

    static Th() { Set("dark", null, null); }

    static Color C(int r, int g, int b) { return Color.FromArgb(r, g, b); }

    static Color Shift(Color c, int n)
    {
        Func<int, int> k = v => Math.Max(0, Math.Min(255, v + n));
        return Color.FromArgb(k(c.R), k(c.G), k(c.B));
    }

    static Color Parse(string s, Color def)
    {
        try { if (!string.IsNullOrEmpty(s)) return ColorTranslator.FromHtml(s); } catch { }
        return def;
    }

    public static Color[] Snapshot() { return new[] { Bg, Side, Field, Tool, Dim, UiText, Sep, Card }; }

    public static bool WindowsLight()
    {
        try
        {
            using (var k = Microsoft.Win32.Registry.CurrentUser.OpenSubKey(@"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"))
            {
                var v = k == null ? null : k.GetValue("AppsUseLightTheme");
                return v is int && (int)v == 1;
            }
        }
        catch { return false; }
    }

    public static void Set(string name, string customBg, string customAccent)
    {
        if (name == "auto") name = WindowsLight() ? "light" : "dark";
        Name = name ?? "dark";
        if (Name == "light")
        {
            Bg = C(246, 247, 249); Side = C(232, 235, 240); Field = C(228, 232, 238); Tool = C(238, 241, 245); Dim = C(112, 120, 134);
            UiText = C(40, 48, 62); Sep = C(214, 220, 230); Card = C(255, 255, 255);
            Head = C(0, 95, 190); Pos = C(0, 120, 200); Trans = C(35, 100, 70); ResText = C(50, 58, 72);
        }
        else if (Name == "verbace")
        {
            Bg = C(236, 241, 247); Side = C(222, 230, 240); Field = C(225, 231, 239); Tool = C(244, 247, 251); Dim = C(112, 120, 134);
            UiText = C(40, 48, 62); Sep = C(212, 220, 232); Card = C(255, 255, 255);
            Head = C(30, 100, 190); Pos = C(190, 178, 100); Trans = C(40, 52, 70); ResText = C(50, 58, 72);
        }
        else if (Name == "custom")
        {
            var bg = Parse(customBg, C(30, 33, 40));
            var acc = Parse(customAccent, Accent);
            bool dark = bg.GetBrightness() < 0.5f;
            int s = dark ? 1 : -1;
            Bg = bg; Side = Shift(bg, -7); Field = Shift(bg, 15 * s); Tool = Shift(bg, 4 * s); Sep = Shift(bg, 26 * s);
            Card = Shift(bg, dark ? 8 : 12);
            Dim = dark ? C(140, 146, 160) : C(112, 120, 134);
            UiText = dark ? C(255, 255, 255) : C(40, 48, 62);
            ResText = dark ? C(225, 228, 235) : C(50, 58, 72);
            Trans = dark ? C(152, 215, 130) : C(40, 100, 70);
            Head = acc; Pos = acc;
        }
        else
        {
            Name = "dark";
            Bg = C(30, 33, 40); Side = C(24, 26, 32); Field = C(46, 50, 60); Tool = C(34, 37, 45); Dim = C(140, 146, 160);
            UiText = C(255, 255, 255); Sep = C(55, 60, 72); Card = C(38, 42, 51);
            Head = C(255, 200, 87); Pos = C(97, 175, 239); Trans = C(152, 215, 130); ResText = C(225, 228, 235);
        }
    }

    public static void Apply(string name, string customBg, string customAccent)
    {
        var old = Snapshot();
        Set(name, customBg, customAccent);
        var h = Changed;
        if (h != null) h(old);
    }

    static Color Map(Color c, Color[] o, Color[] n)
    {
        int a = c.ToArgb();
        for (int i = 0; i < o.Length; i++) if (o[i].ToArgb() == a) return n[i];
        return c;
    }

    public static void Recolor(Control root, Color[] o, Color[] n)
    {
        int acc = Accent.ToArgb();
        Action<Control> go = null;
        go = c =>
        {
            bool onAccent = c.BackColor.ToArgb() == acc;
            c.BackColor = Map(c.BackColor, o, n);
            if (!onAccent) c.ForeColor = Map(c.ForeColor, o, n);
            foreach (Control k in c.Controls) go(k);
        };
        go(root);
    }
}

public class Entry { public string Dict; public string Head; public string Text; public string Example; }
public class Ctx { public string Word; public List<string> Line = new List<string>(); public int Idx; }
public class DefItem { public string Pos; public string Text; public string Example; }

public class Result
{
    public string Word;
    public string Phonetic;
    public string Lemma;
    public string Translation;
    public bool Arabic;
    public bool Loading;
    public string Audio;
    public Dictionary<string, string> Tr = new Dictionary<string, string>();
    public List<Entry> Offline = new List<Entry>();
    public List<string[]> Examples = new List<string[]>();
    public List<DefItem> Defs = new List<DefItem>();
}

public static class Diag
{
    public static string Path;
    public static void Step(string s) { try { if (Path != null) System.IO.File.AppendAllText(Path, s + "\r\n"); } catch { } }
}

public static class Util
{
    public static bool IsArabic(string s)
    {
        if (string.IsNullOrEmpty(s)) return false;
        foreach (var c in s) if (c >= 0x0600 && c <= 0x06FF) return true;
        return false;
    }

    // Which way a line reads: a line that is mostly Arabic is laid out right to left, a line that
    // is mostly English keeps its brackets and stops left to right even when an Arabic word sits
    // inside it. Choosing per line, not per character, is what stops "(Egyptian)" from turning
    // into "Egyptian)" and jumping to the other side.
    public static bool MostlyArabic(string s)
    {
        if (string.IsNullOrEmpty(s)) return false;
        int ar = 0, lat = 0;
        foreach (var c in s)
        {
            if (c >= 0x0600 && c <= 0x06FF) ar++;
            else if ((c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z')) lat++;
        }
        return ar > lat;
    }

    public static bool IsLatin(string s)
    {
        foreach (var c in s) if (char.IsLetter(c)) return c <= 0x24F;
        return false;
    }

    public static string Norm(string s)
    {
        var sb = new System.Text.StringBuilder();
        foreach (var c in s.Trim())
        {
            if ((c >= 0x064B && c <= 0x065F) || c == 0x0670 || c == 0x0640) continue;
            sb.Append(char.ToLowerInvariant(c));
        }
        return sb.ToString();
    }

    public static string Clean(string raw)
    {
        if (string.IsNullOrWhiteSpace(raw)) return null;
        var sb = new System.Text.StringBuilder();
        foreach (var c in raw.Trim())
        {
            if (char.IsLetter(c) || (c >= 0x064B && c <= 0x065F) || c == '\'' || c == '\u2019' || c == '-') sb.Append(c);
            else if (sb.Length > 0) break;
        }
        var w = sb.ToString().Trim('\'', '\u2019', '-');
        return w.Length >= 2 && w.Length <= 40 ? w : null;
    }

    public static IEnumerable<string> Stems(string word)
    {
        var w = word.ToLowerInvariant();
        yield return w;
        if (IsArabic(w))
        {
            var n = Norm(w);
            foreach (var pre in new[] { "\u0648\u0627\u0644", "\u0628\u0627\u0644", "\u0643\u0627\u0644", "\u0641\u0627\u0644", "\u0644\u0644", "\u0627\u0644", "\u0648", "\u0628", "\u0644" })
                if (n.StartsWith(pre) && n.Length > pre.Length + 1) yield return n.Substring(pre.Length);
            yield break;
        }
        if (w.EndsWith("ies") && w.Length > 4) yield return w.Substring(0, w.Length - 3) + "y";
        if (w.EndsWith("es") && w.Length > 3) yield return w.Substring(0, w.Length - 2);
        if (w.EndsWith("s") && w.Length > 3) yield return w.Substring(0, w.Length - 1);
        if (w.EndsWith("ing") && w.Length > 5)
        {
            yield return w.Substring(0, w.Length - 3);
            yield return w.Substring(0, w.Length - 3) + "e";
        }
        if (w.EndsWith("ed") && w.Length > 4)
        {
            yield return w.Substring(0, w.Length - 2);
            yield return w.Substring(0, w.Length - 1);
        }
        if (w.EndsWith("ly") && w.Length > 4) yield return w.Substring(0, w.Length - 2);
    }
}

public static class Dicts
{
    static Dictionary<string, List<Entry>> map = new Dictionary<string, List<Entry>>();
    public static int Count;
    public static bool CacheUsed;
    public static string DirPath => Path.Combine(Settings.Dir, "dicts");
    public static string PackRoot => Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData), "VidLingoDictionaries", "packs");

    static void Add(Dictionary<string, List<Entry>> m, string k, string text, string dict, string example = null)
    {
        var key = Util.Norm(k);
        if (key.Length == 0 || string.IsNullOrWhiteSpace(text)) return;
        addedN++;
        if (!m.TryGetValue(key, out var l)) m[key] = l = new List<Entry>();
        l.Add(new Entry { Dict = dict, Head = k.Trim(), Text = text, Example = example });
    }

    public static List<string> Roots = new List<string>();
    public static volatile bool Dirty;
    static readonly object lk = new object();
    static readonly List<FileSystemWatcher> watchers = new List<FileSystemWatcher>();
    static System.Threading.Timer deb;
    static string watchKey = "";

    public static void Load()
    {
        lock (lk) { LoadCore(); Watch(); }
    }

    public static List<string> Files()
    {
        var list = new List<string>();
        try { Directory.CreateDirectory(DirPath); list.AddRange(Directory.GetFiles(DirPath)); } catch { }
        foreach (var r in Roots.ToList())
        {
            try
            {
                if (!Directory.Exists(r)) continue;
                foreach (var f in Directory.EnumerateFiles(r, "*", new EnumerationOptions { RecurseSubdirectories = true, IgnoreInaccessible = true }))
                {
                    var e = Path.GetExtension(f).ToLowerInvariant();
                    if (e == ".dict" || e == ".dz" || e == ".dct" || e == ".dic" || e == ".bgl" || e == ".mdx" || e == ".lsd" || e == ".ld2" || e == ".ldx" || e == ".dsl" || e == ".ifo" || e == ".xdxf" || e == ".tsv" || e == ".csv" || e == ".sqlite" || e == ".sqlite3" || e == ".dictdb" || e == ".json" || f.EndsWith(".dsl.dz", StringComparison.OrdinalIgnoreCase)) list.Add(f);
                }
            }
            catch { }
        }
        try { var pr = PackRoot; if (Directory.Exists(pr)) foreach (var pf in Directory.EnumerateFiles(pr, "*.ifo", SearchOption.AllDirectories)) list.Add(pf); } catch { }
        try
        {
            var dl = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.UserProfile), "Downloads");
            if (Directory.Exists(dl))
                foreach (var f in Directory.EnumerateFiles(dl, "*", new EnumerationOptions { RecurseSubdirectories = false, IgnoreInaccessible = true }))
                {
                    var e = Path.GetExtension(f).ToLowerInvariant();
                    if (e == ".ifo" || e == ".mdx" || e == ".dsl" || e == ".dz" || e == ".xdxf" || e == ".tsv") list.Add(f);
                }
        }
        catch { }
        var full = new List<string>(list.Count);
        var seenPath = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
        foreach (var f in list) { try { var fp2 = Path.GetFullPath(f); if (seenPath.Add(fp2)) full.Add(fp2); } catch { } }
        return full.OrderBy(x => x, StringComparer.OrdinalIgnoreCase).ToList();
    }

    static void Watch()
    {
        var roots = new List<string> { DirPath };
        roots.AddRange(Roots);
        try { Directory.CreateDirectory(PackRoot); roots.Add(PackRoot); } catch { }
        var key = string.Join("|", roots);
        if (key == watchKey) return;
        watchKey = key;
        foreach (var w in watchers) { try { w.Dispose(); } catch { } }
        watchers.Clear();
        foreach (var r in roots)
        {
            try
            {
                if (!Directory.Exists(r)) continue;
                var w = new FileSystemWatcher(r);
                w.IncludeSubdirectories = true;
                w.NotifyFilter = NotifyFilters.FileName | NotifyFilters.LastWrite | NotifyFilters.DirectoryName | NotifyFilters.Size;
                FileSystemEventHandler h = (o, e) => Kick();
                w.Created += h; w.Changed += h; w.Deleted += h;
                w.Renamed += (o, e) => Kick();
                w.EnableRaisingEvents = true;
                watchers.Add(w);
            }
            catch { }
        }
    }

    static void Kick()
    {
        lock (lk)
        {
            if (deb == null) deb = new System.Threading.Timer(st => { try { Load(); Dirty = true; } catch { } }, null, System.Threading.Timeout.Infinite, System.Threading.Timeout.Infinite);
            deb.Change(2500, System.Threading.Timeout.Infinite);
        }
    }

    static string[] sortedKeys;
    static string[] phraseKeys;
    static Dictionary<string, List<string>> phraseIndex;

    static int Lev(string s, string t, int max)
    {
        int n = s.Length, mm = t.Length;
        var prev = new int[mm + 1];
        var cur = new int[mm + 1];
        for (int j = 0; j <= mm; j++) prev[j] = j;
        for (int i = 1; i <= n; i++)
        {
            cur[0] = i;
            int rowMin = cur[0];
            for (int j = 1; j <= mm; j++)
            {
                int cost = s[i - 1] == t[j - 1] ? 0 : 1;
                cur[j] = Math.Min(Math.Min(prev[j] + 1, cur[j - 1] + 1), prev[j - 1] + cost);
                if (cur[j] < rowMin) rowMin = cur[j];
            }
            if (rowMin > max) return max + 1;
            var tmp = prev; prev = cur; cur = tmp;
        }
        return prev[mm];
    }

    public static List<Entry> Suggest(string w, int n)
    {
        var k = Util.Norm(w);
        var a = sortedKeys;
        var mp = map;
        var res = new List<Entry>();
        if (a == null || k.Length < 3 || k.Length > 30) return res;
        var first = k.Substring(0, 1);
        int lo = Array.BinarySearch(a, first, StringComparer.Ordinal);
        if (lo < 0) lo = ~lo;
        var best = new List<KeyValuePair<int, string>>();
        for (int i = lo; i < a.Length && a[i].StartsWith(first, StringComparison.Ordinal); i++)
        {
            var c = a[i];
            if (Math.Abs(c.Length - k.Length) > 2 || c == k) continue;
            int d = Lev(k, c, 2);
            if (d <= 2) best.Add(new KeyValuePair<int, string>(d, c));
        }
        foreach (var kv in best.OrderBy(x => x.Key).ThenBy(x => Math.Abs(x.Value.Length - k.Length)).ThenBy(x => x.Value, StringComparer.Ordinal).Take(n))
        {
            List<Entry> v;
            if (!mp.TryGetValue(kv.Value, out v) || v.Count == 0) continue;
            var t = v[0].Text;
            if (t.Length > 160) t = t.Substring(0, 160) + "...";
            res.Add(new Entry { Dict = "Did you mean?", Head = v[0].Head, Text = t });
        }
        return res;
    }

    public static List<Entry> PhrasesWith(string w, int n)
    {
        var k = Util.Norm(w);
        var idx = phraseIndex;
        var mp = map;
        var res = new List<Entry>();
        if (k.Length < 2) return res;
        var pat = " " + k + " ";
        var cand = new List<string>();
        var seen = new HashSet<string>(StringComparer.Ordinal);
        if (idx != null)
        {
            foreach (var tok in k.Split(' '))
            {
                if (tok.Length < 2) continue;
                List<string> l;
                if (!idx.TryGetValue(tok, out l)) continue;
                foreach (var c in l)
                {
                    if (c.Length > 70 || c == k || seen.Contains(c)) continue;
                    if ((" " + c + " ").Contains(pat)) { seen.Add(c); cand.Add(c); }
                }
            }
        }
        foreach (var c in cand.OrderBy(x => x.Length).ThenBy(x => x, StringComparer.Ordinal).Take(n))
        {
            List<Entry> v;
            if (!mp.TryGetValue(c, out v) || v.Count == 0) continue;
            var t = v[0].Text;
            if (t.Length > 200) t = t.Substring(0, 200) + "...";
            res.Add(new Entry { Dict = "Phrases and sentences with \"" + w + "\"", Head = v[0].Head, Text = t });
        }
        return res;
    }

    static List<string> PrefixKeys(string q, int n)
    {
        var k = Util.Norm(q);
        var a = sortedKeys;
        var res = new List<string>();
        if (a == null || k.Length == 0) return res;
        int lo = Array.BinarySearch(a, k, StringComparer.Ordinal);
        if (lo < 0) lo = ~lo;
        for (int i = lo; i < a.Length && a[i].StartsWith(k, StringComparison.Ordinal); i++)
        {
            if (a[i] != k) res.Add(a[i]);
            if (res.Count >= n * 6) break;
        }
        return res.OrderBy(x => x.Length).ThenBy(x => x, StringComparer.Ordinal).Take(n).ToList();
    }

    public static List<string> PrefixWords(string q, int n)
    {
        var m = map;
        return PrefixKeys(q, n).Select(x => m[x][0].Head).ToList();
    }

    public static List<Entry> PrefixEntries(string q, int n)
    {
        var m = map;
        var l = new List<Entry>();
        foreach (var k in PrefixKeys(q, n)) { List<Entry> v; if (m.TryGetValue(k, out v) && v.Count > 0) l.Add(v[0]); }
        return l;
    }

    // Loading runs off the UI thread, one file at a time and in parallel across files. A file
    // whose length and modified time match its cached copy is read back instead of parsed, so
    // the second start of the app does no MDX work at all. While the files are still coming in,
    // the index published so far is searchable and the window says what is left.
    public static volatile bool Busy;
    // True once this start has the headword index on disk: the first start of a fresh install has
    // none, so the window says the index is being prepared instead of looking stuck.
    public static volatile bool HeadwordsReady;
    public static volatile string BusyFile = "";
    public static volatile int BusyDone;
    public static volatile int BusyTotal;

    // A first start of a fresh install has no headword index on disk yet, so a word can only be
    // found once a file has been parsed. One quiet line in the interface language says the index is
    // being built, so a slow first start reads as working rather than stuck.
    // A card with no sense line yet: while the load is running it says the entry is still coming;
    // once every file is in it says plainly that the installed dictionaries have nothing for it,
    // so no card can sit on "loading" for good.
    public static string EmptyLine()
    {
        // The loading line lives only as long as the load: once every file is in, a card with nothing
        // to show says so plainly, so no card can sit on "loading" for good.
        if (Busy) return "loading the entry\u2026";
        return "no definition in the installed dictionaries";
    }

    public static string IndexLine()
    {
        return "Building the index\u2026 (" + BusyDone + " of " + BusyTotal + ")";
    }

    static string NameFor(string f)
    {
        var name = Path.GetFileNameWithoutExtension(f);
        if (name.StartsWith("builtin-wordnet")) name = "WordNet 3.0";
        else if (name.StartsWith("builtin-awn")) name = "Arabic WordNet (CC BY-SA 3.0)";
        else if (name.StartsWith("builtin-cmudict")) name = "CMUdict pronunciation (BSD)";
        else if (name.StartsWith("builtin-wiktionary-enwikt-idioms")) name = "Idioms and phrases (English Wiktionary, CC BY-SA)";
        else if (name.StartsWith("builtin-wiktionary-enwikt-usage")) name = "Usage examples (English Wiktionary, CC BY-SA)";
        else if (name.StartsWith("builtin-wiktionary-enwikt")) name = "English Wiktionary translations (CC BY-SA)";
        else if (name.StartsWith("builtin-wiktionary")) name = "Wiktionary (CC BY-SA)";
        else if (name.StartsWith("builtin-tatoeba")) name = "Tatoeba EN-AR (CC BY 2.0 FR)";
        return name;
    }

    static void SeedFiles()
    {
        var readme = Path.Combine(DirPath, "README.txt");
        if (File.Exists(readme)) return;
        File.WriteAllText(readme, "Put dictionary files here, then use the tray menu: Reload dictionaries.\r\n\r\n.tsv / .txt / .csv : one entry per line, word TAB meaning (csv: word,meaning). Use \\n for a line break.\r\n.json : {\"word\": \"meaning\", ...}\r\nLines starting with # are ignored. Any number of files, Arabic supported.\r\n");
        File.WriteAllText(Path.Combine(DirPath, "sample.tsv"), "hello\tمرحبا\r\nserendipity\tمصادفة سعيدة\r\nكتاب\tbook\r\n", new System.Text.UTF8Encoding(true));
    }

    static void LoadCore()
    {
        try { System.Threading.Thread.CurrentThread.Priority = System.Threading.ThreadPriority.BelowNormal; } catch { }
        // A blocking gen2 collection while the parsers allocate hundreds of thousands of strings is
        // what froze the window for a quarter to half a second mid-load. Sustained low latency asks
        // for background collection instead, so the window keeps drawing while files are read.
        var oldLat = System.Runtime.GCSettings.LatencyMode;
        try { System.Runtime.GCSettings.LatencyMode = System.Runtime.GCLatencyMode.SustainedLowLatency; } catch { }
        lock (report) report.Clear();
        Busy = true; HeadwordsReady = false; BusyDone = 0; BusyTotal = 0; BusyFile = "";
        lock (pubLock) lastPub = 0;
        var sw = System.Diagnostics.Stopwatch.StartNew();
        try
        {
            try { Directory.CreateDirectory(DirPath); EnsureBuiltin(); } catch { }
            try { SeedFiles(); } catch { }
            var files = Files();
            files = OrderByValue(files);
            BusyTotal = files.Count;
            Diag.Step("perf: index files " + files.Count);
            string fp = "";
            try { fp = Fingerprint(files); } catch { }
            bool quick = false;
            if (fp.Length > 0)
            {
                var qk = TryKeys(fp);
                if (qk != null && qk.Length > 0)
                {
                    var qm = new Dictionary<string, List<Entry>>(qk.Length);
                    // A headword with no text yet: the card shows the word and says the entry is still
                    // loading, and the real entries replace this list the moment the file lands.
                    for (int qi = 0; qi < qk.Length; qi++) qm[qk[qi]] = new List<Entry>(1) { new Entry { Dict = "", Head = qk[qi], Text = "" } };
                    lock (pubLock) { pubMap = qm; lastPub = 0; Count = qm.Count; }
                    map = qm; sortedKeys = qk; quick = true; HeadwordsReady = true;
                    Diag.Step("perf: headword index " + qk.Length + " keys at " + sw.ElapsedMilliseconds + " ms");
                }
            }
            if (fp.Length > 0)
            {
                var mc = new Dictionary<string, List<Entry>>();
                if (TryCache(mc, fp))
                {
                    CacheUsed = true;
                    Finish(mc);
                    Diag.Step("perf: index cache hit " + sw.ElapsedMilliseconds + " ms, entries " + Count);
                    return;
                }
                Diag.Step("perf: index cache miss at " + sw.ElapsedMilliseconds + " ms, file " + (File.Exists(CachePath) ? "present" : "absent") + ", fingerprint " + fp.Length + " chars");
            }
            var parts = new Dictionary<string, List<Entry>>[files.Count];
            lock (pubLock)
            {
                if (!quick) { pubMap = new Dictionary<string, List<Entry>>(); Count = 0; }
                lastPub = 0;
            }
            // One core stays free so a keystroke never queues behind a parse.
            int dop = Math.Max(2, Math.Min(Math.Max(files.Count, 1), Math.Max(2, Environment.ProcessorCount - 1)));
            System.Threading.Tasks.Parallel.For(0, files.Count, new System.Threading.Tasks.ParallelOptions { MaxDegreeOfParallelism = dop }, i =>
            {
                // The parse threads sit below the window's thread, so a keystroke never waits behind a
                // file being decompressed. Without this the window went 270 to 460 ms without pumping
                // a message while the big files were being read.
                try { System.Threading.Thread.CurrentThread.Priority = System.Threading.ThreadPriority.BelowNormal; } catch { }
                var f = files[i];
                var name = NameFor(f);
                var part = new Dictionary<string, List<Entry>>();
                var sig = Signature(f);
                bool tat = Path.GetFileName(f).StartsWith("builtin-tatoeba", StringComparison.OrdinalIgnoreCase);
                bool hit = false;
                if (sig.Length > 0) { try { hit = TryBlob(FileCachePath(f), sig, part); } catch { hit = false; } }
                if (hit)
                {
                    if (tat) { try { LoadExPool(sig); } catch { } }
                    lock (report) report.Add(Path.GetFileName(f) + " | cache | read back from the index cache");
                }
                else
                {
                    part.Clear();
                    try { ParseFile(f, name, part); } catch (Exception ex) { Diag.Step("perf: parse failed " + Path.GetFileName(f) + ": " + ex.Message); }
                    try { if (sig.Length > 0) { var cp = FileCachePath(f); if (cp != null) SaveBlob(cp, sig, part); } }
                    catch (Exception ex) { Log.Note("cache", "write failed for " + Path.GetFileName(f) + ": " + ex.Message); }
                    if (tat) { try { SaveExPool(sig); } catch (Exception ex) { Log.Note("cache", "write failed for the example pool: " + ex.Message); } }
                }
                parts[i] = part;
                BusyFile = name;
                BusyDone = BusyDone + 1;
                Diag.Step("perf: file ready " + name + " " + part.Count + " keys at " + sw.ElapsedMilliseconds + " ms" + (hit ? " (cache)" : ""));
                Publish(part, sw);
            });
            var m = pubMap ?? new Dictionary<string, List<Entry>>();
            try { LoadPacks(m); } catch { }
            try { AttachExamples(m); } catch { }
            try { lock (report) File.WriteAllText(Path.Combine(Settings.Dir, "dictionary-report.txt"), "File | detected format | status\r\n" + string.Join("\r\n", report) + "\r\n"); } catch { }
            Finish(m);
            Diag.Step("perf: index ready " + sw.ElapsedMilliseconds + " ms, entries " + Count);
            if (fp.Length > 0) SaveKeys(fp, sortedKeys);
            try { if (fp.Length > 0 && m.Count > 0) SaveCache(m, fp); }
            catch (Exception ex) { Log.Note("cache", "write failed for the index: " + ex.Message); }
        }
        finally
        {
            try { System.Runtime.GCSettings.LatencyMode = oldLat; } catch { }
            Busy = false; BusyFile = "";
            // Results computed while the files were still coming in are missing whatever had not
            // landed yet, so they are dropped here: the next keystroke fills the entry in.
            try { global::Lookup.ClearCache(); } catch { }
        }
    }

    // The order files are read in is the order the index fills up. English to Arabic first, then
    // Arabic WordNet, so a keystroke three hundred milliseconds into a cold start already has a real
    // answer instead of an empty list.
    static int FileRank(string f)
    {
        var n = Path.GetFileName(f).ToLowerInvariant();
        if (n.StartsWith("builtin-wiktionary-en-ar")) return 0;
        if (n.StartsWith("builtin-awn")) return 1;
        if (n.StartsWith("builtin-wiktionary-enwikt-en-ar")) return 2;
        if (n.StartsWith("builtin-tatoeba")) return 3;
        if (n.EndsWith(".mdx")) return 4;
        if (n.EndsWith(".dsl") || n.EndsWith(".dsl.dz") || n.EndsWith(".ifo") || n.EndsWith(".xdxf")) return 5;
        if (n.StartsWith("builtin-cmudict") || n.StartsWith("builtin-wordnet") || n.StartsWith("builtin-wiktionary-enwikt-idioms") || n.StartsWith("builtin-wiktionary-enwikt-usage")) return 7;
        if (n.StartsWith("builtin") || n == "readme.txt" || n == "sample.tsv") return 8;
        return 6;
    }

    static List<string> OrderByValue(List<string> files)
    {
        try
        {
            return files.Select((f, i) => new { f, i, r = FileRank(f) })
                        .OrderBy(x => x.r).ThenBy(x => x.i)
                        .Select(x => x.f).ToList();
        }
        catch { return files; }
    }

    static void MergeOne(Dictionary<string, List<Entry>> into, Dictionary<string, List<Entry>> part)
    {
        if (part == null) return;
        foreach (var kv in part)
        {
            List<Entry> l;
            if (into.TryGetValue(kv.Key, out l))
            {
                if (IsPending(l)) { into[kv.Key] = kv.Value; continue; }
                var nl = new List<Entry>(l); nl.AddRange(kv.Value); into[kv.Key] = nl;
            }
            else into[kv.Key] = kv.Value;
        }
    }

    // Headwords whose entry text has not arrived yet. The headword index is on screen within about a
    // tenth of a second, so a keystroke finds the word at once and the card says the entry is still
    // loading instead of showing an empty list.
    public static bool IsPending(List<Entry> l)
    {
        return l != null && l.Count == 1 && (l[0].Dict ?? "").Length == 0 && (l[0].Text ?? "").Length == 0;
    }

    static string KeysCachePath { get { var d = CacheDir; return d == null ? null : Path.Combine(d, "keys.cache"); } }

    static void SaveKeys(string fp, string[] keys)
    {
        try
        {
            var p = KeysCachePath;
            if (p == null || keys == null || keys.Length == 0) return;
            var dir = Path.GetDirectoryName(p);
            if (!string.IsNullOrEmpty(dir)) Directory.CreateDirectory(dir);
            var tmp = p + ".tmp";
            using (var fs = new FileStream(tmp, FileMode.Create, FileAccess.Write, FileShare.None, 1 << 20))
            using (var bw = new BinaryWriter(fs, System.Text.Encoding.UTF8))
            {
                bw.Write("HDKY1");
                bw.Write(fp);
                bw.Write(keys.Length);
                foreach (var k in keys) bw.Write(k);
            }
            try { File.Move(tmp, p, true); } catch { try { File.Copy(tmp, p, true); File.Delete(tmp); } catch { } }
            Diag.Step("perf: headword index saved, " + keys.Length + " keys");
        }
        catch (Exception ex) { Log.Note("cache", "keys write failed: " + ex.Message); }
    }

    static string[] TryKeys(string fp)
    {
        try
        {
            var p = KeysCachePath;
            if (p == null || !File.Exists(p)) return null;
            using (var ms = new MemoryStream(File.ReadAllBytes(p)))
            using (var br = new BinaryReader(ms, System.Text.Encoding.UTF8))
            {
                if (br.ReadString() != "HDKY1") return null;
                if (br.ReadString() != fp) return null;
                int n = br.ReadInt32();
                if (n <= 0 || n > 5000000) return null;
                var keys = new string[n];
                for (int i = 0; i < n; i++) keys[i] = br.ReadString();
                return keys;
            }
        }
        catch (Exception ex) { Log.Note("cache", "keys read failed: " + ex.Message); return null; }
    }

    static readonly object pubLock = new object();
    static long lastPub;
    static Dictionary<string, List<Entry>> pubMap;

    // Make what has arrived searchable without waiting for the rest. The file's entries are merged
    // in as soon as that file is done; rebuilding the key list and the phrase index on top of them
    // is what costs about two seconds, so it is throttled.
    static void Publish(Dictionary<string, List<Entry>> part, System.Diagnostics.Stopwatch sw)
    {
        lock (pubLock)
        {
            MergeOne(pubMap, part);
            // The first file to land is published at once: that is the difference between typing at
            // 200 ms and finding nothing, and typing at 200 ms and finding a dictionary.
            if (lastPub != 0 && sw.ElapsedMilliseconds - lastPub < 200) return;
            lastPub = sw.ElapsedMilliseconds;
            if (pubMap.Count == 0) return;
            // Only the headword map is swapped while the files are still coming in. Sorting the keys
            // and building the phrase token index costs about two seconds, and doing that on every
            // publish is what made typing wait behind the loader. The full index is built once, when
            // the last file is in.
            map = pubMap;
            Count += part.Values.Sum(v => v.Count);
            Diag.Step("perf: partial index " + pubMap.Count + " keys at " + sw.ElapsedMilliseconds + " ms, entries " + Count);
        }
    }

    static void ParseFile(string f, string name, Dictionary<string, List<Entry>> m)
    {
        var ext = Path.GetExtension(f).ToLowerInvariant();
        if (ext == ".json")
        {
            using (var d = JsonDocument.Parse(File.ReadAllText(f)))
            {
                if (d.RootElement.ValueKind == JsonValueKind.Object)
                    foreach (var p in d.RootElement.EnumerateObject())
                        Add(m, p.Name, p.Value.ValueKind == JsonValueKind.String ? p.Value.GetString() : p.Value.ToString(), name);
            }
        }
        else if (ext == ".dsl" || f.EndsWith(".dsl.dz", StringComparison.OrdinalIgnoreCase)) LoadDsl(m, f, name);
        else if (ext == ".ifo") LoadStar(m, f, name);
        else if (ext == ".sqlite" || ext == ".sqlite3" || ext == ".db" || ext == ".dictdb") LoadSqlite(m, f, name);
        else if (ext == ".xdxf" || ext == ".xml") LoadXdxf(m, f, name);
        else if (ext == ".dict" || ext == ".dz" || ext == ".dct" || ext == ".dic" || ext == ".bgl" || ext == ".mdx" || ext == ".lsd" || ext == ".ld2" || ext == ".ldx") LoadOther(m, f, name);
        else if (ext == ".tsv" || ext == ".txt" || ext == ".csv")
        {
            bool tat = Path.GetFileName(f).StartsWith("builtin-tatoeba", StringComparison.OrdinalIgnoreCase);
            foreach (var line in File.ReadLines(f))
            {
                if (line.Length == 0 || line[0] == '#') continue;
                int i = line.IndexOf('\t');
                if (i < 0 && ext == ".csv") i = line.IndexOf(',');
                if (i <= 0) continue;
                var key = line.Substring(0, i).Trim();
                var val = line.Substring(i + 1).Trim().Replace("\\n", "\n");
                if (tat) { TatLine(m, key, val, name); continue; }
                Add(m, key, val, name);
            }
        }
    }

    static string Signature(string f)
    {
        try { var fi = new FileInfo(f); return "hd6|" + fi.Length + "|" + fi.LastWriteTimeUtc.Ticks; }
        catch { return ""; }
    }

    // The index cache lives in local app data: it is rebuilt from the dictionaries in seconds and
    // must never travel with a roaming profile.
    static string CacheDir
    {
        get
        {
            try { return Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "HoverDict", "index-cache"); }
            catch { return Path.Combine(Settings.Dir, "index-cache"); }
        }
    }

    static string CachePath { get { return Path.Combine(CacheDir, "index.cache"); } }
    // Where the index cache actually lives, for the self test and the diagnostics window.
    public static string CacheFilePath { get { return CachePath; } }

    static string FileCachePath(string f)
    {
        try
        {
            using (var sha = System.Security.Cryptography.SHA1.Create())
            {
                var h = sha.ComputeHash(System.Text.Encoding.UTF8.GetBytes(Path.GetFullPath(f).ToLowerInvariant()));
                var sb = new System.Text.StringBuilder();
                foreach (var b in h) sb.Append(b.ToString("x2"));
                var dir = CacheDir;
                Directory.CreateDirectory(dir);
                return Path.Combine(dir, sb.ToString() + ".bin");
            }
        }
        catch { return null; }
    }

    static string ExPoolPath { get { return Path.Combine(CacheDir, "ex-pool.bin"); } }

    static void SaveExPool(string sig)
    {
        try
        {
            var path = ExPoolPath;
            Directory.CreateDirectory(Path.GetDirectoryName(path));
            var tmp = path + ".tmp";
            using (var fs = new FileStream(tmp, FileMode.Create, FileAccess.Write, FileShare.None, 1 << 16))
            using (var bw = new BinaryWriter(fs, System.Text.Encoding.UTF8))
            {
                bw.Write("EXPO1"); bw.Write(sig); bw.Write(exPool.Count);
                foreach (var kv in exPool) { bw.Write(kv.Key); bw.Write(kv.Value[0] ?? ""); bw.Write(kv.Value[1] ?? ""); }
            }
            try { if (File.Exists(path)) File.Delete(path); } catch { }
            File.Move(tmp, path);
        }
        catch { }
    }

    static void LoadExPool(string sig)
    {
        try
        {
            var path = ExPoolPath;
            if (!File.Exists(path)) return;
            using (var fs = new FileStream(path, FileMode.Open, FileAccess.Read, FileShare.Read, 1 << 16))
            using (var br = new BinaryReader(fs, System.Text.Encoding.UTF8))
            {
                if (br.ReadString() != "EXPO1") return;
                if (br.ReadString() != sig) return;
                int n = br.ReadInt32();
                var pool = new Dictionary<string, string[]>(StringComparer.OrdinalIgnoreCase);
                for (int i = 0; i < n; i++)
                {
                    var k = br.ReadString();
                    var a = br.ReadString();
                    var b = br.ReadString();
                    pool[k] = new[] { a, b };
                }
                if (pool.Count == 0) return;
                foreach (var kv in pool) exPool[kv.Key] = kv.Value;
            }
        }
        catch { }
    }

    static string Fingerprint(List<string> files)
    {
        var sb = new System.Text.StringBuilder();
        sb.Append("hd-index-7|");
        foreach (var f in files)
        {
            try { var fi = new FileInfo(f); sb.Append(f).Append('|').Append(fi.Length).Append('|').Append(fi.LastWriteTimeUtc.Ticks).Append('\n'); }
            catch { sb.Append(f).Append("|?\n"); }
        }
        return sb.ToString();
    }

    static bool TryCache(Dictionary<string, List<Entry>> m, string fp) { return TryBlob(CachePath, fp, m); }

    static bool TryBlob(string path, string sig, Dictionary<string, List<Entry>> m)
    {
        try
        {
            if (path == null || !File.Exists(path)) return false;
            using (var fs = new FileStream(path, FileMode.Open, FileAccess.Read, FileShare.Read, 1 << 16))
            using (var br = new BinaryReader(fs, System.Text.Encoding.UTF8))
            {
                if (br.ReadString() != "HDIX6") return false;
                if (br.ReadString() != sig) return false;
                int n = br.ReadInt32();
                for (int i = 0; i < n; i++)
                {
                    var k = br.ReadString();
                    int cnt = br.ReadInt32();
                    var list = new List<Entry>(cnt);
                    for (int j = 0; j < cnt; j++)
                    {
                        var en = new Entry { Dict = br.ReadString(), Head = br.ReadString(), Text = br.ReadString() };
                        var ex = br.ReadString();
                        if (ex.Length > 0) en.Example = ex;
                        list.Add(en);
                    }
                    m[k] = list;
                }
            }
            return m.Count > 0;
        }
        catch (Exception ex) { m.Clear(); Log.Note("cache", "read failed " + path + ": " + ex.Message); return false; }
    }

    static void SaveCache(Dictionary<string, List<Entry>> m, string fp) { SaveBlob(CachePath, fp, m); }

    static void SaveBlob(string path, string sig, Dictionary<string, List<Entry>> m)
    {
        if (path == null) return;
        var dir = Path.GetDirectoryName(path);
        if (!string.IsNullOrEmpty(dir)) Directory.CreateDirectory(dir);
        var tmp = path + ".tmp";
        using (var fs = new FileStream(tmp, FileMode.Create, FileAccess.Write, FileShare.None, 1 << 16))
        using (var bw = new BinaryWriter(fs, System.Text.Encoding.UTF8))
        {
            bw.Write("HDIX6"); bw.Write(sig); bw.Write(m.Count);
            foreach (var kv in m)
            {
                bw.Write(kv.Key); bw.Write(kv.Value.Count);
                foreach (var en in kv.Value) { bw.Write(en.Dict ?? ""); bw.Write(en.Head ?? ""); bw.Write(en.Text ?? ""); bw.Write(en.Example ?? ""); }
            }
        }
        try { if (File.Exists(path)) File.Delete(path); } catch { }
        File.Move(tmp, path);
    }

    // English-Arabic sentence pairs from Tatoeba. A single-word key becomes the example sentence
    // of that headword; a key that holds a whole sentence stays a searchable entry.
    static readonly Dictionary<string, string[]> exPool = new Dictionary<string, string[]>(StringComparer.OrdinalIgnoreCase);

    static void TatLine(Dictionary<string, List<Entry>> m, string key, string val, string name)
    {
        if (key.Length == 0) return;
        if (key.IndexOf(' ') >= 0) { Add(m, key, val, name); return; }
        if (key.Length > 25 || exPool.ContainsKey(key)) return;
        var parts = val.Split('\n');
        var en = parts.Length > 0 ? parts[0].Trim() : "";
        var ar = parts.Length > 1 ? parts[1].Trim() : "";
        if (en.Length < 8) return;
        exPool[key] = new[] { en, ar };
    }

    static void AttachExamples(Dictionary<string, List<Entry>> m)
    {
        int n = 0;
        foreach (var kv in exPool)
        {
            List<Entry> l;
            if (!m.TryGetValue(kv.Key, out l) || l == null || l.Count == 0) continue;
            var ex = kv.Value[1].Length > 0 ? kv.Value[0] + " \u2014 " + kv.Value[1] : kv.Value[0];
            foreach (var e in l)
                if (string.IsNullOrEmpty(e.Example)) { e.Example = ex; n++; break; }
        }
        Diag.Step("examples attached to " + n + " headwords");
    }

    static void Finish(Dictionary<string, List<Entry>> m)
    {
        // A headword from the headword index that no file ever filled would otherwise sit on screen
        // saying "loading the entry" for good. Once every file is in, a placeholder has no owner.
        try
        {
            var dead = new List<string>();
            foreach (var kv in m) if (IsPending(kv.Value)) dead.Add(kv.Key);
            foreach (var d in dead) m.Remove(d);
            if (dead.Count > 0) Diag.Step("perf: dropped " + dead.Count + " headwords with no entry");
        }
        catch (Exception ex) { Log.Note("index", "placeholder sweep failed: " + ex.Message); }
        var keys = m.Keys.ToArray();
        Array.Sort(keys, StringComparer.Ordinal);
        sortedKeys = keys;
        phraseKeys = keys.Where(x => x.IndexOf(' ') > 0).ToArray();
        // Token index over the phrase keys. Without it every keystroke walked every phrase key in
        // the file, which is what made the search crawl on a large index. Short phrases only: a
        // sentence from an example pack is never the phrase a hover is looking for.
        var pi = new Dictionary<string, List<string>>(StringComparer.Ordinal);
        foreach (var k in phraseKeys)
        {
            if (k.Length > 70) continue;
            var toks = k.Split(' ');
            if (toks.Length > 5) continue;
            foreach (var t in toks)
            {
                if (t.Length < 2) continue;
                List<string> l;
                if (!pi.TryGetValue(t, out l)) { l = new List<string>(); pi[t] = l; }
                l.Add(k);
            }
        }
        phraseIndex = pi;
        map = m;
        Count = m.Values.Sum(v => v.Count);
        // The window searches the published map, so the finished map replaces it here: a headword
        // from the headword index that no file filled must not survive the load on screen.
        lock (pubLock) { pubMap = m; lastPub = 0; }
        Diag.Step("perf: index entries " + Count + ", keys " + keys.Length + ", phrase keys " + phraseKeys.Length);
    }

    static readonly List<string> report = new List<string>();
    [ThreadStatic] static int addedN;

    static void Rep(string f, string kind, string status)
    {
        lock (report) report.Add(Path.GetFileName(f) + " | " + kind + " | " + status);
    }

    // What the last load did with each file, for the diagnostics dump and the dictionary manager.
    public static List<string> ReportLines()
    {
        lock (report) return new List<string>(report);
    }

    static string Sniff(string f)
    {
        byte[] h = new byte[512];
        int n;
        using (var fs = File.OpenRead(f)) n = fs.Read(h, 0, 512);
        if (n >= 4 && h[0] == (byte)'s' && h[1] == (byte)'d' && h[2] == (byte)'c' && h[3] == (byte)'t') return "sdict";
        if (n >= 15 && Encoding.ASCII.GetString(h, 0, 15) == "SQLite format 3") return "sqlite";
        if (n >= 2 && h[0] == 0x1f && h[1] == 0x8b) return "gzip";
        if (n >= 4 && h[0] == 0x50 && h[1] == 0x4b && (h[2] == 3 || h[2] == 5)) return "zip";
        if (n >= 4 && h[0] == 0x12 && h[1] == 0x34 && h[2] == 0 && h[3] <= 2) return "bgl";
        if (n >= 12 && h[4] == (byte)'<' && h[5] == 0 && (h[6] == (byte)'D' || h[6] == (byte)'L') && h[7] == 0) return "mdict";
        if (n >= 2 && ((h[0] == 0xFF && h[1] == 0xFE) || (h[0] == 0xFE && h[1] == 0xFF))) return "dsl";
        if (n >= 3 && h[0] == (byte)'L' && h[1] == (byte)'i' && h[2] == (byte)'n') return "lingvo-binary";
        for (int i = 0; i < n; i++) if (h[i] == 0) return "binary";
        string s = Encoding.UTF8.GetString(h, 0, n).TrimStart('\uFEFF', ' ', '\r', '\n');
        if (s.StartsWith("<?xml") || s.StartsWith("<xdxf")) return "xdxf";
        if (s.StartsWith("{")) return "json";
        if (s.StartsWith("#NAME") || s.StartsWith("#INDEX_LANGUAGE")) return "dsl";
        if (s.StartsWith("StarDict's")) return "ifo";
        if (s.IndexOf('\t') > 0) return "tsv";
        return "text";
    }

    static string StripExt(string f, string[] exts)
    {
        foreach (var e in exts) if (f.EndsWith(e, StringComparison.OrdinalIgnoreCase)) return f.Substring(0, f.Length - e.Length);
        return f;
    }

    static void LoadOther(Dictionary<string, List<Entry>> m, string f, string name)
    {
        string lower = f.ToLowerInvariant();
        int before = addedN;
        string kind = "";
        try
        {
            if (lower.EndsWith(".dict") || lower.EndsWith(".dict.dz"))
            {
                string bs = StripExt(f, new[] { ".dict.dz", ".dict" });
                if (File.Exists(bs + ".ifo")) return;
                string ix = File.Exists(bs + ".index") ? bs + ".index" : (File.Exists(bs + ".idx") ? bs + ".idx" : null);
                if (ix != null && ix.EndsWith(".index"))
                {
                    kind = "dictd";
                    LoadDictd(m, f, ix, Path.GetFileName(bs));
                    Rep(f, kind, "OK, " + (addedN - before) + " entries");
                    return;
                }
                Rep(f, "dict (no .index/.ifo next to it)", "SKIPPED: needs matching .index file");
                return;
            }
            if (lower.EndsWith(".dsl.dz")) return;
            kind = Sniff(f);
            switch (kind)
            {
                case "sdict":
                    LoadSdict(m, f, Path.GetFileNameWithoutExtension(f));
                    break;
                case "sqlite": LoadSqlite(m, f, name); break;
                case "xdxf": LoadXdxf(m, f, name); break;
                case "dsl":
                    if (lower.EndsWith(".dz")) LoadDsl(m, f, name); else LoadDsl(m, f, name);
                    break;
                case "json":
                    using (var d = JsonDocument.Parse(File.ReadAllText(f)))
                        if (d.RootElement.ValueKind == JsonValueKind.Object)
                            foreach (var p in d.RootElement.EnumerateObject())
                                Add(m, p.Name, p.Value.ValueKind == JsonValueKind.String ? p.Value.GetString() : p.Value.ToString(), name);
                    break;
                case "tsv":
                    foreach (var line in File.ReadLines(f))
                    {
                        if (line.Length == 0 || line[0] == '#') continue;
                        int i = line.IndexOf('\t');
                        if (i <= 0) continue;
                        Add(m, line.Substring(0, i), line.Substring(i + 1).Trim().Replace("\\n", "\n"), name);
                    }
                    break;
                case "gzip":
                    if (lower.EndsWith(".dz") && StartsWithDsl(f)) { LoadDsl(m, f, name); kind = "dsl.dz"; }
                    else { Rep(f, "gzip/dictzip data", "SKIPPED: needs a matching .index (dictd) or .ifo (StarDict) file"); return; }
                    break;
                case "bgl": Rep(f, "Babylon BGL", "NOT READABLE: proprietary format, send a sample file to add a reader"); return;
                case "mdict":
                    if (lower.EndsWith(".mdd")) return;
                    LoadMdx(m, f, name);
                    Rep(f, "MDict (.mdx)", addedN > before ? "OK, " + (addedN - before) + " entries" : "no entries found");
                    return;
                case "zip": Rep(f, "zip container", "NOT READABLE: unknown dictionary package, send a sample file"); return;
                default: Rep(f, kind, "NOT READABLE: unknown or proprietary/encrypted format, send a sample file"); return;
            }
            Rep(f, kind, addedN > before ? "OK, " + (addedN - before) + " entries" : "no entries found");
        }
        catch (NotSupportedException ex) { Rep(f, kind, ex.Message); }
        catch (Exception ex) { Rep(f, kind, "ERROR: " + ex.Message); }
    }

    static bool StartsWithDsl(string f)
    {
        try
        {
            using (var fs = File.OpenRead(f))
            using (var gz = new System.IO.Compression.GZipStream(fs, System.IO.Compression.CompressionMode.Decompress))
            {
                var b = new byte[64]; int n = gz.Read(b, 0, 64);
                var s = Encoding.Unicode.GetString(b, 0, n & ~1).TrimStart('\uFEFF');
                var s2 = Encoding.UTF8.GetString(b, 0, n);
                return s.StartsWith("#NAME") || s2.TrimStart('\uFEFF').StartsWith("#NAME");
            }
        }
        catch { return false; }
    }

    static int B64(string s)
    {
        long v = 0;
        foreach (char c in s)
        {
            int d = c >= 'A' && c <= 'Z' ? c - 'A' : c >= 'a' && c <= 'z' ? c - 'a' + 26 : c >= '0' && c <= '9' ? c - '0' + 52 : c == '+' ? 62 : c == '/' ? 63 : -1;
            if (d < 0) break;
            v = v * 64 + d;
        }
        return (int)Math.Min(v, int.MaxValue);
    }

    static string DecodeText(byte[] d, int off, int sz)
    {
        try { return new UTF8Encoding(false, true).GetString(d, off, sz); }
        catch { return Encoding.GetEncoding(28591).GetString(d, off, sz); }
    }

    static string PlainHtml(string t)
    {
        t = System.Text.RegularExpressions.Regex.Replace(t, @"<br\s*/?>|</div>|</p>|</li>", "\n");
        t = System.Text.RegularExpressions.Regex.Replace(t, @"<[^>]+>", "");
        return System.Net.WebUtility.HtmlDecode(t).Trim();
    }

    static void LoadDictd(Dictionary<string, List<Entry>> m, string dataPath, string indexPath, string name)
    {
        byte[] dict = ReadAll(dataPath);
        var list = new List<Tuple<string, int, int>>();
        string bname = name;
        foreach (var line in File.ReadLines(indexPath, Encoding.UTF8))
        {
            var p = line.Split('\t');
            if (p.Length < 3) continue;
            int off = B64(p[1]), sz = B64(p[2]);
            if (off < 0 || sz <= 0 || (long)off + sz > dict.Length) continue;
            if (p[0].StartsWith("00-database-", StringComparison.Ordinal) || p[0].StartsWith("00database", StringComparison.Ordinal))
            {
                if (p[0] == "00-database-short")
                {
                    var t = DecodeText(dict, off, sz);
                    t = t.Replace("00-database-short", "").Trim();
                    if (t.Length > 0 && t.Length < 120) bname = t.Split('\n')[0].Trim();
                }
                continue;
            }
            list.Add(Tuple.Create(p[0], off, sz));
        }
        foreach (var t in list) Add(m, t.Item1, PlainHtml(DecodeText(dict, t.Item2, t.Item3)), bname);
    }

    static void LoadSdict(Dictionary<string, List<Entry>> m, string f, string name)
    {
        byte[] b = File.ReadAllBytes(f);
        if (b.Length < 43) throw new Exception("file too short");
        Func<int, long> U32 = q => BitConverter.ToUInt32(b, q);
        int comp = b[10] & 0x0F;
        long words = U32(11), tOff = U32(19), cOff = U32(23), fOff = U32(35), aOff = U32(39);
        if (comp == 2) { Rep(f, "SDict (.dct), bzip2", "NOT READABLE yet: bzip2-compressed variant, send a sample file"); return; }
        if (comp > 2) { Rep(f, "SDict (.dct), compression " + comp, "NOT READABLE: unknown compression"); return; }
        if (tOff < 43 || cOff <= tOff || cOff > b.Length || fOff >= b.Length || aOff >= b.Length) throw new Exception("bad header");
        string title = name;
        try
        {
            long ts = tOff;
            long L = U32((int)tOff);
            if (L > 0 && L <= cOff - tOff) ts += 4;
            var t = new string(Encoding.UTF8.GetString(b, (int)ts, (int)(cOff - ts)).Where(c => c >= ' ').ToArray()).Trim();
            if (t.Length > 0 && t.Length < 200) title = t;
        }
        catch { }
        int before = addedN;
        long p = fOff;
        for (long i = 0; i < words && p + 6 <= b.Length; i++)
        {
            int rl = BitConverter.ToUInt16(b, (int)p);
            if (rl < 6 || p + rl > b.Length) break;
            long ptr = U32((int)p + 2);
            string key = Encoding.UTF8.GetString(b, (int)p + 6, rl - 6);
            p += rl;
            long ap = aOff + ptr;
            if (ap + 4 > b.Length) continue;
            long L = U32((int)ap);
            long avail = b.Length - ap - 4;
            string text;
            try
            {
                if (comp == 0) text = Encoding.UTF8.GetString(b, (int)ap + 4, (int)Math.Min(L, avail));
                else text = Inflate(b, (int)ap + 4, (int)Math.Min(L + 8, avail));
            }
            catch { continue; }
            Add(m, key, PlainHtml(text), title);
        }
        Rep(f, "SDict (.dct)", addedN > before ? "OK, " + (addedN - before) + " entries (UNTESTED on real files)" : "no entries found");
    }

    static byte[] InflateBytes(byte[] b, int off, int len)
    {
        var ms = new MemoryStream();
        try
        {
            using (var z = new System.IO.Compression.ZLibStream(new MemoryStream(b, off, len), System.IO.Compression.CompressionMode.Decompress))
                z.CopyTo(ms);
        }
        catch
        {
            if (ms.Length == 0)
            {
                try
                {
                    using (var z = new System.IO.Compression.DeflateStream(new MemoryStream(b, off + 2, len - 2), System.IO.Compression.CompressionMode.Decompress))
                        z.CopyTo(ms);
                }
                catch { }
            }
        }
        return ms.ToArray();
    }

    static string Inflate(byte[] b, int off, int len)
    {
        return Encoding.UTF8.GetString(InflateBytes(b, off, len));
    }

    static string HdrAttr(string hdr, string k)
    {
        var mm = System.Text.RegularExpressions.Regex.Match(hdr, k + "=\"([^\"]*)\"");
        return mm.Success ? System.Net.WebUtility.HtmlDecode(mm.Groups[1].Value) : "";
    }

    static byte[] MdxBlock(byte[] b, long off, long comp, long decomp)
    {
        if (comp < 8 || off + comp > b.Length) throw new Exception("bad block");
        int type = b[off];
        int o = (int)off + 8, n = (int)comp - 8;
        if (type == 0) { var r = new byte[n]; Array.Copy(b, o, r, 0, n); return r; }
        if (type == 2)
        {
            var ms = new MemoryStream();
            using (var z = new System.IO.Compression.ZLibStream(new MemoryStream(b, o, n), System.IO.Compression.CompressionMode.Decompress)) z.CopyTo(ms);
            return ms.ToArray();
        }
        throw new NotSupportedException("NOT READABLE yet: this MDict file uses LZO compression, send a sample file");
    }

    static void LoadMdx(Dictionary<string, List<Entry>> m, string f, string name)
    {
        byte[] b = File.ReadAllBytes(f);
        int hl = (int)BE(b, 0, 4);
        string hdr = Encoding.Unicode.GetString(b, 4, hl);
        long p = 4 + hl + 4;
        double ver;
        double.TryParse(HdrAttr(hdr, "GeneratedByEngineVersion"), System.Globalization.NumberStyles.Float, System.Globalization.CultureInfo.InvariantCulture, out ver);
        bool v2 = ver >= 2.0;
        string encs = HdrAttr(hdr, "Encoding").ToUpperInvariant();
        string encr = HdrAttr(hdr, "Encrypted");
        // Encrypted="2" only means the high bit is set on the key-block index. The key blocks and the
        // record blocks stay plain zlib, so the entries read fine once the index is rebuilt by walking
        // the blocks. Only a file that really wants a registration code is refused.
        if (encr == "Yes" || encr == "1") throw new NotSupportedException("NOT READABLE: this MDict file needs a registration code");
        bool u16 = encs == "UTF-16" || encs == "UTF-16LE";
        if (!(encs == "" || encs == "UTF-8" || u16)) throw new NotSupportedException("NOT READABLE yet: MDict encoding " + encs + ", send a sample file");
        Encoding enc = u16 ? Encoding.Unicode : Encoding.UTF8;
        int tw = u16 ? 2 : 1;
        int nw = v2 ? 8 : 4;
        long nBlocks = BE(b, (int)p, nw); p += nw;
        long nEntries = BE(b, (int)p, nw); p += nw;
        long infoRaw = BE(b, (int)p, nw); p += nw;
        long infoSize = BE(b, (int)p, nw); p += nw;
        long blocksSize = BE(b, (int)p, nw); p += nw;
        if (v2) p += 4;
        byte[] info = null;
        if (v2) { try { info = MdxBlock(b, p, infoSize, 0); } catch { info = null; } }
        else { info = new byte[infoSize]; Array.Copy(b, p, info, 0, (int)infoSize); }
        // An encrypted index does not fail cleanly: a block of type 0 is handed back as raw bytes. The
        // length it should decompress to is the test, and when it does not match the index is rebuilt
        // by walking the blocks instead.
        bool haveInfo = info != null && (infoRaw <= 0 || info.Length == infoRaw);
        p += infoSize;
        if (!haveInfo)
        {
            // The block index is encrypted in this file. Walk the blocks instead of reading the index.
            LoadMdxWalk(b, p, nBlocks, nEntries, enc, u16, m, f, name, hdr);
            return;
        }
        long keyStart = p;
        int q = 0;
        var blocks = new List<long[]>();
        for (long i = 0; i < nBlocks; i++)
        {
            q += nw;
            for (int k = 0; k < 2; k++)
            {
                int fl = v2 ? (int)BE(info, q, 2) : info[q];
                q += v2 ? 2 : 1;
                q += fl * tw + (v2 ? tw : 0);
            }
            long comp = BE(info, q, nw); q += nw;
            long dec = BE(info, q, nw); q += nw;
            blocks.Add(new[] { comp, dec });
        }
        var keys = new List<KeyValuePair<long, string>>();
        foreach (var bl in blocks)
        {
            var data = MdxBlock(b, p, bl[0], bl[1]);
            p += bl[0];
            int pos = 0;
            while (pos + nw < data.Length)
            {
                long id = BE(data, pos, nw); pos += nw;
                int e = pos;
                if (u16) { while (e + 1 < data.Length && !(data[e] == 0 && data[e + 1] == 0)) e += 2; }
                else { while (e < data.Length && data[e] != 0) e++; }
                keys.Add(new KeyValuePair<long, string>(id, enc.GetString(data, pos, e - pos)));
                pos = e + tw;
            }
        }
        p = keyStart + blocksSize;
        long nrb = BE(b, (int)p, nw); p += nw;
        p += nw;
        p += nw;
        p += nw;
        var rinfo = new List<long[]>();
        for (long i = 0; i < nrb; i++)
        {
            long comp = BE(b, (int)p, nw); p += nw;
            long dec = BE(b, (int)p, nw); p += nw;
            rinfo.Add(new[] { comp, dec });
        }
        var rec = new MemoryStream();
        foreach (var ri in rinfo)
        {
            var d = MdxBlock(b, p, ri[0], ri[1]);
            p += ri[0];
            rec.Write(d, 0, d.Length);
        }
        EmitMdx(keys, rec.ToArray(), hdr, name, m, enc);
    }

    static void ParseMdxKeys(byte[] data, List<KeyValuePair<long, string>> keys, bool u16, Encoding enc, int nw, int tw)
    {
        int pos = 0;
        while (pos + nw < data.Length)
        {
            long id = BE(data, pos, nw); pos += nw;
            int e = pos;
            if (u16) { while (e + 1 < data.Length && !(data[e] == 0 && data[e + 1] == 0)) e += 2; }
            else { while (e < data.Length && data[e] != 0) e++; }
            keys.Add(new KeyValuePair<long, string>(id, enc.GetString(data, pos, e - pos)));
            pos = e + tw;
        }
    }

    static void EmitMdx(List<KeyValuePair<long, string>> keys, byte[] rb, string hdr, string name, Dictionary<string, List<Entry>> m, Encoding enc)
    {
        string title = HdrAttr(hdr, "Title");
        if (title.Length == 0 || title.Length > 120 || title.IndexOf('<') >= 0) title = name;
        for (int i = 0; i < keys.Count; i++)
        {
            long s = keys[i].Key;
            long e = i + 1 < keys.Count ? keys[i + 1].Key : rb.Length;
            if (s < 0 || e > rb.Length || e <= s) continue;
            string text = enc.GetString(rb, (int)s, (int)(e - s)).Trim('\0', '\r', '\n', ' ');
            if (text.StartsWith("@@@LINK=")) text = "See: " + text.Substring(8).Trim();
            var head = CleanHead(keys[i].Value);
            var body = PlainHtml(text);
            // The keyword often repeats as a bracketed line at the top of the body. Drop it, so the
            // card shows the real definition and not the headword again.
            if (body.StartsWith("[" + keys[i].Value + "]", StringComparison.OrdinalIgnoreCase))
                body = body.Substring(keys[i].Value.Length + 2);
            else if (body.StartsWith("[" + head + "]", StringComparison.OrdinalIgnoreCase))
                body = body.Substring(head.Length + 2);
            body = body.TrimStart(' ', '|', '-', '\r', '\n', '\u00A0');
            Add(m, head, body, title);
        }
    }

    // The first zlib stream in [from, to). A block header is 4 bytes of type plus 4 bytes of adler32,
    // so the stream starts 8 bytes after a 02 00 00 00 marker.
    static long FirstStream(byte[] b, long from, long to)
    {
        if (to > b.Length) to = b.Length;
        for (long i = Math.Max(0, from); i + 10 < to; i++)
        {
            if (b[i] != 2 || b[i + 1] != 0 || b[i + 2] != 0 || b[i + 3] != 0) continue;
            long s = i + 8;
            if (s + 1 < b.Length && b[s] == 0x78 && (b[s + 1] == 0x01 || b[s + 1] == 0x9c || b[s + 1] == 0xda)) return i;
        }
        return -1;
    }

    // Where the next block begins: the next 02 00 00 00 header followed by a zlib stream.
    static long NextBlock(byte[] b, long from)
    {
        for (long i = from; i + 10 < b.Length; i++)
        {
            if (b[i] != 2 || b[i + 1] != 0 || b[i + 2] != 0 || b[i + 3] != 0) continue;
            long s = i + 8;
            if (b[s] == 0x78 && (b[s + 1] == 0x01 || b[s + 1] == 0x9c || b[s + 1] == 0xda)) return i;
        }
        return -1;
    }

    // Encrypted="2" files keep only the block index encrypted; the key blocks and the record blocks
    // are plain zlib. The index only says where each block starts, so rebuild it by walking them.
    static uint Adler32(byte[] d)
    {
        uint a = 1, b2 = 0;
        for (int i = 0; i < d.Length; i++)
        {
            a = (a + d[i]) % 65521;
            b2 = (b2 + a) % 65521;
        }
        return (b2 << 16) | a;
    }

    // A zlib stream ends with the adler32 of what it decompressed, so that value finds the end of the
    // block without needing the (encrypted) index that would normally give the compressed length.
    static long BlockEnd(byte[] b, long streamStart, long limit, byte[] data)
    {
        uint ad = Adler32(data);
        byte b0 = (byte)(ad >> 24), b1 = (byte)(ad >> 16), b2 = (byte)(ad >> 8), b3 = (byte)ad;
        if (limit > b.Length) limit = b.Length;
        for (long i = streamStart; i + 4 <= limit; i++)
            if (b[i] == b0 && b[i + 1] == b1 && b[i + 2] == b2 && b[i + 3] == b3) return i + 4;
        return -1;
    }

    static void LoadMdxWalk(byte[] b, long p, long nBlocks, long nEntries, Encoding enc, bool u16,
                            Dictionary<string, List<Entry>> m, string f, string name, string hdr)
    {
        int nw = 8, tw = u16 ? 2 : 1;
        long start = FirstStream(b, p, p + 8192);
        if (start < 0) throw new NotSupportedException("NOT READABLE: the key blocks could not be located");
        // The record header starts with the record block count and then the entry count, which is the
        // one number in this file we already know, so it is a safe place to cut the key blocks off.
        long rp = -1;
        for (long i = start; i + 48 < b.Length; i++)
        {
            long n = BE(b, (int)i, 8);
            if (n <= 0 || n > 100000) continue;
            if (BE(b, (int)i + 8, 8) != nEntries) continue;
            rp = i; break;
        }
        if (rp < 0) throw new NotSupportedException("NOT READABLE: the record blocks could not be located");
        var keys = new List<KeyValuePair<long, string>>();
        long cur = start;
        for (long i = 0; i < nBlocks; i++)
        {
            var data = InflateBytes(b, (int)(cur + 8), (int)(rp - cur - 8));
            long end = BlockEnd(b, cur + 8, rp, data);
            if (end < 0) throw new NotSupportedException("NOT READABLE: a key block has no end");
            ParseMdxKeys(data, keys, u16, enc, nw, tw);
            cur = end;
        }
        if (nEntries > 0 && keys.Count != nEntries)
            throw new NotSupportedException("NOT READABLE: read " + keys.Count + " of " + nEntries + " headwords");
        // The record side is not encrypted: after the header comes one (compressed, decompressed) pair
        // per record block, then the blocks themselves, each with the same 8-byte header as a key block.
        long nrb = BE(b, (int)rp, 8);
        long pairs = rp + 32;
        long rc = pairs + 16 * nrb;
        if (nrb <= 0 || rc > b.Length) throw new NotSupportedException("NOT READABLE: the record blocks could not be located");
        var rec = new MemoryStream();
        for (long i = 0; i < nrb; i++)
        {
            long comp = BE(b, (int)(pairs + i * 16), 8);
            if (comp <= 8 || rc + comp > b.Length) throw new NotSupportedException("NOT READABLE: a record block runs past the end of the file");
            var d = InflateBytes(b, (int)(rc + 8), (int)(comp - 8));
            rec.Write(d, 0, d.Length);
            rc += comp;
        }
        EmitMdx(keys, rec.ToArray(), hdr, name, m, enc);
    }

    static void LoadPacks(Dictionary<string, List<Entry>> m)
    {
        var root = PackRoot;
        if (!Directory.Exists(root)) return;
        foreach (var dir in Directory.GetDirectories(root))
        {
            var mf = Path.Combine(dir, "manifest.json");
            if (!File.Exists(mf)) continue;
            string label = Path.GetFileName(dir);
            var files = new List<string>();
            int before = addedN;
            try
            {
                using (var d = JsonDocument.Parse(File.ReadAllText(mf)))
                {
                    var r = d.RootElement;
                    JsonElement nm;
                    if (r.TryGetProperty("name", out nm) && nm.ValueKind == JsonValueKind.String) label = nm.GetString();
                    JsonElement fl;
                    if (r.TryGetProperty("files", out fl) && fl.ValueKind == JsonValueKind.Array)
                        foreach (var fe in fl.EnumerateArray())
                        {
                            JsonElement fnm;
                            if (fe.TryGetProperty("name", out fnm) && fnm.ValueKind == JsonValueKind.String) files.Add(fnm.GetString());
                        }
                }
                foreach (var fname in files)
                {
                    var fp = Path.Combine(dir, fname);
                    if (!File.Exists(fp)) continue;
                    using (var fs2 = File.OpenRead(fp))
                    using (var st = fp.EndsWith(".gz", StringComparison.OrdinalIgnoreCase) ? (Stream)new System.IO.Compression.GZipStream(fs2, System.IO.Compression.CompressionMode.Decompress) : fs2)
                    using (var sr = new StreamReader(st, Encoding.UTF8))
                    {
                        string line;
                        bool first = true;
                        while ((line = sr.ReadLine()) != null)
                        {
                            if (first) { first = false; if (line.StartsWith("head\t")) continue; }
                            if (line.Length == 0 || line[0] == '#') continue;
                            var p = line.Split('\t');
                            if (p.Length < 2 || p[0].Length == 0) continue;
                            string text = p[1];
                            if (p.Length > 2 && p[2].Length > 0) text += "\\n" + p[2];
                            Add(m, p[0], text.Trim().Replace("\\n", "\n"), label);
                        }
                    }
                }
                if (files.Count > 0) Rep(mf, "pack (shared format)", "OK, " + (addedN - before) + " entries");
            }
            catch (Exception ex) { Rep(mf, "pack (shared format)", "ERROR: " + ex.Message); }
        }
    }

    static void LoadSqlite(Dictionary<string, List<Entry>> m, string f, string name)
    {
        string[] kw = { "word", "headword", "head", "term", "entry", "key", "lemma", "expression", "src", "source", "english" };
        string[] mw = { "meaning", "definition", "def", "translation", "trans", "text", "value", "content", "description", "target", "arabic", "gloss" };
        using (var cn = new Microsoft.Data.Sqlite.SqliteConnection("Data Source=" + f + ";Mode=ReadOnly"))
        {
            cn.Open();
            var tables = new List<string>();
            using (var cmd = cn.CreateCommand())
            {
                cmd.CommandText = "SELECT name FROM sqlite_master WHERE type IN ('table','view') AND name NOT LIKE 'sqlite_%'";
                using (var r = cmd.ExecuteReader()) while (r.Read()) tables.Add(r.GetString(0));
            }
            foreach (var t in tables)
            {
                var cols = new List<string>();
                using (var cmd = cn.CreateCommand())
                {
                    cmd.CommandText = "PRAGMA table_info(\"" + t.Replace("\"", "\"\"") + "\")";
                    using (var r = cmd.ExecuteReader()) while (r.Read()) cols.Add(r.GetString(1));
                }
                var usable = cols.Where(x => !x.Equals("id", StringComparison.OrdinalIgnoreCase) && !x.Equals("rowid", StringComparison.OrdinalIgnoreCase)).ToList();
                if (usable.Count < 2) continue;
                string kc = usable.FirstOrDefault(x => kw.Contains(x.ToLowerInvariant())) ?? usable[0];
                string mc = usable.FirstOrDefault(x => x != kc && mw.Contains(x.ToLowerInvariant())) ?? usable.First(x => x != kc);
                using (var cmd = cn.CreateCommand())
                {
                    cmd.CommandText = "SELECT \"" + kc.Replace("\"", "\"\"") + "\", \"" + mc.Replace("\"", "\"\"") + "\" FROM \"" + t.Replace("\"", "\"\"") + "\"";
                    using (var r = cmd.ExecuteReader())
                        while (r.Read())
                        {
                            if (r.IsDBNull(0) || r.IsDBNull(1)) continue;
                            Add(m, Convert.ToString(r.GetValue(0)), Convert.ToString(r.GetValue(1)), name);
                        }
                }
            }
        }
        Microsoft.Data.Sqlite.SqliteConnection.ClearAllPools();
    }

    static void EnsureBuiltin()
    {
        try
        {
            var asm = typeof(Dicts).Assembly;
            var marker = Path.Combine(DirPath, "builtin.version");
            string ver = App.Ver;
            if (File.Exists(marker) && File.ReadAllText(marker) == ver) return;
            foreach (var rn in asm.GetManifestResourceNames().Where(n => n.EndsWith(".tsv.gz")))
            {
                using (var rs = asm.GetManifestResourceStream(rn))
                using (var gz = new System.IO.Compression.GZipStream(rs, System.IO.Compression.CompressionMode.Decompress))
                using (var fo = File.Create(Path.Combine(DirPath, "builtin-" + rn.Substring(0, rn.Length - 3))))
                    gz.CopyTo(fo);
            }
            File.WriteAllText(marker, ver);
        }
        catch { }
    }

    static byte[] ReadAll(string p)
    {
        if (p.EndsWith(".dz", StringComparison.OrdinalIgnoreCase) || p.EndsWith(".gz", StringComparison.OrdinalIgnoreCase))
        {
            using (var fs = File.OpenRead(p))
            using (var gz = new System.IO.Compression.GZipStream(fs, System.IO.Compression.CompressionMode.Decompress))
            using (var ms = new MemoryStream()) { gz.CopyTo(ms); return ms.ToArray(); }
        }
        return File.ReadAllBytes(p);
    }

    static long BE(byte[] b, int p, int n)
    {
        long v = 0;
        for (int i = 0; i < n && p + i < b.Length; i++) v = (v << 8) | b[p + i];
        return v;
    }

    static void StarField(StringBuilder sb, char ty, byte[] d, int pos, int len)
    {
        if (len <= 0 || pos < 0 || pos + len > d.Length) return;
        if ("mlgtxhy".IndexOf(ty) < 0) return;
        var t = Encoding.UTF8.GetString(d, pos, len);
        t = System.Text.RegularExpressions.Regex.Replace(t, @"<br\s*/?>|</div>|</p>|</li>", "\n");
        t = System.Text.RegularExpressions.Regex.Replace(t, @"<[^>]+>", "");
        t = System.Net.WebUtility.HtmlDecode(t).Trim();
        if (t.Length == 0) return;
        if (sb.Length > 0) sb.Append('\n');
        sb.Append(t);
    }

    static string StarText(byte[] d, int off, int sz, string sts)
    {
        var sb = new StringBuilder();
        int pos = off, end = off + sz;
        if (!string.IsNullOrEmpty(sts))
        {
            for (int t = 0; t < sts.Length && pos < end; t++)
            {
                char ty = sts[t];
                int len;
                bool last = t == sts.Length - 1;
                if (last) len = end - pos;
                else if (char.IsUpper(ty)) { len = (int)BE(d, pos, 4); pos += 4; }
                else { int z = Array.IndexOf(d, (byte)0, pos, end - pos); len = (z < 0 ? end : z) - pos; }
                if (len > end - pos) len = end - pos;
                StarField(sb, ty, d, pos, len);
                pos += len + ((!last && char.IsLower(ty)) ? 1 : 0);
            }
        }
        else
        {
            while (pos < end)
            {
                char ty = (char)d[pos++];
                int len;
                if (char.IsUpper(ty)) { len = (int)BE(d, pos, 4); pos += 4; }
                else { int z = Array.IndexOf(d, (byte)0, pos, end - pos); len = (z < 0 ? end : z) - pos; }
                if (len < 0 || len > end - pos) len = end - pos;
                StarField(sb, ty, d, pos, len);
                pos += len + (char.IsLower(ty) ? 1 : 0);
            }
        }
        return sb.ToString();
    }

    static void LoadStar(Dictionary<string, List<Entry>> m, string ifo, string name)
    {
        string bs = ifo.Substring(0, ifo.Length - 4);
        var info = new Dictionary<string, string>();
        foreach (var l in File.ReadAllLines(ifo))
        {
            int i = l.IndexOf('=');
            if (i > 0) info[l.Substring(0, i).Trim()] = l.Substring(i + 1).Trim();
        }
        string ip = File.Exists(bs + ".idx") ? bs + ".idx" : bs + ".idx.gz";
        string dp = File.Exists(bs + ".dict") ? bs + ".dict" : bs + ".dict.dz";
        if (!File.Exists(ip) || !File.Exists(dp)) return;
        byte[] idx = ReadAll(ip);
        byte[] dict = ReadAll(dp);
        info.TryGetValue("sametypesequence", out var sts);
        string ob;
        bool o64 = info.TryGetValue("idxoffsetbits", out ob) && ob == "64";
        string bn;
        string bname = info.TryGetValue("bookname", out bn) && bn.Length > 0 ? bn : name;
        int ol = o64 ? 8 : 4;
        int p = 0;
        var stTexts = new List<string>();
        while (p < idx.Length)
        {
            int z = Array.IndexOf(idx, (byte)0, p);
            if (z < 0 || z + 1 + ol + 4 > idx.Length) break;
            string w = Encoding.UTF8.GetString(idx, p, z - p);
            p = z + 1;
            long off = BE(idx, p, ol); p += ol;
            long sz = BE(idx, p, 4); p += 4;
            if (off < 0 || sz <= 0 || off + sz > dict.Length) { stTexts.Add(null); continue; }
            var stx = StarText(dict, (int)off, (int)sz, sts);
            Add(m, w, stx, bname);
            stTexts.Add(stx);
        }
        if (File.Exists(bs + ".syn"))
        {
            var syn = File.ReadAllBytes(bs + ".syn");
            int sp = 0;
            while (sp < syn.Length)
            {
                int sz0 = Array.IndexOf(syn, (byte)0, sp);
                if (sz0 < 0 || sz0 + 5 > syn.Length) break;
                string sw = Encoding.UTF8.GetString(syn, sp, sz0 - sp);
                long ix = BE(syn, sz0 + 1, 4);
                sp = sz0 + 5;
                if (ix >= 0 && ix < stTexts.Count && stTexts[(int)ix] != null) Add(m, sw, stTexts[(int)ix], bname);
            }
        }
    }

    static void LoadXdxf(Dictionary<string, List<Entry>> m, string f, string name)
    {
        var set = new XmlReaderSettings { DtdProcessing = DtdProcessing.Ignore, XmlResolver = null };
        using (var xr = XmlReader.Create(f, set))
        {
            var doc = XDocument.Load(xr);
            foreach (var ar in doc.Descendants("ar"))
            {
                var ks = ar.Elements("k").ToList();
                if (ks.Count == 0) continue;
                var copy = new XElement(ar);
                copy.Elements("k").Remove();
                string text = System.Text.RegularExpressions.Regex.Replace(copy.Value, @"\s+", " ").Trim();
                foreach (var k in ks) Add(m, k.Value, text, name);
            }
        }
    }

    static string Tags(string t)
    {
        t = System.Text.RegularExpressions.Regex.Replace(t, @"\{\{.*?\}\}", "");
        t = System.Text.RegularExpressions.Regex.Replace(t, @"(?<!\\)\[/?[a-zA-Z0-9\*]+[^\]]*\]", "");
        t = t.Replace("\\[", "[").Replace("\\]", "]").Replace("{", "").Replace("}", "");
        return t.Trim();
    }

    static void LoadDsl(Dictionary<string, List<Entry>> m, string f, string name)
    {
        string text;
        if (f.EndsWith(".dz", StringComparison.OrdinalIgnoreCase))
        {
            using (var fs = File.OpenRead(f))
            using (var gz = new System.IO.Compression.GZipStream(fs, System.IO.Compression.CompressionMode.Decompress))
            using (var sr = new StreamReader(gz, System.Text.Encoding.Unicode, true)) text = sr.ReadToEnd();
            name = Path.GetFileNameWithoutExtension(name);
        }
        else
        {
            using (var sr = new StreamReader(f, System.Text.Encoding.UTF8, true)) text = sr.ReadToEnd();
        }
        var heads = new List<string>();
        var body = new List<string>();
        var ex = new List<string>();
        Action flush = () =>
        {
            if (heads.Count > 0 && body.Count > 0)
            {
                var t = string.Join("\n", body);
                var e = ex.Count > 0 ? string.Join("\n", ex) : null;
                foreach (var h in heads) Add(m, Tags(h), t, name, e);
            }
            heads.Clear(); body.Clear(); ex.Clear();
        };
        foreach (var raw in text.Split('\n'))
        {
            var line = raw.TrimEnd('\r');
            if (line.Length == 0 || line[0] == '#') continue;
            if (line[0] == ' ' || line[0] == '\t')
            {
                if (heads.Count == 0) continue;
                var mm = System.Text.RegularExpressions.Regex.Match(line, @"\[ex\](.*?)\[/ex\]");
                if (mm.Success) { ex.Add(Tags(mm.Groups[1].Value)); continue; }
                var tl = Tags(line);
                if (tl.Length > 0) body.Add(tl);
            }
            else
            {
                if (body.Count > 0) flush();
                heads.Add(line);
            }
        }
        flush();
    }

    public static List<Entry> Prefix(string w, int max)
    {
        var n = Util.Norm(w);
        var res = new List<Entry>();
        if (n.Length < 2) return res;
        foreach (var kv in map)
        {
            if (kv.Key.StartsWith(n) && kv.Key != n) { res.Add(kv.Value[0]); if (res.Count >= max) break; }
        }
        return res;
    }

    public static string[] AllKeys() { return sortedKeys ?? new string[0]; }

    // Statistics for the self test: how many entries exist and how many carry an example sentence.
    public static void ExampleStats(out int total, out int withExample)
    {
        total = 0; withExample = 0;
        foreach (var kv in map)
            foreach (var e in kv.Value)
            {
                total++;
                if (!string.IsNullOrEmpty(e.Example)) withExample++;
            }
    }

    // MDict keys often come wrapped in [[ ]] or carry stray brackets; strip them so a lookup finds the word.
    public static string CleanHead(string head)
    {
        if (string.IsNullOrEmpty(head)) return head;
        if (head.IndexOf('[') < 0 && head.IndexOf(']') < 0) return head;
        var cleaned = head.Replace("[", "").Replace("]", "").Trim();
        return cleaned.Length > 0 ? cleaned : head;
    }

    public static List<Entry> Find(string w)
    {
        return map.TryGetValue(Util.Norm(w), out var l) ? l : new List<Entry>();
    }
}

public static class Lookup
{
    static readonly HttpClient http = CreateClient();
    static readonly Dictionary<string, Result> cache = new Dictionary<string, Result>();

    static HttpClient CreateClient()
    {
        var c = new HttpClient { Timeout = TimeSpan.FromSeconds(7) };
        c.DefaultRequestHeaders.UserAgent.ParseAdd("HoverDict/1.0");
        return c;
    }

    public static void ClearCache() { lock (cache) cache.Clear(); }

    public static async Task<Result> Run(string word, Settings s, string[] phrases, int maxPhr = 4)
    {
        var key = word.ToLowerInvariant() + "|" + s.Target + "|" + s.Online + "|" + s.TranslateSentences + "|" + maxPhr;
        lock (cache) { if (cache.TryGetValue(key, out var c)) return c; }
        var swP = System.Diagnostics.Stopwatch.StartNew();
        var r = new Result { Word = word, Arabic = Util.IsArabic(word) };
        if (phrases != null) foreach (var ph in phrases) r.Offline.AddRange(Dicts.Find(ph));
        int pc = r.Offline.Count;
        foreach (var st in Util.Stems(word))
        {
            r.Offline.AddRange(Dicts.Find(st));
            if (r.Offline.Count > pc) break;
        }
        long msPhrases = swP.ElapsedMilliseconds;
        bool latin = Util.IsLatin(word);
        string src = r.Arabic ? "ar" : (latin ? "en" : "autodetect");
        string tgt = r.Arabic ? (s.Target == "ar" ? "en" : s.Target) : s.Target;
        if (s.Online)
        {
            var tTr = Translate(word, src, tgt);
            Task tDef = latin ? Define(word, r) : Task.CompletedTask;
            try { r.Translation = await tTr; } catch { }
            try { await tDef; } catch { }
            if (latin) { try { await Examples(word, r); } catch { } }
        }
        long msStems = swP.ElapsedMilliseconds;
        if (r.Offline.Count == 0) r.Offline.AddRange(Dicts.Prefix(word, 8));
        long msPrefix = swP.ElapsedMilliseconds;
        try
        {
            if (r.Offline.Count == 0) r.Offline.AddRange(Dicts.Suggest(word, 5));
            if (maxPhr > 0 && word.Length >= 2) r.Offline.AddRange(Dicts.PhrasesWith(word, maxPhr));
        }
        catch { }
        Diag.Step("perf: lookup '" + word + "' phrases " + msPhrases + " ms, stems " + (msStems - msPhrases)
            + " ms, prefix " + (msPrefix - msStems) + " ms, phrases-with " + (swP.ElapsedMilliseconds - msPrefix)
            + " ms, offline total " + swP.ElapsedMilliseconds + " ms, entries " + r.Offline.Count);
        // The phrase pass and the stem pass can both return the same dictionary entry, and a dictionary
        // that is indexed twice would too. One entry, one card.
        if (r.Offline.Count > 1)
        {
            var seen = new HashSet<string>();
            var once = new List<Entry>(r.Offline.Count);
            foreach (var e in r.Offline)
            {
                string k = (e.Dict ?? "") + "\u0001" + (e.Head ?? "") + "\u0001" + (e.Text ?? "");
                if (seen.Add(k)) once.Add(e);
            }
            if (once.Count != r.Offline.Count) { r.Offline.Clear(); r.Offline.AddRange(once); }
        }
        if (s.Online && s.TranslateSentences && s.Target != "en") await TranslateSentences(r, s);
        if (r.Offline.Count > 0 || r.Translation != null || r.Defs.Count > 0)
            lock (cache) { cache[key] = r; }
        return r;
    }

    static async Task TranslateSentences(Result r, Settings s)
    {
        var texts = new List<string>();
        foreach (var e in r.Offline.Take(4))
            foreach (var raw in e.Text.Split('\n'))
            {
                var ln = raw.Trim();
                if (ln.Length == 0 || Util.IsArabic(ln)) continue;
                if (ln[0] == '[' && ln.IndexOf(']') > 0) ln = ln.Substring(ln.IndexOf(']') + 1).Trim();
                else if (ln[0] != '"') continue;
                if (ln.Length > 3 && ln.Length < 300) texts.Add(ln);
            }
        foreach (var d in r.Defs)
        {
            if (!string.IsNullOrEmpty(d.Text)) texts.Add(d.Text);
            if (!string.IsNullOrEmpty(d.Example)) texts.Add(d.Example);
        }
        var uniq = texts.Distinct().Take(10).ToList();
        var tasks = uniq.Select(async t =>
        {
            try { return new KeyValuePair<string, string>(t, await Translate(t.Trim('"'), "en", s.Target)); }
            catch { return new KeyValuePair<string, string>(t, null); }
        }).ToList();
        foreach (var kv in await Task.WhenAll(tasks))
            if (!string.IsNullOrEmpty(kv.Value)) r.Tr[kv.Key] = kv.Value;
    }

    static async Task<string> Translate(string q, string src, string tgt)
    {
        if (src == tgt) return null;
        var url = "https://api.mymemory.translated.net/get?q=" + Uri.EscapeDataString(q) + "&langpair=" + Uri.EscapeDataString(src + "|" + tgt);
        var js = await http.GetStringAsync(url);
        using (var d = JsonDocument.Parse(js))
        {
            var t = d.RootElement.GetProperty("responseData").GetProperty("translatedText").GetString();
            if (string.IsNullOrWhiteSpace(t)) return null;
            if (t.StartsWith("MYMEMORY WARNING", StringComparison.OrdinalIgnoreCase) || t.StartsWith("PLEASE SELECT", StringComparison.OrdinalIgnoreCase)) return null;
            t = WebUtility.HtmlDecode(t);
            if (string.Equals(t, q, StringComparison.OrdinalIgnoreCase)) return null;
            return t;
        }
    }

    static async Task Examples(string word, Result r)
    {
        var url = "https://tatoeba.org/en/api_v0/search?from=eng&to=ara&query=" + Uri.EscapeDataString(word) + "&orphans=no&unapproved=no&sort=relevance";
        var js = await http.GetStringAsync(url);
        using (var d = JsonDocument.Parse(js))
        {
            foreach (var it in d.RootElement.GetProperty("results").EnumerateArray())
            {
                if (r.Examples.Count >= 3) break;
                var en = it.GetProperty("text").GetString();
                string ar = null;
                foreach (var grp in it.GetProperty("translations").EnumerateArray())
                {
                    if (grp.ValueKind != JsonValueKind.Array) continue;
                    foreach (var tr in grp.EnumerateArray())
                        if (tr.TryGetProperty("lang", out var lg) && lg.GetString() == "ara") { ar = tr.GetProperty("text").GetString(); break; }
                    if (ar != null) break;
                }
                if (ar != null && en.Length < 140) r.Examples.Add(new[] { en, ar });
            }
        }
    }

    static async Task Define(string word, Result r)
    {
        foreach (var st in Util.Stems(word))
        {
            try
            {
                var resp = await http.GetAsync("https://api.dictionaryapi.dev/v2/entries/en/" + Uri.EscapeDataString(st));
                if (!resp.IsSuccessStatusCode) continue;
                using (var d = JsonDocument.Parse(await resp.Content.ReadAsStringAsync()))
                {
                    var root = d.RootElement[0];
                    if (root.TryGetProperty("phonetic", out var ph) && ph.ValueKind == JsonValueKind.String) r.Phonetic = ph.GetString();
                    if (string.IsNullOrEmpty(r.Phonetic) && root.TryGetProperty("phonetics", out var phs))
                    {
                        foreach (var x in phs.EnumerateArray())
                        {
                            if (x.TryGetProperty("text", out var tx) && tx.ValueKind == JsonValueKind.String) { r.Phonetic = tx.GetString(); break; }
                        }
                    }
                    if (root.TryGetProperty("phonetics", out var phl))
                        foreach (var x in phl.EnumerateArray())
                            if (x.TryGetProperty("audio", out var au) && au.ValueKind == JsonValueKind.String && !string.IsNullOrEmpty(au.GetString())) { r.Audio = au.GetString(); break; }
                    foreach (var m in root.GetProperty("meanings").EnumerateArray())
                    {
                        string pos = m.GetProperty("partOfSpeech").GetString();
                        int n = 0;
                        foreach (var df in m.GetProperty("definitions").EnumerateArray())
                        {
                            if (n++ >= 2 || r.Defs.Count >= 6) break;
                            string ex = df.TryGetProperty("example", out var exv) && exv.ValueKind == JsonValueKind.String ? exv.GetString() : null;
                            r.Defs.Add(new DefItem { Pos = pos, Text = df.GetProperty("definition").GetString(), Example = ex });
                        }
                    }
                }
                if (st != word.ToLowerInvariant()) r.Lemma = st;
                return;
            }
            catch { }
        }
    }
}

public static class Grab
{
    static List<OcrEngine> engines;

    static void InitEngines()
    {
        engines = new List<OcrEngine>();
        var prof = OcrEngine.TryCreateFromUserProfileLanguages();
        if (prof != null) engines.Add(prof);
        foreach (var tag in new[] { "en-US", "ar" })
        {
            try
            {
                var l = new Language(tag);
                if (!OcrEngine.IsLanguageSupported(l)) continue;
                var e = OcrEngine.TryCreateFromLanguage(l);
                if (e != null && !engines.Any(x => x.RecognizerLanguage.LanguageTag == e.RecognizerLanguage.LanguageTag)) engines.Add(e);
            }
            catch { }
        }
    }

    // Screen rectangle the capture must ignore, normally the popup card that is still
    // showing: without it the OCR can read the card's own text instead of the page.
    public static Rectangle Avoid = Rectangle.Empty;

    // last good read, so coming back to the same spot is instant
    static Ctx lastCtx;
    static DateTime lastAt = DateTime.MinValue;
    static Point lastPoint;

    // what the last attempt actually did, for the diagnostics window
    public static DateTime LastAt = DateTime.MinValue;
    public static string LastWord = "";
    public static string LastText = "";
    public static Rectangle LastRect = Rectangle.Empty;

    class Hit { public Ctx C; public double Score; }

    const int MODE_CONTRAST = 0, MODE_INVERT = 1, MODE_BINARIZE = 2;

    // Adaptive black/white pass: Otsu-lite on the mean. Text on a dark page comes out
    // dark-on-white, which the OCR engine handles far better than light-on-dark.
    static Bitmap Binarize(Bitmap src)
    {
        var b = new Bitmap(src.Width, src.Height, PixelFormat.Format32bppArgb);
        using (var g = Graphics.FromImage(b)) g.DrawImage(src, 0, 0, src.Width, src.Height);
        var rect = new Rectangle(0, 0, b.Width, b.Height);
        var bd = b.LockBits(rect, ImageLockMode.ReadWrite, PixelFormat.Format32bppArgb);
        try
        {
            int n = bd.Stride * b.Height;
            var buf = new byte[n];
            System.Runtime.InteropServices.Marshal.Copy(bd.Scan0, buf, 0, n);
            long sum = 0; int cnt = 0;
            for (int i = 0; i + 3 < n; i += 4)
            {
                sum += (buf[i] * 114 + buf[i + 1] * 587 + buf[i + 2] * 299) / 1000;
                cnt++;
            }
            int mean = cnt == 0 ? 128 : (int)(sum / cnt);
            bool dark = mean < 120;
            for (int i = 0; i + 3 < n; i += 4)
            {
                int lum = (buf[i] * 114 + buf[i + 1] * 587 + buf[i + 2] * 299) / 1000;
                bool on = dark ? (lum > Math.Max(60, mean + 18)) : (lum < Math.Min(200, mean - 18));
                byte v = (byte)(on ? 0 : 255);
                buf[i] = v; buf[i + 1] = v; buf[i + 2] = v; buf[i + 3] = 255;
            }
            System.Runtime.InteropServices.Marshal.Copy(buf, 0, bd.Scan0, n);
        }
        finally { b.UnlockBits(bd); }
        return b;
    }

    static Bitmap Prep(Bitmap src, int s, int mode)
    {
        var big = new Bitmap(src.Width * s, src.Height * s, PixelFormat.Format32bppArgb);
        using (var g = Graphics.FromImage(big))
        {
            g.InterpolationMode = InterpolationMode.HighQualityBicubic;
            g.PixelOffsetMode = PixelOffsetMode.HighQuality;
            g.DrawImage(src, new Rectangle(0, 0, big.Width, big.Height));
        }
        if (mode == MODE_BINARIZE)
        {
            var bin = Binarize(big);
            big.Dispose();
            return bin;
        }
        bool invert = mode == MODE_INVERT;
        float c = invert ? 1.9f : 1.45f;
        float t = 0.5f * (1f - c);
        float row = invert ? 1f - t : t;
        float sign = invert ? -1f : 1f;
        var m = new ColorMatrix(new[]
        {
            new[] { 0.299f * c * sign, 0.299f * c * sign, 0.299f * c * sign, 0f, 0f },
            new[] { 0.587f * c * sign, 0.587f * c * sign, 0.587f * c * sign, 0f, 0f },
            new[] { 0.114f * c * sign, 0.114f * c * sign, 0.114f * c * sign, 0f, 0f },
            new[] { 0f, 0f, 0f, 1f, 0f },
            new[] { row, row, row, 0f, 1f }
        });
        var dst = new Bitmap(big.Width, big.Height, PixelFormat.Format32bppArgb);
        using (var ia = new ImageAttributes())
        {
            ia.SetColorMatrix(m);
            using (var g = Graphics.FromImage(dst))
                g.DrawImage(big, new Rectangle(0, 0, big.Width, big.Height), 0, 0, big.Width, big.Height, GraphicsUnit.Pixel, ia);
        }
        big.Dispose();
        return dst;
    }

    static byte[] Png(Bitmap b)
    {
        try { using (var ms = new MemoryStream()) { b.Save(ms, ImageFormat.Png); return ms.ToArray(); } }
        catch { return null; }
    }

    static string TrimWord(string w)
    {
        if (string.IsNullOrEmpty(w)) return "";
        char[] cut = { '.', ',', ';', ':', '!', '?', '"', '\'', '(', ')', '[', ']', '{', '}', '<', '>', '\u00AB', '\u00BB', '\u060C', '\u061B', '\u061F', '-', '\u2013', '\u2014', '\u2026', '/', '\\', '|', '*', '_', '=', '\u2019', '\u2018', '\u201C', '\u201D' };
        var s = w.Trim().Trim(cut);
        var sb = new System.Text.StringBuilder(s.Length);
        foreach (var ch in s)
        {
            if (ch == '\u0640' || (ch >= '\u064B' && ch <= '\u0652') || ch == '\u0670') continue;
            sb.Append(ch);
        }
        return sb.ToString().Trim(cut).Trim();
    }

    // Where the capture time goes, for the hover log.
    public static long LastShotMs, LastPrepMs, LastOcrMs;
    public static string LastOcrBreak = "";

    static async Task Read(byte[] png, double cx, double cy, double tol, Rectangle rect, int S, List<Hit> hits)
    {
        if (png == null) return;
        var swOcr = System.Diagnostics.Stopwatch.StartNew();
        using (var ras = new InMemoryRandomAccessStream())
        {
            var dw = new DataWriter(ras);
            dw.WriteBytes(png);
            await dw.StoreAsync();
            dw.DetachStream();
            ras.Seek(0);
            var dec = await BitmapDecoder.CreateAsync(ras);
            using (var sb = await dec.GetSoftwareBitmapAsync(BitmapPixelFormat.Bgra8, BitmapAlphaMode.Premultiplied))
            {
                foreach (var eng in engines)
                {
                    try
                    {
                        var res = await eng.RecognizeAsync(sb);
                        foreach (var line in res.Lines)
                        {
                            var words = line.Words.ToList();
                            for (int i = 0; i < words.Count; i++)
                            {
                                var b = words[i].BoundingRect;
                                double dx = 0, dy = 0;
                                if (cx < b.X) dx = b.X - cx; else if (cx > b.X + b.Width) dx = cx - (b.X + b.Width);
                                if (cy < b.Y) dy = b.Y - cy; else if (cy > b.Y + b.Height) dy = cy - (b.Y + b.Height);
                                // leaving the pointer's own line is worse than moving along it
                                double sx = dx * 0.75, sy = dy * 1.7;
                                double dist = Math.Sqrt(sx * sx + sy * sy);
                                if (dist > tol) continue;
                                if (!Avoid.IsEmpty)
                                {
                                    var sr = new Rectangle((int)(rect.X + b.X / S), (int)(rect.Y + b.Y / S),
                                        Math.Max(1, (int)(b.Width / S)), Math.Max(1, (int)(b.Height / S)));
                                    if (Avoid.IntersectsWith(sr)) continue;
                                }
                                var w = TrimWord(words[i].Text);
                                if (w.Length == 0) continue;
                                var c = new Ctx { Word = w, Idx = i };
                                foreach (var ww in words) c.Line.Add(ww.Text);
                                hits.Add(new Hit { C = c, Score = dist });
                            }
                        }
                    }
                    catch { }
                    // The word under the pointer is what he is looking at: once an engine reads it
                    // there is nothing to gain from running the other engines over the same pixels.
                    if (hits.Count > 0 && hits.Any(h => h.Score <= S * 1.5))
                    {
                        LastOcrBreak = eng.RecognizerLanguage.LanguageTag;
                        break;
                    }
                }
            }
        }
        LastOcrMs = swOcr.ElapsedMilliseconds;
    }

    public static List<string> EngineLangs()
    {
        var l = new List<string>();
        try
        {
            if (engines == null) InitEngines();
            foreach (var e in engines) l.Add(e.RecognizerLanguage.LanguageTag);
        }
        catch { }
        return l;
    }

    static async Task<Ctx> Shot(Point p, Rectangle mon, int W, int H, int S, int mode, List<Hit> hits)
    {
        var rect = new Rectangle(p.X - W / 2, p.Y - H / 2, W, H);
        rect.Intersect(mon);
        if (rect.Width < 24 || rect.Height < 16) return null;
        LastRect = rect;
        var swShot = System.Diagnostics.Stopwatch.StartNew();
        Bitmap shot;
        try
        {
            shot = new Bitmap(rect.Width, rect.Height, PixelFormat.Format32bppArgb);
            using (var g2 = Graphics.FromImage(shot)) g2.CopyFromScreen(rect.Location, Point.Empty, rect.Size);
        }
        catch { return null; }
        LastShotMs = swShot.ElapsedMilliseconds;
        double cx = (p.X - rect.X) * S, cy = (p.Y - rect.Y) * S;
        double tol = S * 4.0;
        try
        {
            var swPrep = System.Diagnostics.Stopwatch.StartNew();
            using (var prepped = Prep(shot, S, mode))
            {
                var bytes = Png(prepped);
                LastPrepMs = swPrep.ElapsedMilliseconds;
                await Read(bytes, cx, cy, tol, rect, S, hits);
            }
        }
        catch { }
        finally { try { shot.Dispose(); } catch { } }
        if (hits.Count == 0) return null;
        var best = hits.OrderBy(h => h.Score).ThenByDescending(h => h.C.Word.Length).First();
        var ar = hits.Where(h => Util.IsArabic(h.C.Word)).OrderBy(h => h.Score).FirstOrDefault();
        var picked = (ar != null && ar.Score <= best.Score + S * 2) ? ar.C : best.C;
        lastCtx = picked; lastAt = DateTime.UtcNow; lastPoint = p;
        LastAt = DateTime.Now; LastWord = picked.Word;
        try { LastText = string.Join(" ", picked.Line); } catch { }
        return picked;
    }

    // Reads the word under the pointer. Several passes are tried in order and the first
    // one that finds a word wins: normal contrast, inverted for dark pages, then a wider
    // region, then a 4x adaptive black/white pass for small or low-contrast text.
    public static async Task<Ctx> WordAt(Point p)
    {
        if (engines == null) InitEngines();
        if (engines.Count == 0) return null;
        if (lastCtx != null && (DateTime.UtcNow - lastAt).TotalMilliseconds < 2000
            && Math.Abs(p.X - lastPoint.X) <= 8 && Math.Abs(p.Y - lastPoint.Y) <= 8)
            return lastCtx;
        Rectangle mon;
        try { mon = Screen.FromPoint(p).Bounds; }
        catch { mon = SystemInformation.VirtualScreen; }
        if (mon.Width < 24 || mon.Height < 24) mon = SystemInformation.VirtualScreen;
        int[,] passes =
        {
            { 460, 96, 3, MODE_CONTRAST },
            { 460, 96, 3, MODE_INVERT },
            { 700, 150, 3, MODE_CONTRAST },
            { 700, 150, 3, MODE_INVERT },
            { 560, 130, 4, MODE_BINARIZE }
        };
        for (int i = 0; i < passes.GetLength(0); i++)
        {
            var hits = new List<Hit>();
            Ctx c = null;
            try { c = await Shot(p, mon, passes[i, 0], passes[i, 1], passes[i, 2], passes[i, 3], hits); }
            catch { }
            if (c != null) return c;
        }
        return null;
    }
}

public static class Log
{
    static readonly object gate = new object();
    public static string FilePath { get { return Path.Combine(Settings.Dir, "error.log"); } }
    public static string Last = "";

    public static void Note(string where, string msg)
    {
        Last = DateTime.Now.ToString("HH:mm:ss") + " " + where + ": " + msg;
        try
        {
            lock (gate)
            {
                Directory.CreateDirectory(Settings.Dir);
                var f = FilePath;
                try { if (File.Exists(f) && new FileInfo(f).Length > 300000) File.Delete(f); } catch { }
                File.AppendAllText(f, DateTime.Now.ToString("yyyy-MM-dd HH:mm:ss") + "  " + where + ": " + msg + "\r\n");
            }
        }
        catch { }
    }

    public static void Err(string where, Exception ex)
    {
        if (ex == null) { Note(where, "error"); return; }
        Last = DateTime.Now.ToString("HH:mm:ss") + " " + where + ": " + ex.GetType().Name + ": " + ex.Message;
        try
        {
            lock (gate)
            {
                Directory.CreateDirectory(Settings.Dir);
                var f = FilePath;
                try { if (File.Exists(f) && new FileInfo(f).Length > 300000) File.Delete(f); } catch { }
                File.AppendAllText(f, DateTime.Now.ToString("yyyy-MM-dd HH:mm:ss") + "  " + where + ": " + ex.GetType().Name + ": " + ex.Message + "\r\n" + ex.StackTrace + "\r\n");
            }
        }
        catch { }
    }
}

public static class History
{
    public class Item { public string Word; public DateTime Time; public int Count; }
    static readonly List<Item> items = new List<Item>();
    static string FilePath { get { return Path.Combine(Settings.Dir, "history.tsv"); } }

    public static void Load()
    {
        items.Clear();
        try
        {
            if (!File.Exists(FilePath)) return;
            foreach (var l in File.ReadLines(FilePath))
            {
                var p = l.Split('\t');
                if (p.Length < 2) continue;
                DateTime t;
                DateTime.TryParse(p[1], out t);
                Touch(p[0].TrimStart('\uFEFF'), t, false);
            }
        }
        catch { }
    }

    static void Touch(string w, DateTime t, bool persist)
    {
        var it = items.FirstOrDefault(x => string.Equals(x.Word, w, StringComparison.OrdinalIgnoreCase));
        if (it == null) { it = new Item { Word = w }; items.Add(it); }
        it.Count++;
        it.Time = t;
        if (persist)
        {
            try
            {
                Directory.CreateDirectory(Settings.Dir);
                File.AppendAllText(FilePath, w + "\t" + t.ToString("s") + "\r\n", new UTF8Encoding(false));
            }
            catch { }
        }
    }

    public static void Add(string w)
    {
        if (string.IsNullOrWhiteSpace(w)) return;
        Touch(w.Trim(), DateTime.Now, true);
    }

    public static List<Item> Search(string q)
    {
        return items.Where(x => string.IsNullOrEmpty(q) || x.Word.IndexOf(q, StringComparison.OrdinalIgnoreCase) >= 0).OrderByDescending(x => x.Time).ToList();
    }

    public static void Clear()
    {
        items.Clear();
        try { File.Delete(FilePath); } catch { }
    }
}
