#!/usr/bin/env python3
"""Writes the MDict (.mdx) test files the Rust build check uses.

The words, the definitions and the Arabic here are written for the check.
Nothing in this file comes from any dictionary the user bought: the real
files never leave his machine and are never part of a build.

usage:
  make_fixture.py out_dir            three small dictionaries with bilingual entries
  make_fixture.py out_dir 64000      one dictionary of that many entries, for timing a cold start
"""
import os
import struct
import sys
import zlib

HEADER = ('<Dictionary GeneratedByEngineVersion="2.0" RequiredEngineVersion="2.0" '
          'Encrypted="2" RegisterBy="EMail" Format="Html" KeyCaseSensitive="No" '
          'Description="" Title="{title}" Encoding="UTF-8" '
          'Compact="No" Compat="No" Left2Right="Yes" DataSourceFormat="106" StyleSheet="" />')

# word, phonetic, part of speech, [(english, arabic, example)]
ENTRIES = [
    ("car", "k\u0251\u02d0r", "n.", [
        ("a road vehicle with four wheels and an engine",
         "\u0633\u064a\u0627\u0631\u0629: \u0645\u0631\u0643\u0628\u0629 \u0630\u0627\u062a \u0623\u0631\u0628\u0639 \u0639\u062c\u0644\u0627\u062a",
         "he parked the car outside"),
        ("a carriage on a passenger train",
         "\u0639\u0631\u0628\u0629: \u0642\u0637\u0627\u0631 \u0644\u0644\u0645\u0633\u0627\u0641\u0631\u064a\u0646",
         ""),
        ("the part of a lift that carries people",
         "\u0643\u0628\u064a\u0646\u0629",
         ""),
    ]),
    ("carburetor", "\u02c8k\u0251\u02d0b\u0259re\u026at\u0259r", "n.", [
        ("a device that mixes fuel with air in an engine",
         "\u0645\u0643\u0631\u0628\u0646: \u062c\u0647\u0627\u0632 \u064a\u062e\u0644\u0637 \u0627\u0644\u0648\u0642\u0648\u062f \u0628\u0627\u0644\u0647\u0648\u0627\u0621",
         "the carburetor was dirty"),
    ]),
    ("harbourlight", "\u02c8h\u0251\u02d0b\u0259la\u026at", "n.", [
        ("a light raised at the mouth of a harbour to guide ships in",
         "\u0636\u0648\u0621 \u0627\u0644\u0645\u064a\u0646\u0627\u0621: \u0646\u0648\u0631 \u064a\u064f\u0631\u0641\u0639 \u0644\u062f\u0644\u0627\u0644\u0629 \u0627\u0644\u0633\u0641\u0646",
         ""),
        ("the lamp on the quay that burns through the night",
         "\u0636\u0648\u0621 \u0627\u0644\u0631\u0635\u064a\u0641 \u0641\u064a \u0627\u0644\u0644\u064a\u0644",
         ""),
    ]),
    ("absolutism", "\u02c8\u00e6bs\u0259lu\u02d0t\u026az\u0259m", "n.", [
        ("the principle that the ruler holds all the power",
         "\u0627\u0644\u0627\u0633\u062a\u0628\u062f\u0627\u062f\u064a\u0629: \u0646\u0638\u0631\u064a\u0629 \u0633\u064a\u0627\u0633\u064a\u0629",
         ""),
    ]),
    ("quay", "ki\u02d0", "n.", [
        ("a stone platform where ships load and unload",
         "\u0631\u0635\u064a\u0641 \u0627\u0644\u0645\u064a\u0646\u0627\u0621",
         ""),
    ]),
    ("man", "m\u00e6n", "n.", [
        ("an adult male person",
         "\u0631\u062c\u0644",
         ""),
        ("a human being, one of the people",
         "\u0625\u0646\u0633\u0627\u0646",
         ""),
    ]),
]

# A second source for the same headwords, so the page shows two sources on one entry.
SECOND = [
    ("car", "k\u0251\u02d0r", "n.", [
        ("a motor vehicle with four wheels",
         "\u0639\u0631\u0628\u0629 \u0622\u0644\u064a\u0629",
         ""),
    ]),
    ("harbour", "\u02c8h\u0251\u02d0b\u0259", "n.", [
        ("a sheltered place where ships stay at anchor",
         "\u0645\u064a\u0646\u0627\u0621: \u0645\u0643\u0627\u0646 \u062a\u0631\u0633\u0648 \u0641\u064a\u0647 \u0627\u0644\u0633\u0641\u0646",
         ""),
    ]),
    ("quay", "ki\u02d0", "n.", [
        ("a landing place built along the water",
         "\u0631\u0635\u064a\u0641 \u0639\u0644\u0649 \u0627\u0644\u0645\u0627\u0621",
         ""),
    ]),
]


def zstream(data):
    c = zlib.compressobj(9)
    return c.compress(data) + c.flush()


def block(data):
    return struct.pack("<I", 2) + struct.pack(">I", zlib.adler32(data) & 0xFFFFFFFF) + zstream(data)


def html(entry):
    word, phon, pos, senses = entry
    out = ['<link rel="stylesheet" type="text/css" href="fixture.css" />',
           '<br><div class="entry">%s</div>' % word,
           '<span class="Phonetic">%s</span>' % phon,
           '<br><br><div class="pos">%s</div><ol>' % pos]
    for en, ar, ex in senses:
        out.append('<li>%s %s</li>' % (en, ar))
        if ex:
            out.append('<li>"%s"</li>' % ex)
    out.append('</ol>')
    return "".join(out)


def write_mdx(path, title, entries):
    header = HEADER.format(title=title)
    hb = header.encode("utf-16-le")

    chunks = []
    keys = []
    pos = 0
    for e in entries:
        keys.append((pos, e[0]))
        b = html(e).encode("utf-8") + b"\x00"
        chunks.append(b)
        pos += len(b)
    records = b"".join(chunks)

    rec_block = block(records)
    rec_pairs = struct.pack(">QQ", len(rec_block), len(records))
    rec_area = (struct.pack(">Q", 1) +
                struct.pack(">Q", len(keys)) +
                struct.pack(">Q", len(rec_pairs)) +
                struct.pack(">Q", len(rec_block)) + rec_pairs + rec_block)

    kchunks = []
    for off, head in keys:
        kchunks.append(struct.pack(">Q", off) + head.encode("utf-8") + b"\x00")
    key_data = b"".join(kchunks)
    key_block = block(key_data)

    # The block index is encrypted the way the real bilingual files encrypt it.
    junk = b"\x03" + b"\x00" * 7 + bytes((i * 37 + 11) & 0xFF for i in range(120))

    body = key_block + rec_area
    head_fields = (struct.pack(">I", zlib.adler32(b"\x00\x00\x00\x00") & 0xFFFFFFFF) +
                   struct.pack(">Q", 1) +
                   struct.pack(">Q", len(keys)) +
                   struct.pack(">Q", len(key_data)) +
                   struct.pack(">Q", len(junk)) +
                   struct.pack(">Q", len(key_block)) +
                   b"\x00\x00\x00\x00")
    data = struct.pack(">I", len(hb)) + hb + head_fields + junk + body
    with open(path, "wb") as f:
        f.write(data)
    return len(data), len(keys)


AR = ["\u0645\u0639\u0646\u0649", "\u0643\u0644\u0645\u0629", "\u062c\u0645\u0644\u0629", "\u0645\u062b\u0627\u0644",
      "\u0627\u0633\u062a\u062e\u062f\u0627\u0645", "\u062a\u0631\u062c\u0645\u0629", "\u0642\u0627\u0645\u0648\u0633", "\u0645\u062f\u062e\u0644"]
EN = ["meaning", "word", "sentence", "example", "usage", "entry", "dictionary", "sense"]


def many(count):
    out = []
    for i in range(count):
        w = "w%06d" % i
        senses = []
        for k in range(3):
            senses.append(("%s %d-%d" % (EN[(i * 3 + k) % len(EN)], i, k),
                           "%s %d" % (AR[(i * 7 + k) % len(AR)], i),
                           ""))
        out.append((w, "\u02c8w\u0259d", "n.", senses))
    return out


def main():
    out_dir = sys.argv[1] if len(sys.argv) > 1 else "fx"
    count = int(sys.argv[2]) if len(sys.argv) > 2 else 0
    os.makedirs(out_dir, exist_ok=True)
    if count > 0:
        n, k = write_mdx(os.path.join(out_dir, "big.mdx"), "Fixture big", many(count))
        print("wrote %s/big.mdx %d bytes %d entries" % (out_dir, n, k))
        return
    n, k = write_mdx(os.path.join(out_dir, "fixture-a.mdx"), "Fixture A", ENTRIES)
    print("wrote %s/fixture-a.mdx %d bytes %d entries" % (out_dir, n, k))
    n, k = write_mdx(os.path.join(out_dir, "fixture-b.mdx"), "Fixture B", SECOND)
    print("wrote %s/fixture-b.mdx %d bytes %d entries" % (out_dir, n, k))


if __name__ == "__main__":
    main()
