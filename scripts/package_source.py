#!/usr/bin/env python3
"""Package source deterministically; no user database, secrets or build caches."""
from pathlib import Path
import hashlib,json,zipfile,argparse
parser=argparse.ArgumentParser();parser.add_argument("--checkpoint",default="02");args=parser.parse_args()
if not args.checkpoint.isdigit(): parser.error("checkpoint must be numeric")
root=Path(__file__).resolve().parents[1]
exclude={'target','node_modules','dist','artifacts','.git','__pycache__'}
files=[p for p in root.rglob('*') if p.is_file() and not any(x in exclude for x in p.relative_to(root).parts) and p.suffix not in {'.sqlite3','.sock','.pyc','.tsbuildinfo'} and p.name!='.env']
files.sort()
manifest={str(p.relative_to(root)):hashlib.sha256(p.read_bytes()).hexdigest() for p in files}
out=root/'artifacts'/f'prompt-workbench-checkpoint-{args.checkpoint}-source.zip';out.parent.mkdir(exist_ok=True)
with zipfile.ZipFile(out,'w',zipfile.ZIP_DEFLATED,compresslevel=9) as z:
 for p in files:
  info=zipfile.ZipInfo('prompt-workbench/'+str(p.relative_to(root)),(2026,10,17,0,0,0));info.compress_type=zipfile.ZIP_DEFLATED;info.external_attr=(0o755 if p.suffix in {'.sh','.py'} else 0o644)<<16;z.writestr(info,p.read_bytes())
 info=zipfile.ZipInfo('prompt-workbench/SOURCE-MANIFEST.json',(2026,10,17,0,0,0));info.compress_type=zipfile.ZIP_DEFLATED;info.external_attr=0o644<<16;z.writestr(info,json.dumps(manifest,indent=2))
with zipfile.ZipFile(out) as z: assert z.testzip() is None
print(out);print(out.stat().st_size);print(hashlib.sha256(out.read_bytes()).hexdigest())
