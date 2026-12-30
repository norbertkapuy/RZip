#!/usr/bin/env python3
import sys,os,json,shutil,pathlib
args=sys.argv[1:]
if any('libms_compress-' in a for a in args):
    root=pathlib.Path('target/relink')
    root.mkdir(exist_ok=True)
    out=[]
    for a in args:
        if a.endswith(('.rlib','.o','.a')) and os.path.isfile(a):
            p=root/pathlib.Path(a).name
            shutil.copyfile(a,p)
            a=p.name
        out.append(a)
    out[out.index('-o')+1]='RZip'
    (root/'args.json').write_text(json.dumps(out))
os.execvp('cc',['cc',*args])
