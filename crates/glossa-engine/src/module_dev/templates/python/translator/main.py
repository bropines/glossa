"""{{name}}: a Glossa translator in Python.

Glossa calls the ``@mod.translate`` handler with:
    req = {"text", "from", "to", "options", ...}   ("from" may be "auto")
and expects {"text", "detected_from"} back, or a plain string.
``host.http`` goes through Glossa (its proxy and network permissions).
``print()`` lines show in the editor's Log.
"""

import json

from glossa_module import Module, ModuleError

mod = Module()


@mod.translate
def translate(req, host):
    key = host.option("api_key")
    if not key:
        raise ModuleError("missing_credential", "api_key")

    resp = host.http(
        "POST",
        "https://api.example.com/v1/translate",
        headers={"Authorization": "Bearer " + key},
        json_body={
            "text": req["text"],
            "source": None if req["from"] == "auto" else req["from"],
            "target": req["to"],
        },
        timeout=20,
    )
    status = resp.get("status", 0)
    if status in (401, 403):
        raise ModuleError("missing_credential", "api_key")
    if status == 429:
        raise ModuleError("rate_limited", "too many requests")
    if not 200 <= status < 300:
        raise ModuleError("http", "HTTP %d" % status)

    data = json.loads(resp.get("body") or "{}")
    print("translated %d characters" % len(req["text"]))
    return {"text": data.get("translation", ""), "detected_from": data.get("detected_source")}


mod.run()
