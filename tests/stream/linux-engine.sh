#!/usr/bin/env bash
# Run a Hesper engine in WSL with a virtual screen and a busy picture. Used by run.py --wsl.
# The engine lives on its own private network, so the kernel can slow it down.
# Usage: linux-engine.sh <engine program> <config file> <socket> <base port>
#        linux-engine.sh room <kbps>
if [ "$1" = room ]; then
  # What does not fit is dropped at once, like the mobile relay in our first real test.
  exec ip netns exec hesper tc qdisc replace dev eth0 root tbf rate "$2kbit" burst 32k latency 8ms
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
Xvfb :9 -screen 0 1920x1080x24 > /tmp/hesper-x.log 2>&1 &
sleep 2
# Hard to compress, so the bitrate really matters.
ffplay -hide_banner -loglevel error -noborder -left 0 -top 0 -an -f lavfi \
  -i "testsrc2=s=480x270:r=60,noise=alls=30:allf=t,scale=1920:1080:flags=neighbor" < /dev/null > /tmp/hesper-play.log 2>&1 &
ip link del hesper0 2> /dev/null
ip netns del hesper 2> /dev/null
sleep 1
ip netns add hesper
ip link add hesper0 type veth peer name eth0 netns hesper
ip addr add 10.78.0.1/24 dev hesper0
ip link set hesper0 up
ip netns exec hesper sh -c 'ip addr add 10.78.0.2/24 dev eth0; ip link set eth0 up; ip link set lo up'
tc qdisc add dev hesper0 root netem delay 60ms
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
