#!/usr/bin/env python3
import os,sys,json
if 'ms_compress' in sys.argv: open(os.environ['CAPTURE'],'w').write(json.dumps(sys.argv[2:]))
os.execvp(sys.argv[1],sys.argv[1:])
