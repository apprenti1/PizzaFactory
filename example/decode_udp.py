import json, io, sys

import cbor2._decoder as _dec
_dec.semantic_decoders.pop(37, None)
_dec.semantic_decoders.pop(260, None)
from cbor2._decoder import CBORDecoder as _PyCBORDecoder

HEX_KEYS = {"udp.payload", "data.data"}


def cbor_to_obj(hex_str):
    raw = bytes.fromhex(hex_str.replace(":", ""))
    return _PyCBORDecoder(io.BytesIO(raw)).decode()


def make_serializable(obj):
    if isinstance(obj, dict):
        return {k: make_serializable(v) for k, v in obj.items()}
    elif isinstance(obj, list):
        return [make_serializable(v) for v in obj]
    elif hasattr(obj, "tag"):
        tag_name = "UUID" if obj.tag == 37 else "NetAddr" if obj.tag == 260 else f"Tag{obj.tag}"
        return {tag_name: make_serializable(obj.value)}
    else:
        return obj


def decode_all(obj):
    """Recursively walk the entire structure and decode any hex CBOR field."""
    if isinstance(obj, dict):
        for k, v in obj.items():
            if k in HEX_KEYS and isinstance(v, str) and ":" in v:
                try:
                    obj[k] = make_serializable(cbor_to_obj(v))
                except Exception as e:
                    obj[k] = {"error": str(e), "raw": v}
            else:
                decode_all(v)
    elif isinstance(obj, list):
        for item in obj:
            decode_all(item)


input_file = sys.argv[1] if len(sys.argv) > 1 else "udp loopback.json"
output_file = sys.argv[2] if len(sys.argv) > 2 else input_file.replace(".json", "_decoded.json")

with open(input_file, "r") as f:
    packets = json.load(f)

decode_all(packets)

with open(output_file, "w") as f:
    json.dump(packets, f, indent=2, ensure_ascii=False)

print(f"Done: {output_file}")
