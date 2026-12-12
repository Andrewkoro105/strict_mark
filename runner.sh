#!/bin/sh

cargo run --release -- -p -- example_sm/a_bit_of_nonsense_ru.sm || exit 1
clear

log=$(mktemp)
trap 'rm -f "$log"' EXIT

while true; do
  cargo run --release -- -p -- example_sm/a_bit_of_nonsense_ru.sm >"$log" 2>&1
  clear
  cat "$log"
done
