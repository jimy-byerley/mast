#!/bin/bash
# build the rpm, install it in the SDK emulator, start the app and take a screenshot
#   scripts/emulator-run.sh [--no-build] [screenshot.png]
# the app is started with MAST_FAKE=1: the emulator has no modem and no wifi, cells and access points are made up
# only ever talks to the emulator (ssh on 127.0.0.1:2223), never to a real device
set -e
cd "$(dirname "$0")/.."
SDK=${SDK:-$HOME/jolla/sdk}
TARGET=${SFDK_TARGET:-SailfishOS-5.1.0.11-i486}
SSH_OPTIONS="-i $SDK/vmshare/ssh/private_keys/sdk -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o LogLevel=ERROR -o BatchMode=yes"
HOST=defaultuser@127.0.0.1

if [ "$1" = "--no-build" ]; then shift; else
    "$SDK/bin/sfdk" -c target="$TARGET" build
fi
SHOT=${1:-target/screenshot.png}
# installed with rpm over ssh: `sfdk deploy --sdk` can wait forever for a confirmation on the emulator screen
RPM=$(ls -t RPMS/mast-*.rpm | head -1)
scp -P 2223 $SSH_OPTIONS "$RPM" root@127.0.0.1:/tmp/mast.rpm
ssh -p 2223 $SSH_OPTIONS root@127.0.0.1 'rpm -U --force /tmp/mast.rpm && rm /tmp/mast.rpm'
# the launcher of the emulator starts it with made up cells too
ssh -p 2223 $SSH_OPTIONS root@127.0.0.1 "sed -i 's|^Exec=.*|Exec=env MAST_FAKE=1 mast|' /usr/share/applications/mast.desktop"

# the screenshot service only answers to the privileged group
ssh -p 2223 $SSH_OPTIONS root@127.0.0.1 'id -Gn defaultuser | grep -qw privileged || usermod -a -G privileged defaultuser'
ssh -p 2223 $SSH_OPTIONS $HOST '
    export XDG_RUNTIME_DIR=/run/user/$(id -u) WAYLAND_DISPLAY=../../display/wayland-0
    export DBUS_SESSION_BUS_ADDRESS=unix:path=$XDG_RUNTIME_DIR/dbus/user_bus_socket
    pkill -x mast; rm -f shot.png
    MAST_FAKE=1 setsid mast > mast.log 2>&1 < /dev/null &
    sleep 6
    sg privileged -c "dbus-send --session --print-reply --dest=org.nemomobile.lipstick /org/nemomobile/lipstick/screenshot org.nemomobile.lipstick.saveScreenshot string:$HOME/shot.png" > /dev/null
    sleep 1
    pgrep -x mast > /dev/null || echo "mast is not running anymore"
    echo "--- app output"; cat mast.log'
mkdir -p "$(dirname "$SHOT")"
ssh -p 2223 $SSH_OPTIONS $HOST 'cat shot.png' > "$SHOT"
echo "screenshot saved to $SHOT"
