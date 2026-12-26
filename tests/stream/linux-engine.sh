#!/usr/bin/env bash
# Run a Hesper engine in WSL with a virtual screen and a busy picture. Used by run.py --wsl.
# The engine lives on its own private network, so the kernel can slow it down.
# Usage: linux-engine.sh <engine program> <config file> <socket> <base port> [one|two] [frames per second] [jumpy]
# "two" adds a second, plain green screen of 1280 x 720 (needs xserver-xorg-video-dummy).
#        linux-engine.sh room <kbps> [longest queue in ms]
if [ "$1" = room ]; then
  # What does not fit is dropped at once, like the mobile relay in our first real test,
  # or waits first, like in a home router.
  exec ip netns exec hesper tc qdisc replace dev eth0 root tbf rate "$2kbit" burst 32k latency "${3:-8}ms"
fi
set -u
unset WAYLAND_DISPLAY
export DISPLAY=:9 XDG_SESSION_TYPE=x11 XDG_RUNTIME_DIR=/tmp/hesper-run HOME=/tmp/hesper-home HESPER_LINK="$3"
mkdir -p "$XDG_RUNTIME_DIR" "$HOME"
chmod 700 "$XDG_RUNTIME_DIR"
# WSL mounts its own read-only folder here, which would hide our screen
mountpoint -q /tmp/.X11-unix && umount /tmp/.X11-unix
mkdir -p /tmp/.X11-unix
trap 'kill $(jobs -p) 2>/dev/null' EXIT
if [ "${5:-}" = two ]; then
  cat > /tmp/hesper-x.conf << 'CONF'
Section "Device"
  Identifier "card"
  Driver "dummy"
  VideoRam 256000
EndSection
Section "Monitor"
  Identifier "monitor"
  HorizSync 5-1000
  VertRefresh 5-300
EndSection
Section "Screen"
  Identifier "screen"
  Device "card"
  Monitor "monitor"
  DefaultDepth 24
  SubSection "Display"
    Depth 24
    Modes "1920x1080"
    Virtual 4000 1200
  EndSubSection
EndSection
CONF
  Xorg :9 -config /tmp/hesper-x.conf -noreset -logfile /tmp/hesper-xorg.log > /tmp/hesper-x.log 2>&1 &
  sleep 3
  xrandr --addmode DUMMY1 1280x720
  xrandr --output DUMMY1 --mode 1280x720 --pos 1920x0
  xsetroot -solid '#00a000'
else
  Xvfb :9 -screen 0 1920x1080x24 > /tmp/hesper-x.log 2>&1 &
  sleep 2
fi
# Hard to compress, so the bitrate really matters.
ffplay -hide_banner -loglevel error -noborder -left 0 -top 0 -an -f lavfi \
  -i "testsrc2=s=480x270:r=${6:-60},noise=alls=30:allf=t,scale=1920:1080:flags=neighbor" < /dev/null > /tmp/hesper-play.log 2>&1 &
ip link del hesper0 2> /dev/null
ip netns del hesper 2> /dev/null
sleep 1
ip netns add hesper
ip link add hesper0 type veth peer name eth0 netns hesper
ip addr add 10.78.0.1/24 dev hesper0
ip link set hesper0 up
ip netns exec hesper sh -c 'ip addr add 10.78.0.2/24 dev eth0; ip link set eth0 up; ip link set lo up'
tc qdisc add dev hesper0 root netem delay 60ms
if [ "${7:-}" = jumpy ]; then
  # Replies come now early, now late, as on mobile data on 26 December 2026
  while true; do
    for more in 0 40 15 160 5 60 25 0 230 30 10 90 0 180 170 20 300 45; do
      tc qdisc change dev hesper0 root netem delay "$((190 + more))ms"
      sleep 0.5
    done
  done &
fi
# Whole packets, as on a real network, not bundles that the narrow point would drop at once
ethtool -K hesper0 gso off tso off gro off > /dev/null 2>&1
ip netns exec hesper ethtool -K eth0 gso off tso off gro off > /dev/null 2>&1
bash "$0" room 40000
python3 "$(dirname "$0")/../android/link.py" 10.78.0.2 "$4" /tmp/hesper-link-off > /tmp/hesper-link.log 2>&1 &
ip netns exec hesper "$1" "$2" &
engine=$!
# The test ends when it closes our input.
cat > /dev/null
kill "$engine"
