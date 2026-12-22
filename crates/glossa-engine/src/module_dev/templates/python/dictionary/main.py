"""{{name}}: a Glossa dictionary in Python.

Glossa calls the ``@mod.dictionary`` handler with:
    req = {"text", "from", "to", "exact", "options"}
and expects an article:
    {"headword", "pronunciations", "explanations", "examples"}
See docs/modules/protocol.md, "dictionary".
"""

import json
from urllib.parse import quote

from glossa_module import Module, ModuleError

mod = Module()


@mod.dictionary
def dictionary(req, host):
    if req.get("from") not in ("en", "auto"):
        raise ModuleError("source_language", "only English words")
    word = req["text"].strip().lower()
    if not word:
        raise ModuleError("bad_request", "nothing to look up")

    resp = host.http("GET", "https://api.dictionaryapi.dev/api/v2/entries/en/" + quote(word))
    status = resp.get("status", 0)
    if status == 404:
        raise ModuleError("not_found", word)
    if not 200 <= status < 300:
        raise ModuleError("http", "HTTP %d" % status)

    limit = int(host.option("max_definitions") or 3)
    article = {"headword": word, "pronunciations": [], "explanations": [], "examples": []}
    for entry in json.loads(resp.get("body") or "[]"):
        for p in entry.get("phonetics") or []:
            if p.get("text"):
                article["pronunciations"].append({"symbol": p["text"]})
        for m in entry.get("meanings") or []:
            defs = (m.get("definitions") or [])[:limit]
            article["explanations"].append(
                {
                    "part_of_speech": m.get("partOfSpeech") or "",
                    "definitions": [d["definition"] for d in defs if d.get("definition")],
                }
            )
            for d in defs:
                if d.get("example"):
                    article["examples"].append({"source": d["example"]})
    print("%s: %d parts of speech" % (word, len(article["explanations"])))
    return article


mod.run()
