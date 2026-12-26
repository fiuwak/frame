import time,subprocess,os
import sys
for size in ['1920x1080','2560x1440','3840x2160']:
    start=time.monotonic()
    p=subprocess.Popen(f'ffmpeg -v error -f lavfi -i testsrc2=size={size}:rate=60 -frames:v 120 -c:v libx264 -preset {sys.argv[1]} -b:v 12M -g 120 -f null -'.split())
    _,status,usage=os.wait4(p.pid,0)
    elapsed=time.monotonic()-start
    print(size,status,elapsed,120/elapsed,usage.ru_maxrss,flush=True)
