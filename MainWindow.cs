using System;
using System.Collections.Generic;
using System.Drawing;
using System.IO;
using System.Linq;
using System.Windows.Forms;

class ResultView : Panel
{
    Dictionary<string, string> tr;
    public double Zoom = 1.0;
    public Action<int> OnCtrlWheel;
    public Action<string> OnSpeakWord;
    public Action<string, string> OnSaveWord;
    readonly ToolTip rtt = new ToolTip { InitialDelay = 250, AutoPopDelay = 8000 };
    readonly FlowLayoutPanel flow = new FlowLayoutPanel();
    Result cur;
    int lastW;
    int W { get { return Math.Max(300, Width - 50); } }
    static readonly Color Bg = Color.FromArgb(30, 33, 40), HeadC = Color.FromArgb(255, 200, 87), PosC = Color.FromArgb(97, 175, 239),
        TransC = Color.FromArgb(152, 215, 130), Dim = Color.FromArgb(140, 146, 160), TextC = Color.FromArgb(225, 228, 235);

    public ResultView()
    {
        AutoScroll = true;
        BackColor = Bg;
        flow.FlowDirection = FlowDirection.TopDown;
        flow.WrapContents = false;
        flow.AutoSize = true;
        flow.AutoSizeMode = AutoSizeMode.GrowAndShrink;
        flow.BackColor = Bg;
        flow.Location = new Point(14, 10);
        Controls.Add(flow);
        MouseWheel += Wheel;
        flow.MouseWheel += Wheel;
        Resize += (o, e) => { if (cur != null && Math.Abs(lastW - Width) > 25) Render(cur); };
    }

    void Wheel(object o, MouseEventArgs e)
    {
        if ((ModifierKeys & Keys.Control) != 0 && OnCtrlWheel != null) OnCtrlWheel(e.Delta);
    }

    Label Mk(string t, float size, Color c, FontStyle st = FontStyle.Regular, int indent = 0)
    {
        bool rtl = Util.IsArabic(t);
        var f = new Font("Segoe UI", (float)(size * Zoom), st);
        int w = W - indent;
        var sz = TextRenderer.MeasureText(t, f, new Size(w, 0), TextFormatFlags.WordBreak | (rtl ? TextFormatFlags.RightToLeft : 0));
        var l = new Label { Text = t, Font = f, ForeColor = c, AutoSize = false, Width = w, Height = sz.Height + 6, Margin = new Padding(indent, 0, 0, 2), BackColor = Bg };
        if (rtl) l.RightToLeft = RightToLeft.Yes;
        l.MouseWheel += Wheel;
        return l;
    }

    Label Sep()
    {
        return new Label { AutoSize = false, Width = W, Height = 1, BackColor = Color.FromArgb(55, 60, 72), Margin = new Padding(0, 4, 0, 6) };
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

    Control HeadRow(string head, string text)
    {
        var row = new FlowLayoutPanel { FlowDirection = FlowDirection.LeftToRight, WrapContents = false, AutoSize = true, AutoSizeMode = AutoSizeMode.GrowAndShrink, BackColor = Bg, Margin = new Padding(0, 0, 0, 2) };
        var l = new Label { Text = "\u2022 " + head, Font = new Font("Segoe UI", (float)(14f * Zoom), FontStyle.Bold), ForeColor = HeadC, AutoSize = true, Margin = new Padding(0, 4, 10, 0), BackColor = Bg };
        l.MouseWheel += Wheel;
        row.Controls.Add(l);
        var sp = new Button { Text = "\U0001F50A", Size = new Size(34, 30), FlatStyle = FlatStyle.Flat, ForeColor = Color.White, BackColor = Color.FromArgb(46, 50, 60), Font = new Font("Segoe UI Emoji", 10f), Margin = new Padding(0, 2, 4, 0), TabStop = false };
        sp.FlatAppearance.BorderSize = 0;
        sp.Click += (o, e) => { if (OnSpeakWord != null) OnSpeakWord(head); };
        rtt.SetToolTip(sp, "Pronounce this word");
        var st = new Button { Text = "\u2606", Size = new Size(34, 30), FlatStyle = FlatStyle.Flat, ForeColor = Color.White, BackColor = Color.FromArgb(46, 50, 60), Font = new Font("Segoe UI Emoji", 10f), Margin = new Padding(0, 2, 0, 0), TabStop = false };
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
                if (rest.Length > 0) { flow.Controls.Add(Mk(rest, 12f, Util.IsArabic(rest) ? TransC : TextC, FontStyle.Regular, 24)); AddTr(rest, 34); }
            }
            else if (ln[0] == '=') flow.Controls.Add(Mk(ln, 10.5f, Dim, FontStyle.Regular, 24));
            else if (ln[0] == '"') { flow.Controls.Add(Mk(ln, 10.5f, Dim, FontStyle.Italic, 24)); AddTr(ln, 34); }
            else flow.Controls.Add(Mk(ln, 12f, Util.IsArabic(ln) ? TransC : TextC, FontStyle.Regular, 14));
        }
    }

    public void Clear()
    {
        cur = null;
        foreach (Control c in flow.Controls.Cast<Control>().ToList()) { flow.Controls.Remove(c); c.Dispose(); }
    }

    public int Render(Result r)
    {
        cur = r;
        lastW = Width;
        tr = r.Tr;
        SuspendLayout();
        flow.SuspendLayout();
        foreach (Control c in flow.Controls.Cast<Control>().ToList()) { flow.Controls.Remove(c); c.Dispose(); }
        if (!string.IsNullOrEmpty(r.Phonetic)) flow.Controls.Add(Mk(r.Phonetic + (r.Lemma != null ? "   (" + r.Lemma + ")" : ""), 11f, Dim));
        foreach (var e in r.Offline)
        {
            flow.Controls.Add(HeadRow(e.Head, e.Text));
            AddLines(e.Text);
            if (!string.IsNullOrEmpty(e.Example)) flow.Controls.Add(Mk(e.Example, 11f, Dim, FontStyle.Italic, 14));
            flow.Controls.Add(Mk("[" + e.Dict + "]", 9f, Dim, FontStyle.Regular, 14));
            flow.Controls.Add(Sep());
        }
        if (r.Translation != null)
        {
            flow.Controls.Add(Mk("\u2022 " + r.Word, 14f, HeadC, FontStyle.Bold));
            flow.Controls.Add(Mk(r.Translation, 15f, TransC, FontStyle.Regular, 14));
            flow.Controls.Add(Sep());
        }
        foreach (var d in r.Defs)
        {
            flow.Controls.Add(Mk("[" + d.Pos + "]", 11f, PosC, FontStyle.Bold));
            flow.Controls.Add(Mk(d.Text, 12f, TextC, FontStyle.Regular, 14));
            AddTr(d.Text, 24);
            if (!string.IsNullOrEmpty(d.Example)) flow.Controls.Add(Mk("\u201C" + d.Example + "\u201D", 11f, Dim, FontStyle.Italic, 14));
            AddTr(d.Example, 24);
        }
        if (r.Examples.Count > 0)
        {
            flow.Controls.Add(Sep());
            flow.Controls.Add(Mk("Examples", 11f, PosC, FontStyle.Bold));
            foreach (var ex in r.Examples)
            {
                flow.Controls.Add(Mk(ex[0], 11f, TextC, FontStyle.Regular, 8));
                flow.Controls.Add(Mk(ex[1], 11.5f, TransC, FontStyle.Regular, 8));
            }
        }
        int n = r.Offline.Count + (r.Translation != null ? 1 : 0) + r.Defs.Count;
        if (n == 0 && !r.Loading) flow.Controls.Add(Mk("No result. Check the connection or add a dictionary.", 11f, Dim));
        if (r.Loading) flow.Controls.Add(Mk("Looking up...", 11f, Dim));
        flow.ResumeLayout(true);
        ResumeLayout(true);
        AutoScrollPosition = new Point(0, 0);
        return n;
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
    readonly ResultView view = new ResultView();
    readonly ListView lv = new ListView();
    readonly Label lblDicts = new Label();
    readonly CheckBox cbEnabled = new CheckBox(), cbOcr = new CheckBox(), cbStart = new CheckBox();
    readonly ComboBox cbTrig = new ComboBox(), cbLang = new ComboBox();
    readonly NumericUpDown nudDwell = new NumericUpDown();
    Panel side, strip;
    readonly ToolTip tt = new ToolTip { InitialDelay = 250, ReshowDelay = 100, AutoPopDelay = 8000 };
    readonly System.Windows.Forms.Timer liveT = new System.Windows.Forms.Timer { Interval = 220 };
    readonly System.Windows.Forms.Timer idleT = new System.Windows.Forms.Timer { Interval = 900 };
    readonly FlowLayoutPanel sugBar = new FlowLayoutPanel();
    readonly CheckBox cbAuto = new CheckBox(), cbCompact = new CheckBox();
    readonly ListBox lbFolders = new ListBox();
    Button btnMode, starBtn;
    FlowLayoutPanel tb;
    readonly Panel pSaved = new Panel();
    readonly ListView lvs = new ListView();
    string lastSpoken = "";
    bool settingText, compactApplied;
    class TabState { public string Title = "New tab"; public string Query = ""; public Result R; }
    readonly List<TabState> tabs = new List<TabState> { new TabState() };
    int active;
    readonly FlowLayoutPanel tabBar = new FlowLayoutPanel();
    readonly ComboBox cbPanel = new ComboBox();
    Result cur;
    bool loading;
    int gen;
    static readonly Color Bg = Color.FromArgb(30, 33, 40), Side = Color.FromArgb(24, 26, 32), Field = Color.FromArgb(46, 50, 60), Dim = Color.FromArgb(140, 146, 160);
    static readonly string[][] Trigs = { new[] { "ctrl", "Hold Ctrl" }, new[] { "alt", "Hold Alt" }, new[] { "shift", "Hold Shift" }, new[] { "none", "Hover only (no key)" } };
    static readonly string[][] Panels = { new[] { "auto", "Hide when the mouse moves away" }, new[] { "click", "Stay until I click elsewhere" }, new[] { "pin", "Pinned (close with X or Esc)" } };
    static readonly string[][] Langs = { new[] { "ar", "Arabic" }, new[] { "en", "English" }, new[] { "fr", "French" }, new[] { "es", "Spanish" }, new[] { "de", "German" }, new[] { "tr", "Turkish" }, new[] { "ru", "Russian" } };

    public MainWindow(Settings s, Action changed, Action reload, Action<Result> speak, Action<Result> save, Action<double> zoomChanged)
    {
        S = s; this.changed = changed; this.reload = reload; this.speak = speak; this.save = save; this.zoomChanged = zoomChanged;
        Text = "HoverDict v" + App.Ver;
        FormBorderStyle = FormBorderStyle.None;
        Padding = new Padding(6);
        Size = new Size(980, 680);
        MinimumSize = new Size(720, 480);
        StartPosition = FormStartPosition.CenterScreen;
        BackColor = Bg;
        ForeColor = Color.White;
        Font = new Font("Segoe UI", 10f);
        BuildNav();
        BuildDict();
        BuildDicts();
        BuildSettings();
        BuildHist();
        BuildSaved();
        Controls.Add(pDict); Controls.Add(pHist); Controls.Add(pDicts); Controls.Add(pSet); Controls.Add(pSaved);
        foreach (var p in new[] { pDict, pHist, pDicts, pSet, pSaved }) { p.Dock = DockStyle.Fill; p.BackColor = Bg; }
        foreach (var p in new[] { pDict, pHist, pDicts, pSet, pSaved }) p.BringToFront();
        side.SendToBack();
        tb.SendToBack();
        strip.SendToBack();
        Select(0);
        liveT.Tick += (o, e) => { liveT.Stop(); DoSearch(true, false); };
        idleT.Tick += (o, e) => { idleT.Stop(); DoSearch(false, false); };
        ApplyMode();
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
    }

    [System.Runtime.InteropServices.DllImport("user32.dll")] static extern bool ReleaseCapture();
    [System.Runtime.InteropServices.DllImport("user32.dll")] static extern IntPtr SendMessage(IntPtr h, int msg, int w, int l);

    protected override void WndProc(ref Message m)
    {
        if (m.Msg == 0x84 && WindowState == FormWindowState.Normal)
        {
            long lp = m.LParam.ToInt64();
            var p = PointToClient(new Point((short)(lp & 0xFFFF), (short)((lp >> 16) & 0xFFFF)));
            int g = 7;
            bool l = p.X < g, r = p.X >= ClientSize.Width - g, t = p.Y < g, b = p.Y >= ClientSize.Height - g;
            int hit = 0;
            if (t && l) hit = 13; else if (t && r) hit = 14; else if (b && l) hit = 16; else if (b && r) hit = 17;
            else if (l) hit = 10; else if (r) hit = 11; else if (t) hit = 12; else if (b) hit = 15;
            if (hit != 0) { m.Result = (IntPtr)hit; return; }
        }
        base.WndProc(ref m);
    }

    void BuildNav()
    {
        strip = new Panel { Dock = DockStyle.Top, Height = 30, BackColor = Side, Cursor = Cursors.SizeAll };
        var title = new Label { Text = "\u2261  HoverDict v" + App.Ver, ForeColor = Dim, Location = new Point(10, 6), AutoSize = true, Font = new Font("Segoe UI", 9.5f) };
        strip.Controls.Add(title);
        MouseEventHandler drag = (o, e) => { if (e.Button == MouseButtons.Left) { ReleaseCapture(); SendMessage(Handle, 0xA1, 2, 0); } };
        strip.MouseDown += drag;
        title.MouseDown += drag;
        strip.DoubleClick += (o, e) => WindowState = WindowState == FormWindowState.Maximized ? FormWindowState.Normal : FormWindowState.Maximized;
        string[] glyphs = { "\u2715", "\u25A1", "\u2013" };
        for (int i = 0; i < 3; i++)
        {
            int k = i;
            var cb = new Button { Text = glyphs[i], Dock = DockStyle.Right, Width = 44, FlatStyle = FlatStyle.Flat, ForeColor = Color.White, BackColor = Side, TabStop = false };
            cb.FlatAppearance.BorderSize = 0;
            cb.Click += (o, e) =>
            {
                if (k == 0) Hide();
                else if (k == 1) WindowState = WindowState == FormWindowState.Maximized ? FormWindowState.Normal : FormWindowState.Maximized;
                else WindowState = FormWindowState.Minimized;
            };
            tt.SetToolTip(cb, k == 0 ? "Close to the tray (HoverDict keeps running)" : k == 1 ? "Maximize or restore" : "Minimize");
            strip.Controls.Add(cb);
        }
        btnMode = new Button { Text = "\u25AD", Dock = DockStyle.Right, Width = 44, FlatStyle = FlatStyle.Flat, ForeColor = Color.White, BackColor = Side, TabStop = false };
        btnMode.FlatAppearance.BorderSize = 0;
        btnMode.Click += (o, e) => SetCompact(!S.Compact);
        strip.Controls.Add(btnMode);
        side = new Panel { Dock = DockStyle.Top, Height = 42, BackColor = Bg };
        var names = new[] { "Dictionary", "History", "Dictionaries", "Settings" };
        for (int i = 0; i < 4; i++)
        {
            int k = i;
            var b = new Button { Text = names[i], Location = new Point(8 + i * 130, 4), Size = new Size(126, 34), FlatStyle = FlatStyle.Flat, ForeColor = Color.White, BackColor = Bg, Font = new Font("Segoe UI", 10.5f) };
            b.FlatAppearance.BorderSize = 0;
            b.Click += (o, e) => Select(k);
            nav[i] = b;
            tt.SetToolTip(b, new[] { "Look up words and read definitions (Ctrl+T opens a new tab)", "Words you searched before", "Manage dictionaries and watched folders", "Hover, language and other options" }[i]);
            side.Controls.Add(b);
        }
        tb = new FlowLayoutPanel { Dock = DockStyle.Top, Height = 46, BackColor = Color.FromArgb(34, 37, 45), Padding = new Padding(8, 6, 0, 0), WrapContents = false };
        starBtn = Btn("\u2606", 42, (o, e) => { if (cur != null) { save(cur); RefreshStar(); } }, "Save this word to your favourites");
        tb.Controls.Add(Btn("\U0001F50D", 42, (o, e) => Select(0), "Dictionary: search and read definitions"));
        tb.Controls.Add(starBtn);
        tb.Controls.Add(Btn("\U0001F50A", 42, (o, e) => { if (cur != null) speak(cur); }, "Pronounce the word"));
        tb.Controls.Add(Btn("\U0001F4D1", 42, (o, e) => Select(4), "Favourites: your saved words"));
        tb.Controls.Add(Btn("\U0001F552", 42, (o, e) => Select(1), "History of searched words"));
        tb.Controls.Add(Btn("\U0001F4DA", 42, (o, e) => Select(2), "Dictionaries and watched folders"));
        tb.Controls.Add(Btn("\u2699", 42, (o, e) => Select(3), "Settings"));
        tb.Controls.Add(Btn("A\u2212", 44, (o, e) => Zoom(-0.15), "Smaller text"));
        tb.Controls.Add(Btn("A+", 44, (o, e) => Zoom(0.15), "Bigger text"));
        Controls.Add(side);
        Controls.Add(tb);
        Controls.Add(strip);
    }

    void Select(int i)
    {
        pDict.Visible = i == 0; pHist.Visible = i == 1; pDicts.Visible = i == 2; pSet.Visible = i == 3; pSaved.Visible = i == 4;
        for (int k = 0; k < 4; k++) nav[k].BackColor = k == i ? Color.FromArgb(52, 120, 246) : Bg;
        if (i == 4) RefreshSaved();
        if (i == 1) RefreshHist();
        if (i == 2) RefreshDicts();
        if (i == 3) LoadSettings();
        if (i == 0) box.Focus();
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

    Button Btn(string t, int w, EventHandler click, string tip = null)
    {
        var b = new Button { Text = t, Size = new Size(w, 34), FlatStyle = FlatStyle.Flat, BackColor = Field, ForeColor = Color.White, Font = new Font("Segoe UI Emoji", 10f), Margin = new Padding(4, 0, 0, 0) };
        b.FlatAppearance.BorderSize = 0;
        b.Click += click;
        if (tip != null) tt.SetToolTip(b, tip);
        return b;
    }

    void BuildDict()
    {
        var top = new Panel { Dock = DockStyle.Top, Height = 92, BackColor = Bg };
        box.Location = new Point(16, 16);
        box.Size = new Size(500, 34);
        box.Font = new Font("Segoe UI", 13f);
        box.BackColor = Field;
        box.ForeColor = Color.White;
        box.BorderStyle = BorderStyle.FixedSingle;
        box.Anchor = AnchorStyles.Top | AnchorStyles.Left;
        box.TextChanged += (o, e) => { if (settingText) return; liveT.Stop(); idleT.Stop(); liveT.Start(); idleT.Start(); };
        box.KeyDown += (o, e) => { if (e.KeyCode == Keys.Enter) { e.SuppressKeyPress = true; DoSearch(false, true); } };
        top.Controls.Add(box);
        var go = Btn("Search", 90, (o, e) => DoSearch(false, true));
        go.Location = new Point(524, 16);
        go.Anchor = AnchorStyles.Top | AnchorStyles.Left;
        top.Controls.Add(go);
        lblCount.Location = new Point(16, 60);
        lblCount.AutoSize = true;
        lblCount.ForeColor = Dim;
        lblCount.Font = new Font("Segoe UI Semibold", 10.5f);
        top.Controls.Add(lblCount);
        var bar = new FlowLayoutPanel { Location = new Point(300, 54), Size = new Size(190, 36), FlowDirection = FlowDirection.RightToLeft, Anchor = AnchorStyles.Top | AnchorStyles.Left, BackColor = Bg };
        bar.Controls.Add(Btn("\u2605", 40, (o, e) => { if (cur != null) save(cur); }, "Save this word (export later as Anki or CSV)"));
        bar.Controls.Add(Btn("\U0001F50A", 40, (o, e) => { if (cur != null) speak(cur); }, "Pronounce the word"));
        bar.Controls.Add(Btn("A+", 44, (o, e) => Zoom(0.15), "Bigger text (Ctrl + mouse wheel)"));
        bar.Controls.Add(Btn("A\u2212", 44, (o, e) => Zoom(-0.15), "Smaller text (Ctrl + mouse wheel)"));
        tt.SetToolTip(go, "Search now (Enter). Results also appear while you type");
        tt.SetToolTip(box, "Type a word: results appear as you type. Enter also pronounces it");
        top.Resize += (o, e) => { go.Left = top.Width - go.Width - 14; box.Width = Math.Max(120, go.Left - 8 - box.Left); bar.Left = top.Width - bar.Width - 10; };
        view.Dock = DockStyle.Fill;
        view.Zoom = S.Zoom;
        view.OnSpeakWord = h => speak(new Result { Word = h });
        view.OnSaveWord = (h, m) => { save(new Result { Word = h, Translation = string.IsNullOrEmpty(m) ? null : m }); RefreshStar(); };
        view.OnCtrlWheel = d => Zoom(d > 0 ? 0.1 : -0.1);
        pDict.Controls.Add(view);
        pDict.Controls.Add(top);
        tabBar.Dock = DockStyle.Top;
        tabBar.Height = 38;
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
        sugBar.SendToBack();
        top.SendToBack();
        tabBar.SendToBack();
        view.BringToFront();
        RebuildTabs();
    }

    void RebuildTabs()
    {
        tabBar.SuspendLayout();
        foreach (Control c in tabBar.Controls.Cast<Control>().ToList()) { tabBar.Controls.Remove(c); c.Dispose(); }
        for (int i = 0; i < tabs.Count; i++)
        {
            int k = i;
            var t = tabs[i];
            var title = t.Title.Length > 16 ? t.Title.Substring(0, 15) + "\u2026" : t.Title;
            var pn = new Panel { Size = new Size(150, 30), Margin = new Padding(0, 0, 4, 0), BackColor = k == active ? Color.FromArgb(52, 120, 246) : Field };
            var bt = new Button { Text = title, Location = new Point(0, 0), Size = new Size(118, 30), FlatStyle = FlatStyle.Flat, ForeColor = Color.White, BackColor = pn.BackColor, TabStop = false, TextAlign = ContentAlignment.MiddleLeft };
            bt.FlatAppearance.BorderSize = 0;
            bt.Click += (o, e) => SwitchTab(k);
            tt.SetToolTip(bt, "Show this tab");
            var x = new Button { Text = "\u2715", Location = new Point(120, 0), Size = new Size(30, 30), FlatStyle = FlatStyle.Flat, ForeColor = Color.White, BackColor = pn.BackColor, TabStop = false };
            x.FlatAppearance.BorderSize = 0;
            x.Click += (o, e) => CloseTab(k);
            tt.SetToolTip(x, "Close this tab (Ctrl+W)");
            pn.Controls.Add(bt);
            pn.Controls.Add(x);
            tabBar.Controls.Add(pn);
        }
        var plus = new Button { Text = "+", Size = new Size(34, 30), FlatStyle = FlatStyle.Flat, ForeColor = Color.White, BackColor = Field, TabStop = false, Margin = new Padding(0) };
        plus.FlatAppearance.BorderSize = 0;
        plus.Click += (o, e) => NewTab();
        tt.SetToolTip(plus, "New tab (Ctrl+T)");
        tabBar.Controls.Add(plus);
        tabBar.ResumeLayout(true);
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

    void SetBox(string t)
    {
        settingText = true;
        box.Text = t;
        settingText = false;
        liveT.Stop();
        idleT.Stop();
    }

    void UpdateSug(string w)
    {
        sugBar.SuspendLayout();
        foreach (Control c in sugBar.Controls.Cast<Control>().ToList()) { sugBar.Controls.Remove(c); c.Dispose(); }
        var list = w.Length == 0 ? new List<string>() : Dicts.PrefixWords(w, 8);
        foreach (var s in list)
        {
            var word = s;
            var b = new Button { Text = word, AutoSize = true, FlatStyle = FlatStyle.Flat, BackColor = Field, ForeColor = Color.FromArgb(97, 175, 239), Margin = new Padding(4, 2, 0, 2), Height = 28, TabStop = false };
            b.FlatAppearance.BorderSize = 0;
            b.Click += (o, e) => { SetBox(word); DoSearch(false, true); };
            tt.SetToolTip(b, "Search for " + word);
            sugBar.Controls.Add(b);
        }
        sugBar.Visible = list.Count > 0;
        sugBar.ResumeLayout(true);
    }

    void ApplyMode()
    {
        bool c = S.Compact;
        side.Visible = !c;
        tabBar.Visible = !c;
        if (c && !compactApplied) { MinimumSize = new Size(440, 300); Size = new Size(460, 500); Select(0); }
        else if (!c && compactApplied) { MinimumSize = new Size(720, 480); Size = new Size(980, 680); }
        compactApplied = c;
        if (btnMode != null)
        {
            btnMode.Text = c ? "\u25A3" : "\u25AD";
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

    async void DoSearch(bool live = false, bool enter = false)
    {
        liveT.Stop();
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
            return;
        }
        int my = ++gen;
        UpdateSug(w);
        view.Zoom = S.Zoom;
        if (!live && (S.Online || enter)) { lblCount.Text = "..."; view.Render(new Result { Word = w, Loading = true }); }
        Result r;
        try { r = await global::Lookup.Run(w, live ? S.Offline() : S, new[] { w }); }
        catch { r = new Result { Word = w }; }
        if (my != gen) return;
        cur = r;
        tabs[active].Query = w;
        tabs[active].Title = w;
        tabs[active].R = r;
        RebuildTabs();
        int n = view.Render(r);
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
        var hint = new Label { Text = "Dictionary files in your dictionaries folder. Supported: Lingvo DSL (.dsl, .dsl.dz), .tsv, .txt, .csv, .json, StarDict (.ifo with .idx and .dict/.dict.dz), XDXF (.xdxf). You can also drop files or a folder on this window. Babylon .bgl, MDict and SQLite are not supported yet. Add a folder below and HoverDict scans it, including subfolders, and reloads when files change.", Location = new Point(16, 8), Size = new Size(700, 50), ForeColor = Dim };
        hint.Anchor = AnchorStyles.Top | AnchorStyles.Left | AnchorStyles.Right;
        pDicts.Controls.Add(hint);
        lv.View = View.Details;
        lv.FullRowSelect = true;
        lv.BackColor = Field;
        lv.ForeColor = Color.White;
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
        lbFolders.ForeColor = Color.White;
        lbFolders.BorderStyle = BorderStyle.None;
        lbFolders.Anchor = AnchorStyles.Top | AnchorStyles.Left | AnchorStyles.Right | AnchorStyles.Bottom;
        pDicts.Controls.Add(lbFolders);
        var row = new FlowLayoutPanel { Dock = DockStyle.Bottom, Height = 100, Padding = new Padding(12, 8, 0, 0), BackColor = Bg };
        row.Controls.Add(Btn("Add folder...", 130, (o, e) => AddFolder(), "Pick any folder. HoverDict scans it and its subfolders and reloads when files change"));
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
        var f = Path.Combine(Settings.Dir, "saved.tsv");
        try
        {
            if (File.Exists(f))
                foreach (var line in File.ReadAllLines(f))
                {
                    var p = line.TrimStart('\uFEFF').Split('\t');
                    if (p.Length >= 1 && p[0].Length > 0) l.Add(p);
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
    }

    void RefreshSaved()
    {
        lvs.Items.Clear();
        foreach (var p in LoadSaved())
        {
            var li = new ListViewItem(p[0]);
            li.SubItems.Add(p.Length > 1 ? p[1] : "");
            li.SubItems.Add(p.Length > 2 ? p[2] : "");
            lvs.Items.Add(li);
        }
    }

    void DeleteSaved()
    {
        if (lvs.SelectedIndices.Count == 0) return;
        int idx = lvs.SelectedIndices[0];
        var l = LoadSaved();
        if (idx < l.Count)
        {
            l.RemoveAt(idx);
            try { File.WriteAllLines(Path.Combine(Settings.Dir, "saved.tsv"), l.Select(p => string.Join("\t", p)), new System.Text.UTF8Encoding(true)); } catch { }
        }
        RefreshSaved();
        RefreshStar();
    }

    void BuildSaved()
    {
        var top = new Panel { Dock = DockStyle.Top, Height = 54, BackColor = Bg };
        var b1 = Btn("Open", 90, (o, e) => { if (lvs.SelectedItems.Count > 0) Lookup(lvs.SelectedItems[0].Text); }, "Look up the selected word");
        b1.Location = new Point(12, 10);
        var b2 = Btn("Delete", 90, (o, e) => DeleteSaved(), "Remove the selected word from favourites");
        b2.Location = new Point(110, 10);
        var b3 = Btn("Export...", 110, (o, e) => ExportSaved(), "Export favourites as Anki TSV or CSV");
        b3.Location = new Point(208, 10);
        top.Controls.Add(b1); top.Controls.Add(b2); top.Controls.Add(b3);
        lvs.View = View.Details;
        lvs.FullRowSelect = true;
        lvs.BackColor = Field;
        lvs.ForeColor = Color.White;
        lvs.BorderStyle = BorderStyle.None;
        lvs.Columns.Add("Word", 220);
        lvs.Columns.Add("Meaning", 480);
        lvs.Columns.Add("Saved", 110);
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
        var top = new Panel { Dock = DockStyle.Top, Height = 62, BackColor = Bg };
        boxh.Location = new Point(16, 14);
        boxh.Size = new Size(340, 30);
        boxh.Font = new Font("Segoe UI", 11f);
        boxh.BackColor = Field;
        boxh.ForeColor = Color.White;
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
        lvh.View = View.Details;
        lvh.FullRowSelect = true;
        lvh.BackColor = Field;
        lvh.ForeColor = Color.White;
        lvh.BorderStyle = BorderStyle.None;
        lvh.Columns.Add("Word", 300);
        lvh.Columns.Add("Times", 80);
        lvh.Columns.Add("Last searched", 200);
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
            lvh.Items.Add(li);
        }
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
        var l = new Label { Text = t, Location = new Point(24, y + 4), AutoSize = true, ForeColor = Color.White };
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
        var attr = new Label { Text = "Offline data: Wiktionary via kaikki.org (CC BY-SA 4.0), WordNet 3.0 (Princeton). Online extras: dictionaryapi.dev, MyMemory, Tatoeba (CC BY 2.0 FR).", Location = new Point(24, 506), Size = new Size(700, 50), ForeColor = Dim };
        pSet.Controls.Add(attr);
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

    void LoadSettings()
    {
        loading = true;
        cbEnabled.Checked = S.Enabled;
        cbOcr.Checked = S.Ocr;
        cbOnline.Checked = S.Online;
        cbTr.Checked = S.TranslateSentences;
        cbAuto.Checked = S.AutoSpeak;
        cbCompact.Checked = S.Compact;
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
        bool modeChg = cbCompact.Checked != S.Compact;
        S.Compact = cbCompact.Checked;
        S.DwellMs = (int)nudDwell.Value;
        if (cbTrig.SelectedIndex >= 0) S.Trigger = Trigs[cbTrig.SelectedIndex][0];
        if (cbPanel.SelectedIndex >= 0) S.PanelMode = Panels[cbPanel.SelectedIndex][0];
        if (cbLang.SelectedIndex >= 0) S.Target = Langs[cbLang.SelectedIndex][0];
        S.Save();
        if (modeChg) ApplyMode();
        changed();
    }
}
