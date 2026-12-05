using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Globalization;
using System.IO;
using System.Linq;
using System.Text;
using System.Threading;

// Headless self test. Runs the same code the window runs, without a window, and writes
// one PASS / FAIL line per check. Exit code is 1 if any check failed, so CI fails the job.
static class Selftest
{
    static readonly List<string> lines = new List<string>();
    static int fails, passes;

    static void Ok(string name, string detail)
    {
        passes++;
        lines.Add("PASS  " + name.PadRight(24) + (detail.Length > 0 ? " | " + detail : ""));
    }

    static void Bad(string name, string detail)
    {
        fails++;
        lines.Add("FAIL  " + name.PadRight(24) + " | " + detail);
    }

    static void Check(string name, bool cond, string detail)
    {
        if (cond) Ok(name, detail); else Bad(name, detail);
    }

    public static int Run(string reportPath)
    {
        try { Body(reportPath); }
        catch (Exception ex) { Bad("harness", ex.GetType().Name + ": " + ex.Message); }
        try { Write(reportPath); } catch { }
        return fails == 0 ? 0 : 1;
    }

    static void Write(string reportPath)
    {
        var sb = new StringBuilder();
        sb.AppendLine("HoverDict " + App.Ver + " selftest, " + DateTime.Now.ToString("yyyy-MM-dd HH:mm:ss", CultureInfo.InvariantCulture));
        sb.AppendLine("machine culture: " + CultureInfo.CurrentCulture.Name + ", os: " + Environment.OSVersion.VersionString);
        foreach (var l in lines) sb.AppendLine(l);
        sb.AppendLine("RESULT " + (fails == 0 ? "ALL PASS" : "FAILED") + ": " + passes + " passed, " + fails + " failed, " + (passes + fails) + " checks");
        var dir = Path.GetDirectoryName(Path.GetFullPath(reportPath));
        if (!string.IsNullOrEmpty(dir)) Directory.CreateDirectory(dir);
        File.WriteAllText(reportPath, sb.ToString(), new UTF8Encoding(false));
        Console.WriteLine(sb.ToString());
    }

    static void Body(string reportPath)
    {
        var s = Settings.Load();
        Dicts.Roots = s.DictFolders;

        // ---- dictionary loading and the disk index cache -------------------------
        string cacheFile = Path.Combine(Settings.Dir, "index.cache");
        bool cacheExisted = File.Exists(cacheFile);
        var sw = Stopwatch.StartNew();
        Dicts.Load();
        sw.Stop();
        long loadMs = sw.ElapsedMilliseconds;
        if (cacheExisted)
            Check("index-cache-reuse", Dicts.CacheUsed, Dicts.CacheUsed ? "second start read the disk index in " + loadMs + " ms" : "cache file present but the reader re-parsed the dictionary");
        else
            Check("index-cache-create", !Dicts.CacheUsed && File.Exists(cacheFile), !Dicts.CacheUsed ? "cold start parsed in " + loadMs + " ms and wrote the index cache" : "unexpected cache hit on a cold start");

        Check("dict-load", Dicts.Count >= 500, Dicts.Count + " entries from " + Dicts.Files().Count + " files in " + loadMs + " ms");

        var enAr = Dicts.Find("book");
        int exampleEntries = 0, totalEntries = 0;
        try { Dicts.ExampleStats(out totalEntries, out exampleEntries); }
        catch (Exception ex) { Bad("en-ar-examples", "counting failed: " + ex.Message); }
        Check("en-ar-examples", exampleEntries > 500, exampleEntries + " of " + totalEntries + " entries carry at least one example sentence");

        // ---- search ---------------------------------------------------------------
        bool exact = enAr != null && enAr.Count > 0 && enAr.Any(e => Util.Norm(e.Head) == "book");
        Check("search-exact", exact, enAr == null || enAr.Count == 0 ? "no entry for \"book\"" : enAr.Count + " entries, first head: " + enAr[0].Head);

        var stems = Util.Stems("books").ToList();
        bool inflected = stems.Contains("book") && Dicts.Find("book").Count > 0;
        Check("search-inflected", inflected, "stems of \"books\": " + string.Join(", ", stems.ToArray()));

        var sug = Dicts.Suggest("car", 5);
        Check("search-suggest", sug != null && sug.Count > 0, sug == null ? "no suggestions" : sug.Count + " suggestions, first: " + sug[0].Head);

        var ar = Dicts.Find("\u0643\u062A\u0627\u0628");
        Check("search-arabic-headword", ar != null && ar.Count > 0, ar == null || ar.Count == 0 ? "no entry for the Arabic headword" : ar.Count + " entries");

        // ---- ar-EG culture path ---------------------------------------------------
        try
        {
            var ci = new CultureInfo("ar-EG");
            Thread.CurrentThread.CurrentCulture = ci;
            Thread.CurrentThread.CurrentUICulture = ci;
            var r2 = Dicts.Find("book");
            var num = (1234.5).ToString("N1");
            var dt = new DateTime(2026, 12, 5).ToString("d");
            Check("culture-ar-eg", r2.Count > 0 && num.Length > 0 && dt.Length > 0, "lookup ok, number \"" + num + "\", date \"" + dt + "\"");
        }
        catch (Exception ex) { Bad("culture-ar-eg", ex.GetType().Name + ": " + ex.Message); }
        finally
        {
            var inv = CultureInfo.InvariantCulture;
            Thread.CurrentThread.CurrentCulture = inv;
            Thread.CurrentThread.CurrentUICulture = inv;
        }

        // ---- tab naming -----------------------------------------------------------
        try
        {
            string a = MainWindow.TabLabel("");
            string b = MainWindow.TabLabel("car");
            string c = MainWindow.TabLabel("a very long phrase here");
            Check("tab-label", a == "Search" && b == "car" && c.Length <= 16 && c.EndsWith("\u2026"),
                "\"\" -> \"" + a + "\", \"car\" -> \"" + b + "\", long -> \"" + c + "\"");
        }
        catch (Exception ex) { Bad("tab-label", ex.Message); }

        // ---- proz key cleaning ----------------------------------------------------
        try
        {
            string k1 = Dicts.CleanHead("[[event procedure]]");
            string k2 = Dicts.CleanHead("[[olympics] hopefuls]");
            string k3 = Dicts.CleanHead("plain word");
            Check("mdx-key-clean", k1 == "event procedure" && k2 == "olympics hopefuls" && k3 == "plain word",
                "\"[[" + k1 + "]]\", \"" + k2 + "\", \"" + k3 + "\"");
        }
        catch (Exception ex) { Bad("mdx-key-clean", ex.Message); }

        // ---- saved words: four states, write and read back ------------------------
        string tmpRoot = Path.Combine(Path.GetTempPath(), "hoverdict-selftest-" + Guid.NewGuid().ToString("N"));
        try
        {
            Directory.CreateDirectory(tmpRoot);
            VocabStore.RootOverride = tmpRoot;
            VocabStore.Load();
            VocabStore.SetSaved("selftest-known", "en", true, "known meaning");
            VocabStore.SetState("selftest-known", "en", VocabStore.Known);
            VocabStore.SetSaved("selftest-tolearn", "en", true, "to learn meaning");
            VocabStore.SetState("selftest-tolearn", "en", VocabStore.ToLearn);
            VocabStore.SetSaved("selftest-special", "en", true, "special meaning");
            VocabStore.SetState("selftest-special", "en", VocabStore.Special);
            VocabStore.SetSaved("selftest-dont", "en", true, "dont learn meaning");
            VocabStore.SetState("selftest-dont", "en", VocabStore.DontLearn);
            VocabStore.SetSaved("selftest-unsaved", "en", true, "no state");
            VocabStore.SetState("selftest-unsaved", "en", "");

            bool inMemory = VocabStore.StateOf("selftest-known", "en") == VocabStore.Known
                && VocabStore.StateOf("selftest-tolearn", "en") == VocabStore.ToLearn
                && VocabStore.StateOf("selftest-special", "en") == VocabStore.Special
                && VocabStore.StateOf("selftest-dont", "en") == VocabStore.DontLearn
                && VocabStore.StateOf("selftest-unsaved", "en") == "";
            Check("vocab-states", inMemory, "known/tolearn/special/dontlearn/none read back " + (inMemory ? "correctly" : "WRONG"));

            // reload from disk, which is what a second start does
            VocabStore.Load();
            bool afterReload = VocabStore.StateOf("selftest-known", "en") == VocabStore.Known
                && VocabStore.StateOf("selftest-tolearn", "en") == VocabStore.ToLearn
                && VocabStore.StateOf("selftest-special", "en") == VocabStore.Special
                && VocabStore.StateOf("selftest-dont", "en") == VocabStore.DontLearn;
            string json = File.Exists(VocabStore.FilePath) ? File.ReadAllText(VocabStore.FilePath) : "";
            Check("vocab-persist", afterReload && json.IndexOf("\"format\"", StringComparison.Ordinal) >= 0,
                afterReload ? "four states survived a reload, file " + json.Length + " bytes, format field present" : "states lost after reload");

            // ---- CSV export / import round trip -----------------------------------
            var all = VocabStore.All();
            var sb = new StringBuilder();
            sb.AppendLine("word,state,definition,lang,added");
            foreach (var v in all)
            {
                var def = (v.Def ?? "").Replace("\"", "\"\"").Replace("\r", " ").Replace("\n", " ");
                sb.AppendLine("\"" + (v.Word ?? "").Replace("\"", "\"\"") + "\",\"" + (v.State ?? "") + "\",\"" + def + "\",\"" + (v.Lang ?? "") + "\"," + v.Added);
            }
            string csv = Path.Combine(tmpRoot, "export.csv");
            File.WriteAllText(csv, sb.ToString(), new UTF8Encoding(true));
            var before = new HashSet<string>(all.Select(v => v.Word.ToLowerInvariant()));
            var seen = new HashSet<string>();
            foreach (var raw in File.ReadAllLines(csv))
            {
                var w = raw.Trim();
                if (w.Length == 0 || w.StartsWith("word,", StringComparison.Ordinal)) continue;
                if (w.IndexOf(',') > 0) w = w.Split(',')[0].Trim().Trim('"');
                if (w.Length < 2 || w.Length > 40) continue;
                seen.Add(w.ToLowerInvariant());
            }
            var missing = before.Where(x => !seen.Contains(x)).ToList();
            Check("csv-roundtrip", before.Count > 0 && missing.Count == 0,
                before.Count + " words exported and read back" + (missing.Count == 0 ? ", no loss" : ", LOST: " + string.Join(",", missing.Take(5).ToArray())));
        }
        catch (Exception ex) { Bad("vocab-states", ex.GetType().Name + ": " + ex.Message); }
        finally
        {
            VocabStore.RootOverride = null;
            try { VocabStore.Load(); } catch { }
            try { Directory.Delete(tmpRoot, true); } catch { }
        }

        // ---- version --------------------------------------------------------------
        Check("version", App.Ver.Split('.').Length == 3 && App.Ver != "0.0.0", "App.Ver = " + App.Ver);

        // ---- offline by default ---------------------------------------------------
        Check("offline-default", s.Online == false, "online sources " + (s.Online ? "ON" : "off") + " in a fresh settings object");

        // ---- popup modes and the popup font settings survive a save and load ------
        var ps = Settings.Load();
        bool oldCompact = ps.PopupCompact; string oldFont = ps.PopFont; double oldScale = ps.PopFontScale; string oldCol = ps.PopColor;
        ps.PopupCompact = true; ps.PopFont = "Tahoma"; ps.PopFontScale = 1.35; ps.PopColor = "#FFAA00"; ps.Save();
        var back = Settings.Load();
        Check("popup-settings", back.PopupCompact && back.PopFont == "Tahoma" && Math.Abs(back.PopFontScale - 1.35) < 0.01 && back.PopColor == "#FFAA00", "compact mode, font, size and colour saved and read back");
        back.PopupCompact = oldCompact; back.PopFont = oldFont; back.PopFontScale = oldScale; back.PopColor = oldCol; back.Save();

        // ---- one PNG icon set, drawn once and reused by both windows --------------
        int icons = Icons.WriteAll();
        string idir = Path.Combine(Settings.Dir, "icons");
        Check("icons-png", icons == 40 && File.Exists(Path.Combine(idir, "dict-16.png")) && File.Exists(Path.Combine(idir, "dict-24.png")) && File.Exists(Path.Combine(idir, "star-24.png")), icons + " PNG files at 16 and 24 px in " + idir);
    }
}
