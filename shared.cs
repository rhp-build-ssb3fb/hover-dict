using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;

// One saved word or word state, as stored in the shared file.
public class Vocab
{
    public string Word = "", Lang = "en", State = "", Def = "", Pos = "", Ipa = "", Source = "";
    public bool Saved;
    public long Added, Updated;
    public string Key { get { return KeyOf(Word, Lang); } }

    public static string KeyOf(string w, string l)
    {
        return (string.IsNullOrEmpty(l) ? "en" : l) + "|" + (w ?? "").Trim().ToLowerInvariant();
    }

    public static string LangOf(string w)
    {
        return Util.IsArabic(w ?? "") ? "ar" : "en";
    }
}

// Shared saved words and word states, read and written by every app that uses
// %APPDATA%\VidLingoDictionaries. Last write wins per word by the "updated" stamp,
// and fields this app does not use are written back untouched.
public static class VocabStore
{
    public const int Format = 1;
    public const string Known = "known", ToLearn = "tolearn", DontLearn = "dontlearn", Special = "special";

    static readonly Dictionary<string, Vocab> map = new Dictionary<string, Vocab>(StringComparer.OrdinalIgnoreCase);
    static readonly Dictionary<string, JsonObject> raw = new Dictionary<string, JsonObject>(StringComparer.OrdinalIgnoreCase);
    static bool loaded;

    // The self test points this at a temporary folder so it never touches the user's own words.
    public static string RootOverride;

    public static string Root
    {
        get { return RootOverride ?? Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData), "VidLingoDictionaries"); }
    }

    public static string FilePath { get { return Path.Combine(Root, "shared-vocab.json"); } }

    static string LegacyPath
    {
        get { return Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData), "VidLingo", "shared-vocab.json"); }
    }

    static long Now() { return DateTimeOffset.UtcNow.ToUnixTimeMilliseconds(); }

    public static void Load()
    {
        map.Clear();
        raw.Clear();
        loaded = true;
        try { foreach (var o in ReadFile(LegacyPath)) Merge(o); } catch { }
        try { foreach (var o in ReadFile(FilePath)) Merge(o); } catch { }
        if (!File.Exists(FilePath)) ImportSavedTsv();
    }

    static List<JsonObject> ReadFile(string path)
    {
        var res = new List<JsonObject>();
        try
        {
            if (!File.Exists(path)) return res;
            var txt = File.ReadAllText(path, Encoding.UTF8);
            if (txt.Trim().Length == 0) return res;
            JsonNode node = null;
            try { node = JsonNode.Parse(txt); } catch { return res; }
            JsonArray arr = node as JsonArray;
            if (arr == null)
            {
                var obj = node as JsonObject;
                if (obj != null) arr = obj["words"] as JsonArray;
            }
            if (arr == null) return res;
            foreach (var n in arr)
            {
                var o = n as JsonObject;
                if (o != null) res.Add(o);
            }
        }
        catch { }
        return res;
    }

    static string Str(JsonObject o, string k)
    {
        try
        {
            var v = o[k] as JsonValue;
            if (v == null) return "";
            string s;
            if (v.TryGetValue<string>(out s)) return s ?? "";
            return v.ToJsonString().Trim('"');
        }
        catch { return ""; }
    }

    static long Num(JsonObject o, string k)
    {
        try
        {
            var v = o[k] as JsonValue;
            if (v == null) return 0;
            long l;
            if (v.TryGetValue<long>(out l)) return l;
            double d;
            if (v.TryGetValue<double>(out d)) return (long)d;
            string s;
            if (v.TryGetValue<string>(out s)) { long.TryParse(s, out l); return l; }
        }
        catch { }
        return 0;
    }

    static bool Flag(JsonObject o, string k)
    {
        try
        {
            var v = o[k] as JsonValue;
            if (v == null) return false;
            bool b;
            if (v.TryGetValue<bool>(out b)) return b;
            long l;
            if (v.TryGetValue<long>(out l)) return l != 0;
            string s;
            if (v.TryGetValue<string>(out s)) return s == "true" || s == "1";
        }
        catch { }
        return false;
    }

    static string Clean(string state)
    {
        var s = (state ?? "").Trim().ToLowerInvariant();
        if (s == Known || s == ToLearn || s == DontLearn || s == Special) return s;
        return "";
    }

    static void Merge(JsonObject o)
    {
        var w = Str(o, "word").Trim();
        if (w.Length == 0) return;
        var lang = Str(o, "lang");
        if (lang.Length == 0) lang = Vocab.LangOf(w);
        var key = Vocab.KeyOf(w, lang);
        var v = new Vocab
        {
            Word = w,
            Lang = lang,
            State = Clean(Str(o, "state")),
            Saved = Flag(o, "saved"),
            Added = Num(o, "added"),
            Updated = Num(o, "updated"),
            Def = Str(o, "definition"),
            Pos = Str(o, "pos"),
            Ipa = Str(o, "ipa"),
            Source = Str(o, "source")
        };
        Vocab old;
        if (map.TryGetValue(key, out old) && old.Updated > v.Updated) return;
        map[key] = v;
        JsonObject copy = null;
        try { copy = JsonNode.Parse(o.ToJsonString()) as JsonObject; } catch { }
        if (copy != null) raw[key] = copy;
    }

    static void Write()
    {
        try
        {
            Directory.CreateDirectory(Root);
            var arr = new JsonArray();
            foreach (var kv in raw.OrderBy(x => x.Value == null ? 0 : Num(x.Value, "updated")))
            {
                if (kv.Value == null) continue;
                var copy = JsonNode.Parse(kv.Value.ToJsonString());
                if (copy != null) arr.Add(copy);
            }
            var rootObj = new JsonObject();
            rootObj["format"] = Format;
            rootObj["words"] = arr;
            var tmp = FilePath + ".tmp";
            File.WriteAllText(tmp, rootObj.ToJsonString(new JsonSerializerOptions { WriteIndented = true }), new UTF8Encoding(false));
            File.Move(tmp, FilePath, true);
        }
        catch { }
    }

    static Vocab Ensure(string word, string lang)
    {
        if (!loaded) Load();
        word = (word ?? "").Trim();
        if (word.Length == 0) return null;
        if (string.IsNullOrEmpty(lang)) lang = Vocab.LangOf(word);
        var key = Vocab.KeyOf(word, lang);
        Vocab v;
        if (!map.TryGetValue(key, out v))
        {
            v = new Vocab { Word = word, Lang = lang, Added = Now() };
            map[key] = v;
        }
        return v;
    }

    static void Put(Vocab v)
    {
        if (v == null) return;
        if (v.Updated <= 0) v.Updated = Now();
        if (v.Added <= 0) v.Added = v.Updated;
        var key = v.Key;
        JsonObject o;
        if (!raw.TryGetValue(key, out o) || o == null) o = new JsonObject();
        o["word"] = v.Word;
        o["lang"] = v.Lang;
        o["state"] = v.State ?? "";
        o["saved"] = v.Saved;
        o["added"] = v.Added;
        o["updated"] = v.Updated;
        o["source"] = "hoverdict";
        if (!string.IsNullOrEmpty(v.Def)) o["definition"] = v.Def;
        raw[key] = o;
        map[key] = v;
        Write();
    }

    public static string StateOf(string word)
    {
        return StateOf(word, Vocab.LangOf(word ?? ""));
    }

    public static string StateOf(string word, string lang)
    {
        if (!loaded) Load();
        var w = (word ?? "").Trim();
        if (w.Length == 0) return "";
        Vocab v;
        return map.TryGetValue(Vocab.KeyOf(w, string.IsNullOrEmpty(lang) ? Vocab.LangOf(w) : lang), out v) ? v.State : "";
    }

    public static bool IsSaved(string word)
    {
        return IsSaved(word, Vocab.LangOf(word ?? ""));
    }

    public static bool IsSaved(string word, string lang)
    {
        if (!loaded) Load();
        var w = (word ?? "").Trim();
        if (w.Length == 0) return false;
        Vocab v;
        return map.TryGetValue(Vocab.KeyOf(w, string.IsNullOrEmpty(lang) ? Vocab.LangOf(w) : lang), out v) && v.Saved;
    }

    public static void SetState(string word, string lang, string state)
    {
        var v = Ensure(word, lang);
        if (v == null) return;
        v.State = Clean(state);
        v.Updated = Now();
        Put(v);
    }

    public static void SetSaved(string word, string lang, bool saved, string definition = null)
    {
        var v = Ensure(word, lang);
        if (v == null) return;
        v.Saved = saved;
        if (saved && !string.IsNullOrEmpty(definition)) v.Def = definition;
        v.Updated = Now();
        Put(v);
    }

    public static List<Vocab> All()
    {
        if (!loaded) Load();
        return map.Values.OrderByDescending(x => x.Updated).ToList();
    }

    public static List<Vocab> WithState(string state)
    {
        if (!loaded) Load();
        var s = Clean(state);
        return map.Values.Where(x => x.State == s).OrderByDescending(x => x.Updated).ToList();
    }

    public static int Count(string state)
    {
        if (!loaded) Load();
        var s = Clean(state);
        return map.Values.Count(x => x.State == s);
    }

    static void ImportSavedTsv()
    {
        try
        {
            var f = Path.Combine(Settings.Dir, "saved.tsv");
            if (!File.Exists(f)) return;
            long baseTs = Now() - 86400000L * 3650L;
            int i = 0;
            foreach (var line in File.ReadLines(f))
            {
                var p = line.TrimStart('\uFEFF').Split('\t');
                if (p.Length == 0 || p[0].Trim().Length == 0) continue;
                var w = p[0].Trim();
                var v = Ensure(w, Vocab.LangOf(w));
                if (v == null || v.Saved) continue;
                v.Saved = true;
                v.Def = p.Length > 1 ? p[1] : "";
                v.Updated = baseTs + (i++ * 1000L);
                if (v.Added <= 0) v.Added = v.Updated;
                var key = v.Key;
                var o = new JsonObject();
                o["word"] = v.Word;
                o["lang"] = v.Lang;
                o["state"] = "";
                o["saved"] = true;
                o["added"] = v.Added;
                o["updated"] = v.Updated;
                o["source"] = "hoverdict";
                if (!string.IsNullOrEmpty(v.Def)) o["definition"] = v.Def;
                raw[key] = o;
                map[key] = v;
            }
            if (i > 0) Write();
        }
        catch { }
    }
}
