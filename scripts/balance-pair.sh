#!/bin/bash
# Both computer players on a few valleys, side by side: the plain player
# (builds what the demand bars ask) and the eager one (BALANCE_EAGER=1:
# builds for its own sake, as players do). All the games run at once.
#
#   scripts/balance-pair.sh [MAP...]      (default: 1 47 29 19)
#
# Full tables go to target/balance-pair/{plain,eager}-MAP.txt; the summary
# prints people, money, the week's net and homes demand in sample years,
# and for the eager player how its building steps went that year: built
# (streets or land), short of money, or nothing left to build.
set -euo pipefail
cd "$(dirname "$0")/.."
maps=("$@")
[ ${#maps[@]} -eq 0 ] && maps=(1 47 29 19)
out=target/balance-pair
mkdir -p "$out"
cargo test --release -p era-world --test balance --no-run 2>&1 | tail -1
bin=$(cargo test --release -p era-world --test balance --no-run --message-format=json 2>/dev/null | grep -o '"executable":"[^"]*balance-[^"]*"' | tail -1 | cut -d'"' -f4)
for m in "${maps[@]}"; do
    [ -n "${EAGER_ONLY:-}" ] || BALANCE_SEED=$m "$bin" --ignored --nocapture > "$out/plain-$m.txt" 2>&1 &
    BALANCE_SEED=$m BALANCE_EAGER=1 "$bin" --ignored --nocapture > "$out/eager-$m.txt" 2>&1 &
done
wait
years='^(1886|1890|1900|1910|1915|1920|1930|1940|1946|1950|1960|1970|1980|1990|2000|2010|2020)$'
for m in "${maps[@]}"; do
    echo
    echo "map $m                plain                     |                 eager"
    echo "year    pop    money  net/tk  homes |   pop     money  net/tk  homes  built/short/none"
    join <(awk -v y="$years" '$1 ~ y {split($10, d, "/"); printf "%s %s %s %s %s\n", $1, $2, $7, $8, d[1]}' "$out/plain-$m.txt") \
         <(awk -v y="$years" '$1 ~ y {split($10, d, "/"); match($0, /steps:[0-9\/]+/); printf "%s %s %s %s %s %s\n", $1, $2, $7, $8, d[1], substr($0, RSTART + 6, RLENGTH - 6)}' "$out/eager-$m.txt") |
        awk '{printf "%s %6s %8s %7s %6s | %5s %9s %7s %6s  %s\n", $1, $2, $3, $4, $5, $6, $7, $8, $9, $10}'
    grep -h "^ended" "$out/plain-$m.txt" "$out/eager-$m.txt" | sed 's/^/  /'
done
