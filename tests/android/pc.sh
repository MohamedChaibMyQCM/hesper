#!/bin/bash
# A small PC with a moving picture, for testing the Android Client without a real screen.
# Needs a throwaway Ubuntu 24.04 with sunshine, xvfb, x11-apps, x11-xserver-utils, mesa-utils,
# pulseaudio, iproute2, curl and python3. Run as root. "pc.sh pin 1234" accepts a pairing.
BASE=42989
API="curl -sk -m 12 -u hesper:$(cat /root/pass 2>/dev/null) https://10.77.0.2:$((BASE + 1))/api/pin"
if [ "$1" = pin ]; then
    id=$($API | grep -oE '[0-9a-f]{32}' | tail -1)
    exec $API -H 'Content-Type: application/json' -X POST -d "{\"pairing_id\":\"$id\",\"pin\":\"$2\",\"name\":\"phone\"}"
fi
pkill -x sunshine; pkill Xvfb; pkill -f link.py; sleep 1
[ -s /root/pass ] || head -c12 /dev/urandom | od -An -tx1 | tr -d ' \n' > /root/pass

# The PC lives on its own private network, so only the link can reach it
ip link del pc0 2>/dev/null; ip netns del pc 2>/dev/null; sleep 1; ip netns add pc
ip link add pc0 type veth peer name eth0 netns pc
ip addr add 10.77.0.1/24 dev pc0; ip link set pc0 up
ip netns exec pc ip addr add 10.77.0.2/24 dev eth0
ip netns exec pc ip link set eth0 up; ip netns exec pc ip link set lo up
rm -f /tmp/link; python3 "$(dirname "$0")/link.py" 10.77.0.2 $BASE /tmp/link > /tmp/link.log 2>&1 &

unset WAYLAND_DISPLAY; export XDG_SESSION_TYPE=x11 DISPLAY=:7 HOME=/root XDG_RUNTIME_DIR=/tmp/run
mkdir -p $XDG_RUNTIME_DIR /root/.config/sunshine; chmod 700 $XDG_RUNTIME_DIR
# WSL mounts its own read-only folder here, which would hide our screen
mountpoint -q /tmp/.X11-unix && umount /tmp/.X11-unix; mkdir -p /tmp/.X11-unix
Xvfb :7 -screen 0 1280x720x24 > /tmp/x.log 2>&1 &
sleep 2
xsetroot -solid '#203050'
xclock -digital -update 1 -geometry 500x120+390+300 &
glxgears -geometry 300x300+100+100 > /dev/null 2>&1 &
pulseaudio --start --exit-idle-time=-1 > /dev/null 2>&1
printf '%s\n' "sunshine_name = Hesper test PC" "port = $BASE" "capture = x11" "encoder = software" "upnp = disabled" \
    > /root/.config/sunshine/sunshine.conf
sunshine --creds hesper "$(cat /root/pass)" > /dev/null 2>&1
exec ip netns exec pc sunshine > /tmp/sunshine.log 2>&1
