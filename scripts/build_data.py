import sys, os, re, json, gzip, tarfile, io, collections

out_dir = sys.argv[1]
wn_tgz = sys.argv[2] if len(sys.argv) > 2 else None
os.makedirs(out_dir, exist_ok=True)
POS = {"noun": "noun", "verb": "verb", "adj": "adj", "adv": "adv", "name": "name", "pron": "pron",
       "prep": "prep", "conj": "conj", "intj": "intj", "num": "num", "particle": "particle", "phrase": "phrase"}


def clean(t):
    return re.sub(r"\s+", " ", t).strip()


def esc(t):
    return t.replace("\t", " ").replace("\r", "").replace("\n", "\\n")


# ---- Arabic Wiktionary (kaikki.org extract) from stdin ----
ar_en = collections.defaultdict(list)
en_ar = collections.defaultdict(list)
n = 0
for line in sys.stdin.buffer:
    try:
        e = json.loads(line)
    except Exception:
        continue
    if e.get("lang_code") != "ar":
        continue
    word = e.get("word", "")
    if not word or re.search(r"[A-Za-z]", word):
        continue
    pos = POS.get(e.get("pos", ""), e.get("pos", ""))
    roman = ""
    for f in e.get("forms", []):
        if "romanization" in f.get("tags", []):
            roman = f.get("form", "")
            break
    glosses = []
    for s in e.get("senses", []):
        g = [clean(x) for x in s.get("glosses", [])[:1]]
        if g and g[0] and not g[0].startswith("alternative"):
            glosses.append(g[0])
    if not glosses:
        continue
    n += 1
    txt = "[%s] %s" % (pos, "; ".join(glosses[:6]))
    if roman:
        txt = "(%s) " % roman + txt
    ar_en[word].append(txt)
    for g in glosses[:6]:
        g2 = re.sub(r"\([^)]*\)", "", g).strip().lower()
        for part in re.split(r"[;,]", g2):
            part = part.strip()
            if pos == "verb" and part.startswith("to "):
                part = part[3:]
            if re.fullmatch(r"[a-z][a-z' -]{1,28}", part):
                lst = en_ar[part]
                if (pos, word) not in lst and len(lst) < 10:
                    lst.append((pos, word))

with gzip.open(os.path.join(out_dir, "wiktionary-ar-en.tsv.gz"), "wt", encoding="utf-8") as f:
    for w, items in ar_en.items():
        f.write("%s\t%s\n" % (w, esc("\\n".join(items[:5]))))
with gzip.open(os.path.join(out_dir, "wiktionary-en-ar.tsv.gz"), "wt", encoding="utf-8") as f:
    for w, items in en_ar.items():
        bypos = collections.OrderedDict()
        for pos, a in items:
            bypos.setdefault(pos, []).append(a)
        txt = "\\n".join("[%s] %s" % (p, "\u060c ".join(v)) for p, v in bypos.items())
        f.write("%s\t%s\n" % (w, txt))
print("arabic entries", n, "ar-en words", len(ar_en), "en-ar words", len(en_ar), file=sys.stderr)

# ---- WordNet 3.0 ----
if wn_tgz:
    names = {"data.noun": "noun", "data.verb": "verb", "data.adj": "adj", "data.adv": "adv"}
    wn = collections.defaultdict(list)
    with tarfile.open(wn_tgz) as tf:
        for m in tf.getmembers():
            base = os.path.basename(m.name)
            if base not in names:
                continue
            pos = names[base]
            for raw in tf.extractfile(m).read().decode("utf-8", "replace").splitlines():
                if raw.startswith("  ") or " | " not in raw:
                    continue
                left, gloss = raw.split(" | ", 1)
                tok = left.split()
                wc = int(tok[3], 16)
                words = [tok[4 + 2 * i].replace("_", " ") for i in range(wc)]
                words = [re.sub(r"\(.*?\)$", "", w) for w in words]
                parts = [p.strip() for p in gloss.split("; ")]
                defs = [p for p in parts if not p.startswith('"')]
                exs = [p for p in parts if p.startswith('"')]
                text = "[%s] %s" % (pos, "; ".join(defs))
                for w in words:
                    syn = [x for x in words if x != w]
                    t = text
                    if syn:
                        t += "\\n= " + ", ".join(syn[:6])
                    for ex in exs[:2]:
                        t += "\\n" + ex
                    wn[w.lower()].append(t)
    with gzip.open(os.path.join(out_dir, "wordnet-en.tsv.gz"), "wt", encoding="utf-8") as f:
        for w, items in wn.items():
            f.write("%s\t%s\n" % (w, esc("\\n".join(items[:6]))))
    print("wordnet words", len(wn), file=sys.stderr)
