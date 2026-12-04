import sys, os, re, json, gzip, bz2, collections, heapq

out_dir = sys.argv[1]
wikt_gz = sys.argv[2]
tat_dir = sys.argv[3] if len(sys.argv) > 3 else None
stats = []


def esc(t):
    return t.replace("\t", " ").replace("\r", "").replace("\n", "\\n")


def clean(t):
    return re.sub(r"\s+", " ", t).strip()


# ---- English Wiktionary: English words with Arabic translations ----
en_ar = collections.defaultdict(lambda: collections.OrderedDict())
ar_en = collections.defaultdict(list)
ents = 0
with gzip.open(wikt_gz, "rb") as f:
    for line in f:
        if b'"ar"' not in line:
            continue
        try:
            e = json.loads(line)
        except Exception:
            continue
        if e.get("lang_code") != "en":
            continue
        tr = [t for t in e.get("translations", []) if t.get("lang_code") == "ar" and t.get("word")]
        if not tr:
            continue
        w = e.get("word", "")
        if not w or len(w) > 40:
            continue
        pos = e.get("pos", "")
        ents += 1
        for t in tr:
            a = clean(t["word"])
            sense = clean(t.get("sense", ""))[:60]
            tags = t.get("tags", [])
            if "Egyptian-Arabic" in tags:
                a += " (Egyptian)"
            elif any(x.endswith("Arabic") and x != "Egyptian-Arabic" for x in tags):
                a += " (dialect)"
            key = (pos, sense)
            lst = en_ar[w.lower()].setdefault(key, [])
            if a not in lst and len(lst) < 12:
                lst.append(a)
            if len(ar_en[t["word"]]) < 8:
                item = "[%s] %s%s" % (pos, w, " (%s)" % sense if sense else "")
                if item not in ar_en[t["word"]]:
                    ar_en[t["word"]].append(item)

with gzip.open(os.path.join(out_dir, "wiktionary-enwikt-en-ar.tsv.gz"), "wt", encoding="utf-8") as f:
    n = 0
    for w, groups in en_ar.items():
        lines = []
        for (pos, sense), arr in list(groups.items())[:10]:
            lines.append("[%s] %s%s" % (pos, ("%s: " % sense) if sense else "", "\u060c ".join(arr)))
        f.write("%s\t%s\n" % (w, esc("\\n".join(lines))))
        n += 1
stats.append("English Wiktionary translations (EN->AR): %d English words, %d source entries" % (n, ents))
with gzip.open(os.path.join(out_dir, "wiktionary-enwikt-ar-en.tsv.gz"), "wt", encoding="utf-8") as f:
    n = 0
    for w, items in ar_en.items():
        f.write("%s\t%s\n" % (w, esc("\\n".join(items))))
        n += 1
stats.append("English Wiktionary translations (AR->EN): %d Arabic words" % n)

# ---- Tatoeba English-Arabic sentence pairs ----
if tat_dir:
    def rd(p):
        with bz2.open(os.path.join(tat_dir, p), "rt", encoding="utf-8") as fh:
            for l in fh:
                yield l.rstrip("\n").split("\t")
    eng = {}
    ara = {}
    for r in rd("eng_sentences.tsv.bz2"):
        if len(r) >= 3:
            eng[r[0]] = r[2]
    for r in rd("ara_sentences.tsv.bz2"):
        if len(r) >= 3:
            ara[r[0]] = r[2]
    pairs = []
    seen = set()
    for r in rd("eng-ara_links.tsv.bz2"):
        if len(r) >= 2 and r[0] in eng and r[1] in ara and (r[0], r[1]) not in seen:
            seen.add((r[0], r[1]))
            pairs.append((eng[r[0]], ara[r[1]]))
    idx = collections.defaultdict(list)

    def put(key, i, L):
        h = idx[key]
        if len(h) < 4:
            heapq.heappush(h, (-L, i))
        elif -h[0][0] > L:
            heapq.heapreplace(h, (-L, i))

    for i, (a, b) in enumerate(pairs):
        L = len(a)
        for tkn in set(re.findall(r"[a-z][a-z']{2,}", a.lower())):
            put(tkn, i, L)
        for tkn in set(re.findall(r"[\u0621-\u064A]{3,}", b)):
            put(tkn, i, L)
    n = 0
    with gzip.open(os.path.join(out_dir, "tatoeba-en-ar.tsv.gz"), "wt", encoding="utf-8") as f:
        for i, (a, b) in enumerate(pairs):
            f.write("%s\t%s\n" % (esc(a), esc(b)))
            f.write("%s\t%s\n" % (esc(b), esc(a)))
            n += 2
        for k, h in idx.items():
            if len(k) > 25:
                continue
            items = sorted((-x[0], x[1]) for x in h)
            txt = "\\n".join("%s\\n%s\\n" % (esc(pairs[j][0]), esc(pairs[j][1])) for _, j in items)
            f.write("%s\t%s\n" % (k, txt))
            n += 1
    stats.append("Tatoeba EN-AR: %d sentence pairs, %d lines total (sentence lookup both ways + word examples)" % (len(pairs), n))

with open("pack-stats.txt", "w", encoding="utf-8") as f:
    f.write("\n".join(stats) + "\n")
print("\n".join(stats), file=sys.stderr)
