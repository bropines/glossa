"""{{name}}: Glossa text recognition in Python.

Glossa calls the ``@mod.recognize`` handler with:
    req = {"image_base64", "image_handle", "lang", "granularity", "options"}
and expects {"text", "blocks"} back. ``host.image`` prepares the picture.
See docs/modules/ocr-modules.md.
"""

import base64
import json

from glossa_module import Module, ModuleError, map_box_back

mod = Module()


@mod.recognize
def recognize(req, host):
    key = host.option("api_key")
    if not key:
        raise ModuleError("missing_credential", "api_key")

    image = req.get("image_handle")
    if image is None:
        image = host.image.from_bytes(base64.b64decode(req["image_base64"]))
    work = host.image.resize(image, max_side=4000)
    png_bytes = host.image.to_bytes(work, "png")

    resp = host.http(
        "POST",
        "https://api.example.com/v1/ocr",
        headers={"Authorization": "Bearer " + key},
        json_body={
            "image": base64.b64encode(png_bytes).decode("ascii"),
            "language": None if req.get("lang") == "auto" else req.get("lang"),
        },
        timeout=30,
    )
    status = resp.get("status", 0)
    if status in (401, 403):
        raise ModuleError("missing_credential", "api_key")
    if not 200 <= status < 300:
        raise ModuleError("http", "HTTP %d" % status)

    lines = (json.loads(resp.get("body") or "{}")).get("lines") or []
    if not lines:
        raise ModuleError("not_found", "no text in the picture")
    print("recognised %d lines" % len(lines))
    return {
        "text": "\n".join(l.get("text", "") for l in lines),
        "blocks": [
            {"level": "line", "text": l.get("text", ""), "bbox": list(map_box_back(l["box"], work))}
            for l in lines
            if l.get("box")
        ],
    }


mod.run()
