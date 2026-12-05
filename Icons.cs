using System;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.Drawing.Imaging;
using System.Drawing.Text;
using System.IO;
using System.Windows.Forms;

// One PNG icon set, drawn in the popup's coloured style and reused by both windows.
// Each icon is written once at 16 px and once at 24 px under the settings folder, and
// both the popup and the main window load the same files.
static class Icons
{
    static readonly string[] Names = { "dict", "speak", "star", "book", "quiz", "history", "books", "gear", "globe", "aminus", "aplus", "mode", "hamb", "staron", "close", "wand", "pin", "openmain", "copyword", "copydef" };

    static string Dir { get { return Path.Combine(Settings.Dir, "icons"); } }

    public static Image Get(string name, int size)
    {
        if (size < 12) size = 16;
        string path = Path.Combine(Dir, name + "-" + size + ".png");
        try
        {
            if (File.Exists(path))
            {
                var bytes = File.ReadAllBytes(path);
                var ms = new MemoryStream(bytes);
                return Image.FromStream(ms);
            }
        }
        catch { }
        var bmp = Draw(name, size);
        try { Directory.CreateDirectory(Dir); bmp.Save(path, ImageFormat.Png); } catch { }
        return bmp;
    }

    // Writes the whole set at both sizes and returns how many files exist.
    public static int WriteAll()
    {
        int n = 0;
        try { Directory.CreateDirectory(Dir); } catch { }
        foreach (var name in Names)
        {
            foreach (int size in new[] { 16, 24 })
            {
                try
                {
                    var bmp = Draw(name, size);
                    bmp.Save(Path.Combine(Dir, name + "-" + size + ".png"), ImageFormat.Png);
                    n++;
                }
                catch { }
            }
        }
        return n;
    }

    static Color Tint(string name)
    {
        switch (name)
        {
            case "dict": return Color.FromArgb(78, 110, 142);
            case "speak": return Color.FromArgb(40, 128, 226);
            case "star": return Color.FromArgb(212, 158, 44);
            case "staron": return Color.FromArgb(255, 200, 87);
            case "book": return Color.FromArgb(122, 90, 168);
            case "quiz": return Color.FromArgb(47, 158, 143);
            case "history": return Color.FromArgb(107, 122, 143);
            case "books": return Color.FromArgb(62, 110, 94);
            case "gear": return Color.FromArgb(90, 100, 114);
            case "globe": return Color.FromArgb(47, 127, 168);
            case "aminus": return Color.FromArgb(63, 160, 106);
            case "aplus": return Color.FromArgb(92, 104, 126);
            case "mode": return Color.FromArgb(138, 110, 74);
            case "close": return Color.FromArgb(206, 72, 72);
            case "wand": return Color.FromArgb(126, 92, 216);
            case "pin": return Color.FromArgb(120, 100, 190);
            case "openmain": return Color.FromArgb(34, 148, 138);
            case "copyword": return Color.FromArgb(52, 140, 128);
            case "copydef": return Color.FromArgb(96, 116, 140);
            default: return Color.FromArgb(0, 0, 0);
        }
    }

    static bool Emoji(string name)
    {
        switch (name)
        {
            case "speak": case "book": case "quiz": case "history": case "books":
            case "globe": case "pin": case "copyword": case "copydef": case "wand":
                return true;
            default: return false;
        }
    }

    static bool Textual(string name) { return name == "aminus" || name == "aplus"; }

    static string Glyph(string name)
    {
        switch (name)
        {
            case "dict": return "\u2609";
            case "speak": return "\U0001F50A";
            case "star": return "\u2606";
            case "staron": return "\u2605";
            case "book": return "\U0001F4D1";
            case "quiz": return "\U0001F3AF";
            case "history": return "\U0001F552";
            case "books": return "\U0001F4DA";
            case "gear": return "\u2699";
            case "globe": return "\U0001F310";
            case "aminus": return "A\u2212";
            case "aplus": return "A+";
            case "mode": return "\u21C4";
            case "close": return "\u2715";
            case "wand": return "\u2728";
            case "pin": return "\U0001F4CC";
            case "openmain": return "\u2922";
            case "copyword": return "\U0001F4CB";
            case "copydef": return "\U0001F4C4";
            default: return "\u2630";
        }
    }

    static Bitmap Draw(string name, int size)
    {
        var bmp = new Bitmap(size, size, PixelFormat.Format32bppArgb);
        using (var g = Graphics.FromImage(bmp))
        {
            g.SmoothingMode = SmoothingMode.AntiAlias;
            g.TextRenderingHint = TextRenderingHint.AntiAliasGridFit;
            g.Clear(Color.Transparent);
            if (name != "hamb")
            {
                var c = Tint(name);
                int r = Math.Max(3, size / 5);
                using (var path = Round(new Rectangle(0, 0, size - 1, size - 1), r))
                using (var lg = new LinearGradientBrush(new Rectangle(0, 0, size, size), Lighten(c, 0.18), Darken(c, 0.10), LinearGradientMode.Vertical))
                {
                    g.FillPath(lg, path);
                    using (var pen = new Pen(Lighten(c, 0.34), 1f)) g.DrawPath(pen, path);
                }
            }
            var glyph = Glyph(name);
            // Emoji codepoints need the emoji font, the letter glyphs need Segoe UI, and the
            // rest are symbols. TextRenderer draws all three; Graphics.DrawString drew nothing.
            string fam = Emoji(name) ? "Segoe UI Emoji" : (Textual(name) ? "Segoe UI" : "Segoe UI Symbol");
            float fs = Textual(name) ? size * 0.50f : size * 0.60f;
            using (var f = new Font(fam, fs, Textual(name) ? FontStyle.Bold : FontStyle.Regular, GraphicsUnit.Pixel))
            {
                var rect = new Rectangle(0, 0, size, size);
                var flags = TextFormatFlags.HorizontalCenter | TextFormatFlags.VerticalCenter | TextFormatFlags.NoPadding | TextFormatFlags.NoPrefix;
                TextRenderer.DrawText(g, glyph, f, rect, name == "hamb" ? Color.FromArgb(214, 219, 226) : Color.White, flags);
            }
        }
        return bmp;
    }

    static Color Lighten(Color c, double k)
    {
        return Color.FromArgb(c.A, (int)Math.Min(255, c.R + 255 * k), (int)Math.Min(255, c.G + 255 * k), (int)Math.Min(255, c.B + 255 * k));
    }

    static Color Darken(Color c, double k)
    {
        return Color.FromArgb(c.A, (int)Math.Max(0, c.R - 255 * k), (int)Math.Max(0, c.G - 255 * k), (int)Math.Max(0, c.B - 255 * k));
    }

    static GraphicsPath Round(Rectangle r, int radius)
    {
        var p = new GraphicsPath();
        int d = radius * 2;
        p.AddArc(r.X, r.Y, d, d, 180, 90);
        p.AddArc(r.Right - d, r.Y, d, d, 270, 90);
        p.AddArc(r.Right - d, r.Bottom - d, d, d, 0, 90);
        p.AddArc(r.X, r.Bottom - d, d, d, 90, 90);
        p.CloseFigure();
        return p;
    }
}
