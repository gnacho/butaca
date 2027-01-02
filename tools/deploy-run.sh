#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-or-later
# Install the package a GIVEN run produced, by run id.
#
# `tools/deploy-ci.sh` finds the run itself, but only among `ci.yml` ones, and that workflow
# packages the DEVELOPER flavour (`com.butaca.debug`). A joint branch for the television is built
# by `stable-artifact.yml` instead, so the run has to be named rather than searched for.
#
# It also refuses to install while the app is running: an install under a live app leaves the
# television running the old binary and reports success.
#
# The stable artifact weighs 125 MB because it carries the sources, and the download has been
# measured at 0.2 MB/s, so this takes about ten minutes and wants TMPDIR on a disk: /tmp is tmpfs
# here, and 125 MB of it is 125 MB of RAM.
#
# Usage: deploy-run.sh <tv> <app-id> <run-id>
set -euo pipefail

TV=${1:?usage: deploy-run.sh <tv> <app-id> <run-id>}
APPID=${2:?usage: deploy-run.sh <tv> <app-id> <run-id>}
RUN=${3:?usage: deploy-run.sh <tv> <app-id> <run-id>}
REPO=${REPO:-gnacho/butaca}

WORK=$(mktemp -d "${TMPDIR:-/tmp}/butaca-deploy-run-XXXXXX")
trap 'rm -rf "$WORK"' EXIT

echo "deploy-run: $REPO run $RUN -> $APPID on $TV"

# `grep -c` prints 0 AND exits 1 when it matches nothing, so a `|| echo 0` fallback answers with
# two lines and the test below dies on "integer expected". The count is taken on the remote side,
# where `|| true` keeps the zero, and only the first line is read.
PROCS=$(ssh -o BatchMode=yes "root@$TV" "ps | grep -c '[b]utaca' || true" 2>/dev/null | head -1 | tr -cd '0-9')
if [ "${PROCS:-0}" -gt 0 ]; then
  echo "deploy-run: Butaca is running ($PROCS), close it first" >&2
  exit 1
fi

gh run download "$RUN" --repo "$REPO" --dir "$WORK" >/dev/null
IPK=$(find "$WORK" -name '*.ipk' -type f | head -1)
[ -n "$IPK" ] || { echo "deploy-run: the run produced no .ipk" >&2; exit 1; }
echo "deploy-run: $(basename "$IPK") ($(wc -c <"$IPK") bytes)"

mkdir -p "$WORK/x" && ( cd "$WORK/x" && ar x "$IPK" && tar xzf data.tar.gz \
  "usr/palm/applications/$APPID/butaca" 2>/dev/null || tar xzf data.tar.gz \
  "./usr/palm/applications/$APPID/butaca" )
BIN="$WORK/x/usr/palm/applications/$APPID/butaca"
[ -f "$BIN" ] || { echo "deploy-run: the package has no $APPID/butaca" >&2; exit 1; }
WANT=$(grep -a -o 'sha=[0-9a-f]*' "$BIN" | head -1 | cut -d= -f2)
echo "deploy-run: package binary sha=$WANT"

cat > "$WORK/install.sh" <<EOF
#!/bin/sh
exec script -qc "luna-send -i -a com.webos.appInstallService luna://com.webos.appInstallService/dev/install '{\\"id\\":\\"$APPID\\",\\"ipkUrl\\":\\"/tmp/$(basename "$IPK")\\",\\"subscribe\\":true}'" /dev/null
EOF
chmod +x "$WORK/install.sh"
scp -q -o BatchMode=yes "$IPK" "$WORK/install.sh" "root@$TV:/tmp/"

timeout 180 ssh -o BatchMode=yes "root@$TV" \
  "chmod +x /tmp/install.sh && /tmp/install.sh >/tmp/install.out 2>&1" 2>/dev/null || true
REPORT=$(ssh -o BatchMode=yes "root@$TV" "grep -c appInstallService /tmp/install.out 2>/dev/null || echo 0")
if [ "${REPORT:-0}" -lt 1 ]; then
  echo "deploy-run: the installer reported nothing, it did not run" >&2
  exit 1
fi
ssh -o BatchMode=yes "root@$TV" \
  "pkill -f '^luna-send ' || true; rm -f '/tmp/$(basename "$IPK")' /tmp/install.sh /tmp/install.out"

GOT=$(ssh -o BatchMode=yes "root@$TV" \
  "grep -a -o 'sha=[0-9a-f]*' /media/developer/apps/usr/palm/applications/$APPID/butaca | head -1 | cut -d= -f2")
if [ "$GOT" != "$WANT" ]; then
  echo "deploy-run: deployed sha=$GOT, package said sha=$WANT, the install did not land" >&2
  exit 1
fi
echo "deploy-run: verified, the television runs sha=$GOT"
