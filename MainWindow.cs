using System;
using System.Collections.Generic;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.IO;
using System.Linq;
using System.Windows.Forms;

class Btn3D : Button
{
    bool down, hot;
    public Btn3D()
    {
        SetStyle(ControlStyles.UserPaint | ControlStyles.AllPaintingInWmPaint | ControlStyles.OptimizedDoubleBuffer | ControlStyles.ResizeRedraw, true);
        FlatStyle = FlatStyle.Flat;
    }
    static Color Adj(Color c, int n)
    {
        return Color.FromArgb(Math.Max(0, Math.Min(255, c.R + n)), Math.Max(0, Math.Min(255, c.G + n)), Math.Max(0, Math.Min(255, c.B + n)));
    }
    protected override void OnMouseEnter(EventArgs e) { hot = true; Invalidate(); base.OnMouseEnter(e); }
    protected override void OnMouseLeave(EventArgs e) { hot = false; down = false; Invalidate(); base.OnMouseLeave(e); }
    protected override void OnMouseDown(MouseEventArgs e) { down = true; Invalidate(); base.OnMouseDown(e); }
    protected override void OnMouseUp(MouseEventArgs e) { down = false; Invalidate(); base.OnMouseUp(e); }
    protected override void OnPaint(PaintEventArgs e)
    {
        var g = e.Graphics;
        // A button that carries an icon image draws only the image: the PNG is the whole look.
        if (Image != null)
        {
            g.SmoothingMode = SmoothingMode.AntiAlias;
            g.InterpolationMode = InterpolationMode.HighQualityBicubic;
            g.Clear(Parent != null ? Parent.BackColor : BackColor);
            int side = Math.Min(Image.Width, Math.Min(Width - 4, Height - 4));
            int x = (Width - side) / 2, y = (Height - side) / 2;
            if (down) { x++; y++; }
            g.DrawImage(Image, new Rectangle(x, y, side, side));
            return;
        }
        var r = new Rectangle(0, 0, Width - 1, Height - 1);
        var b = BackColor;
        Color top = Adj(b, hot ? 26 : 16), bot = Adj(b, -16);
        if (down) { var t = top; top = bot; bot = t; }
        using (var br = new LinearGradientBrush(new Rectangle(0, 0, Math.Max(1, Width), Math.Max(1, Height)), top, bot, 90f)) g.FillRectangle(br, r);
        using (var pen = new Pen(Color.FromArgb(90, 0, 0, 0))) g.DrawRectangle(pen, r);
        if (!down) using (var pen = new Pen(Color.FromArgb(80, 255, 255, 255))) g.DrawLine(pen, 1, 1, Math.Max(1, Width - 3), 1);
        var rect = ClientRectangle;
        if (down) rect.Offset(1, 1);
        var fl = TextFormatFlags.VerticalCenter | TextFormatFlags.EndEllipsis | TextFormatFlags.NoPrefix;
        if (TextAlign == ContentAlignment.MiddleLeft) { fl |= TextFormatFlags.Left; rect.X += 12; rect.Width -= 12; }
        else fl |= TextFormatFlags.HorizontalCenter;
        TextRenderer.DrawText(g, Text, Font, rect, Enabled ? ForeColor : Th.Dim, fl);
    }
}

class ResultView : Panel
{
    Dictionary<string, string> tr;
    public double Zoom = 1.0;
    // A narrow window shows one popup-like block instead of the full entry list.
    public bool Compact;
    public Action<int> OnCtrlWheel;
    public Action<string> OnSpeakWord;
    public Action<string, string> OnSaveWord;
    readonly ToolTip rtt = new ToolTip { InitialDelay = 250, AutoPopDelay = 8000 };
    readonly FlowLayoutPanel flow = new FlowLayoutPanel();
    Result cur;
    int lastW;
    int W { get { return Math.Max(300, Width - 50); } }
    static Color Bg { get { return Th.Bg; } }
    static Color HeadC { get { return Th.Head; } }
    static Color PosC { get { return Th.Pos; } }
    static Color TransC { get { return Th.Trans; } }
    static Color Dim { get { return Th.Dim; } }
    static Color TextC { get { return Th.ResText; } }
    Control host;
    int cw;
    Color lbg = Th.Bg;
    public Func<string, bool> IsSaved;
    // Cards are built as they are needed: five on the first pass, more when he scrolls.
    List<CardModel> models;
    int builtN;
    Label moreLbl;
    public int Drawn { get { return builtN; } }
    public int PendingShown;
    public Action OnMore;
    // The results are a printed dictionary page: entries separated by a thin rule, no boxes.
    // The old card form is kept behind HOVERDICT_CARDS=1 so the two can be photographed side by side.
    public static readonly bool Plain = Environment.GetEnvironmentVariable("HOVERDICT_CARDS") != "1";
    // The check harness builds the rest of the cards on demand, to time what scrolling costs.
    public int FillAll() { if (models != null) AppendCards(models.Count); return builtN; }

    public ResultView()
    {
        AutoScroll = true;
        BackColor = Bg;
        flow.FlowDirection = FlowDirection.TopDown;
        flow.WrapContents = false;
        flow.AutoSize = true;
        flow.AutoSizeMode = AutoSizeMode.GrowAndShrink;
        flow.BackColor = Bg;
        flow.Dock = DockStyle.Top;
        flow.Padding = new Padding(14, 10, 14, 10);
        host = flow;
        cw = 300;
        Controls.Add(flow);
        MouseWheel += Wheel;
        flow.MouseWheel += Wheel;
        Scroll += (o, e) =>
        {
            try
            {
                if (models != null && builtN < models.Count && Math.Abs(AutoScrollPosition.Y) + ClientSize.Height >= flow.Height - 260)
                    AppendCards(10);
            }
            catch { }
        };
        Resize += (o, e) => { if (cur != null && Math.Abs(lastW - Width) > 25) Render(cur); };
    }

    void Wheel(object o, MouseEventArgs e)
    {
        if ((ModifierKeys & Keys.Control) != 0 && OnCtrlWheel != null) OnCtrlWheel(e.Delta);
    }

    Label Mk(string t, float size, Color c, FontStyle st = FontStyle.Regular, int indent = 0)
    {
        bool rtl = Util.MostlyArabic(t);
        var f = new Font("Segoe UI", (float)(size * Zoom), st);
        int w = cw - indent;
        // A maximum width plus AutoSize is the only shape that reliably wraps a long line inside
        // the card. A fixed-width label drew the line once and cut it at the card edge.
        var l = new Label { Text = t, Font = f, ForeColor = c, AutoSize = true, MaximumSize = new Size(w, 0), Margin = new Padding(indent, 0, 0, 1), BackColor = lbg };
        if (rtl) l.RightToLeft = RightToLeft.Yes;
        l.MouseWheel += Wheel;
        return l;
    }

    Label Sep()
    {
        return new Label { AutoSize = false, Width = cw, Height = 1, BackColor = Th.Sep, Margin = new Padding(0, 4, 0, 6) };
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

    static string FirstPos(string text)
    {
        foreach (var raw in (text ?? "").Split('\n'))
        {
            var ln = raw.Trim();
            if (ln.Length > 2 && ln[0] == '[')
            {
                int c = ln.IndexOf(']');
                if (c > 1) return ln.Substring(1, c - 1);
            }
        }
        return "";
    }

    FlowLayoutPanel NewCard()
    {
        var p = new FlowLayoutPanel { FlowDirection = FlowDirection.TopDown, WrapContents = false, AutoSize = true, AutoSizeMode = AutoSizeMode.GrowAndShrink, BackColor = Th.Card, Padding = new Padding(14, 8, 14, 6), Margin = new Padding(0, 0, 0, 10) };
        p.Paint += (o, e) => { using (var pen = new Pen(Th.Sep)) e.Graphics.DrawRectangle(pen, 0, 0, p.Width - 1, p.Height - 1); };
        p.MouseWheel += Wheel;
        return p;
    }

    Control HeadRow(string head, string text)
    {
        var row = new Panel { Width = cw, Height = (int)(30 * Math.Max(1.0, Zoom)), BackColor = lbg, Margin = new Padding(0, 0, 0, 1) };
        var l = new Label { Text = head, Font = new Font("Segoe UI", (float)(14f * Zoom), FontStyle.Bold), ForeColor = HeadC, AutoSize = true, Location = new Point(0, 4), BackColor = lbg };
        l.MouseWheel += Wheel;
        row.Controls.Add(l);
        var pos = FirstPos(text);
        if (pos.Length > 0)
        {
            var pf = new Font("Segoe UI", (float)(9f * Zoom), FontStyle.Regular);
            var psz = TextRenderer.MeasureText(pos, pf);
            var pl = new Label { Text = pos, Font = pf, ForeColor = Th.UiText, BackColor = PosC, AutoSize = false, Size = new Size(psz.Width + 16, psz.Height + 6), TextAlign = ContentAlignment.MiddleCenter };
            pl.Location = new Point(Math.Max(0, cw - pl.Width), 6);
            row.Controls.Add(pl);
        }
        return row;
    }

    Control ActionRow(string head, string text)
    {
        var row = new Panel { Width = cw, Height = 32, BackColor = lbg, Margin = new Padding(0, 0, 0, 0) };
        var sp = new Button { Text = "\U0001F50A", Size = new Size(36, 32), FlatStyle = FlatStyle.Flat, ForeColor = Color.FromArgb(40, 170, 200), BackColor = lbg, Font = new Font("Segoe UI Emoji", 11f), Location = new Point(Math.Max(0, cw - 78), 2), TabStop = false };
        sp.FlatAppearance.BorderSize = 0;
        sp.Click += (o, e) => { if (OnSpeakWord != null) OnSpeakWord(head); };
        rtt.SetToolTip(sp, "Pronounce this word");
        bool saved = IsSaved != null && IsSaved(head);
        var st = new Button { Text = saved ? "\u2605" : "\u2606", Size = new Size(36, 32), FlatStyle = FlatStyle.Flat, ForeColor = saved ? Color.FromArgb(255, 200, 87) : Dim, BackColor = lbg, Font = new Font("Segoe UI Emoji", 11f), Location = new Point(Math.Max(0, cw - 40), 2), TabStop = false };
        st.FlatAppearance.BorderSize = 0;
        st.Click += (o, e) => { if (OnSaveWord != null) OnSaveWord(head, FirstMeaning(text)); st.Text = "\u2605"; st.ForeColor = Color.FromArgb(255, 200, 87); };
        rtt.SetToolTip(st, "Save this word to favourites");
        row.Controls.Add(sp);
        row.Controls.Add(st);
        return row;
    }

    void AddTr(string key, int indent)
    {
        string t;
        if (tr != null && key != null && tr.TryGetValue(key, out t)) host.Controls.Add(Mk(t, 11.5f, TransC, FontStyle.Regular, indent));
    }

    void AddLines(string text)
    {
        var rows = text.Split('\n');
        // The pos badge on the head row already shows the bracketed tag; do not print it again here.
        var badge = FirstPos(text);
        bool badgeSeen = false;
        foreach (var raw in rows)
        {
            var ln = raw.Trim();
            if (ln.Length == 0) continue;
            if (ln[0] == '[' && ln.IndexOf(']') > 0)
            {
                int c = ln.IndexOf(']');
                var tag = ln.Substring(1, c - 1).Trim();
                var rest = ln.Substring(c + 1).Trim();
                bool isBadge = !badgeSeen && badge.Length > 0 && string.Equals(tag, badge, StringComparison.OrdinalIgnoreCase);
                if (isBadge) badgeSeen = true;
                if (!isBadge) host.Controls.Add(Mk(ln.Substring(0, c + 1), 10.5f, PosC, FontStyle.Bold, 14));
                if (rest.Length > 0) { host.Controls.Add(Mk(rest, 12f, Util.IsArabic(rest) ? TransC : TextC, FontStyle.Regular, 24)); AddTr(rest, 34); }
                else if (!isBadge) { }
            }
            else if (ln[0] == '=') host.Controls.Add(Mk(ln, 10.5f, Dim, FontStyle.Regular, 24));
            else if (ln[0] == '"') { host.Controls.Add(Mk(ln, 10.5f, Dim, FontStyle.Italic, 24)); AddTr(ln, 34); }
            else host.Controls.Add(Mk(ln, 12f, Util.IsArabic(ln) ? TransC : TextC, FontStyle.Regular, 14));
        }
    }

    // Shrink a card to the width its own text needs, so a short definition does not leave
    // a wide empty strip on the right. Long text keeps the full width.
    void FitCard(FlowLayoutPanel card)
    {
        int natural = 0;
        foreach (Control c in card.Controls)
        {
            var lb = c as Label;
            if (lb != null && !string.IsNullOrEmpty(lb.Text))
            {
                int n = TextRenderer.MeasureText(lb.Text, lb.Font).Width + lb.Margin.Left + lb.Margin.Right;
                if (n > natural) natural = n;
                continue;
            }
            var row = c as Panel;
            if (row == null) continue;
            int leftNeed = 0, tailNeed = 0;
            foreach (Control k in row.Controls)
            {
                int fromRight = row.Width - k.Left;
                var kl = k as Label;
                int textW = kl != null && !string.IsNullOrEmpty(kl.Text) ? TextRenderer.MeasureText(kl.Text, kl.Font).Width : k.Width;
                if (fromRight < textW + 60) { if (fromRight > tailNeed) tailNeed = fromRight; }
                else if (k.Left + textW > leftNeed) leftNeed = k.Left + textW;
            }
            int need = leftNeed + (leftNeed > 0 ? 24 : 0) + tailNeed;
            if (need > natural) natural = need;
        }
        int pad = card.Padding.Left + card.Padding.Right;
        int target = Math.Min(cw, Math.Max(240, natural + pad + 2));
        if (target >= cw - 8) return;
        int inner = target - pad;
        foreach (Control c in card.Controls)
        {
            var lb = c as Label;
            if (lb != null)
            {
                lb.MaximumSize = new Size(Math.Max(40, inner - lb.Margin.Left), 0);
                continue;
            }
            var row = c as Panel;
            if (row == null) continue;
            int oldW = row.Width;
            row.Width = inner;
            foreach (Control k in row.Controls)
            {
                int fromRight = oldW - k.Left;
                k.Left = Math.Max(0, inner - fromRight);
            }
        }
        card.Width = target;
    }

    // The compact block: word, phonetic, pos, the Arabic meaning, one example and the icon row.
    int RenderCompact(Result r)
    {
        var first = r.Offline.OrderByDescending(x => Util.IsArabic(x.Text) ? 1 : 0).FirstOrDefault();
        string head = first != null && !string.IsNullOrEmpty(first.Head) ? first.Head : r.Word;
        if (!string.IsNullOrEmpty(head)) host.Controls.Add(Mk(head, 17f, HeadC, FontStyle.Bold));
        if (!string.IsNullOrEmpty(r.Phonetic)) host.Controls.Add(Mk(r.Phonetic, 11f, Dim));
        if (first != null)
        {
            var pos = FirstPos(first.Text);
            if (pos.Length > 0) host.Controls.Add(Mk("[" + pos + "]", 10.5f, PosC, FontStyle.Bold));
        }
        if (first != null)
        {
            var meaning = FirstMeaning(first.Text);
            if (meaning.Length > 0) host.Controls.Add(Mk(meaning, 12f, Util.IsArabic(meaning) ? TransC : TextC));
        }
        if (first != null && !string.IsNullOrEmpty(first.Example)) host.Controls.Add(Mk("\u201C" + first.Example + "\u201D", 11f, Dim, FontStyle.Italic));
        // The Arabic line comes last, the way the popup shows it.
        if (!string.IsNullOrEmpty(r.Translation)) host.Controls.Add(Mk(r.Translation, 15f, TransC, FontStyle.Regular, 14));
        if (first != null) host.Controls.Add(ActionRow(head ?? "", first.Text));
        int n = first != null ? 1 : 0;
        if (n == 0 && !r.Loading && Dicts.Busy) host.Controls.Add(Mk(Dicts.HeadwordsReady ? "Still loading the dictionaries (" + Dicts.BusyDone + " of " + Dicts.BusyTotal + "): nothing for this word yet." : Dicts.IndexLine(), 11f, Dim, FontStyle.Italic));
        else if (n == 0 && !r.Loading) host.Controls.Add(Mk("No result. Check the connection or add a dictionary.", 11f, Dim));
        if (r.Loading) host.Controls.Add(Mk("Looking up...", 11f, Dim));
        return n;
    }

    // ---------------- card model ----------------
    // One card per headword. Sources are merged into that card, and every line is split into
    // runs of one script so English and Arabic never share a label: that is what moved the
    // brackets in a mixed line and cut the definition at the card edge.
    readonly HashSet<string> expandedCards = new HashSet<string>(StringComparer.OrdinalIgnoreCase);

    static bool ArChar(char c) { return (c >= '\u0600' && c <= '\u06FF') || (c >= '\u0750' && c <= '\u077F') || (c >= '\uFB50' && c <= '\uFEFF'); }

    internal static int Script(char c)
    {
        if ((c >= '\u0600' && c <= '\u06FF') || (c >= '\u0750' && c <= '\u077F') || (c >= '\uFB50' && c <= '\uFEFF')) return 1;
        if ((c >= 'A' && c <= 'Z') || (c >= 'a' && c <= 'z') || (c >= '\u00C0' && c <= '\u024F') || (c >= '\u0370' && c <= '\u03FF')) return 2;
        return 0;
    }

    // Split a line at script changes only. Punctuation, spaces and digits stay with the run they
    // sit in, otherwise an Arabic list separated by commas falls apart into one word per line.
    internal static List<KeyValuePair<string, bool>> Runs(string line)
    {
        var res = new List<KeyValuePair<string, bool>>();
        var sb = new System.Text.StringBuilder();
        int cur = 0;
        Action flush = () =>
        {
            var t = sb.ToString().Trim();
            if (t.Length > 0) res.Add(new KeyValuePair<string, bool>(t, cur == 1));
            sb.Clear();
        };
        foreach (var ch in line)
        {
            int sc = Script(ch);
            if (sc != 0)
            {
                if (cur == 0) cur = sc;
                else if (sc != cur)
                {
                    // A bracket or space at the boundary belongs with the run that follows it:
                    // "(Egyptian)" stays whole instead of leaving a stray "(" on the Arabic run.
                    var txt = sb.ToString();
                    int cut = txt.Length;
                    // Only whitespace and an opening bracket move to the run that follows. A closing
                    // bracket stays with the text it closes, otherwise "(a conveyance ... railway)"
                    // came out as "(a conveyance ... railway" with the bracket stranded on the Arabic.
                    while (cut > 0)
                    {
                        char tc = txt[cut - 1];
                        if (char.IsWhiteSpace(tc) || tc == '(' || tc == '[' || tc == '{' || tc == '"' || tc == '\u201C' || tc == '\'') cut--;
                        else break;
                    }
                    var carry = txt.Substring(cut);
                    sb.Clear(); sb.Append(txt.Substring(0, cut));
                    flush();
                    sb.Append(carry);
                    cur = sc;
                }
            }
            sb.Append(ch);
        }
        flush();
        return res;
    }

    internal class Sense
    {
        public string Pos = "", Text = "", Example = "", Source = "";
        public List<string> Ar = new List<string>();
    }

    internal class CardModel
    {
        public string Head = "", Phonetic = "", HeadAr = "";
        public bool Pending;
        public List<Sense> Senses = new List<Sense>();
        public List<string> Sources = new List<string>();
        public List<string[]> Examples = new List<string[]>();
        // Arabic that arrived without an English sense: it goes under the first sense that lands.
        public List<string> PendingAr = new List<string>();
        public void Add(Sense s)
        {
            if ((s.Text ?? "").Length > 0)
            {
                foreach (var x in Senses)
                {
                    if (!SameDef(x.Text, s.Text)) continue;
                    if (s.Text.Length > x.Text.Length) x.Text = s.Text;
                    MergeAr(x.Ar, s.Ar);
                    if (x.Example.Length == 0) x.Example = s.Example;
                    if (x.Pos.Length == 0) x.Pos = s.Pos;
                    return;
                }
            }
            Senses.Add(s);
        }
    }

    static string CleanPart(string t)
    {
        return (t ?? "").Replace("\u200f", "").Replace("\u200e", "").Trim();
    }

    static string FirstPhonetic(string text)
    {
        foreach (var raw in (text ?? "").Split('\n'))
        {
            var ln = raw.Trim();
            if (ln.Length > 2 && ln[0] == '/' && ln.IndexOf('/', 1) > 1) return ln;
            // The pronunciation packs write "Pronunciation (US): /k\u0251\u02d0r/", so the slash group
            // has to be picked out of the line instead of requiring the line to start with it.
            if (ln.StartsWith("Pronunciation", StringComparison.OrdinalIgnoreCase))
            {
                int a = ln.IndexOf('/');
                if (a >= 0) { int b = ln.IndexOf('/', a + 1); if (b > a + 1) return ln.Substring(a, b - a + 1); }
            }
        }
        return "";
    }

    // The same word however a source voweled or accented it: Arabic harakat, the tatweel, and Latin
    // combining accents all go before anything is compared. Without this "سيارة" and "سَيّارَة" were
    // two different translations and both ended up on the line.
    static string KeyText(string s)
    {
        if (string.IsNullOrEmpty(s)) return "";
        var sb = new System.Text.StringBuilder(s.Length);
        foreach (var ch in s.Normalize(System.Text.NormalizationForm.FormD))
        {
            if (System.Globalization.CharUnicodeInfo.GetUnicodeCategory(ch) == System.Globalization.UnicodeCategory.NonSpacingMark) continue;
            if (ch >= '\u064B' && ch <= '\u065F') continue;
            if (ch == '\u0670' || ch == '\u0640') continue;
            if (ch >= '\u06D6' && ch <= '\u06ED') continue;
            sb.Append(ch);
        }
        return sb.ToString();
    }

    // Two senses are the same sense when their definitions read the same once brackets and case are
    // ignored: the packs repeat "a motor vehicle with four wheels" with and without a gloss bracket.
    static string DefKey(string s)
    {
        if (string.IsNullOrEmpty(s)) return "";
        s = KeyText(s);
        var sb = new System.Text.StringBuilder(s.Length);
        bool gap = false;
        foreach (var ch in s)
        {
            if (ch == '(' || ch == ')' || ch == '[' || ch == ']' || ch == '{' || ch == '}') continue;
            if (char.IsWhiteSpace(ch)) { gap = true; continue; }
            if (gap && sb.Length > 0) sb.Append(' ');
            gap = false;
            sb.Append(char.ToLowerInvariant(ch));
        }
        return sb.ToString().Trim().Trim('.', ';', ':', ',', '\u060C');
    }

    // One Arabic line per sense. Several translations of the same sense are a comma-separated list on
    // one line, never a stack of lines.
    static void MergeAr(List<string> into, IEnumerable<string> more)
    {
        var all = new List<string>();
        var seen = new List<string>();
        Action<string> take = delegate (string raw)
        {
            foreach (var piece in (raw ?? "").Split(new[] { '\u060C', ',', ';', '\u061B' }, StringSplitOptions.RemoveEmptyEntries))
            {
                var t = piece.Trim().Trim('(', ')', '[', ']', ':', '.').Trim();
                if (t.Length == 0) continue;
                var k = KeyText(t);
                if (k.Length == 0 || seen.Contains(k)) continue;
                seen.Add(k);
                all.Add(t);
            }
        };
        foreach (var a in into) take(a);
        foreach (var a in more) take(a);
        into.Clear();
        if (all.Count > 0) into.Add(string.Join("\u060C ", all));
    }

    // Same sense when the definitions read the same, or when the shorter one is a whole-word prefix
    // of the longer: the Arabic WordNet gloss stops at "a motor vehicle with four wheels" where the
    // other source carries on "; usually propelled by an internal combustion engine".
    static bool SameDef(string a, string b)
    {
        var ka = DefKey(a); var kb = DefKey(b);
        if (ka.Length == 0 || kb.Length == 0) return false;
        if (ka == kb) return true;
        var shortK = ka.Length <= kb.Length ? ka : kb;
        var longK = ka.Length <= kb.Length ? kb : ka;
        if (shortK.Length < 12) return false;
        if (longK.Length > shortK.Length * 3) return false;
        return longK.StartsWith(shortK, StringComparison.Ordinal) && (longK[shortK.Length] == ' ' || longK[shortK.Length] == ';' || longK[shortK.Length] == ',');
    }

    // One line of the stored entry is one sense. The packs write a line as
    // "[pos] sense: Arabic, Arabic" (Wiktionary), "[pos] (gloss) Arabic" (WordNet and AWN),
    // "\"example\"" and "- example" (examples), "Usage examples:" and "Pronunciation ..." (notes).
    // Splitting a line into a label per script run turned one sense into four fragments, which is
    // why the page read as nonsense: a sense is a line, not a script run.
    static List<Sense> ParseSenses(Entry e, string src) { List<string> drop; return ParseSenses(e, src, out drop); }

    // leftover: Arabic lines that found no English sense. They are not senses of their own; the card
    // puts them under the first sense that does arrive, and if none ever does the entry says so.
    static List<Sense> ParseSenses(Entry e, string src, out List<string> leftover)
    {
        leftover = new List<string>();
        var list = new List<Sense>();
        Sense cur = null;
        var pending = new List<string>();
        string pos = FirstPos(e.Text);
        foreach (var raw in (e.Text ?? "").Split('\n'))
        {
            var ln = raw.Trim();
            if (ln.Length == 0) continue;
            if (ln.StartsWith("Usage examples", StringComparison.OrdinalIgnoreCase)) continue;
            if (ln.StartsWith("Pronunciation", StringComparison.OrdinalIgnoreCase)) continue;
            if (ln[0] == '"' || ln.StartsWith("- "))
            {
                if (cur != null && cur.Example.Length == 0) cur.Example = ln.Trim('"', ' ', '-', '\u201C', '\u201D');
                continue;
            }
            if (ln[0] == '=') continue;
            var tag = pos;
            if (ln[0] == '[' && ln.IndexOf(']') > 0)
            {
                int c = ln.IndexOf(']');
                tag = ln.Substring(1, c - 1).Trim();
                ln = ln.Substring(c + 1).Trim();
                if (ln.Length == 0) continue;
            }
            var english = "";
            var arabic = new List<string>();
            foreach (var r in Runs(ln))
            {
                if (r.Value) arabic.Add(CleanPart(r.Key));
                else if (english.Length == 0) english = CleanPart(r.Key);
            }
            english = english.Trim().TrimEnd(':', ';', ',', '\u060C').Trim();
            var ar = new List<string>();
            foreach (var a in arabic)
            {
                var t = a.Trim().Trim('(', ')', '[', ']', '\u060C', ';', ',', ':', '.').Trim();
                if (t.Length > 0 && !ar.Contains(t)) ar.Add(t);
            }
            if (english.Length == 0 && ar.Count == 0) continue;
            if (english.Length == 0)
            {
                // Arabic with no English gloss is not a sense of its own: it belongs to the sense that
                // follows, otherwise the numbered list starts at 2 with a bare Arabic line above it.
                pending.AddRange(ar);
                continue;
            }
            Sense same = null;
            foreach (var x in list) if (SameDef(x.Text, english)) { same = x; break; }
            if (same != null)
            {
                if (english.Length > same.Text.Length) same.Text = english;
                MergeAr(same.Ar, ar);
                if (same.Example.Length == 0 && cur != null && cur.Example.Length > 0) same.Example = cur.Example;
                cur = same;
                continue;
            }
            cur = new Sense { Pos = tag, Text = english, Source = src };
            MergeAr(cur.Ar, pending.Concat(ar));
            pending.Clear();
            list.Add(cur);
        }
        if (pending.Count > 0 && list.Count > 0) MergeAr(list[list.Count - 1].Ar, pending);
        else if (pending.Count > 0) leftover.AddRange(pending);
        return list;
    }

    internal static List<CardModel> Models(Result r)
    {
        var order = new List<string>();
        var byHead = new Dictionary<string, CardModel>(StringComparer.OrdinalIgnoreCase);
        Func<string, CardModel> Get = delegate (string head)
        {
            CardModel m;
            if (head == null) head = "";
            if (!byHead.TryGetValue(head, out m)) { m = new CardModel { Head = head }; byHead[head] = m; order.Add(head); }
            return m;
        };
        foreach (var e in r.Offline.OrderByDescending(x => Util.IsArabic(x.Text) ? 1 : 0))
        {
            // A headword from the headword index whose entry text has not been read yet: the card
            // shows the word and says the entry is still coming. Once every file is in, a placeholder
            // has no owner any more, so it makes no card at all - it can never sit on "loading".
            if (string.IsNullOrEmpty(e.Text) && string.IsNullOrEmpty(e.Dict))
            {
                if (!Dicts.Busy) continue;
                Get(string.IsNullOrEmpty(e.Head) ? r.Word : e.Head).Pending = true;
                continue;
            }
            var m = Get(string.IsNullOrEmpty(e.Head) ? r.Word : e.Head);
            if (string.IsNullOrEmpty(m.Phonetic)) m.Phonetic = FirstPhonetic(e.Text);
            var src = e.Dict ?? "";
            if (src.Length > 0 && !m.Sources.Contains(src)) m.Sources.Add(src);
            // An Arabic line with no English gloss never becomes a numbered sense, and a pronunciation
            // line is a phonetic on the headword, never a sense: ParseSenses drops both. What is left
            // over is not a definition, so the entry shows what it has and the card says the rest.
            List<string> leftover;
            var parsed = ParseSenses(e, src, out leftover);
            foreach (var sn in parsed) m.Add(sn);
            if (leftover.Count > 0)
            {
                // A source gave Arabic and no English sense: that is the meaning of the word, so it
                // sits under the headword as a translation, and the numbered senses start at 1 from
                // the first English one.
                var all = new List<string>();
                if (!string.IsNullOrEmpty(m.HeadAr)) all.AddRange(m.HeadAr.Split(new[] { "\u060C " }, StringSplitOptions.RemoveEmptyEntries));
                MergeAr(all, leftover);
                m.HeadAr = string.Join("\u060C ", all);
            }
        }
        if (r.Defs.Count > 0 || r.Examples.Count > 0 || r.Translation != null)
        {
            var m = Get(r.Word ?? "");
            if (string.IsNullOrEmpty(m.Phonetic) && !string.IsNullOrEmpty(r.Phonetic)) m.Phonetic = r.Phonetic;
            if (!string.IsNullOrEmpty(r.Translation)) m.HeadAr = r.Translation;
            foreach (var d in r.Defs) m.Add(new Sense { Pos = d.Pos ?? "", Text = d.Text ?? "", Example = d.Example ?? "", Source = "HoverDict" });
            foreach (var ex in r.Examples) m.Examples.Add(ex);
            if (!m.Sources.Contains("HoverDict")) m.Sources.Add("HoverDict");
        }
        var list = new List<CardModel>();
        foreach (var h in order)
        {
            var m = byHead[h];
            // A headword whose only content is its pronunciation still earns a card: the phonetic is
            // shown on the headword line and the card says plainly that there is no definition.
            if (m.Senses.Count > 0 || !string.IsNullOrEmpty(m.HeadAr) || !string.IsNullOrEmpty(m.Phonetic) || m.Pending) list.Add(m);
        }
        return list;
    }

    Control HeadLine(CardModel m)
    {
        var row = new Panel { Width = cw, Height = (int)(32 * Math.Max(1.0, Zoom)), BackColor = lbg, Margin = new Padding(0, 0, 0, 2) };
        var h = new Label { Text = m.Head, Font = new Font("Segoe UI", (float)(15f * Zoom), FontStyle.Bold), ForeColor = HeadC, AutoSize = true, Location = new Point(0, 2), BackColor = lbg };
        h.MouseWheel += Wheel;
        row.Controls.Add(h);
        if (!string.IsNullOrEmpty(m.Phonetic))
        {
            var p = new Label { Text = m.Phonetic, Font = new Font("Segoe UI", (float)(10.5f * Zoom)), ForeColor = Dim, AutoSize = true, Location = new Point(h.Width + 10, 8), BackColor = lbg };
            p.MouseWheel += Wheel;
            row.Controls.Add(p);
        }
        var pos = m.Senses.Select(x => x.Pos).FirstOrDefault(x => !string.IsNullOrEmpty(x));
        if (!string.IsNullOrEmpty(pos))
        {
            var pf = new Font("Segoe UI", (float)(9f * Zoom));
            var psz = TextRenderer.MeasureText(pos, pf);
            var pl = new Label { Text = pos, Font = pf, ForeColor = Th.UiText, BackColor = PosC, AutoSize = false, Size = new Size(psz.Width + 14, psz.Height + 4), TextAlign = ContentAlignment.MiddleCenter };
            pl.Location = new Point(Math.Max(0, cw - pl.Width), 6);
            row.Controls.Add(pl);
        }
        return row;
    }

    Label Rule()
    {
        var l = new Label { AutoSize = false, Width = Math.Max(80, cw), Height = 1, BackColor = Th.Sep, Margin = new Padding(0, 12, 0, 12) };
        l.MouseWheel += Wheel;
        return l;
    }

    // One dictionary entry, printed: headword, then the phonetic and the part of speech on the same
    // line, then numbered senses with their Arabic underneath, examples in italic, source last.
    // Arabic is set a size larger than the English so its diacritics stay legible, and the Arabic
    // line keeps a wider bottom margin so the two never read as one paragraph.
    void BuildPlainEntry(CardModel m, int maxSenses)
    {
        host = flow; cw = W; lbg = Th.Bg;
        var row = new FlowLayoutPanel
        {
            FlowDirection = FlowDirection.LeftToRight,
            WrapContents = true,
            AutoSize = true,
            AutoSizeMode = AutoSizeMode.GrowAndShrink,
            MaximumSize = new Size(Math.Max(200, cw), 0),
            BackColor = Th.Bg,
            Margin = new Padding(0, 4, 0, 6)
        };
        row.Controls.Add(Mk(m.Head, 15.5f, HeadC, FontStyle.Bold));
        if (!string.IsNullOrEmpty(m.Phonetic)) row.Controls.Add(Mk(m.Phonetic, 10.5f, Dim, FontStyle.Regular, 0));
        var pos = string.Join(", ", m.Senses.Select(x => x.Pos).Where(x => !string.IsNullOrEmpty(x)).Distinct());
        if (pos.Length > 0) row.Controls.Add(Mk(pos, 10.5f, PosC, FontStyle.Bold, 0));
        flow.Controls.Add(row);
        if (m.Senses.Count == 0 && string.IsNullOrEmpty(m.HeadAr))
        {
            // The headword is known and the entry text is still being read. Say so quietly instead of
            // showing an empty entry or claiming there is no result.
            flow.Controls.Add(Mk(Dicts.EmptyLine(), 10.5f, Dim, FontStyle.Italic, 2));
            return;
        }
        // The Arabic of an entry that gave no English sense, printed under the headword before the list.
        if (!string.IsNullOrEmpty(m.HeadAr)) flow.Controls.Add(Mk(m.HeadAr, 14f, TransC, FontStyle.Regular, 26));
        int i = 0;
        foreach (var sen in m.Senses.Take(maxSenses))
        {
            i++;
            if (!string.IsNullOrEmpty(sen.Text)) flow.Controls.Add(Mk(i + ".\u200E  " + sen.Text, 12f, TextC, FontStyle.Regular, 0));
            foreach (var a in sen.Ar) flow.Controls.Add(Mk(a, 14f, TransC, FontStyle.Regular, 26));
            if (!string.IsNullOrEmpty(sen.Example)) flow.Controls.Add(Mk("\u201C" + sen.Example + "\u201D", 11f, Dim, FontStyle.Italic, 34));
        }
        if (m.Senses.Count > maxSenses)
            flow.Controls.Add(Mk("+ " + (m.Senses.Count - maxSenses) + " more in the main window", 10f, Dim, FontStyle.Regular, 0));
        var src = string.Join(" \u00B7 ", m.Sources.Where(x => !string.IsNullOrEmpty(x)).Distinct());
        if (src.Length > 0) flow.Controls.Add(Mk(src, 9f, Dim, FontStyle.Regular, 0));
    }

    void CardControls(Control card, CardModel m)
    {
        card.Controls.Add(HeadLine(m));
        if (m.Senses.Count == 0 && string.IsNullOrEmpty(m.HeadAr))
        {
            card.Controls.Add(Mk(Dicts.EmptyLine(), 10f, Dim, FontStyle.Italic, 2));
            return;
        }
        string ar = !string.IsNullOrEmpty(m.HeadAr) ? m.HeadAr : m.Senses.SelectMany(x => x.Ar).FirstOrDefault();
        if (!string.IsNullOrEmpty(ar)) card.Controls.Add(Mk(ar, 13.5f, TransC, FontStyle.Regular, 2));
        bool all = expandedCards.Contains(m.Head);
        int show = all ? m.Senses.Count : Math.Min(3, m.Senses.Count);
        for (int i = 0; i < show; i++)
        {
            var s = m.Senses[i];
            if (!string.IsNullOrEmpty(s.Text)) card.Controls.Add(Mk((i + 1) + ".\u200E  " + s.Text, 11.5f, TextC, FontStyle.Regular, 2));
            foreach (var a in s.Ar) card.Controls.Add(Mk(a, 12f, TransC, FontStyle.Regular, 26));
            if (!string.IsNullOrEmpty(s.Example)) card.Controls.Add(Mk("\u201C" + s.Example + "\u201D", 10.5f, Dim, FontStyle.Italic, 26));
        }
        if (!all && m.Senses.Count > 3)
        {
            var more = new Button { Text = "+ " + (m.Senses.Count - 3) + " more", Size = new Size(110, 24), FlatStyle = FlatStyle.Flat, ForeColor = Dim, BackColor = Th.Card, Margin = new Padding(2, 2, 0, 2), TabStop = false, TextAlign = ContentAlignment.MiddleLeft };
            more.FlatAppearance.BorderSize = 0;
            more.MouseWheel += Wheel;
            more.Click += (o, e) => { expandedCards.Add(m.Head); Render(cur); };
            card.Controls.Add(more);
        }
        int exShown = 0;
        foreach (var ex in m.Examples)
        {
            if (!all && exShown >= 2) break;
            exShown++;
            if (!string.IsNullOrEmpty(ex[0])) card.Controls.Add(Mk(ex[0], 10.5f, TextC, FontStyle.Regular, 26));
            if (ex.Length > 1 && !string.IsNullOrEmpty(ex[1])) card.Controls.Add(Mk(ex[1], 11f, TransC, FontStyle.Regular, 26));
        }
        if (m.Sources.Count > 0) card.Controls.Add(Mk(string.Join("  \u00B7  ", m.Sources), 9f, Dim, FontStyle.Regular, 2));
        card.Controls.Add(ActionRow(m.Head, m.Senses.Count > 0 ? m.Senses[0].Text : ""));
    }

    public void Clear()
    {
        cur = null;
        foreach (Control c in flow.Controls.Cast<Control>().ToList()) { flow.Controls.Remove(c); c.Dispose(); }
    }

    public int Render(Result r) { return Render(r, 5); }

    void AppendCards(int k)
    {
        if (models == null || k <= 0) return;
        int added = 0;
        try
        {
            // The "showing the first N" line always stays below the last card.
            if (moreLbl != null && !moreLbl.IsDisposed) { try { flow.Controls.Remove(moreLbl); } catch { } }
            flow.SuspendLayout();
            while (builtN < models.Count && added < k)
            {
                var m = models[builtN];
                builtN++; added++;
                if (m.Pending) PendingShown++;
                if (Plain)
                {
                    if (builtN > 1) flow.Controls.Add(Rule());
                    BuildPlainEntry(m, int.MaxValue);
                }
                else
                {
                    var card = NewCard();
                    // Each control added to a live card made the card lay itself out again; on a
                    // keystroke that is a dozen layouts per card. Build the whole card first, then
                    // lay it out once.
                    card.SuspendLayout();
                    host = card; cw = W - 30; lbg = Th.Card;
                    CardControls(card, m);
                    FitCard(card);
                    card.ResumeLayout(true);
                    host = flow; cw = W; lbg = Th.Bg;
                    flow.Controls.Add(card);
                }
            }
            flow.ResumeLayout(true);
        }
        catch { try { flow.ResumeLayout(true); } catch { } }
        if (moreLbl != null && !moreLbl.IsDisposed)
        {
            if (builtN >= models.Count) { try { flow.Controls.Remove(moreLbl); moreLbl.Dispose(); } catch { } moreLbl = null; }
            else
            {
                moreLbl.Text = "Showing the first " + builtN + " of " + models.Count + " words. Scroll for more, or type more letters to narrow it down.";
                try { flow.Controls.Add(moreLbl); } catch { }
            }
        }
        if (added > 0 && OnMore != null) { try { OnMore(); } catch { } }
    }

    public int Render(Result r, int first)
    {
        cur = r;
        lastW = Width;
        tr = r.Tr;
        host = flow; cw = W; lbg = Th.Bg;
        BackColor = Th.Bg; flow.BackColor = Th.Bg;
        SuspendLayout();
        flow.SuspendLayout();
        foreach (Control c in flow.Controls.Cast<Control>().ToList()) { flow.Controls.Remove(c); c.Dispose(); }
        models = null; builtN = 0; moreLbl = null; PendingShown = 0;
        if (Compact)
        {
            int nc = RenderCompact(r);
            flow.ResumeLayout(true);
            ResumeLayout(true);
            flow.PerformLayout();
            PerformLayout();
            AutoScrollPosition = new Point(0, 0);
            Invalidate(true);
            return nc;
        }
        models = Models(r);
        builtN = 0;
        AppendCards(first);
        if (models.Count > builtN)
        {
            moreLbl = Mk("Showing the first " + builtN + " of " + models.Count + " words. Scroll for more, or type more letters to narrow it down.", 11f, Dim);
            host.Controls.Add(moreLbl);
        }
        int n = builtN;

        if (n == 0 && !r.Loading && Dicts.Busy) host.Controls.Add(Mk(Dicts.HeadwordsReady ? "Still loading the dictionaries (" + Dicts.BusyDone + " of " + Dicts.BusyTotal + "): nothing for this word yet." : Dicts.IndexLine(), 11f, Dim, FontStyle.Italic));
        else if (n == 0 && !r.Loading) host.Controls.Add(Mk("No result. Check the connection or add a dictionary.", 11f, Dim));
        if (r.Loading) host.Controls.Add(Mk("Looking up...", 11f, Dim));
        flow.ResumeLayout(true);
        ResumeLayout(true);
        flow.PerformLayout();
        PerformLayout();
        AutoScrollPosition = new Point(0, 0);
        Invalidate(true);
        return n;
    }
}

class PackInfo
{
    public string Id = "", Name = "", Version = "", Licence = "", Lang = "", Kinds = "", Note = "", Url = "", Sha256 = "", Type = "hdpack";
    public long Size;
}

class PackManager : Form
{
    const string CatalogUrl = "https://github.com/rhp-build-ssb3fb/hover-dict/releases/download/packs/index.json";
    static readonly System.Net.Http.HttpClient http = new System.Net.Http.HttpClient { Timeout = TimeSpan.FromMinutes(30) };
    readonly ListView lv = new ListView();
    readonly Label status = new Label(), note = new Label();
    readonly ProgressBar pb = new ProgressBar();
    readonly Button bGet = new Button(), bDel = new Button(), bRef = new Button(), bClose = new Button();
    readonly List<PackInfo> cat = new List<PackInfo>();
    readonly Action reload;
    bool busy;

    static string Str(System.Text.Json.JsonElement e, string k)
    {
        System.Text.Json.JsonElement v;
        if (!e.TryGetProperty(k, out v)) return "";
        if (v.ValueKind == System.Text.Json.JsonValueKind.String) return v.GetString() ?? "";
        if (v.ValueKind == System.Text.Json.JsonValueKind.Array) return string.Join(",", v.EnumerateArray().Select(x => x.ToString()));
        return v.ToString();
    }

    static PackInfo FromJson(System.Text.Json.JsonElement e)
    {
        var p = new PackInfo { Id = Str(e, "id"), Name = Str(e, "name"), Version = Str(e, "version"), Licence = Str(e, "licence"), Lang = Str(e, "lang"), Kinds = Str(e, "kinds"), Note = Str(e, "licence_note"), Url = Str(e, "url"), Sha256 = Str(e, "sha256"), Type = Str(e, "type") };
        if (p.Type.Length == 0) p.Type = "hdpack";
        long sz;
        long.TryParse(Str(e, "size"), out sz);
        p.Size = sz;
        return p;
    }

    public PackManager(Action reload)
    {
        this.reload = reload;
        Text = "Pack manager";
        Size = new Size(940, 560);
        MinimumSize = new Size(700, 420);
        StartPosition = FormStartPosition.CenterParent;
        BackColor = Th.Bg;
        ForeColor = Th.UiText;
        Font = new Font("Segoe UI", 10f);
        var hint = new Label { Text = "Optional dictionary packs. Each pack is one folder you can install, update or delete. Packs live in %APPDATA%\\VidLingoDictionaries\\packs and are shared with VidLingo.", Dock = DockStyle.Top, Height = 48, Padding = new Padding(12, 10, 12, 0), ForeColor = Th.Dim };
        lv.View = View.Details;
        lv.FullRowSelect = true;
        lv.HideSelection = false;
        lv.MultiSelect = false;
        lv.BackColor = Th.Field;
        lv.ForeColor = Th.UiText;
        lv.BorderStyle = BorderStyle.None;
        lv.Columns.Add("Pack", 300);
        lv.Columns.Add("Language", 70);
        lv.Columns.Add("Contents", 110);
        lv.Columns.Add("Licence", 110);
        lv.Columns.Add("Installed", 90);
        lv.Columns.Add("Available", 90);
        lv.Columns.Add("Size", 70);
        lv.Columns.Add("Status", 110);
        lv.Dock = DockStyle.Fill;
        lv.SelectedIndexChanged += (o, e) => OnSel();
        var bottom = new Panel { Dock = DockStyle.Bottom, Height = 130, BackColor = Th.Bg };
        note.Location = new Point(12, 6);
        note.Size = new Size(880, 50);
        note.Anchor = AnchorStyles.Top | AnchorStyles.Left | AnchorStyles.Right;
        note.ForeColor = Th.Dim;
        pb.Location = new Point(12, 58);
        pb.Size = new Size(880, 10);
        pb.Anchor = AnchorStyles.Top | AnchorStyles.Left | AnchorStyles.Right;
        status.Location = new Point(12, 70);
        status.Size = new Size(880, 22);
        status.Anchor = AnchorStyles.Top | AnchorStyles.Left | AnchorStyles.Right;
        status.ForeColor = Th.Dim;
        Action<Button, string, int, int> setup = (b, t, x, w) =>
        {
            b.Text = t; b.Location = new Point(x, 94); b.Size = new Size(w, 30);
            b.FlatStyle = FlatStyle.Flat; b.BackColor = Th.Field; b.ForeColor = Th.UiText;
            b.FlatAppearance.BorderColor = Th.Sep;
        };
        setup(bGet, "Download / Update", 12, 170);
        setup(bDel, "Delete", 192, 100);
        setup(bRef, "Refresh list", 302, 120);
        setup(bClose, "Close", 432, 100);
        bGet.Click += (o, e) => { var _ = Install(); };
        bDel.Click += (o, e) => Delete();
        bRef.Click += (o, e) => { var _ = LoadCatalog(); };
        bClose.Click += (o, e) => Close();
        bottom.Controls.AddRange(new Control[] { note, pb, status, bGet, bDel, bRef, bClose });
        Controls.Add(lv);
        Controls.Add(bottom);
        Controls.Add(hint);
        bDel.Enabled = false;
        bGet.Enabled = false;
        cat.Add(new PackInfo
        {
            Id = "koreader-en-ar",
            Name = "English to Arabic with inflected forms (koreader-dicts, StarDict)",
            Version = "2026.09.11",
            Url = "https://github.com/DanielGregorini/koreader-dicts/releases/latest/download/en-ar.zip",
            Size = 12266650,
            Licence = "CC-BY-SA-4.0",
            Lang = "en-ar",
            Kinds = "words",
            Type = "upstream-zip",
            Note = "Compiled by koreader-dicts from Arabic WordNet, WordNet 3.0 and English Wiktionary (CC BY-SA 4.0 and the WordNet licence). Mostly overlaps the bundled data but also finds inflected forms (took, taken)."
        });
        Shown += (o, e) => { Refresh(); var _ = LoadCatalog(); };
    }

    Dictionary<string, PackInfo> Installed()
    {
        var res = new Dictionary<string, PackInfo>(StringComparer.OrdinalIgnoreCase);
        try
        {
            if (!Directory.Exists(Dicts.PackRoot)) return res;
            foreach (var dir in Directory.GetDirectories(Dicts.PackRoot))
            {
                var p = new PackInfo { Id = Path.GetFileName(dir), Name = Path.GetFileName(dir), Version = "?" };
                var mf = Path.Combine(dir, "manifest.json");
                try
                {
                    if (File.Exists(mf))
                        using (var d = System.Text.Json.JsonDocument.Parse(File.ReadAllText(mf)))
                        {
                            var r = d.RootElement;
                            var n = Str(r, "name"); if (n.Length > 0) p.Name = n;
                            var v = Str(r, "version"); if (v.Length > 0) p.Version = v;
                            p.Licence = Str(r, "licence"); p.Lang = Str(r, "lang"); p.Note = Str(r, "licence_note");
                        }
                }
                catch { }
                res[p.Id] = p;
            }
        }
        catch { }
        return res;
    }

    static string Mb(long b) { return b <= 0 ? "" : (b / 1048576.0).ToString("0.0") + " MB"; }

    void Refresh()
    {
        var inst = Installed();
        lv.Items.Clear();
        foreach (var c in cat)
        {
            PackInfo i;
            bool have = inst.TryGetValue(c.Id, out i);
            string st = !have ? "Not installed" : (i.Version == c.Version ? "Up to date" : "Update available");
            var it = new ListViewItem(new[] { c.Name, c.Lang, c.Kinds, c.Licence, have ? i.Version : "", c.Version, Mb(c.Size), st }) { Tag = c };
            lv.Items.Add(it);
        }
        foreach (var kv in inst)
            if (!cat.Any(c => string.Equals(c.Id, kv.Key, StringComparison.OrdinalIgnoreCase)))
                lv.Items.Add(new ListViewItem(new[] { kv.Value.Name, kv.Value.Lang, "", kv.Value.Licence, kv.Value.Version, "", "", "Installed" }) { Tag = kv.Value });
        OnSel();
    }

    PackInfo Sel() { return lv.SelectedItems.Count > 0 ? lv.SelectedItems[0].Tag as PackInfo : null; }

    void OnSel()
    {
        var s = Sel();
        var inst = Installed();
        bool have = s != null && inst.ContainsKey(s.Id);
        bGet.Enabled = !busy && s != null && !string.IsNullOrEmpty(s.Url);
        bDel.Enabled = !busy && have;
        note.Text = s == null ? "" : (s.Name + "\r\nLicence: " + s.Licence + (s.Note.Length > 0 ? "\r\n" + s.Note : ""));
    }

    async System.Threading.Tasks.Task LoadCatalog()
    {
        status.Text = "Loading the pack list...";
        try
        {
            var js = await http.GetStringAsync(CatalogUrl);
            using (var d = System.Text.Json.JsonDocument.Parse(js))
            {
                var root = d.RootElement;
                var arr = root.ValueKind == System.Text.Json.JsonValueKind.Array ? root : (root.TryGetProperty("packs", out var pk) ? pk : root);
                if (arr.ValueKind == System.Text.Json.JsonValueKind.Array)
                    foreach (var e in arr.EnumerateArray())
                    {
                        var p = FromJson(e);
                        if (p.Id.Length == 0) continue;
                        cat.RemoveAll(x => string.Equals(x.Id, p.Id, StringComparison.OrdinalIgnoreCase));
                        cat.Add(p);
                    }
            }
            status.Text = "Pack list updated.";
        }
        catch { status.Text = "Could not reach the pack list (offline?). Showing the built-in list and installed packs."; }
        Refresh();
    }

    async System.Threading.Tasks.Task Install()
    {
        var s = Sel();
        if (s == null || busy || string.IsNullOrEmpty(s.Url)) return;
        if (s.Licence.StartsWith("GPL", StringComparison.OrdinalIgnoreCase) || s.Licence.StartsWith("AGPL", StringComparison.OrdinalIgnoreCase))
        {
            var ok = MessageBox.Show(this, s.Name + "\r\n\r\nLicence: " + s.Licence + "\r\n" + s.Note + "\r\n\r\nInstall this pack?", "Licence notice", MessageBoxButtons.OKCancel, MessageBoxIcon.Information);
            if (ok != DialogResult.OK) return;
        }
        busy = true; OnSel();
        string tmp = Path.Combine(Path.GetTempPath(), "hd-pack-" + Guid.NewGuid().ToString("N"));
        string zip = tmp + ".zip";
        try
        {
            using (var resp = await http.GetAsync(s.Url, System.Net.Http.HttpCompletionOption.ResponseHeadersRead))
            {
                resp.EnsureSuccessStatusCode();
                long total = resp.Content.Headers.ContentLength ?? s.Size;
                using (var src = await resp.Content.ReadAsStreamAsync())
                using (var dst = File.Create(zip))
                {
                    var buf = new byte[81920];
                    long got = 0;
                    int n;
                    while ((n = await src.ReadAsync(buf, 0, buf.Length)) > 0)
                    {
                        await dst.WriteAsync(buf, 0, n);
                        got += n;
                        if (total > 0) pb.Value = (int)Math.Min(100, got * 100 / total);
                        status.Text = "Downloading " + s.Name + ": " + Mb(got) + (total > 0 ? " of " + Mb(total) : "");
                    }
                }
            }
            status.Text = "Installing...";
            if (s.Sha256.Length > 0)
            {
                using (var sha = System.Security.Cryptography.SHA256.Create())
                using (var fs = File.OpenRead(zip))
                {
                    var h = BitConverter.ToString(sha.ComputeHash(fs)).Replace("-", "").ToLowerInvariant();
                    if (h != s.Sha256.ToLowerInvariant()) throw new Exception("checksum mismatch, the download is damaged");
                }
            }
            System.IO.Compression.ZipFile.ExtractToDirectory(zip, tmp);
            var fin = Path.Combine(Dicts.PackRoot, s.Id);
            Directory.CreateDirectory(Dicts.PackRoot);
            if (Directory.Exists(fin)) Directory.Delete(fin, true);
            Directory.Move(tmp, fin);
            var mf = Path.Combine(fin, "manifest.json");
            if (!File.Exists(mf))
            {
                var man = new Dictionary<string, object> { { "format", 1 }, { "id", s.Id }, { "name", s.Name }, { "version", s.Version }, { "licence", s.Licence }, { "licence_note", s.Note }, { "source_url", s.Url }, { "lang", s.Lang }, { "files", new object[0] } };
                File.WriteAllText(mf, System.Text.Json.JsonSerializer.Serialize(man), new System.Text.UTF8Encoding(false));
            }
            pb.Value = 100;
            status.Text = "Installed " + s.Name + ". Reloading dictionaries...";
            try { reload(); } catch { }
        }
        catch (Exception ex) { status.Text = "Failed: " + ex.Message; try { if (Directory.Exists(tmp)) Directory.Delete(tmp, true); } catch { } }
        try { if (File.Exists(zip)) File.Delete(zip); } catch { }
        busy = false;
        Refresh();
    }

    void Delete()
    {
        var s = Sel();
        if (s == null || busy) return;
        if (MessageBox.Show(this, "Delete the pack \"" + s.Name + "\" from this computer? You can download it again later.", "Delete pack", MessageBoxButtons.YesNo, MessageBoxIcon.Question) != DialogResult.Yes) return;
        try
        {
            var dir = Path.Combine(Dicts.PackRoot, s.Id);
            if (Directory.Exists(dir)) Directory.Delete(dir, true);
            status.Text = "Deleted " + s.Name + ".";
            try { reload(); } catch { }
        }
        catch (Exception ex) { status.Text = "Could not delete: " + ex.Message; }
        Refresh();
    }
}

class MainWindow : Form
{
    readonly Settings S;
    readonly Action changed, reload;
    readonly Action<Result> speak, save;
    readonly Action<double> zoomChanged;
    readonly Panel pDict = new Panel(), pDicts = new Panel(), pSet = new Panel();
    readonly Button[] nav = new Button[4];
    readonly Panel pHist = new Panel();
    readonly ListView lvh = new ListView();
    readonly TextBox boxh = new TextBox();
    readonly CheckBox cbOnline = new CheckBox();
    readonly CheckBox cbTr = new CheckBox();
    readonly TextBox box = new TextBox();
    readonly Label lblCount = new Label();
    // The long "still loading" sentence gets a line of its own only while it has something to say.
    readonly Label lblStatus = new Label();
    readonly ResultView view = new ResultView();
    readonly ListView lv = new ListView();
    readonly Label lblDicts = new Label();
    readonly CheckBox cbEnabled = new CheckBox(), cbOcr = new CheckBox(), cbStart = new CheckBox();
    readonly ComboBox cbTrig = new ComboBox(), cbLang = new ComboBox();
    readonly NumericUpDown nudDwell = new NumericUpDown();
    Panel side, strip, hdr;
    readonly ToolTip tt = new ToolTip { InitialDelay = 250, ReshowDelay = 100, AutoPopDelay = 8000 };
    readonly System.Windows.Forms.Timer liveT = new System.Windows.Forms.Timer { Interval = 220 };
    // 220 ms of dead time before anything appears is the pause he feels, so typing now looks up
    // after 30 ms and the first cards are drawn on the spot.
    // A WinForms timer cannot fire faster than the system tick (about 15.6 ms on Windows), so a
    // 15 ms interval actually waited two ticks, about 31 ms, before the first search of a
    // keystroke even started. 1 ms means the next tick, about 16 ms.
    readonly System.Windows.Forms.Timer quickT = new System.Windows.Forms.Timer { Interval = 1 };
    readonly System.Windows.Forms.Timer idleT = new System.Windows.Forms.Timer { Interval = 900 };
    // Watches for the moment the load finishes, so the card on screen fills in without him typing again.
    readonly System.Windows.Forms.Timer loadT = new System.Windows.Forms.Timer { Interval = 500 };
    bool loadWatched;
    // The check harness runs both search paths in one build, so the two numbers are comparable:
    // the old 220 ms debounce with the full card build, and the new one.
    public static readonly bool OldSearch = Environment.GetEnvironmentVariable("HOVERDICT_OLD_SEARCH") == "1";
    readonly Dictionary<string, Result> recentQ = new Dictionary<string, Result>(StringComparer.OrdinalIgnoreCase);
    int recentQAt;
    long keystrokeAt;
    // How long the last complete search took. When it is fast, drawing the index-only cards first
    // and then throwing them away to draw the real ones is work nobody ever sees.
    long lastFullMs = -1;
    public int Drawn;
    public int PendingCards;
    public string CountLine { get { return lblCount.Text; } }
    public int FillAll() { return view.FillAll(); }
    public long MsFirstCard, MsFull;
    public volatile bool SearchDone;
    readonly FlowLayoutPanel sugBar = new FlowLayoutPanel();
    readonly CheckBox cbAuto = new CheckBox(), cbCompact = new CheckBox(), cbPopCompact = new CheckBox();
    readonly ComboBox cbPopFont = new ComboBox();
    readonly NumericUpDown nudPopSize = new NumericUpDown();
    readonly Button bPopColor = new Button();
    string popColor = "";
    readonly ListBox lbFolders = new ListBox();
    Button btnMode, starBtn;
    readonly Panel pQuiz = new Panel();
    readonly Label qWord = new Label(), qInfo = new Label();
    readonly Button[] qOpt = new Button[4];
    readonly Random rnd = new Random();
    string qAnswer, qSpeak, favFilter = "all", favMode = "saved";
    int qTotal, qCorrect;
    readonly ComboBox cbTheme = new ComboBox(), cbVoice = new ComboBox();
    readonly NumericUpDown nudRate = new NumericUpDown();
    readonly TextBox tbAudio = new TextBox(), tbTts = new TextBox();
    static readonly string[][] Themes = { new[] { "dark", "Dark" }, new[] { "light", "Light" }, new[] { "verbace", "Verbace-like (light, blue and khaki)" }, new[] { "custom", "Custom colours" } };
    FlowLayoutPanel tb;
    readonly Panel pSaved = new Panel();
    readonly ListView lvs = new ListView();
    string lastSpoken = "";
    bool settingText, compactApplied;
    class TabState { public string Title = ""; public string Query = ""; public Result R; }
    readonly List<TabState> tabs = new List<TabState> { new TabState() };
    int active;
    readonly FlowLayoutPanel tabBar = new FlowLayoutPanel();
    readonly FlowLayoutPanel bookBar = new FlowLayoutPanel();
    Panel topRow;
    Button hamb;
    Label vlab;
    bool autoNarrow;
    bool compactLayout;
    readonly Panel menuBar = new Panel();
    public Action OnExportCsv, OnImportList, OnDiagnostics, OnPause, OnPacks;
    readonly ComboBox cbPanel = new ComboBox();
    Result cur;
    bool loading;
    int gen;
    static Color Bg { get { return Th.Bg; } }
    static Color Side { get { return Th.Side; } }
    static Color Field { get { return Th.Field; } }
    static Color Dim { get { return Th.Dim; } }
    static readonly string[][] Trigs = { new[] { "ctrl", "Hold Ctrl" }, new[] { "alt", "Hold Alt" }, new[] { "shift", "Hold Shift" }, new[] { "none", "Hover only (no key)" } };
    static readonly string[][] Panels = { new[] { "auto", "Hide when the mouse moves away" }, new[] { "click", "Stay until I click elsewhere" }, new[] { "pin", "Pinned (close with X or Esc)" } };
    static readonly string[][] Langs = { new[] { "ar", "Arabic" }, new[] { "en", "English" }, new[] { "fr", "French" }, new[] { "es", "Spanish" }, new[] { "de", "German" }, new[] { "tr", "Turkish" }, new[] { "ru", "Russian" } };

    public MainWindow(Settings s, Action changed, Action reload, Action<Result> speak, Action<Result> save, Action<double> zoomChanged)
    {
        Diag.Step("ctor: start");
        S = s; this.changed = changed; this.reload = reload; this.speak = speak; this.save = save; this.zoomChanged = zoomChanged;
        Text = "HoverDict v" + App.Ver;
        SetStyle(ControlStyles.ResizeRedraw, true);
        FormBorderStyle = FormBorderStyle.None;
        Padding = new Padding(10);
        Size = new Size(980, 680);
        MinimumSize = new Size(360, 220);
        ShowInTaskbar = true;
        MinimizeBox = true;
        MaximizeBox = true;
        StartPosition = FormStartPosition.CenterScreen;
        try
        {
            if (S.WinW >= 200 && S.WinH >= 150)
            {
                var b = new Rectangle(S.WinX, S.WinY, S.WinW, S.WinH);
                foreach (var sc in Screen.AllScreens)
                    if (sc.WorkingArea.IntersectsWith(b)) { StartPosition = FormStartPosition.Manual; Bounds = b; break; }
            }
        }
        catch { }
        var bt = new System.Windows.Forms.Timer { Interval = 900 };
        bt.Tick += (o, e) => { bt.Stop(); SaveBounds(); };
        ResizeEnd += (o, e) => { bt.Stop(); bt.Start(); };
        LocationChanged += (o, e) => { if (WindowState == FormWindowState.Normal) { bt.Stop(); bt.Start(); } };
        BackColor = Bg;
        ForeColor = Th.UiText;
        Font = new Font("Segoe UI", 10f);
        Diag.Step("ctor:begin");
        Diag.Step("ctor: BuildNav"); BuildNav();
        Diag.Step("ctor:nav");
        Diag.Step("ctor: BuildDict"); BuildDict();
        Diag.Step("ctor:dict");
        Diag.Step("ctor: BuildDicts"); BuildDicts();
        Diag.Step("ctor:dicts");
        Diag.Step("ctor: BuildSettings"); BuildSettings();
        Diag.Step("ctor:settings");
        Diag.Step("ctor: BuildHist"); BuildHist();
        Diag.Step("ctor:hist");
        Diag.Step("ctor: BuildSaved"); BuildSaved();
        Diag.Step("ctor:saved");
        Diag.Step("ctor: BuildQuiz"); BuildQuiz();
        Diag.Step("ctor:quiz");
        Controls.Add(pDict); Controls.Add(pHist); Controls.Add(pDicts); Controls.Add(pSet); Controls.Add(pSaved); Controls.Add(pQuiz);
        foreach (var p in new[] { pDict, pHist, pDicts, pSet, pSaved, pQuiz }) { p.Dock = DockStyle.Fill; p.BackColor = Bg; }
        foreach (var p in new[] { pDict, pHist, pDicts, pSet, pSaved, pQuiz }) p.BringToFront();
        side.SendToBack();
        tb.SendToBack();
        strip.SendToBack();
        // The back-most top bar takes the top edge, so the menu strip is sent back last.
        menuBar.SendToBack();
        Diag.Step("ctor:controls");
        Select(0);
        Diag.Step("ctor:select");
        liveT.Tick += (o, e) => { liveT.Stop(); DoSearch(true, false); };
        quickT.Tick += (o, e) => { quickT.Stop(); DoSearch(true, false); };
        idleT.Tick += (o, e) => { idleT.Stop(); DoSearch(false, false); };
        loadT.Tick += (o, e) =>
        {
            if (Dicts.Busy) { loadWatched = true; return; }
            if (!loadWatched) return;
            loadWatched = false;
            // Everything is in: drop the results built from a partial index and draw the card again.
            try { global::Lookup.ClearCache(); } catch { }
            try { recentQ.Clear(); } catch { }
            if ((box.Text ?? "").Trim().Length > 0) DoSearch(true, false);
        };
        ApplyMode();
        Th.Changed += old => { Th.Recolor(this, old, Th.Snapshot()); if (hdr != null) hdr.Invalidate(); RebuildTabs(); if (cur != null) view.Render(cur); RefreshStar(); };
        FormClosing += (o, e) => { if (e.CloseReason == CloseReason.UserClosing) { e.Cancel = true; Hide(); } };
        Activated += (o, e) => LoadSettings();
        AllowDrop = true;
        DragEnter += OnDragEnter;
        DragDrop += OnDragDrop;
        foreach (var c in new Control[] { pDict, pHist, pDicts, pSet, lv, lvh, view })
        {
            c.AllowDrop = true;
            c.DragEnter += OnDragEnter;
            c.DragDrop += OnDragDrop;
        }
        Diag.Step("ctor:done");
    }

    [System.Runtime.InteropServices.DllImport("dwmapi.dll")] static extern int DwmSetWindowAttribute(IntPtr h, int attr, ref int val, int size);

    protected override CreateParams CreateParams
    {
        get { var cp = base.CreateParams; cp.ClassStyle |= 0x20000; return cp; }
    }

    protected override void OnHandleCreated(EventArgs e)
    {
        base.OnHandleCreated(e);
        try { int v = 2; DwmSetWindowAttribute(Handle, 33, ref v, 4); } catch { }
    }

    protected override void OnPaint(PaintEventArgs e)
    {
        base.OnPaint(e);
        using (var po = new Pen(Color.FromArgb(222, 226, 232), 1)) e.Graphics.DrawRectangle(po, 0, 0, Width - 1, Height - 1);
        using (var pi = new Pen(Color.FromArgb(104, 110, 120), 1)) e.Graphics.DrawRectangle(pi, 1, 1, Width - 3, Height - 3);
        using (var pb = new Pen(Color.FromArgb(168, 174, 184), 1)) e.Graphics.DrawRectangle(pb, 2, 2, Width - 5, Height - 5);
    }

    [System.Runtime.InteropServices.DllImport("user32.dll")] static extern bool ReleaseCapture();
    [System.Runtime.InteropServices.DllImport("user32.dll")] static extern IntPtr SendMessage(IntPtr h, int msg, int w, int l);

    protected override void WndProc(ref Message m)
    {
        if (m.Msg == 0x84 && WindowState == FormWindowState.Normal)
        {
            long lp = m.LParam.ToInt64();
            var p = PointToClient(new Point((short)(lp & 0xFFFF), (short)((lp >> 16) & 0xFFFF)));
            int g = 10;
            bool l = p.X < g, r = p.X >= ClientSize.Width - g, t = p.Y < g, b = p.Y >= ClientSize.Height - g;
            int hit = 0;
            if (t && l) hit = 13; else if (t && r) hit = 14; else if (b && l) hit = 16; else if (b && r) hit = 17;
            else if (l) hit = 10; else if (r) hit = 11; else if (t) hit = 12; else if (b) hit = 15;
            if (hit != 0) { m.Result = (IntPtr)hit; return; }
        }
        base.WndProc(ref m);
    }

    // A thin vertical rule that groups the icon toolbar into clusters.
    static Panel Sep()
    {
        return new Panel { Width = 1, Height = 30, BackColor = Th.Sep, Margin = new Padding(7, 2, 7, 2) };
    }

    void BuildNav()
    {
        strip = new Panel { Height = 0, Visible = false };
        side = new Panel { Height = 0, Visible = false };
        var names = new[] { "Dictionary", "History", "Dictionaries", "Settings" };
        for (int i = 0; i < 4; i++)
        {
            int k = i;
            nav[i] = new Button { Text = names[i], Size = new Size(1, 1), TabStop = false, FlatStyle = FlatStyle.Flat, BackColor = Bg, ForeColor = Th.UiText };
            nav[i].Click += (o, e) => Select(k);
            side.Controls.Add(nav[i]);
        }
        btnMode = new Button { Text = "\u21D4", Width = 26, Height = 22, FlatStyle = FlatStyle.Flat, ForeColor = Th.UiText, BackColor = Side, TabStop = false, Margin = new Padding(2, 0, 2, 0) };
        btnMode.FlatAppearance.BorderSize = 0;
        btnMode.Click += (o, e) => SetCompact(!S.Compact);
        tt.SetToolTip(btnMode, "Compact mode: a small window with just the search and the results. Ctrl+M");
        tb = new FlowLayoutPanel { Dock = DockStyle.Top, Height = 42, BackColor = Th.Tool, Padding = new Padding(8, 6, 0, 0), WrapContents = false };
        starBtn = Btn("\u2606", 42, (o, e) => { if (cur != null) { save(cur); RefreshStar(); } }, "Save this word to your favourites");
        tb.Controls.Add(Btn("\U0001F50D", 42, (o, e) => Select(0), "Dictionary: search and read definitions"));
        tb.Controls.Add(starBtn);
        tb.Controls.Add(Btn("\U0001F50A", 42, (o, e) => { if (cur != null) speak(cur); }, "Pronounce the word"));
        tb.Controls.Add(Sep());
        tb.Controls.Add(Btn("\U0001F4D1", 42, (o, e) => Select(4), "Favourites: your saved words"));
        tb.Controls.Add(Btn("\U0001F3AF", 42, (o, e) => Select(5), "Quiz: test yourself on your favourite words"));
        tb.Controls.Add(Btn("\U0001F552", 42, (o, e) => Select(1), "History of searched words"));
        tb.Controls.Add(Btn("\U0001F4DA", 42, (o, e) => Select(2), "Dictionaries and watched folders"));
        tb.Controls.Add(Sep());
        tb.Controls.Add(Btn("\u2699", 42, (o, e) => Select(3), "Settings"));
        tb.Controls.Add(Btn("\U0001F310", 42, (o, e) => WebMenu((Control)o), "Look this word up on the web: Cambridge, Oxford, Merriam-Webster, Wiktionary, Wikipedia, pictures"));
        tb.Controls.Add(Btn("A\u2212", 44, (o, e) => Zoom(-0.15), "Smaller text"));
        tb.Controls.Add(Btn("A+", 44, (o, e) => Zoom(0.15), "Bigger text"));
        Controls.Add(tb);
        Diag.Step("ctor: BuildMenu"); BuildMenu();
        Controls.Add(menuBar);
        // The menu strip is the very top bar and the icon toolbar sits directly under it.
        Controls.SetChildIndex(tb, Controls.Count - 1);
        Controls.SetChildIndex(menuBar, Controls.Count - 1);
    }

    ContextMenuStrip IconMenu()
    {
        var m = MkMenu();
        Mi(m, "Dictionary", () => Select(0));
        Mi(m, "Save this word", () => { if (cur != null) { save(cur); RefreshStar(); } });
        Mi(m, "Pronounce the word", () => { if (cur != null) speak(cur); });
        m.Items.Add(new ToolStripSeparator());
        Mi(m, "Favourites", () => Select(4));
        Mi(m, "Quiz", () => Select(5));
        Mi(m, "History", () => Select(1));
        Mi(m, "Dictionaries", () => Select(2));
        Mi(m, "Settings", () => Select(3));
        m.Items.Add(new ToolStripSeparator());
        Mi(m, "Look this word up on the web", () => WebMenu(menuBar));
        Mi(m, "Bigger text", () => Zoom(0.15));
        Mi(m, "Smaller text", () => Zoom(-0.15));
        m.Items.Add(new ToolStripSeparator());
        Mi(m, "About HoverDict", () => MessageBox.Show("HoverDict v" + App.Ver, "About HoverDict"));
        Mi(m, "Exit", () => Application.Exit());
        return m;
    }

    // A narrow window folds the icon toolbar into the hamburger; the menu strip stays.
    public bool CompactLayout { get { return compactLayout; } }

    void ApplyAutoBars()
    {
        bool narrow = ClientSize.Width < 620;
        bool small = ClientSize.Width < 380;
        if (narrow == autoNarrow && small == compactLayout) return;
        autoNarrow = narrow;
        compactLayout = small;
        if (tb != null && !tb.IsDisposed) tb.Visible = !narrow;
        if (vlab != null && !vlab.IsDisposed) vlab.Visible = !small;
        // The compact window is allowed to be smaller than the full one.
        MinimumSize = small ? new Size(300, 170) : new Size(360, 220);
        // The compact window keeps the search row close to the block: no counter line under it.
        if (topRow != null && !topRow.IsDisposed) topRow.Height = small ? 50 : TopRowHeight();
        if (bookBar != null && !bookBar.IsDisposed) bookBar.Visible = !small;
        if (lblCount != null && !lblCount.IsDisposed) lblCount.Visible = !small;
        foreach (var b in menuBtns) if (b != null && !b.IsDisposed) b.Visible = !small;
        if (tabBar != null && !tabBar.IsDisposed) tabBar.Visible = tabs.Count > 1 && !small && !S.Compact;
        if (view != null && !view.IsDisposed)
        {
            view.Compact = small;
            if (cur != null) view.Render(cur);
        }
    }

    // The visible top bars in screen order, for the layout check at each width.
    public List<KeyValuePair<string, int>> BarOrder()
    {
        var list = new List<KeyValuePair<string, int>>();
        var bars = new Control[] { menuBar, tb, topRow, tabBar, bookBar };
        var names = new[] { "menu", "icons", "search", "tabs", "bookmarks" };
        for (int i = 0; i < bars.Length; i++)
        {
            var c = bars[i];
            if (c == null || c.IsDisposed || !c.Visible) continue;
            list.Add(new KeyValuePair<string, int>(names[i], PointToClient(c.PointToScreen(Point.Empty)).Y));
        }
        return list;
    }

    protected override void OnResize(EventArgs e)
    {
        base.OnResize(e);
        try { ApplyNarrow(); ApplyAutoBars(); } catch (Exception ex) { Log.Err("resize", ex); }
    }

    void WebMenu(Control anchor)
    {
        string w = cur != null && !string.IsNullOrWhiteSpace(cur.Word) ? cur.Word : (box.Text ?? "").Trim();
        if (string.IsNullOrWhiteSpace(w)) return;
        string q = Uri.EscapeDataString(w.Trim());
        var ms = new ContextMenuStrip();
        var items = new[]
        {
            new[] { "Cambridge Dictionary", "https://dictionary.cambridge.org/dictionary/english/" + q },
            new[] { "Oxford Learner's Dictionaries", "https://www.oxfordlearnersdictionaries.com/definition/english/" + q },
            new[] { "Merriam-Webster", "https://www.merriam-webster.com/dictionary/" + q },
            new[] { "Wiktionary", "https://en.wiktionary.org/wiki/" + q },
            new[] { "Wikipedia", "https://en.wikipedia.org/wiki/" + q },
            new[] { "Pictures (Google Images)", "https://www.google.com/search?tbm=isch&q=" + q },
            new[] { "Google Translate", "https://translate.google.com/?sl=auto&tl=ar&text=" + q }
        };
        foreach (var it in items)
        {
            var url = it[1];
            ms.Items.Add(it[0], null, (o2, e2) => { try { System.Diagnostics.Process.Start(new System.Diagnostics.ProcessStartInfo(url) { UseShellExecute = true }); } catch { } });
        }
        ms.Show(anchor, new Point(0, anchor.Height));
    }

    void BuildHeader()
    {
        hdr = new Panel { Dock = DockStyle.Top, Height = 34, BackColor = Bg };
        hdr.Paint += (o, e) =>
        {
            var g = e.Graphics;
            g.SmoothingMode = SmoothingMode.AntiAlias;
            g.TextRenderingHint = System.Drawing.Text.TextRenderingHint.ClearTypeGridFit;
            using (var gf = new Font("Segoe UI Symbol", 15f))
            using (var gb = new SolidBrush(Th.Accent))
                g.DrawString("\u2699", gf, gb, 12, 4);
            int bx = hdr.Width - 34;
            using (var bb = new SolidBrush(Color.FromArgb(214, 60, 60)))
                g.FillPolygon(bb, new[] { new Point(bx, 6), new Point(bx + 18, 6), new Point(bx + 18, 30), new Point(bx + 9, 23), new Point(bx, 30) });
            using (var p = new Pen(Th.Side, 1))
                g.DrawLine(p, 0, hdr.Height - 1, hdr.Width, hdr.Height - 1);
        };
        hdr.MouseMove += (o, e) => hdr.Cursor = (e.X < 56 || e.X > hdr.Width - 60) ? Cursors.Hand : Cursors.Default;
        hdr.MouseClick += (o, e) => { if (e.X < 56) Select(3); else if (e.X > hdr.Width - 60) Select(4); };
        hdr.Resize += (o, e) => hdr.Invalidate();
        tt.SetToolTip(hdr, "Gear: settings. Bookmark: your favourites");
    }

    void Select(int i)
    {
        pDict.Visible = i == 0; pHist.Visible = i == 1; pDicts.Visible = i == 2; pSet.Visible = i == 3; pSaved.Visible = i == 4; pQuiz.Visible = i == 5;
        for (int k = 0; k < 4; k++) { nav[k].BackColor = k == i ? Color.FromArgb(52, 120, 246) : Bg; nav[k].ForeColor = k == i ? Color.White : Th.UiText; }
        if (i == 4) RefreshSaved();
        if (i == 5) NewQuestion();
        if (i == 1) RefreshHist();
        if (i == 2) RefreshDicts();
        if (i == 3) LoadSettings();
        if (i == 0) box.Focus();
    }

    void SaveBounds()
    {
        try
        {
            if (WindowState != FormWindowState.Normal || Width < 200 || Height < 150) return;
            S.WinX = Left; S.WinY = Top; S.WinW = Width; S.WinH = Height;
            S.Save();
        }
        catch { }
    }

    class FlatColors : ProfessionalColorTable
    {
        public override Color MenuItemSelected { get { return Th.Field; } }
        public override Color MenuItemSelectedGradientBegin { get { return Th.Field; } }
        public override Color MenuItemSelectedGradientEnd { get { return Th.Field; } }
        public override Color MenuItemBorder { get { return Th.Sep; } }
        public override Color ToolStripDropDownBackground { get { return Th.Card; } }
        public override Color ImageMarginGradientBegin { get { return Th.Card; } }
        public override Color ImageMarginGradientMiddle { get { return Th.Card; } }
        public override Color ImageMarginGradientEnd { get { return Th.Card; } }
        public override Color SeparatorDark { get { return Th.Sep; } }
        public override Color SeparatorLight { get { return Th.Sep; } }
    }

    ContextMenuStrip MkMenu()
    {
        var m = new ContextMenuStrip { BackColor = Th.Card, ForeColor = Th.UiText, Font = new Font("Segoe UI", 9f), ShowImageMargin = false, Padding = new Padding(2) };
        m.Renderer = new ToolStripProfessionalRenderer(new FlatColors());
        return m;
    }

    ToolStripMenuItem Mi(ContextMenuStrip m, string text, Action act)
    {
        var it = new ToolStripMenuItem(text);
        it.ForeColor = Th.UiText;
        if (act != null) it.Click += (o, e) => { try { act(); } catch (Exception ex) { Log.Err("menu", ex); } };
        m.Items.Add(it);
        return it;
    }

    void ShowMenu(Control anchor, ContextMenuStrip m)
    {
        try { m.Show(anchor, new Point(0, anchor.Height)); } catch (Exception ex) { Log.Err("menu-show", ex); }
    }

    Button MenuBtn(string text, int w, EventHandler click, string tip)
    {
        var b = new Button { Text = text, Size = new Size(w, 22), FlatStyle = FlatStyle.Flat, ForeColor = Th.UiText, BackColor = Side, Font = new Font("Segoe UI", 8.25f), TabStop = false, Margin = new Padding(0, 0, 2, 0) };
        b.FlatAppearance.BorderSize = 0;
        b.Click += click;
        tt.SetToolTip(b, tip);
        return b;
    }

    void BuildMenu()
    {
        menuBar.Dock = DockStyle.Top;
        menuBar.Height = 26;
        menuBar.BackColor = Side;
        var flow = new FlowLayoutPanel { Dock = DockStyle.Fill, WrapContents = false, BackColor = Side, Padding = new Padding(8, 2, 0, 0) };
        menuBar.Controls.Add(flow);
        MouseEventHandler drag = (o, e) => { if (e.Button == MouseButtons.Left) { ReleaseCapture(); SendMessage(Handle, 0xA1, 2, 0); } };
        menuBar.MouseDown += drag;
        flow.MouseDown += drag;
        menuBar.Cursor = Cursors.SizeAll;
        menuBar.DoubleClick += (o, e) => WindowState = WindowState == FormWindowState.Maximized ? FormWindowState.Normal : FormWindowState.Maximized;
        var grip = new Label { Text = "\u2261", AutoSize = true, ForeColor = Dim, Font = new Font("Segoe UI", 9f), Margin = new Padding(0, 4, 6, 0), Cursor = Cursors.SizeAll };
        grip.MouseDown += drag;
        tt.SetToolTip(grip, "Drag here to move the window");
        flow.Controls.Add(grip);
        vlab = new Label { Text = "HoverDict v" + App.Ver, AutoSize = true, ForeColor = Dim, Font = new Font("Segoe UI", 8.25f), Margin = new Padding(0, 5, 10, 0), Cursor = Cursors.SizeAll };
        vlab.MouseDown += drag;
        tt.SetToolTip(vlab, "HoverDict version " + App.Ver + ". Drag here to move the window");
        flow.Controls.Add(vlab);

        var file = MkMenu();
        Mi(file, "New tab", () => { Select(0); NewTab(); });
        Mi(file, "Close tab", () => CloseTab(active));
        file.Items.Add(new ToolStripSeparator());
        Mi(file, "Export saved words to CSV...", () => { if (OnExportCsv != null) OnExportCsv(); });
        Mi(file, "Import a word list...", () => { if (OnImportList != null) OnImportList(); });
        file.Items.Add(new ToolStripSeparator());
        Mi(file, "Exit", () => { Application.Exit(); });

        var edit = MkMenu();
        Mi(edit, "Copy the word", () => { if (cur != null && cur.Word != null) Clipboard.SetText(cur.Word); });
        Mi(edit, "Copy the definition", () => { var t = PlainText(cur); if (t != null) Clipboard.SetText(t); });
        edit.Items.Add(new ToolStripSeparator());
        Mi(edit, "Clear the search box", () => { SetBox(""); DoSearch(false, false); box.Focus(); });
        Mi(edit, "Clear the lookup history", () => { History.Clear(); RefreshStates(); });

        var view = MkMenu();
        Mi(view, "Full mode", () => SetCompact(false));
        Mi(view, "Compact mode", () => SetCompact(true));
        view.Items.Add(new ToolStripSeparator());
        var themes = new ToolStripMenuItem("Theme") { ForeColor = Th.UiText };
        foreach (var th in new[] { new[] { "dark", "Dark" }, new[] { "light", "Light" }, new[] { "verbace", "Verbace-like" }, new[] { "auto", "Follow Windows" } })
        {
            var code = th[0];
            var ti = new ToolStripMenuItem(th[1]) { ForeColor = Th.UiText };
            ti.Click += (o, e) => { S.Theme = code; S.Save(); Th.Apply(code, S.CustomBg, S.CustomAccent); LoadSettings(); };
            themes.DropDownItems.Add(ti);
        }
        view.Items.Add(themes);
        view.Items.Add(new ToolStripSeparator());
        Mi(view, "Bigger text", () => Zoom(0.15));
        Mi(view, "Smaller text", () => Zoom(-0.15));

        var tools = MkMenu();
        Mi(tools, "Diagnostics...", () => { if (OnDiagnostics != null) OnDiagnostics(); });
        Mi(tools, "Pause hover for 30 minutes", () => { if (OnPause != null) OnPause(); });
        tools.Items.Add(new ToolStripSeparator());
        Mi(tools, "Open the dictionaries folder", () => { try { Directory.CreateDirectory(Dicts.DirPath); System.Diagnostics.Process.Start("explorer.exe", Dicts.DirPath); } catch (Exception ex) { Log.Err("open-dicts", ex); } });
        Mi(tools, "Reload dictionaries", () => { reload(); });
        Mi(tools, "Dictionary packs...", () => { if (OnPacks != null) OnPacks(); });

        var help = MkMenu();
        Mi(help, "About HoverDict", () => MessageBox.Show("HoverDict v" + App.Ver + "\r\nHover translate dictionary. Works offline.\r\n\r\nData: Wiktionary via kaikki.org (CC BY-SA 4.0), Tatoeba (CC BY 2.0 FR), Arabic WordNet (CC BY-SA 3.0), CMU Pronouncing Dictionary (BSD), WordNet 3.0.\r\n\r\nData folder: " + Settings.Dir, "About HoverDict"));
        Mi(help, "Keyboard shortcuts", () => MessageBox.Show("Ctrl+Alt+D  read the word under the pointer now\r\nCtrl+T  new tab\r\nCtrl+W  close tab\r\nCtrl+M  compact mode\r\nCtrl+wheel  bigger or smaller text\r\nEsc  close the hover card", "Shortcuts"));

        menuBtns.Clear();
        menuBtns.Add(MenuBtn("File", 44, (o, e) => ShowMenu((Control)o, file), "File menu: new tab, close tab, export or import your word list, exit"));
        menuBtns.Add(MenuBtn("Edit", 44, (o, e) => ShowMenu((Control)o, edit), "Edit menu: copy the word or the definition, clear the search box, clear the history"));
        menuBtns.Add(MenuBtn("View", 46, (o, e) => ShowMenu((Control)o, view), "View menu: full or compact mode, theme, bigger or smaller text"));
        menuBtns.Add(MenuBtn("Tools", 48, (o, e) => ShowMenu((Control)o, tools), "Tools menu: diagnostics, pause hover, dictionaries, packs"));
        menuBtns.Add(MenuBtn("Help", 44, (o, e) => ShowMenu((Control)o, help), "Help menu: About and keyboard shortcuts"));
        foreach (var mb in menuBtns) flow.Controls.Add(mb);
        try { ApplyNarrow(); } catch { }

        var right = new FlowLayoutPanel { Dock = DockStyle.Right, Width = 246, FlowDirection = FlowDirection.RightToLeft, WrapContents = false, BackColor = Side, Padding = new Padding(0, 2, 6, 0) };
        var bMin = MenuBtn("\u2013", 30, (o, e) => WindowState = FormWindowState.Minimized, "Minimize");
        var bMax = MenuBtn("\u25A1", 30, (o, e) => WindowState = WindowState == FormWindowState.Maximized ? FormWindowState.Normal : FormWindowState.Maximized, "Maximize or restore");
        var bClose = MenuBtn("\u2715", 30, (o, e) => Hide(), "Close to the tray (HoverDict keeps running)");
        bMin.Font = new Font("Segoe UI", 9f); bMax.Font = new Font("Segoe UI", 9f); bClose.Font = new Font("Segoe UI", 9f);
        right.Controls.Add(bMin);
        right.Controls.Add(bMax);
        right.Controls.Add(bClose);
        right.Controls.Add(MenuBtn("\u2699", 26, (o, e) => Select(3), "Settings"));
        right.Controls.Add(MenuBtn("\u2728", 26, (o, e) => { if (HoverToggle != null) HoverToggle(); }, "Turn hover translation on or off (the wand)"));
        right.Controls.Add(MenuBtn("\u2605", 26, (o, e) => { if (cur != null) { save(cur); RefreshStar(); } }, "Save this word to your favourites"));
        hamb = MenuBtn("\u2630", 22, (o, e) => ShowMenu((Control)o, IconMenu()), "Every toolbar command in one menu");
        right.Controls.Add(hamb);
        right.Controls.Add(btnMode);
        menuBar.Controls.Add(right);
    }

    public Action HoverToggle;

    bool narrowApplied;
    readonly List<Button> menuBtns = new List<Button>();
    static readonly string[] MenuNames = { "File", "Edit", "View", "Tools", "Help" };
    static readonly string[] MenuIcons = { "\u2261", "\u270E", "\u25A3", "\u2692", "?" };
    static readonly int[] MenuWide = { 44, 44, 46, 48, 44 };

    bool inNarrow;

    void ApplyNarrow()
    {
        if (inNarrow) return;
        inNarrow = true;
        try
        {
            bool n = ClientSize.Width < 640;
            if (n == narrowApplied || menuBtns.Count == 0) return;
            narrowApplied = n;
            for (int i = 0; i < menuBtns.Count && i < MenuNames.Length; i++)
            {
                var b = menuBtns[i];
                if (b == null || b.IsDisposed) continue;
                var t = n ? MenuIcons[i] : MenuNames[i];
                int w = n ? 26 : MenuWide[i];
                if (b.Text != t) b.Text = t;
                if (b.Width != w) b.Width = w;
            }
        }
        catch { }
        finally { inNarrow = false; }
    }

    static string PlainText(Result r)
    {
        if (r == null) return null;
        var sb = new System.Text.StringBuilder();
        if (!string.IsNullOrEmpty(r.Word)) sb.AppendLine(r.Word);
        if (!string.IsNullOrEmpty(r.Translation)) sb.AppendLine(r.Translation);
        foreach (var e in r.Offline.Take(4)) if (e != null && !string.IsNullOrEmpty(e.Text)) sb.AppendLine(e.Text);
        var t = sb.ToString().Trim();
        return t.Length == 0 ? null : t;
    }

    static string ShortName(string path)
    {
        try
        {
            var n = Path.GetFileName(path.TrimEnd('\\', '/'));
            if (string.IsNullOrEmpty(n)) n = path;
            return n.Length > 18 ? n.Substring(0, 17) + "\u2026" : n;
        }
        catch { return path; }
    }

    void BuildBookBar()
    {
        bookBar.SuspendLayout();
        foreach (Control c in bookBar.Controls.Cast<Control>().ToList()) { bookBar.Controls.Remove(c); c.Dispose(); }
        if (S.Pins == null) S.Pins = new List<string>();
        if (S.RecentPaths == null) S.RecentPaths = new List<string>();
        var lbl = new Label { Text = "Pinned:", AutoSize = true, ForeColor = Dim, Font = new Font("Segoe UI", 8.25f), Margin = new Padding(0, 5, 6, 0) };
        bookBar.Controls.Add(lbl);
        foreach (var pth in S.Pins.ToList())
        {
            var path = pth;
            var b = new Button { Text = ShortName(path), AutoSize = true, Height = 22, FlatStyle = FlatStyle.Flat, BackColor = Field, ForeColor = Th.UiText, Font = new Font("Segoe UI", 8.25f), Margin = new Padding(0, 0, 4, 0), TabStop = false };
            b.FlatAppearance.BorderSize = 0;
            b.Click += (o, e) => OpenPin(path);
            var cm = MkMenu();
            Mi(cm, "Open it", () => OpenPin(path));
            Mi(cm, "Remove from the bar", () => RemovePin(path));
            b.MouseUp += (o, e) => { if (e.Button == MouseButtons.Right) cm.Show(b, new Point(0, b.Height)); };
            tt.SetToolTip(b, path);
            bookBar.Controls.Add(b);
        }
        var add = new Button { Text = "+ pin a folder", AutoSize = true, Height = 22, FlatStyle = FlatStyle.Flat, BackColor = Side, ForeColor = Th.UiText, Font = new Font("Segoe UI", 8.25f), Margin = new Padding(0, 0, 4, 0), TabStop = false };
        add.FlatAppearance.BorderSize = 0;
        add.Click += (o, e) => AddPin();
        tt.SetToolTip(add, "Pin a folder of dictionaries to this bar");
        bookBar.Controls.Add(add);
        var rec = new Button { Text = "recent \u25BE", AutoSize = true, Height = 22, FlatStyle = FlatStyle.Flat, BackColor = Side, ForeColor = Th.UiText, Font = new Font("Segoe UI", 8.25f), Margin = new Padding(0, 0, 4, 0), TabStop = false };
        rec.FlatAppearance.BorderSize = 0;
        rec.Click += (o, e) =>
        {
            var cm = MkMenu();
            if (S.RecentPaths.Count == 0) Mi(cm, "Nothing yet", null);
            foreach (var pth in S.RecentPaths.ToList())
            {
                var path = pth;
                Mi(cm, ShortName(path) + "   (" + path + ")", () => { AddPinPath(path); });
            }
            if (S.RecentPaths.Count > 0) { cm.Items.Add(new ToolStripSeparator()); Mi(cm, "Clear the list", () => { S.RecentPaths.Clear(); S.Save(); BuildBookBar(); }); }
            cm.Show(rec, new Point(0, rec.Height));
        };
        tt.SetToolTip(rec, "Folders you removed from the bar");
        bookBar.Controls.Add(rec);
        bookBar.ResumeLayout(true);
    }

    void AddPin()
    {
        try
        {
            using (var d = new FolderBrowserDialog())
            {
                d.Description = "Pick a folder of dictionaries to pin";
                if (d.ShowDialog() != DialogResult.OK) return;
                AddPinPath(d.SelectedPath);
            }
        }
        catch (Exception ex) { Log.Err("addpin", ex); }
    }

    void AddPinPath(string path)
    {
        try
        {
            if (string.IsNullOrWhiteSpace(path)) return;
            if (!S.Pins.Any(p => string.Equals(p, path, StringComparison.OrdinalIgnoreCase))) S.Pins.Add(path);
            S.RecentPaths.RemoveAll(p => string.Equals(p, path, StringComparison.OrdinalIgnoreCase));
            if (Directory.Exists(path) && !S.DictFolders.Any(p => string.Equals(p, path, StringComparison.OrdinalIgnoreCase))) S.DictFolders.Add(path);
            S.Save();
            Dicts.Roots = S.DictFolders;
            Dicts.Load();
            BuildBookBar();
            reload();
            MessageBox.Show("Pinned. " + Dicts.Count + " entries loaded.", "HoverDict");
        }
        catch (Exception ex) { Log.Err("addpin2", ex); }
    }

    void RemovePin(string path)
    {
        try
        {
            S.Pins.RemoveAll(p => string.Equals(p, path, StringComparison.OrdinalIgnoreCase));
            if (!S.RecentPaths.Any(p => string.Equals(p, path, StringComparison.OrdinalIgnoreCase))) S.RecentPaths.Insert(0, path);
            while (S.RecentPaths.Count > 10) S.RecentPaths.RemoveAt(S.RecentPaths.Count - 1);
            S.Save();
            BuildBookBar();
        }
        catch (Exception ex) { Log.Err("removepin", ex); }
    }

    void OpenPin(string path)
    {
        try
        {
            if (Directory.Exists(path))
            {
                if (!S.DictFolders.Any(p => string.Equals(p, path, StringComparison.OrdinalIgnoreCase))) { S.DictFolders.Add(path); S.Save(); }
                Dicts.Roots = S.DictFolders;
                Dicts.Load();
                reload();
                MessageBox.Show("Loaded " + Dicts.Count + " entries from " + path, "HoverDict");
            }
            else if (File.Exists(path)) System.Diagnostics.Process.Start(new System.Diagnostics.ProcessStartInfo(path) { UseShellExecute = true });
            else MessageBox.Show("Not there any more:\r\n" + path);
        }
        catch (Exception ex) { Log.Err("openpin", ex); }
    }

    // The window is up before the dictionaries are: this line says what is still coming in.
    public void ShowLoadProgress()
    {
        try
        {
            string t = "";
            if (Dicts.Busy && box.Text.Trim().Length == 0 && !(cur != null && (cur.Offline.Count > 0 || cur.Defs.Count > 0)))
                t = Dicts.HeadwordsReady
                    ? "Loading dictionaries: " + (Dicts.BusyFile.Length > 0 ? Dicts.BusyFile : "starting")
                      + " (" + Dicts.BusyDone + " of " + Dicts.BusyTotal + ")"
                    : Dicts.IndexLine();
            ShowStatus(t);
        }
        catch { }
    }

    // The count now lives on the search row, so the loading sentence needs a line of its own - one
    // that exists only while there is something to say, and gives the space back when there is not.
    void ShowStatus(string t)
    {
        if (lblStatus == null || lblStatus.IsDisposed) return;
        t = t ?? "";
        bool want = t.Length > 0;
        if (lblStatus.Text == t && lblStatus.Visible == want) return;
        lblStatus.Text = t;
        lblStatus.Visible = want;
        if (topRow != null && !topRow.IsDisposed) topRow.Height = TopRowHeight();
    }

    int TopRowHeight()
    {
        if (compactLayout) return 50;
        return lblStatus != null && !lblStatus.IsDisposed && lblStatus.Visible ? 76 : 50;
    }

    public void ShotQuery(string q)
    {
        try
        {
            Select(0);
        loadT.Start();
            SetBox(q);
            DoSearch(false, false);
            for (int i = 0; i < 80 && cur == null; i++) { Application.DoEvents(); System.Threading.Thread.Sleep(40); }
            for (int i = 0; i < 12; i++) { Application.DoEvents(); System.Threading.Thread.Sleep(40); }
            Diag.Step("shot-query " + q + " -> " + (cur == null ? "no result"
                : cur.Offline.Count + " dictionary entries, " + lblCount.Text
                  + (cur.Defs.Count > 0 ? ", " + cur.Defs.Count + " definition cards" : "")));
        }
        catch (Exception ex) { Log.Err("shot", ex); }
    }

    public void ShotResult()
    {
        try
        {
            Select(0);
            var r = new Result { Word = "car", Phonetic = "/kɑːr/", Translation = "سيارة" };
            r.Offline.Add(new Entry { Dict = "Wiktionary (CC BY-SA)", Head = "car", Text = "[noun] a road vehicle with four wheels\n\"he parked the car outside\"" });
            r.Offline.Add(new Entry { Dict = "WordNet 3.0", Head = "car", Text = "[noun] a motor vehicle with four wheels" });
            r.Examples.Add(new[] { "I bought a new car.", "اشتريت عربية جديدة." });
            r.Examples.Add(new[] { "The car is parked outside.", "العربية واقفة بره." });
            r.Defs.Add(new DefItem { Pos = "noun", Text = "a road vehicle with four wheels", Example = "he parked the car outside" });
            SetBox("car");
            cur = r;
            tabs[active].Query = "car";
            tabs[active].Title = "car";
            tabs[active].R = r;
            RebuildTabs();
            int n = view.Render(r);
            lblCount.Text = n + (n == 1 ? " match" : " matches");
            RefreshStar();
            Application.DoEvents();
            Diag.Step("shot-result: rendered " + n);
        }
        catch (Exception ex) { Diag.Step("shot-result failed: " + ex); }
    }

    public string DumpTree()
    {
        var sb = new System.Text.StringBuilder();
        Dump(this, 0, sb);
        return sb.ToString();
    }

    static void Dump(Control c, int d, System.Text.StringBuilder sb)
    {
        sb.Append(new string(' ', d * 2)).Append(c.GetType().Name);
        var t = (c.Text ?? "").Replace("\r", " ").Replace("\n", " ");
        if (t.Length > 30) t = t.Substring(0, 30);
        sb.Append(" [").Append(t).Append("] ").Append(c.Bounds.X).Append(",").Append(c.Bounds.Y).Append(" ").Append(c.Bounds.Width).Append("x").Append(c.Bounds.Height).Append(c.Visible ? " vis" : " HIDDEN");
        if (c.Parent != null) sb.Append(" z=").Append(c.Parent.Controls.GetChildIndex(c));
        sb.AppendLine();
        foreach (Control k in c.Controls) Dump(k, d + 1, sb);
    }

    public void ShowMain()
    {
        if (!Visible) Show();
        if (WindowState == FormWindowState.Minimized) WindowState = FormWindowState.Normal;
        Activate();
        box.Focus();
    }

    public void Lookup(string text)
    {
        ShowMain();
        Select(0);
        if (tabs[active].R != null) NewTab();
        SetBox(text);
        DoSearch(false, true);
    }

    // The toolbar glyphs map onto the one PNG set that the popup's coloured style defines.
    static string IconNameFor(string glyph)
    {
        switch (glyph)
        {
            case "\U0001F50D": return "dict";
            case "\u2606": return "star";
            case "\u2605": return "staron";
            case "\U0001F50A": return "speak";
            case "\U0001F4D1": return "book";
            case "\U0001F3AF": return "quiz";
            case "\U0001F552": return "history";
            case "\U0001F4DA": return "books";
            case "\u2699": return "gear";
            case "\U0001F310": return "globe";
            case "A\u2212": return "aminus";
            case "A+": return "aplus";
            case "\u21C4": return "mode";
            case "\u21D4": return "mode";
            case "\u2630": return "hamb";
            default: return null;
        }
    }

    Button Btn(string t, int w, EventHandler click, string tip = null)
    {
        var b = new Btn3D { Text = t, Size = new Size(w, 34), FlatStyle = FlatStyle.Flat, BackColor = Field, ForeColor = Th.UiText, Font = new Font("Segoe UI Emoji", 10f), Margin = new Padding(4, 0, 0, 0) };
        b.FlatAppearance.BorderSize = 0;
        var icon = IconNameFor(t);
        if (icon != null)
        {
            try
            {
                b.Image = Icons.Get(icon, 24);
                b.Text = "";
                b.ImageAlign = ContentAlignment.MiddleCenter;
            }
            catch (Exception ex) { Log.Err("icon", ex); }
        }
        b.Click += click;
        if (tip != null) tt.SetToolTip(b, tip);
        return b;
    }

    void BuildDict()
    {
        topRow = new Panel { Dock = DockStyle.Top, Height = 50, BackColor = Bg };
        var top = topRow;
        box.Location = new Point(16, 16);
        box.Size = new Size(500, 34);
        box.Font = new Font("Segoe UI", 13f);
        box.BackColor = Field;
        box.ForeColor = Th.UiText;
        box.BorderStyle = BorderStyle.FixedSingle;
        box.Margin = new Padding(0, 0, 8, 0);
        box.TextChanged += (o, e) =>
        {
            if (settingText) return;
            keystrokeAt = Environment.TickCount64;
            liveT.Stop(); quickT.Stop(); idleT.Stop();
            if (OldSearch) liveT.Start(); else quickT.Start();
            idleT.Start();
        };
        box.KeyDown += (o, e) => { if (e.KeyCode == Keys.Enter) { e.SuppressKeyPress = true; DoSearch(false, true); } };
        var row = new TableLayoutPanel { Dock = DockStyle.Top, Height = 50, ColumnCount = 4, RowCount = 1, Padding = new Padding(14, 10, 14, 0), BackColor = Bg };
        row.ColumnStyles.Add(new ColumnStyle(SizeType.Percent, 100f));
        row.ColumnStyles.Add(new ColumnStyle(SizeType.Absolute, 112f));
        row.ColumnStyles.Add(new ColumnStyle(SizeType.Absolute, 46f));
        row.ColumnStyles.Add(new ColumnStyle(SizeType.Absolute, 106f));
        row.RowStyles.Add(new RowStyle(SizeType.Absolute, 34f));
        box.Dock = DockStyle.Fill;
        row.Controls.Add(box, 0, 0);
        var go = Btn("Search", 90, (o, e) => DoSearch(false, true));
        go.Dock = DockStyle.Fill;
        go.Margin = new Padding(0);
        row.Controls.Add(go, 3, 0);
        // The count sits on the search row itself, right after the field, so the results start one
        // line higher instead of spending a whole row on "5 matches".
        lblCount.AutoSize = false;
        lblCount.Dock = DockStyle.Fill;
        lblCount.TextAlign = ContentAlignment.MiddleLeft;
        lblCount.Margin = new Padding(8, 0, 0, 0);
        lblCount.ForeColor = Dim;
        lblCount.Font = new Font("Segoe UI Semibold", 10.5f);
        row.Controls.Add(lblCount, 1, 0);
        lblStatus.AutoSize = false;
        lblStatus.Location = new Point(16, 52);
        lblStatus.Size = new Size(Math.Max(200, ClientSize.Width - 32), 20);
        lblStatus.Anchor = AnchorStyles.Top | AnchorStyles.Left | AnchorStyles.Right;
        lblStatus.ForeColor = Dim;
        lblStatus.Font = new Font("Segoe UI", 10.5f, FontStyle.Italic);
        lblStatus.Visible = false;
        top.Controls.Add(lblStatus);
        var clr = Btn("\u2715", 34, (o, e) => { SetBox(""); DoSearch(false, false); box.Focus(); }, "Clear the search box");
        clr.Dock = DockStyle.Fill;
        clr.Margin = new Padding(0, 0, 6, 0);
        row.Controls.Add(clr, 2, 0);
        top.Controls.Add(row);
        tt.SetToolTip(go, "Search now (Enter). Results also appear while you type");
        tt.SetToolTip(box, "Type a word: results appear as you type. Enter also pronounces it");
        top.SizeChanged += (o, e) => { };
        view.Dock = DockStyle.Fill;
        view.Zoom = S.Zoom;
        view.IsSaved = h => IsSaved(h);
        view.OnSpeakWord = h => speak(new Result { Word = h });
        view.OnSaveWord = (h, m) => { save(new Result { Word = h, Translation = string.IsNullOrEmpty(m) ? null : m }); RefreshStar(); };
        view.OnCtrlWheel = d => Zoom(d > 0 ? 0.1 : -0.1);
        // The count line follows the cards that are actually on screen, so it never claims more
        // than he can see, and it grows as he scrolls.
        view.OnMore = () =>
        {
            Drawn = view.Drawn;
            PendingCards = view.PendingShown;
            lblCount.Text = Drawn + (Drawn == 1 ? " match" : " matches");
        };
        pDict.Controls.Add(view);
        pDict.Controls.Add(top);
        tabBar.Dock = DockStyle.Top;
        tabBar.Height = 34;
        tabBar.BackColor = Side;
        tabBar.Padding = new Padding(8, 4, 0, 0);
        pDict.Controls.Add(tabBar);
        sugBar.Dock = DockStyle.Top;
        sugBar.Height = 36;
        sugBar.BackColor = Bg;
        sugBar.WrapContents = false;
        sugBar.Padding = new Padding(12, 2, 0, 0);
        sugBar.Visible = false;
        pDict.Controls.Add(sugBar);
        bookBar.Dock = DockStyle.Top;
        bookBar.Height = 26;
        bookBar.BackColor = Side;
        bookBar.WrapContents = false;
        bookBar.Padding = new Padding(10, 3, 0, 0);
        pDict.Controls.Add(bookBar);
        BuildBookBar();
        // The bar that sits furthest back takes the top edge first, so the stack is set
        // from the bottom bar upward: bookmarks, suggestions, tabs, then the search row.
        pDict.Controls.SetChildIndex(bookBar, pDict.Controls.Count - 1);
        pDict.Controls.SetChildIndex(sugBar, pDict.Controls.Count - 1);
        pDict.Controls.SetChildIndex(tabBar, pDict.Controls.Count - 1);
        pDict.Controls.SetChildIndex(top, pDict.Controls.Count - 1);
        view.BringToFront();
        RebuildTabs();
    }

    // The tab caption: the word that was looked up, or "Search" when the tab is empty.
    public static string TabLabel(string title)
    {
        if (string.IsNullOrEmpty(title)) return "Search";
        return title.Length > 16 ? title.Substring(0, 15) + "\u2026" : title;
    }

    void RebuildTabs()
    {
        tabBar.SuspendLayout();
        foreach (Control c in tabBar.Controls.Cast<Control>().ToList()) { tabBar.Controls.Remove(c); c.Dispose(); }
        for (int i = 0; i < tabs.Count; i++)
        {
            int k = i;
            var t = tabs[i];
            var title = TabLabel(t.Title);
            var pn = new Panel { Size = new Size(150, 30), Margin = new Padding(0, 0, 4, 0), BackColor = k == active ? Color.FromArgb(52, 120, 246) : Field };
            var bt = new Button { Text = title, Location = new Point(0, 0), Size = new Size(118, 30), FlatStyle = FlatStyle.Flat, ForeColor = k == active ? Color.White : Th.UiText, BackColor = pn.BackColor, TabStop = false, TextAlign = ContentAlignment.MiddleLeft };
            bt.FlatAppearance.BorderSize = 0;
            bt.Click += (o, e) => SwitchTab(k);
            tt.SetToolTip(bt, "Show this tab");
            var x = new Button { Text = "\u2715", Location = new Point(120, 0), Size = new Size(30, 30), FlatStyle = FlatStyle.Flat, ForeColor = k == active ? Color.White : Th.UiText, BackColor = pn.BackColor, TabStop = false };
            x.FlatAppearance.BorderSize = 0;
            x.Click += (o, e) => CloseTab(k);
            tt.SetToolTip(x, "Close this tab (Ctrl+W)");
            pn.Controls.Add(bt);
            pn.Controls.Add(x);
            tabBar.Controls.Add(pn);
        }
        var plus = new Button { Text = "+", Size = new Size(34, 30), FlatStyle = FlatStyle.Flat, ForeColor = Th.UiText, BackColor = Field, TabStop = false, Margin = new Padding(0) };
        plus.FlatAppearance.BorderSize = 0;
        plus.Click += (o, e) => NewTab();
        tt.SetToolTip(plus, "New tab (Ctrl+T)");
        tabBar.Controls.Add(plus);
        tabBar.ResumeLayout(true);
        tabBar.Visible = tabs.Count > 1 && !S.Compact;
    }

    void SwitchTab(int i)
    {
        if (i < 0 || i >= tabs.Count) return;
        tabs[active].Query = box.Text;
        active = i;
        var t = tabs[i];
        SetBox(t.Query);
        cur = t.R; RefreshStar();
        view.Zoom = S.Zoom;
        if (t.R != null)
        {
            int n = view.Render(t.R);
            lblCount.Text = n + (n == 1 ? " match" : " matches");
        }
        else { view.Clear(); lblCount.Text = ""; }
        RebuildTabs();
        box.Focus();
    }

    void NewTab()
    {
        tabs[active].Query = box.Text;
        tabs.Add(new TabState());
        SwitchTab(tabs.Count - 1);
    }

    void CloseTab(int i)
    {
        if (tabs.Count == 1) { tabs[0] = new TabState(); active = 0; SwitchTab(0); return; }
        tabs.RemoveAt(i);
        if (active >= tabs.Count) active = tabs.Count - 1;
        else if (i < active) active--;
        var keep = active;
        active = Math.Min(keep, tabs.Count - 1);
        var t = tabs[active];
        SetBox(t.Query);
        cur = t.R; RefreshStar();
        if (t.R != null) { int n = view.Render(t.R); lblCount.Text = n + (n == 1 ? " match" : " matches"); }
        else { view.Clear(); lblCount.Text = ""; }
        RebuildTabs();
    }

    protected override bool ProcessCmdKey(ref Message msg, Keys keyData)
    {
        if (keyData == (Keys.Control | Keys.T)) { Select(0); NewTab(); return true; }
        if (keyData == (Keys.Control | Keys.M)) { SetCompact(!S.Compact); return true; }
        if (keyData == (Keys.Control | Keys.W)) { CloseTab(active); return true; }
        return base.ProcessCmdKey(ref msg, keyData);
    }

    void Zoom(double d)
    {
        view.Zoom = Math.Max(0.7, Math.Min(2.4, view.Zoom + d));
        S.Zoom = view.Zoom;
        S.Save();
        zoomChanged(view.Zoom);
        if (cur != null) view.Render(cur);
    }

    static Result WithRelated(Result r, string w, int n)
    {
        var r2 = new Result { Word = r.Word, Phonetic = r.Phonetic, Lemma = r.Lemma, Translation = r.Translation, Arabic = r.Arabic, Loading = r.Loading, Audio = r.Audio, Tr = r.Tr };
        r2.Offline.AddRange(r.Offline);
        r2.Examples.AddRange(r.Examples);
        r2.Defs.AddRange(r.Defs);
        foreach (var e in Dicts.PrefixEntries(w, n))
            if (!r2.Offline.Any(x => x.Head == e.Head && x.Dict == e.Dict)) r2.Offline.Add(e);
        return r2;
    }

    void SetBox(string t)
    {
        settingText = true;
        box.Text = t;
        settingText = false;
        liveT.Stop();
        quickT.Stop();
        idleT.Stop();
    }

    void UpdateSug(string w)
    {
        sugBar.SuspendLayout();
        foreach (Control c in sugBar.Controls.Cast<Control>().ToList()) { sugBar.Controls.Remove(c); c.Dispose(); }
        var list = w.Length == 0 ? new List<string>() : Dicts.PrefixWords(w, 8);
        // Only as many chips as fit across the window: measure against the panel they sit in, not
        // against the chip bar, which has not been laid out yet when this runs.
        int frame = pDict.ClientSize.Width > 200 ? pDict.ClientSize.Width : ClientSize.Width;
        int avail = Math.Max(120, frame - 40);
        int used = 0;
        foreach (var s in list)
        {
            var word = s;
            int need = TextRenderer.MeasureText(word, sugBar.Font).Width + 28;
            if (used + need > avail && used > 0) break;
            used += need;
            var b = new Button { Text = word, AutoSize = true, FlatStyle = FlatStyle.Flat, BackColor = Field, ForeColor = Color.FromArgb(97, 175, 239), Margin = new Padding(4, 2, 0, 2), Height = 28, TabStop = false };
            b.FlatAppearance.BorderSize = 0;
            b.Click += (o, e) => { SetBox(word); DoSearch(false, true); };
            tt.SetToolTip(b, "Search for " + word);
            sugBar.Controls.Add(b);
        }
        sugBar.Visible = list.Count > 0 && !compactLayout;
        sugBar.ResumeLayout(true);
    }

    void ApplyMode()
    {
        bool c = S.Compact;
        side.Visible = false;
        tabBar.Visible = !c && tabs.Count > 1;
        if (c && !compactApplied) { MinimumSize = new Size(300, 170); Size = new Size(430, 460); Select(0); }
        else if (!c && compactApplied) { MinimumSize = new Size(360, 220); Size = new Size(980, 680); }
        compactApplied = c;
        if (btnMode != null)
        {
            btnMode.Text = c ? "\u2194" : "\u21D4";
            tt.SetToolTip(btnMode, c ? "Switch to full mode (tabs, history, settings). Ctrl+M" : "Switch to compact mode (small window). Ctrl+M");
        }
    }

    void SetCompact(bool c)
    {
        S.Compact = c;
        S.Save();
        ApplyMode();
        loading = true; cbCompact.Checked = c; loading = false;
        changed();
    }

    public void RefreshMode() { ApplyMode(); }

    // A keystroke, as the check harness types it: same timer the text box starts.
    public void TypeQuery(string q)
    {
        keystrokeAt = Environment.TickCount64;
        SetBox(q);
        if (OldSearch) liveT.Start(); else quickT.Start();
    }

    public void ClearQuery()
    {
        gen++;
        SearchDone = false;
        Drawn = 0;
        MsFirstCard = 0;
        MsFull = 0;
        SetBox("");
    }

    async void DoSearch(bool live = false, bool enter = false)
    {
        liveT.Stop();
        quickT.Stop();
        if (!live) idleT.Stop();
        var w = (box.Text ?? "").Trim();
        if (w.Length == 0)
        {
            gen++;
            view.Clear();
            lblCount.Text = "";
            cur = null;
            tabs[active].R = null;
            UpdateSug("");
            SearchDone = true;
            return;
        }
        int my = ++gen;
        // How much of the wait is the keystroke coalescing timer and how much is our own work.
        Diag.Step("perf: search '" + w + "' started " + (Environment.TickCount64 - keystrokeAt) + " ms after the keystroke");
        SearchDone = false;
        UpdateSug(w);
        view.Zoom = S.Zoom;
        if (!live && (S.Online || enter)) { lblCount.Text = "..."; view.Render(new Result { Word = w, Loading = true }); }
        // Backspace back onto a word he already looked at: draw it again from memory instead of
        // searching again.
        if (!OldSearch)
        {
            // A reloaded index makes yesterday's answers wrong, so the memory starts again.
            if (recentQAt != Dicts.Count) { recentQ.Clear(); recentQAt = Dicts.Count; }
            Result had;
            if (recentQ.TryGetValue(w, out had) && had != null)
            {
                cur = had;
                tabs[active].Query = w;
                tabs[active].Title = w;
                tabs[active].R = had;
                RebuildTabs();
                int nc = view.Render(had);
                Drawn = nc;
                lblCount.Text = nc + (nc == 1 ? " match" : " matches");
                RefreshStar();
                MsFirstCard = Environment.TickCount64 - keystrokeAt;
                MsFull = MsFirstCard;
                SearchDone = true;
                lastFullMs = MsFirstCard;
                Diag.Step("perf: search '" + w + "' from memory, first card " + MsFirstCard + " ms, cards " + nc);
                if (live) return;
                if (nc > 0) History.Add(w);
                return;
            }
        }
        // The first cards come from the index alone, before the full lookup has finished: he sees
        // something on the keystroke, not after it. When the last search came back inside 40 ms the
        // cards are drawn twice for no gain - the index-only ones appear and are replaced almost at
        // once - so a fast source goes straight to the real cards.
        bool skipQuick = !Dicts.Busy && !S.Online;
        if (!OldSearch && !skipQuick)
        {
            try
            {
                var quick = new Result { Word = w };
                quick.Offline.AddRange(Dicts.Find(w));
                if (quick.Offline.Count > 0)
                {
                    int qn = view.Render(quick, 3);
                    Drawn = qn;
                    MsFirstCard = Environment.TickCount64 - keystrokeAt;
                    lblCount.Text = qn + (qn == 1 ? " match" : " matches");
                    Diag.Step("perf: first cards for '" + w + "' at " + MsFirstCard + " ms, index only");
                }
            }
            catch { }
        }
        var swSearch = System.Diagnostics.Stopwatch.StartNew();
        Result r;
        try { r = await global::Lookup.Run(w, live ? S.Offline() : S, new[] { w }, live ? 12 : 40); }
        catch { r = new Result { Word = w }; }
        long msLook = swSearch.ElapsedMilliseconds;
        if (my != gen) return;
        try { r = WithRelated(r, w, live ? 15 : 8); } catch { }
        long msRelated = swSearch.ElapsedMilliseconds - msLook;
        cur = r;
        tabs[active].Query = w;
        tabs[active].Title = w;
        tabs[active].R = r;
        RebuildTabs();
        long msBeforeRender = swSearch.ElapsedMilliseconds;
        int n = view.Render(r, OldSearch ? 40 : 5);
        Drawn = n;
        MsFirstCard = Environment.TickCount64 - keystrokeAt;
        MsFull = swSearch.ElapsedMilliseconds;
        SearchDone = true;
        if (!OldSearch && n > 0) { if (recentQ.Count > 80) recentQ.Clear(); recentQ[w] = r; }
        Diag.Step("perf: search '" + w + "' live=" + live + " old=" + OldSearch + " lookup " + msLook + " ms, related " + msRelated
            + " ms, render " + (swSearch.ElapsedMilliseconds - msBeforeRender) + " ms, cards " + n
            + ", first card " + MsFirstCard + " ms, total " + swSearch.ElapsedMilliseconds + " ms");
        lastFullMs = swSearch.ElapsedMilliseconds;
        lblCount.Text = n + (n == 1 ? " match" : " matches");
        RefreshStar();
        if (live) return;
        if (n > 0)
        {
            History.Add(w);
            if (S.AutoSpeak && (enter || w != lastSpoken)) { lastSpoken = w; speak(r); }
        }
    }

    void BuildDicts()
    {
        var hint = new Label { Text = "Dictionary files in your dictionaries folder. Supported: Lingvo DSL (.dsl, .dsl.dz), .tsv, .txt, .csv, .json, StarDict (.ifo with .idx and .dict/.dict.dz), XDXF (.xdxf). You can also drop files or a folder on this window. MDict (.mdx) is read, including files that only encrypt their index; Babylon .bgl and SQLite are not supported yet. Add a folder below and HoverDict scans it, including subfolders, and reloads when files change.", Location = new Point(16, 8), ForeColor = Dim, AutoSize = false };
        Action fitHint = () =>
        {
            int hw = Math.Max(160, pDicts.ClientSize.Width - 32);
            hint.Width = hw;
            hint.Height = TextRenderer.MeasureText(hint.Text, hint.Font, new Size(hw, 0), TextFormatFlags.WordBreak).Height + 8;
            // The list keeps its bottom edge and gives up whatever height the paragraph needs.
            int extra = Math.Max(0, hint.Height - 44);
            lv.Top = 60 + extra;
            lv.Height = Math.Max(120, 220 - extra);
            lv.Width = Math.Max(400, pDicts.ClientSize.Width - 32);
        };
        fitHint();
        pDicts.Resize += (s2, e2) => fitHint();
        if (Util.IsArabic(hint.Text)) hint.RightToLeft = RightToLeft.Yes;
        hint.Anchor = AnchorStyles.Top | AnchorStyles.Left | AnchorStyles.Right;
        pDicts.Controls.Add(hint);
        lv.View = View.Details;
        lv.FullRowSelect = true;
        lv.BackColor = Field;
        lv.ForeColor = Th.UiText;
        lv.BorderStyle = BorderStyle.None;
        lv.Columns.Add("File", 380);
        lv.Columns.Add("Type", 150);
        lv.Columns.Add("Size", 80);
        lv.Columns.Add("Folder", 300);
        lv.Location = new Point(16, 60);
        lv.Size = new Size(700, 220);
        lv.Anchor = AnchorStyles.Top | AnchorStyles.Left | AnchorStyles.Right;
        pDicts.Controls.Add(lv);
        pDicts.Controls.Add(new Label { Text = "Watched folders (any location, scanned recursively):", Location = new Point(16, 290), AutoSize = true, ForeColor = Dim });
        lbFolders.Location = new Point(16, 314);
        lbFolders.Size = new Size(700, 100);
        lbFolders.BackColor = Field;
        lbFolders.ForeColor = Th.UiText;
        lbFolders.BorderStyle = BorderStyle.None;
        lbFolders.Anchor = AnchorStyles.Top | AnchorStyles.Left | AnchorStyles.Right | AnchorStyles.Bottom;
        pDicts.Controls.Add(lbFolders);
        var row = new FlowLayoutPanel { Dock = DockStyle.Bottom, Height = 100, Padding = new Padding(12, 8, 0, 0), BackColor = Bg };
        row.Controls.Add(Btn("Pack manager...", 160, (o, e) => { using (var pmx = new PackManager(reload)) pmx.ShowDialog(this); RefreshDicts(); }, "Download, update or delete optional dictionary packs (shared with VidLingo)"));
        row.Controls.Add(Btn("Choose folder...", 140, (o, e) => AddFolder(), "Pick your main dictionaries folder, anywhere. HoverDict scans it and all subfolders, loads every dictionary and reloads when files change"));
        row.Controls.Add(Btn("Remove folder", 130, (o, e) => RemoveFolder(), "Stop watching the selected folder (files are not deleted)"));
        row.Controls.Add(Btn("Add dictionary...", 160, (o, e) => AddDict(), "Copy one or more dictionary files into HoverDict's own folder"));
        row.Controls.Add(Btn("Remove selected", 150, (o, e) => RemoveDict(), "Delete the selected file from HoverDict's own folder"));
        row.Controls.Add(Btn("Open folder", 120, (o, e) => { Directory.CreateDirectory(Dicts.DirPath); System.Diagnostics.Process.Start("explorer.exe", Dicts.DirPath); }, "Open HoverDict's own dictionaries folder in Explorer"));
        row.Controls.Add(Btn("Reload", 100, (o, e) => { reload(); RefreshDicts(); }, "Rescan all folders now"));
        lblDicts.AutoSize = true;
        lblDicts.ForeColor = Dim;
        lblDicts.Margin = new Padding(14, 10, 0, 0);
        row.Controls.Add(lblDicts);
        pDicts.Controls.Add(row);
        row.SendToBack();
    }

    void OnDragEnter(object o, DragEventArgs e)
    {
        e.Effect = e.Data.GetDataPresent(DataFormats.FileDrop) ? DragDropEffects.Copy : DragDropEffects.None;
    }

    void CopyInto(string src)
    {
        if (Directory.Exists(src))
        {
            foreach (var f in Directory.GetFiles(src)) CopyInto(f);
            return;
        }
        try { File.Copy(src, Path.Combine(Dicts.DirPath, Path.GetFileName(src)), true); } catch { }
    }

    void OnDragDrop(object o, DragEventArgs e)
    {
        var files = e.Data.GetData(DataFormats.FileDrop) as string[];
        if (files == null) return;
        Directory.CreateDirectory(Dicts.DirPath);
        foreach (var f in files)
        {
            if (Directory.Exists(f)) { if (!S.DictFolders.Contains(f)) S.DictFolders.Add(f); }
            else CopyInto(f);
        }
        S.Save();
        reload();
        Select(2);
    }

    List<string[]> LoadSaved()
    {
        var l = new List<string[]>();
        var seen = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
        try
        {
            foreach (var v in VocabStore.All())
            {
                if (!v.Saved || string.IsNullOrEmpty(v.Word)) continue;
                if (!seen.Add(v.Word)) continue;
                var date = v.Updated > 0 ? DateTimeOffset.FromUnixTimeMilliseconds(v.Updated).LocalDateTime.ToString("yyyy-MM-dd") : "";
                l.Add(new[] { v.Word, v.Def ?? "", date });
            }
        }
        catch { }
        var f = Path.Combine(Settings.Dir, "saved.tsv");
        try
        {
            if (File.Exists(f))
                foreach (var line in File.ReadAllLines(f))
                {
                    var p = line.TrimStart('\uFEFF').Split('\t');
                    if (p.Length >= 1 && p[0].Length > 0 && seen.Add(p[0])) l.Add(p);
                }
        }
        catch { }
        return l;
    }

    bool IsSaved(string w)
    {
        return w != null && LoadSaved().Any(p => string.Equals(p[0], w, StringComparison.OrdinalIgnoreCase));
    }

    void RefreshStar()
    {
        if (starBtn == null) return;
        bool s = cur != null && IsSaved(cur.Word);
        starBtn.Text = s ? "\u2605" : "\u2606";
        starBtn.ForeColor = s ? Color.FromArgb(255, 200, 87) : Color.White;
        try { starBtn.Image = Icons.Get(s ? "staron" : "star", 24); starBtn.Text = ""; } catch { }
    }

    static string StateName(string s)
    {
        if (s == VocabStore.Known) return "Known";
        if (s == VocabStore.ToLearn) return "To learn";
        if (s == VocabStore.DontLearn) return "Don't learn";
        if (s == VocabStore.Special) return "Special";
        return "";
    }

    public void RefreshStates()
    {
        try { RefreshSaved(); RefreshStar(); } catch { }
    }

    void RefreshSaved()
    {
        lvs.Items.Clear();
        if (favMode != "saved")
        {
            foreach (var v in VocabStore.WithState(favMode))
            {
                bool ar = Util.IsArabic(v.Word);
                if (favFilter == "en" && ar) continue;
                if (favFilter == "ar" && !ar) continue;
                var li = new ListViewItem(v.Word);
                li.Tag = v.Word;
                li.SubItems.Add(v.Def ?? "");
                li.SubItems.Add(v.Updated > 0 ? DateTimeOffset.FromUnixTimeMilliseconds(v.Updated).LocalDateTime.ToString("yyyy-MM-dd") : "");
                li.SubItems.Add(StateName(v.State));
                lvs.Items.Add(li);
            }
            return;
        }
        var all = LoadSaved();
        for (int ix = 0; ix < all.Count; ix++)
        {
            var p = all[ix];
            bool ar = Util.IsArabic(p[0]);
            if (favFilter == "en" && ar) continue;
            if (favFilter == "ar" && !ar) continue;
            var li = new ListViewItem(p[0]);
            li.Tag = p[0];
            li.SubItems.Add(p.Length > 1 ? p[1] : "");
            li.SubItems.Add(p.Length > 2 ? p[2] : "");
            li.SubItems.Add(StateName(VocabStore.StateOf(p[0])));
            lvs.Items.Add(li);
        }
    }

    void DeleteSaved()
    {
        if (lvs.SelectedItems.Count == 0) return;
        var word = lvs.SelectedItems[0].Text;
        if (string.IsNullOrEmpty(word)) return;
        try { VocabStore.SetSaved(word, Vocab.LangOf(word), false); } catch { }
        try
        {
            var l = LoadSaved().Where(p => !string.Equals(p[0], word, StringComparison.OrdinalIgnoreCase)).ToList();
            File.WriteAllLines(Path.Combine(Settings.Dir, "saved.tsv"), l.Select(p => string.Join("\t", p)), new System.Text.UTF8Encoding(true));
        }
        catch { }
        RefreshSaved();
        RefreshStar();
    }

    void BuildSaved()
    {
        var top = new Panel { Dock = DockStyle.Top, Height = 92, BackColor = Bg };
        var b1 = Btn("Open", 90, (o, e) => { if (lvs.SelectedItems.Count > 0) Lookup(lvs.SelectedItems[0].Text); }, "Look up the selected word");
        b1.Location = new Point(12, 10);
        var b2 = Btn("Delete", 90, (o, e) => DeleteSaved(), "Remove the selected word from favourites");
        b2.Location = new Point(110, 10);
        var b3 = Btn("Export...", 110, (o, e) => ExportSaved(), "Export favourites as Anki TSV or CSV");
        b3.Location = new Point(208, 10);
        top.Controls.Add(b1); top.Controls.Add(b2); top.Controls.Add(b3);
        string[][] fl = { new[] { "all", "All" }, new[] { "en", "English" }, new[] { "ar", "Arabic" } };
        for (int q = 0; q < 3; q++)
        {
            var code = fl[q][0];
            var fb = Btn(fl[q][1], 90, (o, e) => { favFilter = code; RefreshSaved(); }, "Show " + fl[q][1] + " words");
            fb.Location = new Point(340 + q * 96, 10);
            top.Controls.Add(fb);
        }
        var lblMode = new Label { Text = "Show:", Location = new Point(14, 56), Size = new Size(44, 20), ForeColor = Dim };
        top.Controls.Add(lblMode);
        string[][] md = { new[] { "saved", "Saved" }, new[] { VocabStore.Known, "Known" }, new[] { VocabStore.ToLearn, "To learn" }, new[] { VocabStore.DontLearn, "Don't learn" }, new[] { VocabStore.Special, "Special" } };
        for (int q = 0; q < 5; q++)
        {
            var code = md[q][0];
            var mb = Btn(md[q][1], q >= 3 ? 104 : 92, (o, e) => { favMode = code; RefreshSaved(); }, "Show words in this state (shared with VidLingo)");
            mb.Location = new Point(60 + q * 100, 50);
            top.Controls.Add(mb);
        }
        lvs.View = View.Details;
        lvs.FullRowSelect = true;
        lvs.BackColor = Field;
        lvs.ForeColor = Th.UiText;
        lvs.BorderStyle = BorderStyle.None;
        lvs.Columns.Add("Word", 220);
        lvs.Columns.Add("Meaning", 400);
        lvs.Columns.Add("Saved", 100);
        lvs.Columns.Add("State", 100);
        lvs.Dock = DockStyle.Fill;
        lvs.Font = new Font("Segoe UI", 11f);
        lvs.DoubleClick += (o, e) => { if (lvs.SelectedItems.Count > 0) Lookup(lvs.SelectedItems[0].Text); };
        pSaved.Controls.Add(lvs);
        pSaved.Controls.Add(top);
        top.SendToBack();
        lvs.BringToFront();
    }

    void BuildHist()
    {
        var top = new Panel { Dock = DockStyle.Top, Height = 100, BackColor = Bg };
        boxh.Location = new Point(16, 14);
        boxh.Size = new Size(340, 30);
        boxh.Font = new Font("Segoe UI", 11f);
        boxh.BackColor = Field;
        boxh.ForeColor = Th.UiText;
        boxh.BorderStyle = BorderStyle.FixedSingle;
        boxh.TextChanged += (o, e) => RefreshHist();
        top.Controls.Add(boxh);
        var clear = Btn("Clear history", 130, (o, e) =>
        {
            if (MessageBox.Show(this, "Delete all search history?", "Clear history", MessageBoxButtons.YesNo) == DialogResult.Yes) { History.Clear(); RefreshHist(); }
        }, "Delete all search history");
        clear.Location = new Point(366, 12);
        top.Controls.Add(clear);
        var exp = Btn("Export saved words...", 190, (o, e) => ExportSaved(), "Export saved words as Anki TSV or CSV");
        exp.Location = new Point(504, 12);
        top.Controls.Add(exp);
        var expH = Btn("Export history (CSV)...", 200, (o, e) => ExportHistory(), "Export your search history as CSV");
        expH.Location = new Point(704, 12);
        top.Controls.Add(expH);
        // One click puts a word into the memorisation list the quiz reads. The same button takes it out.
        var addM = Btn("Add to memorisation", 180, (o, e) => PromoteHist(true), "Put the selected words in the memorisation list (the quiz uses that list)");
        addM.Location = new Point(16, 54);
        top.Controls.Add(addM);
        var delM = Btn("Remove", 100, (o, e) => PromoteHist(false), "Take the selected words out of the memorisation list");
        delM.Location = new Point(204, 54);
        top.Controls.Add(delM);
        var todayM = Btn("Add today's lookups", 180, (o, e) => PromoteToday(), "Put every word you looked up today into the memorisation list, in one click");
        todayM.Location = new Point(312, 54);
        top.Controls.Add(todayM);
        lvh.View = View.Details;
        lvh.FullRowSelect = true;
        lvh.BackColor = Field;
        lvh.ForeColor = Th.UiText;
        lvh.BorderStyle = BorderStyle.None;
        lvh.Columns.Add("Word", 300);
        lvh.Columns.Add("Times", 80);
        lvh.Columns.Add("Last searched", 200);
        lvh.Columns.Add("In memorisation", 140);
        lvh.Dock = DockStyle.Fill;
        lvh.Font = new Font("Segoe UI", 11f);
        lvh.DoubleClick += (o, e) => { if (lvh.SelectedItems.Count > 0) Lookup(lvh.SelectedItems[0].Text); };
        pHist.Controls.Add(lvh);
        pHist.Controls.Add(top);
        top.SendToBack();
        lvh.BringToFront();
    }

    void RefreshHist()
    {
        lvh.Items.Clear();
        foreach (var it in History.Search(boxh.Text).Take(2000))
        {
            var li = new ListViewItem(it.Word);
            li.SubItems.Add(it.Count.ToString());
            li.SubItems.Add(it.Time.ToString("yyyy-MM-dd HH:mm"));
            string st = "";
            try { st = VocabStore.StateOf(it.Word, Vocab.LangOf(it.Word)); } catch { }
            li.SubItems.Add(st.Length > 0 ? "yes" : "");
            lvh.Items.Add(li);
        }
    }

    // A lookup is only a lookup; memorising it is a separate, reversible step.
    void PromoteHist(bool add)
    {
        var words = lvh.SelectedItems.Cast<ListViewItem>().Select(x => x.Text).ToList();
        PromoteWords(words, add);
    }

    void PromoteToday()
    {
        var words = History.Search("").Where(x => x.Time.Date == DateTime.Now.Date).Select(x => x.Word).Distinct().ToList();
        PromoteWords(words, true);
    }

    void PromoteWords(List<string> words, bool add)
    {
        if (words == null || words.Count == 0) return;
        foreach (var w in words)
        {
            try
            {
                string lang = Vocab.LangOf(w);
                VocabStore.SetSaved(w, lang, add);
                VocabStore.SetState(w, lang, add ? VocabStore.ToLearn : "");
            }
            catch { }
        }
        RefreshHist();
    }

    // Used by the ui-check run to photograph the history and settings pages.
    public void ShotPage(int i)
    {
        Select(i);
        if (i == 1) RefreshHist();
        Application.DoEvents();
    }

    public string DumpHistory()
    {
        var sb = new System.Text.StringBuilder();
        sb.AppendLine("history page: " + lvh.Items.Count + " rows, columns: " + string.Join(" | ", lvh.Columns.Cast<ColumnHeader>().Select(c => c.Text)));
        foreach (ListViewItem li in lvh.Items)
        {
            var cells = new List<string>();
            foreach (ListViewItem.ListViewSubItem s2 in li.SubItems) cells.Add(s2.Text);
            sb.AppendLine("  " + string.Join(" | ", cells));
        }
        return sb.ToString();
    }

    public string DumpSettings()
    {
        var sb = new System.Text.StringBuilder();
        sb.AppendLine("settings page, the four popup controls:");
        foreach (var c in new Control[] { cbPopFont, nudPopSize, bPopColor, cbPopCompact })
        {
            if (c == null) { sb.AppendLine("  MISSING control"); continue; }
            string val = c is CheckBox ? (((CheckBox)c).Checked ? "checked" : "unchecked")
                : c is NumericUpDown ? ((NumericUpDown)c).Value.ToString()
                : c is ComboBox ? ((ComboBox)c).Text
                : c.Text;
            sb.AppendLine("  " + c.GetType().Name + " at " + c.Left + "," + c.Top + " size " + c.Width + "x" + c.Height + " value=" + val + " visible=" + c.Visible);
        }
        return sb.ToString();
    }

    void ExportHistory()
    {
        using (var d = new SaveFileDialog())
        {
            d.Filter = "CSV (*.csv)|*.csv";
            d.FileName = "hoverdict-history";
            if (d.ShowDialog(this) != DialogResult.OK) return;
            try
            {
                var lines = new List<string> { "word,times,last_searched" };
                foreach (var it in History.Search("")) lines.Add("\"" + it.Word.Replace("\"", "\"\"") + "\"," + it.Count + "," + it.Time.ToString("yyyy-MM-dd HH:mm"));
                File.WriteAllLines(d.FileName, lines, new System.Text.UTF8Encoding(true));
            }
            catch (Exception ex) { MessageBox.Show(this, ex.Message, "Export failed"); }
        }
    }

    void BuildQuiz()
    {
        qInfo.Location = new Point(24, 16);
        qInfo.AutoSize = true;
        qInfo.ForeColor = Dim;
        qInfo.Text = "Quiz: pick the right meaning";
        qWord.Location = new Point(24, 52);
        qWord.AutoSize = true;
        qWord.MaximumSize = new Size(800, 0);
        qWord.Font = new Font("Segoe UI", 24f, FontStyle.Bold);
        qWord.ForeColor = Th.Head;
        pQuiz.Controls.Add(qInfo);
        pQuiz.Controls.Add(qWord);
        for (int i = 0; i < 4; i++)
        {
            int k = i;
            var b = Btn("", 620, (o, e) => AnswerQ(k), "Choose this meaning");
            b.Size = new Size(640, 44);
            b.Location = new Point(24, 140 + i * 54);
            b.TextAlign = ContentAlignment.MiddleLeft;
            b.Font = new Font("Segoe UI", 11f);
            qOpt[i] = b;
            pQuiz.Controls.Add(b);
        }
        var nx = Btn("Next \u25B6", 120, (o, e) => NewQuestion(), "Next question");
        nx.Location = new Point(24, 366);
        pQuiz.Controls.Add(nx);
        var sp = Btn("\U0001F50A", 44, (o, e) => { if (qSpeak != null) speak(new Result { Word = qSpeak }); }, "Pronounce the word");
        sp.Location = new Point(154, 366);
        pQuiz.Controls.Add(sp);
    }

    void NewQuestion()
    {
        var l = LoadSaved().Where(p => p.Length > 1 && p[1].Trim().Length > 0).ToList();
        foreach (var b in qOpt) { b.Visible = l.Count >= 4; b.Enabled = true; b.BackColor = Field; b.ForeColor = Th.UiText; }
        if (l.Count < 4)
        {
            qSpeak = null;
            qWord.Font = new Font("Segoe UI", 12f);
            qWord.Text = "Save at least 4 words with the star (with meanings) to start the quiz.";
            return;
        }
        qWord.Font = new Font("Segoe UI", 24f, FontStyle.Bold);
        qWord.ForeColor = Th.Head;
        var q = l[rnd.Next(l.Count)];
        var opts = l.Where(p => p[1] != q[1]).Select(p => p[1]).Distinct().OrderBy(x => rnd.Next()).Take(3).ToList();
        opts.Add(q[1]);
        if (opts.Count < 4) { qWord.Font = new Font("Segoe UI", 12f); qWord.Text = "Not enough different meanings yet. Save more words."; foreach (var b in qOpt) b.Visible = false; return; }
        opts = opts.OrderBy(x => rnd.Next()).ToList();
        qAnswer = q[1];
        qSpeak = q[0];
        qWord.Text = q[0];
        for (int i = 0; i < 4; i++)
        {
            qOpt[i].Tag = opts[i];
            qOpt[i].Text = opts[i].Length > 80 ? opts[i].Substring(0, 79) + "\u2026" : opts[i];
        }
        qInfo.Text = "Score " + qCorrect + "/" + qTotal + "   Pick the right meaning";
    }

    void AnswerQ(int i)
    {
        if (!qOpt[i].Enabled) return;
        bool ok = (qOpt[i].Tag as string) == qAnswer;
        qTotal++;
        if (ok) qCorrect++;
        foreach (var b in qOpt)
        {
            b.Enabled = false;
            if ((b.Tag as string) == qAnswer) { b.BackColor = Color.FromArgb(46, 160, 90); b.ForeColor = Color.White; }
        }
        if (!ok) { qOpt[i].BackColor = Color.FromArgb(200, 70, 70); qOpt[i].ForeColor = Color.White; }
        qInfo.Text = "Score " + qCorrect + "/" + qTotal + (ok ? "   Correct" : "   Wrong");
        if (S.AutoSpeak && qSpeak != null) speak(new Result { Word = qSpeak });
    }

    void ExportSaved()
    {
        var src = Path.Combine(Settings.Dir, "saved.tsv");
        if (!File.Exists(src)) { MessageBox.Show(this, "No saved words yet. Use the star button on a result.", "Export"); return; }
        using (var d = new SaveFileDialog())
        {
            d.Filter = "Anki / TSV (*.tsv)|*.tsv|CSV (*.csv)|*.csv";
            d.FileName = "hoverdict-saved-words";
            if (d.ShowDialog(this) != DialogResult.OK) return;
            try
            {
                var lines = File.ReadAllLines(src);
                if (d.FileName.EndsWith(".csv", StringComparison.OrdinalIgnoreCase))
                    lines = lines.Select(l => string.Join(",", l.Split('\t').Select(c => "\"" + c.Replace("\"", "\"\"") + "\""))).ToArray();
                File.WriteAllLines(d.FileName, lines, new System.Text.UTF8Encoding(true));
            }
            catch (Exception ex) { MessageBox.Show(this, ex.Message, "Export failed"); }
        }
    }

    void RefreshDicts()
    {
        lv.Items.Clear();
        try
        {
            Directory.CreateDirectory(Dicts.DirPath);
            foreach (var f in Dicts.Files())
            {
                var name = Path.GetFileName(f);
                if (name == "README.txt") continue;
                var ext = Path.GetExtension(f).ToLowerInvariant();
                string type = ext == ".dsl" || f.EndsWith(".dsl.dz", StringComparison.OrdinalIgnoreCase) ? "Lingvo DSL" : ext == ".ifo" ? "StarDict" : (ext == ".idx" || ext == ".dict" || ext == ".dz" || ext == ".gz") ? "StarDict data" : (ext == ".xdxf" || ext == ".xml") ? "XDXF" : ext == ".json" ? "JSON" : (ext == ".tsv" || ext == ".txt" || ext == ".csv") ? "Word list" : ext == ".bgl" ? "Babylon (not supported yet)" : "Unknown";
                var it = new ListViewItem(name);
                it.SubItems.Add(type);
                it.SubItems.Add((new FileInfo(f).Length / 1024) + " KB");
                it.SubItems.Add(Path.GetDirectoryName(f));
                it.Tag = f;
                lv.Items.Add(it);
            }
        }
        catch { }
        lbFolders.Items.Clear();
        foreach (var r in S.DictFolders) lbFolders.Items.Add(r);
        lblDicts.Text = Dicts.Count + " entries loaded";
    }

    void AddDict()
    {
        using (var d = new OpenFileDialog())
        {
            d.Multiselect = true;
            d.Filter = "Dictionaries|*.dsl;*.dz;*.tsv;*.txt;*.csv;*.json;*.ifo;*.idx;*.dict;*.xdxf;*.xml;*.bgl|All files|*.*";
            if (d.ShowDialog(this) != DialogResult.OK) return;
            Directory.CreateDirectory(Dicts.DirPath);
            foreach (var f in d.FileNames)
            {
                try { File.Copy(f, Path.Combine(Dicts.DirPath, Path.GetFileName(f)), true); } catch { }
            }
        }
        reload();
        RefreshDicts();
    }

    void AddFolder()
    {
        using (var d = new FolderBrowserDialog())
        {
            d.Description = "Choose a folder with dictionaries. Subfolders are included.";
            if (d.ShowDialog(this) != DialogResult.OK) return;
            if (!S.DictFolders.Contains(d.SelectedPath)) S.DictFolders.Add(d.SelectedPath);
            S.Save();
        }
        reload();
        RefreshDicts();
    }

    void RemoveFolder()
    {
        var it = lbFolders.SelectedItem as string;
        if (it == null) return;
        S.DictFolders.Remove(it);
        S.Save();
        reload();
        RefreshDicts();
    }

    void RemoveDict()
    {
        if (lv.SelectedItems.Count == 0) return;
        var f = lv.SelectedItems[0].Tag as string;
        if (f == null) return;
        if (!f.StartsWith(Dicts.DirPath, StringComparison.OrdinalIgnoreCase)) { MessageBox.Show(this, "This file is in a watched folder. Remove the folder from the list, or delete the file yourself. HoverDict never deletes files outside its own folder.", "Remove dictionary"); return; }
        if (MessageBox.Show(this, "Remove " + Path.GetFileName(f) + " from HoverDict?", "Remove dictionary", MessageBoxButtons.YesNo) != DialogResult.Yes) return;
        try { File.Delete(f); } catch { }
        reload();
        RefreshDicts();
    }

    Label Lbl(string t, int y)
    {
        var l = new Label { Text = t, Location = new Point(24, y + 4), AutoSize = true, ForeColor = Th.UiText };
        pSet.Controls.Add(l);
        return l;
    }

    void BuildSettings()
    {
        cbEnabled.Text = "Hover lookup enabled";
        cbEnabled.Location = new Point(24, 20);
        cbEnabled.AutoSize = true;
        pSet.Controls.Add(cbEnabled);
        Lbl("Trigger key", 64);
        cbTrig.Location = new Point(220, 64); cbTrig.Width = 220; cbTrig.DropDownStyle = ComboBoxStyle.DropDownList;
        foreach (var t in Trigs) cbTrig.Items.Add(t[1]);
        pSet.Controls.Add(cbTrig);
        Lbl("Translate to", 110);
        cbLang.Location = new Point(220, 110); cbLang.Width = 220; cbLang.DropDownStyle = ComboBoxStyle.DropDownList;
        foreach (var t in Langs) cbLang.Items.Add(t[1]);
        pSet.Controls.Add(cbLang);
        Lbl("Hover delay (ms)", 156);
        nudDwell.Location = new Point(220, 156); nudDwell.Width = 100; nudDwell.Minimum = 100; nudDwell.Maximum = 3000; nudDwell.Increment = 50;
        pSet.Controls.Add(nudDwell);
        Lbl("Hover panel", 312);
        cbPanel.Location = new Point(220, 312); cbPanel.Width = 320; cbPanel.DropDownStyle = ComboBoxStyle.DropDownList;
        foreach (var t in Panels) cbPanel.Items.Add(t[1]);
        pSet.Controls.Add(cbPanel);
        cbPanel.SelectedIndexChanged += (o, e) => Apply();
        cbTr.Text = "Online: also translate definitions and example sentences into the target language";
        cbAuto.Text = "Pronounce the word automatically when I search";
        cbAuto.Location = new Point(24, 352); cbAuto.AutoSize = true;
        pSet.Controls.Add(cbAuto);
        cbAuto.CheckedChanged += (o, e) => Apply();
        Lbl("Popup font", 476);
        cbPopFont.Location = new Point(220, 476); cbPopFont.Width = 220; cbPopFont.DropDownStyle = ComboBoxStyle.DropDownList;
        try { foreach (var fam in FontFamily.Families) cbPopFont.Items.Add(fam.Name); } catch (Exception ex) { Log.Err("fonts", ex); }
        pSet.Controls.Add(cbPopFont);
        cbPopFont.SelectedIndexChanged += (o, e) => Apply();
        Lbl("Popup text size (%)", 516);
        nudPopSize.Location = new Point(220, 516); nudPopSize.Width = 80;
        nudPopSize.Minimum = 70; nudPopSize.Maximum = 200; nudPopSize.Increment = 5;
        pSet.Controls.Add(nudPopSize);
        nudPopSize.ValueChanged += (o, e) => Apply();
        Lbl("Popup text colour", 556);
        bPopColor.Location = new Point(220, 556); bPopColor.Size = new Size(90, 26);
        bPopColor.FlatStyle = FlatStyle.Flat; bPopColor.Text = "Choose...";
        pSet.Controls.Add(bPopColor);
        bPopColor.Click += (o, e) =>
        {
            using (var d = new ColorDialog())
            {
                try { if (!string.IsNullOrEmpty(popColor)) d.Color = ColorTranslator.FromHtml(popColor); } catch { }
                if (d.ShowDialog(this) == DialogResult.OK)
                {
                    popColor = "#" + d.Color.R.ToString("X2") + d.Color.G.ToString("X2") + d.Color.B.ToString("X2");
                    bPopColor.BackColor = d.Color;
                    Apply();
                }
            }
        };
        cbPopCompact.Text = "Compact popup: show the meaning only";
        cbPopCompact.Location = new Point(24, 600); cbPopCompact.AutoSize = true;
        pSet.Controls.Add(cbPopCompact);
        cbPopCompact.CheckedChanged += (o, e) => Apply();
        cbCompact.Text = "Compact window (small, like Verbace). Ctrl+M toggles";
        cbCompact.Location = new Point(24, 436); cbCompact.AutoSize = true;
        pSet.Controls.Add(cbCompact);
        cbCompact.CheckedChanged += (o, e) => Apply();
        cbTr.Location = new Point(24, 396); cbTr.AutoSize = true;
        pSet.Controls.Add(cbTr);
        cbTr.CheckedChanged += (o, e) => Apply();
        cbOnline.Text = "Use online sources too (optional extras, needs internet)";
        cbOnline.Location = new Point(24, 276); cbOnline.AutoSize = true;
        pSet.Controls.Add(cbOnline);
        cbOcr.Text = "Read words from the screen (OCR)";
        cbOcr.Location = new Point(24, 204); cbOcr.AutoSize = true;
        pSet.Controls.Add(cbOcr);
        cbStart.Text = "Start with Windows";
        cbStart.Location = new Point(24, 240); cbStart.AutoSize = true;
        pSet.Controls.Add(cbStart);
        var note = new Label { Text = "Settings apply immediately. Data folder: " + Settings.Dir, Location = new Point(24, 476), AutoSize = true, ForeColor = Dim };
        pSet.Controls.Add(note);
        var attr = new Label { Text = "Offline data: Wiktionary (Arabic and English editions) via kaikki.org (CC BY-SA 4.0), WordNet 3.0 (Princeton), Tatoeba EN-AR sentence pairs (CC BY 2.0 FR), Arabic WordNet (CC BY-SA 3.0), CMUdict (BSD). Optional packs (Pack manager): FreeDict English-Arabic (GPL-2.0-or-later, separate optional pack), koreader-dicts EN-AR StarDict (CC BY-SA 4.0). Online extras: dictionaryapi.dev, MyMemory, Tatoeba (CC BY 2.0 FR).", Location = new Point(24, 506), Size = new Size(700, 50), ForeColor = Dim };
        pSet.Controls.Add(attr);
        pSet.AutoScroll = true;
        Lbl("Theme", 580);
        cbTheme.Location = new Point(220, 580); cbTheme.Width = 260; cbTheme.DropDownStyle = ComboBoxStyle.DropDownList;
        foreach (var t in Themes) cbTheme.Items.Add(t[1]);
        pSet.Controls.Add(cbTheme);
        var bcol = Btn("Custom colours...", 170, (o, e) => PickColors(), "Choose background and accent colours for the Custom theme");
        bcol.Location = new Point(490, 576);
        pSet.Controls.Add(bcol);
        Lbl("Voice (Windows)", 626);
        cbVoice.Location = new Point(220, 626); cbVoice.Width = 360; cbVoice.DropDownStyle = ComboBoxStyle.DropDownList;
        cbVoice.Items.Add("(Windows default)");
        foreach (var vn in App.VoiceNames()) cbVoice.Items.Add(vn);
        pSet.Controls.Add(cbVoice);
        Lbl("Speech speed", 672);
        nudRate.Location = new Point(220, 672); nudRate.Width = 80; nudRate.Minimum = -10; nudRate.Maximum = 10;
        pSet.Controls.Add(nudRate);
        Lbl("Audio folder", 718);
        tbAudio.Location = new Point(220, 718); tbAudio.Width = 360;
        pSet.Controls.Add(tbAudio);
        var bb = Btn("Browse...", 100, (o, e) => { using (var d = new FolderBrowserDialog()) { if (d.ShowDialog(this) == DialogResult.OK) tbAudio.Text = d.SelectedPath; } }, "Pick a folder with pronunciation files named like the word (hello.mp3). Subfolders are searched");
        bb.Location = new Point(590, 714);
        pSet.Controls.Add(bb);
        Lbl("External TTS command", 764);
        tbTts.Location = new Point(220, 764); tbTts.Width = 420;
        pSet.Controls.Add(tbTts);
        pSet.Controls.Add(new Label { Text = "Order: audio folder, online audio, external command, then the Windows voice. In the command, {word} is replaced by the word, for example: mytts.exe --say {word}", Location = new Point(24, 800), Size = new Size(640, 44), ForeColor = Dim });
        tt.SetToolTip(cbTheme, "Dark, Light, Verbace-like or your own colours");
        tt.SetToolTip(cbVoice, "Which installed Windows voice pronounces words");
        tt.SetToolTip(nudRate, "Windows voice speed, -10 slow to 10 fast");
        tt.SetToolTip(tbAudio, "Folder with audio files like hello.mp3 (from another program's audio pack, for example)");
        tt.SetToolTip(tbTts, "Optional program to run for pronunciation. {word} is replaced by the word");
        cbTheme.SelectedIndexChanged += (o, e) => Apply();
        cbVoice.SelectedIndexChanged += (o, e) => Apply();
        nudRate.ValueChanged += (o, e) => Apply();
        tbAudio.Leave += (o, e) => Apply();
        tbTts.Leave += (o, e) => Apply();
        cbEnabled.CheckedChanged += (o, e) => Apply();
        cbTrig.SelectedIndexChanged += (o, e) => Apply();
        cbLang.SelectedIndexChanged += (o, e) => Apply();
        nudDwell.ValueChanged += (o, e) => Apply();
        cbOcr.CheckedChanged += (o, e) => Apply();
        cbOnline.CheckedChanged += (o, e) => Apply();
        cbStart.CheckedChanged += (o, e) => { if (!loading) App.SetStartup(cbStart.Checked); };
        tt.SetToolTip(cbEnabled, "Turn hover lookup on or off");
        tt.SetToolTip(cbTrig, "Which key you hold while the mouse rests on a word");
        tt.SetToolTip(cbLang, "Language for translations");
        tt.SetToolTip(nudDwell, "How long the mouse must rest before lookup");
        tt.SetToolTip(cbPanel, "How the hover panel closes");
        tt.SetToolTip(cbOcr, "Read words from any window by screen recognition");
        tt.SetToolTip(cbStart, "Start HoverDict when Windows starts");
        tt.SetToolTip(cbOnline, "Optional extra sources. Off keeps everything offline");
        tt.SetToolTip(cbTr, "Needs online sources on. Sends text to MyMemory");
        tt.SetToolTip(cbAuto, "Speak the word after you press Enter or stop typing");
        tt.SetToolTip(cbCompact, "Small window with search and results only");
    }

    void PickColors()
    {
        using (var d = new ColorDialog())
        {
            d.FullOpen = true;
            d.Color = ColorTranslator.FromHtml(S.CustomBg);
            d.AllowFullOpen = true;
            if (d.ShowDialog(this) != DialogResult.OK) return;
            S.CustomBg = ColorTranslator.ToHtml(d.Color);
            d.Color = ColorTranslator.FromHtml(S.CustomAccent);
            if (d.ShowDialog(this) == DialogResult.OK) S.CustomAccent = ColorTranslator.ToHtml(d.Color);
        }
        S.Theme = "custom";
        S.Save();
        Th.Apply(S.Theme, S.CustomBg, S.CustomAccent);
        loading = true; cbTheme.SelectedIndex = 3; loading = false;
    }

    void LoadSettings()
    {
        loading = true;
        cbTheme.SelectedIndex = Math.Max(0, Array.FindIndex(Themes, t => t[0] == S.Theme));
        cbVoice.SelectedIndex = Math.Max(0, string.IsNullOrEmpty(S.Voice) ? 0 : cbVoice.Items.IndexOf(S.Voice));
        nudRate.Value = Math.Max(nudRate.Minimum, Math.Min(nudRate.Maximum, S.SpeechRate));
        tbAudio.Text = S.AudioFolder ?? "";
        tbTts.Text = S.TtsCommand ?? "";
        cbEnabled.Checked = S.Enabled;
        cbOcr.Checked = S.Ocr;
        cbOnline.Checked = S.Online;
        cbTr.Checked = S.TranslateSentences;
        cbAuto.Checked = S.AutoSpeak;
        cbCompact.Checked = S.Compact;
        cbPopCompact.Checked = S.PopupCompact;
        popColor = S.PopColor ?? "";
        try { bPopColor.BackColor = string.IsNullOrEmpty(popColor) ? Field : ColorTranslator.FromHtml(popColor); } catch { }
        try { int fi = cbPopFont.Items.IndexOf(string.IsNullOrEmpty(S.PopFont) ? "Segoe UI" : S.PopFont); cbPopFont.SelectedIndex = fi >= 0 ? fi : 0; } catch { }
        try { nudPopSize.Value = Math.Max(nudPopSize.Minimum, Math.Min(nudPopSize.Maximum, (decimal)((S.PopFontScale <= 0.2 ? 1.0 : S.PopFontScale) * 100))); } catch { }
        cbStart.Checked = App.StartupOn();
        nudDwell.Value = Math.Max(nudDwell.Minimum, Math.Min(nudDwell.Maximum, S.DwellMs));
        cbTrig.SelectedIndex = Math.Max(0, Array.FindIndex(Trigs, t => t[0] == S.Trigger));
        cbLang.SelectedIndex = Math.Max(0, Array.FindIndex(Langs, t => t[0] == S.Target));
        cbPanel.SelectedIndex = Math.Max(0, Array.FindIndex(Panels, t => t[0] == S.PanelMode));
        loading = false;
    }

    void Apply()
    {
        if (loading) return;
        S.Enabled = cbEnabled.Checked;
        S.Ocr = cbOcr.Checked;
        S.Online = cbOnline.Checked;
        S.TranslateSentences = cbTr.Checked;
        S.AutoSpeak = cbAuto.Checked;
        S.Voice = cbVoice.SelectedIndex > 0 ? cbVoice.Text : "";
        S.SpeechRate = (int)nudRate.Value;
        S.AudioFolder = tbAudio.Text.Trim();
        S.TtsCommand = tbTts.Text.Trim();
        bool themeChg = false;
        if (cbTheme.SelectedIndex >= 0 && Themes[cbTheme.SelectedIndex][0] != S.Theme) { S.Theme = Themes[cbTheme.SelectedIndex][0]; themeChg = true; }
        bool modeChg = cbCompact.Checked != S.Compact;
        S.Compact = cbCompact.Checked;
        S.PopupCompact = cbPopCompact.Checked;
        S.PopColor = popColor ?? "";
        if (cbPopFont.SelectedIndex >= 0) S.PopFont = cbPopFont.Text;
        S.PopFontScale = (double)nudPopSize.Value / 100.0;
        S.DwellMs = (int)nudDwell.Value;
        if (cbTrig.SelectedIndex >= 0) S.Trigger = Trigs[cbTrig.SelectedIndex][0];
        if (cbPanel.SelectedIndex >= 0) S.PanelMode = Panels[cbPanel.SelectedIndex][0];
        if (cbLang.SelectedIndex >= 0) S.Target = Langs[cbLang.SelectedIndex][0];
        S.Save();
        if (modeChg) ApplyMode();
        if (themeChg) Th.Apply(S.Theme, S.CustomBg, S.CustomAccent);
        changed();
    }
}
