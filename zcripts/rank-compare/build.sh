#!/usr/bin/env bash
# Builds one side's zerver under this machine's build lock and copies the binary out of the shared
# target dir, named by commit, so a second run of the same commit builds nothing.
#
#   build.sh <exported tree> <sha> <where the binary goes>
LOCK_SELF="${LOCK_SELF:-$HOME/Developer/qa-composer/lock_self.sh}"
if [ -f "$LOCK_SELF" ]; then
  . "$LOCK_SELF"
elif [ -z "${RANK_LOCKED:-}" ]; then
  export RANK_LOCKED=1
  lock="${ZWIPE_BUILD_LOCK:-/tmp/zwipe-build.lock}"
  if command -v flock >/dev/null; then exec flock "$lock" bash "$0" "$@"; else exec /usr/bin/lockf -k "$lock" bash "$0" "$@"; fi
fi
set -euo pipefail
tree="$1" sha="$2" out="$3"
target="${CARGO_TARGET_DIR:-$HOME/.cache/zwipe-target}"
# git archive stamps files with the commit's time, which cargo can read as older than another
# commit's build in the same target dir.
find "$tree" -type f -exec touch {} +
(cd "$tree" && SQLX_OFFLINE=true CARGO_TARGET_DIR="$target" cargo build -q --bin zerver)
cp "$target/debug/zerver" "$out.part"
mv "$out.part" "$out"
echo "built zerver $sha"
