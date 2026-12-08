#!/usr/bin/env zsh
# The 5-seed balance check: every scripted strategy on seeds 1-5, played to
# 2020, in parallel. Prints how each run ended, its peak and whether it
# survived. Usage: scripts/seed-check.sh [strategy ...]
# (a strategy is the words passed to `examples/report`, e.g. "steward").
set -e
cd "${0:A:h}/.."
cargo build --release --example report 2>&1 | grep -E "^error" && exit 1
BIN=target/release/examples/report
D=$(mktemp -d)
strats=("$@")
[ ${#strats} -eq 0 ] && strats=("passive" "services selective retrofit" "services selective retrofit prudent grow" "steward lazy" "steward coast" "steward")
for strat in "${strats[@]}"; do
  for s in 1 2 3 4 5; do
    a=${strat/passive/}
    ( $BIN $s ${=a} long > "$D/${strat// /_}-$s.txt" 2>&1 ) &
  done
done
wait
for strat in "${strats[@]}"; do
  echo "== $strat"
  for s in 1 2 3 4 5; do
    f="$D/${strat// /_}-$s.txt"
    last=$(grep -E "^(19|20)[0-9][0-9] " $f | tail -1 | awk '{printf "%s pop %s unemp %s%% money %s net %s tax %s", $1,$2,$6,$7,$8,$NF}')
    peak=$(grep -E "^(19|20)[0-9][0-9] " $f | awk 'BEGIN{m=0}{if($2>m){m=$2;y=$1}}END{printf "peak %d in %d", m, y}')
    c=$(grep -E "^COLLAPSED" $f | cut -c12-70)
    echo "  $s: $last | $peak | ${c:-survived}"
  done
done
rm -rf "$D"
