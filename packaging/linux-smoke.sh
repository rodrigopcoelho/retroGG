#!/usr/bin/env bash
# Runs the built AppImage on Arch Linux (SteamOS's base) under a virtual X display and reports
# startup time, RAM (whole process tree: retroGG + WebKit processes), idle CPU and scan time.
#   packaging/linux-smoke.sh release/retroGG-0.1.0-x86_64.AppImage [n_roms]
set -euo pipefail
cd "$(dirname "$0")/.."
img="${1:?path to AppImage}"
n="${2:-2000}"
docker run --rm --platform linux/amd64 -v "$PWD/$img":/app.AppImage:ro -e N="$n" -e REDUCE="${REDUCE:-false}" archlinux:latest bash -euo pipefail -c '
  # Libraries every SteamOS install has (KDE desktop); AppImages rely on the host for these.
  pacman -Sy --noconfirm --needed xorg-server-xvfb mesa procps-ng python fontconfig ttf-dejavu harfbuzz fribidi libx11 libxext libxrender libxcb libxkbcommon >/dev/null 2>&1
  useradd -m deck
  su deck -c "REDUCE=$REDUCE; 
    set -euo pipefail
    export HOME=/home/deck APPIMAGE_EXTRACT_AND_RUN=1
    mkdir -p ~/Documents/retroGG/ROMs/Nintendo/SNES ~/Documents/retroGG/ROMs/Nintendo/NES
    for i in \$(seq 1 \$N); do
      if (( i % 2 )); then printf \"rom-%s\" \$i > ~/Documents/retroGG/ROMs/Nintendo/SNES/\"Game \$i (USA).sfc\";
      else printf \"rom-%s\" \$i > ~/Documents/retroGG/ROMs/Nintendo/NES/\"Game \$i (USA).nes\"; fi
    done
    # Pre-existing folder → not a first run → the start-up scan runs. Covers off: no network noise.
    mkdir -p ~/Documents/retroGG/Metadata
    echo \"{\\\"fetchCovers\\\": false, \\\"reduceMotion\\\": \${REDUCE:-false}}\" > ~/Documents/retroGG/Metadata/settings.json
    Xvfb :99 -screen 0 1280x800x24 >/dev/null 2>&1 &
    export DISPLAY=:99
    sleep 1
    start=\$(date +%s%3N)
    cp /app.AppImage ~/app.AppImage && chmod +x ~/app.AppImage
    ~/app.AppImage >/tmp/app.out 2>&1 &
    pid=\$!
    log=~/.local/state/retroGG/retrogg.log
    for i in \$(seq 1 600); do grep -q \"ui ready\" \$log 2>/dev/null && break; sleep 0.1; done; [ -f \$log ] || { echo NO_LOG; tail -20 /tmp/app.out; exit 1; }
    ready=\$(date +%s%3N)
    echo \"STARTUP_MS \$((ready-start))   (process start to UI ready, includes AppImage self-extraction)\"
    for i in \$(seq 1 300); do grep -q \"scan:\" \$log 2>/dev/null && break; sleep 0.2; done
    grep \"scan:\" \$log | tail -1 | sed \"s/^/SCAN /\"
    tree() { ps -eo pid,ppid,rss,pcpu,comm --no-headers | python -c \"
import sys
rows=[l.split(None,4) for l in sys.stdin]
kids={}
for p,pp,r,c,n in rows: kids.setdefault(pp,[]).append((p,int(r),float(c),n.strip()))
def walk(p):
  out=[]
  for k in kids.get(p,[]): out.append(k); out+=walk(k[0])
  return out
procs=walk(str(\$pid))
print(sum(r for _,r,_,_ in procs)//1024, round(sum(c for _,_,c,_ in procs),1), len(procs), chr(32).join(sorted(set(n for *_,n in procs))))
\"; }
    sleep 3
    echo \"AFTER_SCAN_RSS_MB CPU% PROCS: \$(tree)\"
    sleep 20
    echo \"IDLE_20S_RSS_MB CPU% PROCS: \$(tree)\"
    # CPU over a quiet minute measured from /proc (ps pcpu is a lifetime average).
    t0=\$(awk \"{s+=\\\$14+\\\$15} END{print s}\" /proc/[0-9]*/stat 2>/dev/null)
    sleep 30
    t1=\$(awk \"{s+=\\\$14+\\\$15} END{print s}\" /proc/[0-9]*/stat 2>/dev/null)
    ps -eo pid,comm,time --no-headers | sed \"s/^/PROC_TIME_BEFORE /\" > /tmp/before
    echo \"IDLE_CPU_PERCENT_30S \$(python -c \"print(round((\$t1-\$t0)/30/100*100,2))\")   (all processes in the container)\"
    ps -eo pid,comm,time --no-headers | sed \"s/^/PROC_TIME_AFTER /\"
    cat /tmp/before
    echo \"--- log\"; cat \$log
    echo \"--- stderr\"; tail -15 /tmp/app.out
    kill \$pid || true
  "
'
