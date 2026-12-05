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
    public bool AutoSpeak { get; set; } = true;
    public string Theme { get; set; } = "dark";
    public string CustomBg { get; set; } = "#1E2128";
    public string CustomAccent { get; set; } = "#3478F6";
    public string Voice { get; set; } = "";
    public int SpeechRate { get; set; } = 0;
    public string AudioFolder { get; set; } = "";
    public string TtsCommand { get; set; } = "";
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

    public static void Set(string name, string customBg, string customAccent)
    {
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

public static class Util
{
    public static bool IsArabic(string s)
    {
        if (string.IsNullOrEmpty(s)) return false;
        foreach (var c in s) if (c >= 0x0600 && c <= 0x06FF) return true;
        return false;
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
    public static string DirPath => Path.Combine(Settings.Dir, "dicts");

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
        return list.Distinct(StringComparer.OrdinalIgnoreCase).OrderBy(x => x, StringComparer.OrdinalIgnoreCase).ToList();
    }

    static void Watch()
    {
        var roots = new List<string> { DirPath };
        roots.AddRange(Roots);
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

    static void LoadCore()
    {
        lock (report) report.Clear();
        var m = new Dictionary<string, List<Entry>>();
        try
        {
            Directory.CreateDirectory(DirPath);
            EnsureBuiltin();
            var readme = Path.Combine(DirPath, "README.txt");
            if (!File.Exists(readme))
            {
                File.WriteAllText(readme, "Put dictionary files here, then use the tray menu: Reload dictionaries.\r\n\r\n.tsv / .txt / .csv : one entry per line, word TAB meaning (csv: word,meaning). Use \\n for a line break.\r\n.json : {\"word\": \"meaning\", ...}\r\nLines starting with # are ignored. Any number of files, Arabic supported.\r\n");
                File.WriteAllText(Path.Combine(DirPath, "sample.tsv"), "hello\tمرحبا\r\nserendipity\tمصادفة سعيدة\r\nكتاب\tbook\r\n", new System.Text.UTF8Encoding(true));
            }
            foreach (var f in Files())
            {
                var ext = Path.GetExtension(f).ToLowerInvariant();
                var name = Path.GetFileNameWithoutExtension(f);
                if (name.StartsWith("builtin-wordnet")) name = "WordNet 3.0";
                else if (name.StartsWith("builtin-awn")) name = "Arabic WordNet (CC BY-SA 3.0)";
                else if (name.StartsWith("builtin-cmudict")) name = "CMUdict pronunciation (BSD)";
                else if (name.StartsWith("builtin-wiktionary-enwikt-idioms")) name = "Idioms and phrases (English Wiktionary, CC BY-SA)";
                else if (name.StartsWith("builtin-wiktionary-enwikt-usage")) name = "Usage examples (English Wiktionary, CC BY-SA)";
                else if (name.StartsWith("builtin-wiktionary-enwikt")) name = "English Wiktionary translations (CC BY-SA)";
                else if (name.StartsWith("builtin-wiktionary")) name = "Wiktionary (CC BY-SA)";
                else if (name.StartsWith("builtin-tatoeba")) name = "Tatoeba EN-AR (CC BY 2.0 FR)";
                try
                {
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
                        foreach (var line in File.ReadLines(f))
                        {
                            if (line.Length == 0 || line[0] == '#') continue;
                            int i = line.IndexOf('\t');
                            if (i < 0 && ext == ".csv") i = line.IndexOf(',');
                            if (i <= 0) continue;
                            Add(m, line.Substring(0, i), line.Substring(i + 1).Trim().Replace("\\n", "\n"), name);
                        }
                    }
                }
                catch { }
            }
        }
        catch { }
        try { lock (report) File.WriteAllText(Path.Combine(Settings.Dir, "dictionary-report.txt"), "File | detected format | status\r\n" + string.Join("\r\n", report) + "\r\n"); } catch { }
        var keys = m.Keys.ToArray();
        Array.Sort(keys, StringComparer.Ordinal);
        sortedKeys = keys;
        map = m;
        Count = m.Values.Sum(v => v.Count);
    }

    static readonly List<string> report = new List<string>();
    static int addedN;

    static void Rep(string f, string kind, string status)
    {
        lock (report) report.Add(Path.GetFileName(f) + " | " + kind + " | " + status);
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
                case "mdict": Rep(f, "MDict (mdx/mdd)", "NOT READABLE yet: needs extra decompression code, send a sample file"); return;
                case "zip": Rep(f, "zip container", "NOT READABLE: unknown dictionary package, send a sample file"); return;
                default: Rep(f, kind, "NOT READABLE: unknown or proprietary/encrypted format, send a sample file"); return;
            }
            Rep(f, kind, addedN > before ? "OK, " + (addedN - before) + " entries" : "no entries found");
        }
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

    static string Inflate(byte[] b, int off, int len)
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
        return Encoding.UTF8.GetString(ms.ToArray());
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
        while (p < idx.Length)
        {
            int z = Array.IndexOf(idx, (byte)0, p);
            if (z < 0 || z + 1 + ol + 4 > idx.Length) break;
            string w = Encoding.UTF8.GetString(idx, p, z - p);
            p = z + 1;
            long off = BE(idx, p, ol); p += ol;
            long sz = BE(idx, p, 4); p += 4;
            if (off < 0 || sz <= 0 || off + sz > dict.Length) continue;
            Add(m, w, StarText(dict, (int)off, (int)sz, sts), bname);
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

    public static async Task<Result> Run(string word, Settings s, string[] phrases)
    {
        var key = word.ToLowerInvariant() + "|" + s.Target + "|" + s.Online + "|" + s.TranslateSentences;
        lock (cache) { if (cache.TryGetValue(key, out var c)) return c; }
        var r = new Result { Word = word, Arabic = Util.IsArabic(word) };
        if (phrases != null) foreach (var ph in phrases) r.Offline.AddRange(Dicts.Find(ph));
        int pc = r.Offline.Count;
        foreach (var st in Util.Stems(word))
        {
            r.Offline.AddRange(Dicts.Find(st));
            if (r.Offline.Count > pc) break;
        }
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
        if (r.Offline.Count == 0) r.Offline.AddRange(Dicts.Prefix(word, 8));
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

    public static async Task<Ctx> WordAt(Point p)
    {
        if (engines == null) InitEngines();
        if (engines.Count == 0) return null;
        const int W = 520, H = 110, S = 2;
        var rect = new Rectangle(p.X - W / 2, p.Y - H / 2, W, H);
        rect.Intersect(SystemInformation.VirtualScreen);
        if (rect.Width < 20 || rect.Height < 20) return null;
        byte[] png;
        using (var small = new Bitmap(rect.Width, rect.Height, PixelFormat.Format32bppArgb))
        {
            using (var g2 = Graphics.FromImage(small)) g2.CopyFromScreen(rect.Location, Point.Empty, rect.Size);
            using (var big = new Bitmap(rect.Width * S, rect.Height * S, PixelFormat.Format32bppArgb))
            {
                using (var g = Graphics.FromImage(big))
                {
                    g.InterpolationMode = InterpolationMode.HighQualityBicubic;
                    g.DrawImage(small, 0, 0, big.Width, big.Height);
                }
                using (var ms = new MemoryStream()) { big.Save(ms, ImageFormat.Png); png = ms.ToArray(); }
            }
        }
        double cx = (p.X - rect.X) * S, cy = (p.Y - rect.Y) * S;
        var hits = new List<Ctx>();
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
                            int i = 0;
                            foreach (var w in line.Words)
                            {
                                var b = w.BoundingRect;
                                if (cx >= b.X - 4 && cx <= b.X + b.Width + 4 && cy >= b.Y - 4 && cy <= b.Y + b.Height + 4)
                                {
                                    var c = new Ctx { Word = w.Text, Idx = i };
                                    foreach (var ww in line.Words) c.Line.Add(ww.Text);
                                    hits.Add(c);
                                }
                                i++;
                            }
                        }
                    }
                    catch { }
                }
            }
        }
        var ar = hits.FirstOrDefault(h => Util.IsArabic(h.Word));
        return ar ?? hits.FirstOrDefault();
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
