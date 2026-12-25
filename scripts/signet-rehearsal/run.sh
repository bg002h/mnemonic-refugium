#!/usr/bin/env bash
# DRAFT (M15): the signet rehearsal of spec §7a on hardware signers, one stage
# per TRACE M15 row. Run with `bash run.sh [STAGE...]` (the operator's shell
# is fish). Every mr call passes --network signet.
#
# Node: Core 31.1 with -datadir=/scratch/bitcoin-signet. Its bitcoin.conf
# sets signet=1, so -signet is not needed here (it is harmless if given).
# Purpose: the purpose number PURPOSE_NUMBER = 270028 (mr-codec layout.rs;
# Q35 closed by spec PR 35), coin type 1' on signet; seat j's key sits at
# m/270028'/1'/j' (mr refuses any other).
#
# No seed is typed or stored by this script: keys come from the devices as
# xpub records, and `mr create` prints the `mk encode` command that turns each
# into the seat's mk1 plate (member, address and export take only plates).
#
# Each case (CASE, default `main`) keeps its files in $WORK/$CASE: keys,
# card, plates, import JSON, registration files, PSBTs. Stages read the card
# and plates from there, so they can run in separate invocations.
set -euo pipefail
HERE=$(cd "$(dirname "$0")" && pwd)
# The script runs from its own directory: make caller-relative paths absolute first.
ORIG_PWD=$PWD
abs() { case $1 in /*) echo "$1";; *) echo "$ORIG_PWD/$1";; esac; }
cd "$HERE"

CORE=$(abs "${CORE:-/nix/store/h014588m81wq2q1pw5s81b8hv610ziy3-bitcoind-31.1/bin}")
# PRIV=1: the private signet (challenge OP_TRUE, no peers), where `mine` makes
# blocks on demand; else the public signet. guard() checks which one it is.
PRIV=${PRIV:-0}
if [ "$PRIV" = 1 ]; then DATADIR=$(abs "${DATADIR:-/scratch/bitcoin-privsignet}"); else DATADIR=$(abs "${DATADIR:-/scratch/bitcoin-signet}"); fi
PUBLIC_CHALLENGE=512103ad5e0edad18cb1f0fc0d28a3d4f1f3e445640337489abb10404f2d1e086be430210359ef5021964fe22d6f8e05b2463c9540ce96883fe3b278760f048f5189f2e6c452ae
FUND_WALLET=${FUND_WALLET:-m15-fund}
MR=$(abs "${MR:-/scratch/cargo-target/mr-m15/debug/mr}")
MK=${MK:-mk}                               # mk 0.13.0: mints the seats' mk1 plates
HWI=${HWI:-$HOME/.local/bin/hwi}          # hwi 3.2.0 (uv, Python 3.13): xpubs, Coldcard USB signing
JADE=${JADE:-/scratch/venvs/jade-client/bin/python}   # jade_client 1.0.41 (Blockstream tag)
CC_PY=${CC_PY:-$HOME/.local/share/uv/tools/hwi/bin/python}   # runs cc_named_sign.py (needs hwilib)
JADE_FPS=${JADE_FPS:-}                     # which fingerprints are Jades (they take the jade.py route)
PR=270028; COIN=${COIN:-1}
WORK=$(abs "${WORK:-/scratch/m15-work}")
CASE=${CASE:-main}
D=$WORK/$CASE
WALLET=${WALLET:-m15-$CASE}
PRESET=${PRESET:-owner-heir}
mkdir -p "$D"
[ -z "${KEYS_FROM:-}" ] || KEYS_FROM=$(abs "$KEYS_FROM")

# Seed partition (README): seat labels per preset, and each label's letter.
declare -A SEATS=(
    [owner-heir]="bacon zebra"
    [2of3-heir]="bacon flag gas zebra"
    [3of5-2heirs]="bacon flag gas slice summer they zebra"
)
declare -A LETTER=([bacon]=B [flag]=F [gas]=G [slice]=M [summer]=N [they]=O [zebra]=P)
# Roles per preset (`--role name=role:LETTERS`), checked offline against mr.
declare -A ROLES=(
    [owner-heir]="owner=creator:B heir=heir:P"
    [2of3-heir]="owner=creator:B,F,G heir=heir:P"
    [3of5-2heirs]="owner=creator:B,F,G cosigner4=cosigner:M cosigner5=cosigner:N heir1=heir:O heir2=heir:P"
)
base() { echo "${PRESET%-tr}"; }
labels() { echo "${LABELS:-${SEATS[$(base)]:-}}"; }
seatmap() { local l out=(); for l in $(labels); do out+=("${LETTER[$l]:?unknown seed label $l}"); done; (IFS=,; echo "${out[*]}"); }
role_args() { local r; for r in ${ROLESPEC:-${ROLES[$(base)]:?no roles for $PRESET}}; do printf -- '--role\n%s\n' "$r"; done; }

cli()  { "$CORE/bitcoin-cli" -datadir="$DATADIR" "$@"; }
w()    { cli -rpcwallet="$WALLET" "$@"; }
mr()   { "$MR" "$1" --network signet "${@:2}"; }
say()  { echo "== [$CASE] $*"; }
die()  { echo "run.sh [$CASE]: $*" >&2; exit 1; }
pause(){ read -r -p ">> $* — press enter when done " _; }
log()  { tee -a "$WORK/m15.log"; }
is_jade() { [[ " $JADE_FPS " == *" $1 "* ]]; }
# jade.py: stdout is the result, stderr goes to $D/jade.err (jadepy warns there);
# callers pause first, outside any capture, so the prompt reaches the terminal.
jade() { "$JADE" "$HERE/jade.py" "$@" 2>>"$D/jade.err"; }
# jade.py exit status: 0 ok, 1 the Jade refused, 2 no Jade / not unlocked / pinserver,
# 64 usage. JRC/JOUT hold the last jade_try; jade_result names it for results.tsv.
jade_try() { local expected=$1; shift; JRC=0; JOUT=$(EXPECTED_JADE_FP="$expected" jade "$@") || JRC=$?; }
jade_result() { case $JRC in 0) echo ok;; 1) echo refused;; *) echo error;; esac; }
jade_pause() { pause "connect and unlock the Jade $1 (pinserver needs network)"; }
# Jade names must be under 16 characters: m15-<4 hex of case>-<e>.<s>.
# A Coldcard (EDGE 6.6.1X) matches a PSBT to the FIRST enrolled wallet with the
# same key origins, ignoring <M;N> (wallet.py:321-364), so a later member of a
# card signs over USB only by name. The wallet's name is its import file's name
# up to the first dot (wallet.py:1024), so the name has none: m15-<hash>-e<E>s<S>,
# the hash over CASE and the member's Coldcard file, so any script change (a new
# purpose, keys, locks) gives a new name: signing by name never reaches a stale
# wallet that kept its name. Register writes the file, then names it; the spend
# stages sign by that name (no file yet: no name, so plain hwi).
# CC_WALLET overrides it for a single member (every member would share the name).
# The name is checked here (die exits the substitution, so callers add `|| exit 1`):
# letters, digits, - and _ only (no dot, no slash, no space), 30 characters at most
# (the device's import limit).
cc_name_for() { # e s
    local n f="$D/reg/coldcard-$1-$2.txt"
    if [ -n "${CC_WALLET:-}" ]; then n=$CC_WALLET
    elif [ -s "$f" ]; then n="m15-$( { printf '%s\n' "$CASE"; cat "$f"; } | sha256sum | cut -c1-6)-e$1s$2"
    else echo "no $f: no Coldcard wallet name (plain hwi signing)" >&2; return 0
    fi
    [[ "$n" =~ ^[A-Za-z0-9_-]{1,30}$ ]] || die "Coldcard wallet name '$n' (CC_WALLET) must be 1-30 characters of letters, digits, - and _ (a dot truncates the name at import)"
    echo "$n"
}
# The wallets already on a Coldcard, and a warning if this name is among them:
# the device refuses a duplicate name or policy, so an earlier enrollment must go first.
cc_existing_warn() { # fp name
    local out names
    is_coldcard "$1" || return 0
    local lerr; lerr=$(mktemp)
    out=$("$CC_PY" "$HERE/cc_named_sign.py" --fingerprint "$1" --list 2>"$lerr" || true)
    if ! names=$(jq -r '.wallets | if type == "array" then map(tostring) | join(", ") else error("not a list") end' <<<"$out" 2>/dev/null); then
        say "could not list the wallets on $1 (cc_named_sign.py --list: ${out:-no output}; $(tail -2 "$lerr" | tr '\n' ' ')): delete earlier enrollments of this policy by hand"; rm -f "$lerr"; return 0
    fi
    rm -f "$lerr"
    [ -z "$names" ] || say "wallets already on $1: $names"
    if jq -e --arg n "$2" '.wallets | index($n) != null' <<<"$out" >/dev/null 2>&1; then
        say "$2 is already enrolled on $1: the device refuses a duplicate name; delete it first"
    fi
    return 0
}
is_coldcard() { # fp: `hwi enumerate` lists it as a Coldcard (asked each time: devices come and go)
    local en; en=$("$HWI" enumerate 2>/dev/null || true)
    jq -e --arg fp "$1" 'any(.[]?; .fingerprint == $fp and .type == "coldcard")' <<<"${en:-[]}" >/dev/null 2>&1
}
jname() { local n; n="m15-$(printf %s "$CASE" | sha256sum | cut -c1-4)-$1.$2"; [ "${#n}" -lt 16 ] || die "Jade name $n too long"; echo "$n"; }
# The member's own fingerprints, from mr's `policy key @i: [fp/...` lines.
member_fps() { sed -nE 's/^policy key @[0-9]+: \[([0-9a-f]{8})\/.*/\1/p' "$1" | awk '!seen[$0]++'; }
fps_unique() { tr ' ' '\n' <<<"$FPS" | awk 'NF && !seen[$0]++'; }
need_fps() { [ -n "${FPS:-}" ] || die "set FPS to the device fingerprints (seat order): no device would be checked"; }

guard() { # refuse anything but a synced signet node
    local i; i=$(cli getblockchaininfo)
    [ "$(jq -r .chain <<<"$i")" = signet ] || die "node is not signet"
    if [ "$PRIV" = 1 ]; then
        [ "$(jq -r .signet_challenge <<<"$i")" = 51 ] || die "PRIV=1 but $DATADIR is not the private signet (challenge 51)"
        [ "$(cli getconnectioncount)" = 0 ] || die "the private signet has peers: it must stay isolated"
    else
        [ "$(jq -r .signet_challenge <<<"$i")" = "$PUBLIC_CHALLENGE" ] || die "$DATADIR is not the public signet (set PRIV=1 for the private one)"
    fi
    [ "$(jq -r .initialblockdownload <<<"$i")" = false ] || die "node still in IBD ($(jq -r '"\(.blocks)/\(.headers)"' <<<"$i"))"
}
TIP=()
tip() { TIP=(--height "$(cli getblockcount)" --time "$(cli getblockchaininfo | jq -r .mediantime)"); }

# Results: one row per observation (time, case, what, member, device, result, note).
record() { # what member fp [result [note]]: without a result, the operator types it
    local r=${4:-} note=${5:-}
    if [ -z "$r" ]; then
        while :; do
            read -r -p ">> $1 $2 on $3: result (ok/refused/mismatch/n.a.)? " r || die "no answer for $1 $2 on $3 (input closed)"
            case $r in ok|refused|mismatch|n.a.) break;; *) echo "answer ok, refused, mismatch or n.a." >&2;; esac
        done
        read -r -p ">> note (firmware, message)? " note || note=
    fi
    printf '%s\t%s\t%s\t%s\t%s\t%s\t%s\n' "$(date -u +%FT%TZ)" "$CASE" "$1" "$2" "$3" "$r" "${note//$'\n'/ }" >> "$WORK/results.tsv"
}

# Fingerprint per seed label: recorded the first time, compared after.
fpcheck() { # label fp
    local f="$WORK/fingerprints.tsv" was; touch "$f"
    was=$(awk -v l="$1" '$1==l{print $2}' "$f")
    if [ -z "$was" ]; then printf '%s\t%s\n' "$1" "$2" >> "$f"; record fingerprint "$1" "$2" recorded
    elif [ "$was" != "$2" ]; then die "seed $1 had fingerprint $was, FPS gives $2: wrong seed or wrong FPS order?"; fi
}

# Per-member extra flags: HAND_ARGS (e.g. --lockup-slot, --accept-deadline),
# plus --beyond-horizon for epochs past the heir's default scan (e >= 1).
HAND=()
hand() { HAND=(); [ -n "${HAND_ARGS:-}" ] && read -r -a HAND <<<"$HAND_ARGS"; [ "$1" -ge 1 ] && HAND+=(--beyond-horizon); return 0; }
card() { [ -s "$D/card.mr1" ] || die "no card in $D: run the card stage"; cat "$D/card.mr1"; }
plates() { [ -s "$D/plates.txt" ] || die "no plates in $D: run the card stage"; echo "$D/plates.txt"; }
maddr() { # e s index [--change] -> one address
    local e=$1 s=$2 i=$3 kind=receive; shift 3; [ "${1:-}" = --change ] && kind=change
    hand "$e"; tip
    local out a; out=$(mr address $(card) --keys-file "$(plates)" --epoch "$e" --slot "$s" --index "$i" "$@" "${HAND[@]}" "${TIP[@]}" 2>&1) || die "mr address ($e,$s): $out"
    a=$(sed -n "s/^address ($kind, index $i): //p" <<<"$out")
    [ -n "$a" ] || die "mr address ($e,$s): no $kind address in: $out"; echo "$a"
}

# ---- stage xpubs (TRACE m15_signet_signer_export_pr) --------------------------
# One xpub per seat, seat j at m/270028'/1'/j' (COIN=0 writes its own file for the
# m/Pr'/0'/k' half of the row). FPS: device fingerprints in seat order.
stage_xpubs() {
    local kf="$D/keys-coin$COIN.txt" L F j out x
    if [ -n "${KEYS_FROM:-}" ]; then cp "$KEYS_FROM" "$kf"; say "keys copied from $KEYS_FROM"; return; fi
    read -r -a L <<<"$(labels)"; read -r -a F <<<"${FPS:?set FPS to the device fingerprints, seat order}"
    [ "${#F[@]}" -eq "${#L[@]}" ] || die "FPS has ${#F[@]} fingerprints; $PRESET has ${#L[@]} seats ($(labels))"
    say "devices"; "$HWI" enumerate | jq -c '.[] | {type, model, fingerprint}' | log
    : > "$kf.new"
    for j in "${!L[@]}"; do
        pause "seat @$j = ${L[$j]}: unlock device ${F[$j]} with seed ${L[$j]} active"
        out=$("$HWI" --chain signet --fingerprint "${F[$j]}" getxpub "m/${PR}h/${COIN}h/${j}h" 2>&1)
        x=$(jq -er '.xpub // empty' <<<"$out" 2>/dev/null) || die "getxpub on ${F[$j]} seat @$j: $out"
        fpcheck "${L[$j]}" "${F[$j]}"
        echo "@$j=[${F[$j]}/${PR}h/${COIN}h/${j}h]$x" | tee -a "$kf.new" | log
    done
    mv "$kf.new" "$kf"
}

# ---- stage card: create, then mint the seats' plates ---------------------------
# create needs a slot table (SLOTS, default `--preset classic`), the roles and
# the seat map (from the partition), and --no-other-cards-on-these-paths
# (rehearsal keys are used by no other card). TEMPLATE overrides the preset.
# CREATE_ARGS adds flags (e.g. --lockup-slot, --same-seed).
stage_card() {
    guard; tip
    local kf="$D/keys-coin1.txt" t=() slots=() extra=() roles=()
    [ -s "$kf" ] || die "no $kf: run the xpubs stage (COIN=1)"
    if [ -n "${TEMPLATE:-}" ]; then t=("$TEMPLATE"); else t=(--scheme "$PRESET"); fi
    read -r -a slots <<<"${SLOTS:---preset classic}"
    [ "$(base)" = 3of5-2heirs ] && slots+=(--reorder-slot)
    [ -n "${CREATE_ARGS:-}" ] && read -r -a extra <<<"$CREATE_ARGS"
    mapfile -t roles < <(role_args)
    say "create ${t[*]} ${slots[*]} ${extra[*]} ${roles[*]} --seat-map $(seatmap)"
    mr create "${t[@]}" --keys-file "$kf" "${TIP[@]}" --no-other-cards-on-these-paths "${roles[@]}" \
        --seat-map "$(seatmap)" "${slots[@]}" "${extra[@]}" > "$D/card.txt" 2> "$D/card.err" \
        || { cat "$D/card.err" >&2; die "mr create refused"; }
    # `card:` or, chunked, `card (N chunks):`, then the strings up to a blank line.
    awk '/^card( \([0-9]+ chunks\))?:$/{on=1; next} on && /^[[:space:]]*$/{exit} on' "$D/card.txt" \
        | grep -Eo 'mr1[0-9a-z]+' | paste -sd' ' > "$D/card.mr1" || true
    [ -s "$D/card.mr1" ] || die "no card strings in $D/card.txt"
    # Each `kit mk1 plate for seat @j:` line carries the exact `mk encode` call.
    local l j cmd p n=0
    : > "$D/plates.txt"
    while IFS= read -r l; do
        j=$(sed -E 's/^kit mk1 plate for seat @([0-9]+):.*/\1/' <<<"$l")
        cmd=$(sed -E 's/^[^`]*`mk encode([^`]*)`.*/\1/' <<<"$l")
        p=$(eval "\"\$MK\" encode $cmd" 2>>"$D/mk.err" | grep -Eo '^mk1[0-9a-z]+' | paste -sd' ') || die "mk encode seat @$j failed (see $D/mk.err)"
        [ -n "$p" ] || die "mk encode seat @$j gave no plate"
        echo "@$j=$p" >> "$D/plates.txt"; n=$((n+1))
    done < <(grep -E '^kit mk1 plate for seat @[0-9]+: `mk encode' "$D/card.txt" | sort -u -t: -k1,1)
    [ "$n" -eq "$(wc -w <<<"$(labels)")" ] || die "minted $n plates for $(wc -w <<<"$(labels)") seats"
    say "card $(card | cut -c1-24)…; $n plates"; record card "-" "-" ok "$(card)"
}

# ---- stage addresses: receive and change index 0 of each member (to fund) ------
stage_addresses() {
    local m e s r c
    for m in ${MEMBERS:?set MEMBERS as \"E:S ...\" e.g. \"0:1 1:0\"}; do
        e=${m%:*}; s=${m#*:}
        r=$(maddr "$e" "$s" 0); c=$(maddr "$e" "$s" 0 --change)   # separate assignments: a failure exits
        echo "member ($e,$s): receive $r change $c" | log
    done
}

# ---- stage watch: watch-only wallet, all members in one import (TRACE m15_signet_rehearsal)
stage_watch() {
    guard; tip
    local m e s out res
    if ! cli -named createwallet wallet_name="$WALLET" disable_private_keys=true blank=true load_on_startup=true >/dev/null 2>&1; then
        cli listwallets | jq -e --arg w "$WALLET" 'index($w)' >/dev/null || cli loadwallet "$WALLET" true >/dev/null || die "cannot create or load wallet $WALLET"
    fi
    for m in ${MEMBERS:?}; do
        e=${m%:*}; s=${m#*:}; hand "$e"
        mr member $(card) --keys-file "$(plates)" --epoch "$e" --slot "$s" --for-spend "${HAND[@]}" "${TIP[@]}" \
            > "$D/import-$e-$s.json" 2> "$D/recipe-$e-$s.txt" || { cat "$D/recipe-$e-$s.txt" >&2; die "mr member ($e,$s) --for-spend refused"; }
    done
    jq -s 'add' $(for m in $MEMBERS; do echo "$D/import-${m%:*}-${m#*:}.json"; done) > "$D/import-all.json"
    # timestamp 0 rescans from genesis: no client timeout.
    res=$(cli -rpcclienttimeout=0 -rpcwallet="$WALLET" importdescriptors "$(cat "$D/import-all.json")")
    echo "$res" | jq -c '[.[].success]' | log
    jq -e 'all(.[]; .success == true)' <<<"$res" >/dev/null || die "importdescriptors failed: $res"
}

# ---- stage register (TRACE m15_signet_q5_per_member_registration, q4_signers, liana_key_label)
# HWI 3.2.0 cannot register a policy. Coldcard EDGE: the files in $D/reg go by
# SD card or QR (Settings -> Multisig/Miniscript); the operator records the
# result. Jade: jade.py registers and the result is recorded, refusal included.
stage_register() {
    need_fps; tip; mkdir -p "$D/reg"
    local m e s fp out errs=0 ccn
    [ -z "${CC_WALLET:-}" ] || [ "$(wc -w <<<"$MEMBERS")" -le 1 ] || die "CC_WALLET names one wallet, but MEMBERS lists several: every member would share the name (leave CC_WALLET unset)"
    for m in ${MEMBERS:?}; do
        e=${m%:*}; s=${m#*:}; hand "$e"
        mr member $(card) --keys-file "$(plates)" --epoch "$e" --slot "$s" --as policy "${HAND[@]}" "${TIP[@]}" > "$D/reg/policy-$e-$s.txt" 2> "$D/reg/policy-$e-$s.err" \
            || { cat "$D/reg/policy-$e-$s.err" >&2; die "mr member ($e,$s) --as policy refused"; }
        mr member $(card) --keys-file "$(plates)" --epoch "$e" --slot "$s" --as descriptor "${HAND[@]}" "${TIP[@]}" > "$D/reg/desc-$e-$s.txt" 2> "$D/reg/desc-$e-$s.err" \
            || { cat "$D/reg/desc-$e-$s.err" >&2; die "mr member ($e,$s) --as descriptor refused"; }
        coldcard_file "$e" "$s"
        ccn=$(cc_name_for "$e" "$s") || exit 1
        [ -n "$ccn" ] || die "member ($e,$s): no Coldcard wallet name after writing the file"
        cp "$D/reg/coldcard-$e-$s.txt" "$D/reg/$ccn.txt"
        local mf name seats=0 r; mf=" $(member_fps "$D/reg/policy-$e-$s.txt" | paste -sd' ') "; name=$(jname "$e" "$s")
        for fp in $(fps_unique); do
            if [[ "$mf" != *" $fp "* ]]; then record register "$e,$s" "$fp" n.a. "no seat in this member"; continue; fi
            seats=$((seats+1))
            if is_jade "$fp"; then
                jade_pause "$fp"
                jade_try "$fp" register "$name" "$D/reg/policy-$e-$s.txt"; r=$(jade_result)
                if [ "$r" = ok ]; then record register "$e,$s" "$fp" ok "jade.py $name: $JOUT"
                else record register "$e,$s" "$fp" "$r" "jade.py $name: $(tail -1 "$D/jade.err")"; fi
                echo "$r" > "$D/reg/jade-$fp-$e-$s"; [ "$r" != error ] || errs=$((errs+1))
            else
                cc_existing_warn "$fp" "$ccn"
                pause "register member ($e,$s) on $fp from $D/reg/$ccn.txt (SD only: the file name becomes the wallet name, which signing uses; a QR import names it by checksum; Settings -> Multisig/Miniscript). First delete any earlier enrollment of this policy on the device (it refuses a duplicate name or policy; a re-run of heir_card makes a new policy under the same name). Check every key, <M;N>, and for -tr the internal key against the printed xpub"
                record register "$e,$s" "$fp"
            fi
        done
        [ "$seats" -gt 0 ] || die "member ($e,$s): no fingerprint in FPS ($(fps_unique | paste -sd' ')) holds a seat in it (policy keys:$mf)"
    done
    # An error is not an answer (the Jade never saw the request): stop after the rows are written.
    [ "$errs" -eq 0 ] || die "$errs Jade registration(s) not attempted (error rows in results.tsv): fix the connection and rerun register"
}

# A Coldcard import file: one <M;N> descriptor with the device-form key records
# (mr's `policy key` lines), checksummed by Core. Its text is mr's --as
# descriptor output (rust-miniscript's sugared form, e.g. tv:older(N)) with each
# card-form key swapped for its record: Coldcard 6.6.1X has no bare 0/1
# terminals (miniscript.py:875-900). Since spec PR 39 mr writes both texts with
# no bare 0/1 in the t:/l:/u:/and_n positions, and its added wait is
# andor(pk,older(N),...); the descriptor text passes through with only its keys
# swapped. The conversion stays as a defence: a policy text with a bare 1 would
# be refused by the device, while the sugared t:X imports. Core must give the
# policy text's receive address 0 for it (same script). Without --as descriptor
# text it falls back to the policy text (with a warning); when Core parses
# neither text, the file holds the template and keys for the BIP 388 import
# (also with a warning).
sugared_desc() { # policy-file desc-file -> receive descriptor, device-form keys, <M;N>
    python3 - "$1" "$2" <<'PY'
import re, sys
pol, desc = open(sys.argv[1]).read(), open(sys.argv[2]).read()
tmpl = re.search(r'^policy template: (\S+)', pol, re.M).group(1)
keys = re.findall(r'^policy key @\d+: (\S+)', pol, re.M)
pairs = set(re.findall(r'/<(\d+);(\d+)>/\*', tmpl))
if len(pairs) != 1:
    sys.exit("not exactly one <M;N> pair in the policy template")
m, n = pairs.pop()
rec = re.search(r'^receive: (\S+)', desc, re.M).group(1).split('#')[0]
by_origin, bare = {}, set()
for k in keys:
    o = re.match(r"\[([0-9a-f]{8}/[^\]]+)\]", k)
    if o:
        by_origin[o.group(1).replace("'", "h")] = k
    else:
        bare.add(k)
def swap(mo):
    origin, xpub, chain = mo.group(1), mo.group(2), mo.group(3)
    if chain != m:
        sys.exit(f"receive chain {chain} is not the policy's {m}")
    if origin:
        k = by_origin.get(origin[1:-1].replace("'", "h"))
        if k is None:
            sys.exit(f"no policy key for origin {origin}")
    elif xpub in bare:
        k = xpub
    else:
        sys.exit("an origin-less key that is not one of the policy's")
    return f"{k}/<{m};{n}>/*"
out, subs = re.subn(r"(\[[0-9a-f]{8}/[^\]]+\])?(tpub[1-9A-HJ-NP-Za-km-z]+)/(\d+)/\*", swap, rec)
# fail closed: every key must have become a device-form record (no card-form key left)
if subs == 0 or out.count("/*") != out.count(f"/<{m};{n}>/*"):
    sys.exit("a key in the descriptor text was not swapped for its device-form record (not a tpub?)")
print(out)
PY
}
addr0() { cli deriveaddresses "$1" '[0,0]' | jq -r '.[0] | if type == "array" then .[0] else . end'; }
warn() { echo "run.sh [$CASE]: WARNING: $*" >&2; }
coldcard_file() { # e s
    local pf="$D/reg/policy-$1-$2.txt" df="$D/reg/desc-$1-$2.txt" out="$D/reg/coldcard-$1-$2.txt" t i k d info sd sinfo a1 a2
    rm -f "$out"   # a failed run leaves no earlier file to be picked up
    t=$(sed -n 's/^policy template: //p' "$pf"); [ -n "$t" ] || die "no policy template in $pf"
    d=$t
    while read -r i k; do d=${d//"$i/"/"$k/"}; done < <(sed -nE 's/^policy key (@[0-9]+): (.*)$/\1 \2/p' "$pf" | sort -t@ -k2,2nr)
    [[ "$d" != *@* ]] && info=$(cli getdescriptorinfo "$d" 2>/dev/null) || info=
    # With descriptor text, the conversion must succeed or the run stops: never the
    # policy's 0/1 spelling in its place. If Core rejects the converted text while
    # it parses the policy text, the run stops too, and so it does when Core parses
    # the converted text but not the policy text (nothing to check it against).
    # Only when Core parses neither text does the file fall back to the BIP 388 text.
    [ ! -e "$df" ] || [ -s "$df" ] || die "member ($1,$2): $df is empty (mr member --as descriptor printed nothing)"
    if [ -s "$df" ]; then
        sd=$(sugared_desc "$pf" "$df" 2>"$df.err") || die "member ($1,$2): cannot build the Coldcard file from $df: $(cat "$df.err")"
        sinfo=$(cli getdescriptorinfo "$sd" 2>/dev/null) || sinfo=
        [ -n "$sinfo" ] || [ -z "$info" ] || die "member ($1,$2): Core rejects the Coldcard descriptor built from $df but parses the policy text: refusing to fall back to the BIP 388 text"
        [ -z "$sinfo" ] || [ -n "$info" ] || die "member ($1,$2): Core parses the Coldcard descriptor built from $df but not the policy text: cannot check it is the same script"
    fi
    if [ -n "${sinfo:-}" ]; then
        if [ -n "$info" ]; then
            a1=$(addr0 "$sd#$(jq -r .checksum <<<"$sinfo")"); a2=$(addr0 "$d#$(jq -r .checksum <<<"$info")")
            [ -n "$a1" ] && [ "$a1" = "$a2" ] || die "member ($1,$2): the sugared descriptor's receive 0 ($a1) is not the policy's ($a2)"
        fi
        echo "$sd#$(jq -r .checksum <<<"$sinfo")" > "$out"
        if grep -qE ',[01][),]' "$out"; then warn "member ($1,$2): $out has a bare 0/1 terminal, which Coldcard 6.6.1X refuses"; fi
    elif [ ! -s "$df" ] && [ -n "$info" ]; then
        if grep -qE ',[01][),]' <<<"$d"; then warn "member ($1,$2): no descriptor text: $out holds the policy's 0/1 spelling, which Coldcard 6.6.1X refuses (bare 0/1 terminal)"; fi
        echo "$d#$(jq -r .checksum <<<"$info")" > "$out"
    else
        warn "member ($1,$2): Core parses neither text: $out is the BIP 388 template, not a Core-checked descriptor (may hold bare 0/1 terminals)"
        { echo "# BIP 388 policy (no Core-checkable descriptor for this template)"; echo "template: $t"; sed -n 's/^policy key /key /p' "$pf"; } > "$out"
    fi
}

# ---- stage display: mr vs Core (asserted), then each device -------------------
stage_display() {
    guard; need_fps
    local m e s a c fp j bad=0 seats r
    for m in ${MEMBERS:?}; do
        e=${m%:*}; s=${m#*:}
        a=$(maddr "$e" "$s" 0)
        [ -s "$D/import-$e-$s.json" ] || die "no $D/import-$e-$s.json: run the watch stage"
        c=$(cli deriveaddresses "$(jq -r '.[0].desc' "$D/import-$e-$s.json")" '[0,0]' | jq -r '.[0]')
        [ "$a" = "$c" ] || die "member ($e,$s) index 0: mr $a != Core $c"
        echo "member ($e,$s) index 0: mr = Core = $a" | log
        [ -s "$D/reg/policy-$e-$s.txt" ] || die "no $D/reg/policy-$e-$s.txt: run the register stage"
        local mf; mf=" $(member_fps "$D/reg/policy-$e-$s.txt" | paste -sd' ') "; seats=0
        for fp in $(fps_unique); do
            if [[ "$mf" != *" $fp "* ]]; then record display "$e,$s" "$fp" n.a. "no seat in this member"; continue; fi
            seats=$((seats+1))
            if is_jade "$fp" && [ "$(cat "$D/reg/jade-$fp-$e-$s" 2>/dev/null)" != ok ]; then
                record display "$e,$s" "$fp" n.a. "not registered on this Jade (see the register row)"; continue
            fi
            if is_jade "$fp"; then
                jade_pause "$fp"
                jade_try "$fp" address "$(jname "$e" "$s")" 0 0; r=$(jade_result); j=$(tail -1 <<<"$JOUT")
                if [ "$r" = ok ] && [ "$j" = "$a" ]; then record display "$e,$s" "$fp" ok "jade.py $j"
                elif [ "$r" = ok ]; then record display "$e,$s" "$fp" mismatch "jade.py: $j; expected $a"; bad=$((bad+1))
                else record display "$e,$s" "$fp" "$r" "jade.py: $(tail -1 "$D/jade.err"); expected $a"; bad=$((bad+1)); fi
            else
                pause "on $fp show receive address 0 of member ($e,$s); it must read $a"
                record display "$e,$s" "$fp"
            fi
        done
        [ "$seats" -gt 0 ] || die "member ($e,$s): no fingerprint in FPS ($(fps_unique | paste -sd' ')) holds a seat in it (policy keys:$mf)"
    done
    [ "$bad" -eq 0 ] || die "$bad Jade address mismatch(es) or error(s); see results.tsv"
}

# ---- stage fund (manual faucet) ------------------------------------------------
# mine N: private signet only. maxtries is a budget for the whole call, so
# loop until the height has moved N.
mine() {
    [ "$PRIV" = 1 ] || die "mine: only on the private signet (PRIV=1)"
    local n=$1 h0 a
    h0=$(cli getblockcount) || die "mine: node unreachable"
    a=$(cli -rpcwallet="$FUND_WALLET" getnewaddress mine bech32m) || die "mine: no address from $FUND_WALLET"
    # a dead node must stop mine with an error, never end it as "mined" (explicit
    # die: the check holds even where errexit is suppressed)
    local h
    while :; do
        h=$(cli getblockcount) || die "mine: node unreachable"
        [ "$h" -lt $(( h0 + n )) ] || break
        cli -rpcclienttimeout=0 generatetoaddress $(( h0 + n - h )) "$a" 500000000 >/dev/null || die "mine: generatetoaddress failed"
    done
    say "mined $n block(s): tip $h"
}
stage_mine() { mine "${MINE_BLOCKS:-1}"; }
stage_fund() {
    if [ "$PRIV" = 1 ]; then
        local m e s a t
        for m in ${MEMBERS:?}; do
            e=${m%:*}; s=${m#*:}; a=$(maddr "$e" "$s" 0)
            t=$(cli -rpcwallet="$FUND_WALLET" sendtoaddress "$a" "${FUND_AMOUNT:-0.001}") || die "fund ($e,$s): sendtoaddress to $a failed (is $FUND_WALLET funded and loaded?)"
            echo "fund ($e,$s) $a: $t" | log
        done
        mine 1
    else
        pause "send signet coins (faucet) to the receive addresses from the addresses stage; wait 1 conf"
    fi
    w getbalances | log
}

# Signing: Jade by jade.py; others by hwi signtx when it reports signed, else a
# PSBT file round trip. A refusal is recorded, not fatal. Then combine,
# finalize and broadcast; BCAST_RC/BCAST_OUT hold the broadcast result.
BCAST_RC=0; BCAST_OUT=
sign_send() { # name psbt
    [ -n "${SIGNERS:-}" ] || need_fps
    local n=$1 p=$2 parts=() fp q out f why r failed=() route errf
    mkdir -p "$D/psbt"; echo "$p" > "$D/psbt/$n.psbt"
    for fp in ${SIGNERS:-$(fps_unique)}; do
        q=
        if is_jade "$fp"; then
            jade_pause "$fp"
            jade_try "$fp" sign "$D/psbt/$n.psbt" "$D/psbt/$n-$fp.psbt"; r=$(jade_result)
            if [ "$r" = ok ]; then q=$(cat "$D/psbt/$n-$fp.psbt"); record "sign:$n" - "$fp" ok jade.py
            else record "sign:$n" - "$fp" "$r" "jade.py: $(tail -1 "$D/jade.err")"; fi
        else
            pause "$n: sign on $fp (USB via hwi, or SD/QR with $D/psbt/$n.psbt)"
            # HWI prints progress ("Waiting for OK on the Coldcard...") on stderr: keep it out of the JSON.
            route=hwi; errf="$D/psbt/$n-$fp.hwi.err"
            if [ -n "${CC_NAME:-}" ] && is_coldcard "$fp"; then
                route="cc-named:$CC_NAME"; errf="$D/psbt/$n-$fp.cc.err"
                out=$("$CC_PY" "$HERE/cc_named_sign.py" --fingerprint "$fp" --name "$CC_NAME" "$p" 2>"$errf" || true)
                if jq -e '(.error // "") | test("Miniscript wallet not found")' <<<"$out" >/dev/null 2>&1; then
                    route="hwi (named wallet $CC_NAME not found on the device)"; errf="$D/psbt/$n-$fp.hwi.err"
                    out=$("$HWI" --chain signet --fingerprint "$fp" signtx "$p" 2>"$errf" || true)
                elif ! jq -e 'type == "object"' <<<"$out" >/dev/null 2>&1; then   # CC_PY missing or broken: no JSON
                    route="hwi (cc_named_sign.py gave no JSON, see $n-$fp.cc.err)"; errf="$D/psbt/$n-$fp.hwi.err"
                    out=$("$HWI" --chain signet --fingerprint "$fp" signtx "$p" 2>"$errf" || true)
                fi
            else
                [ -z "${CC_NAME:-}" ] || route="hwi ($fp not enumerated as a Coldcard)"
                out=$("$HWI" --chain signet --fingerprint "$fp" signtx "$p" 2>"$errf" || true)
            fi
            if jq -e '.signed == true' <<<"$out" >/dev/null 2>&1; then q=$(jq -r .psbt <<<"$out"); record "sign:$n" - "$fp" ok "$route"
            else
                # why: hwi's JSON error, else the tail of its stderr (a crash prints no JSON).
                why=$(jq -r '.error // empty' <<<"$out" 2>/dev/null || true)
                [ -n "$why" ] || why=$(tail -3 "$errf" 2>/dev/null | tr '\n' ' ')
                [ -n "$why" ] || why="signed: false"
                read -r -p ">> $route did not sign ($why); path of the signed PSBT from $fp (empty: refused): " f
                if [ -n "$f" ]; then
                    f=$(abs "$f"); [ -r "$f" ] || die "cannot read $f"
                    if [ "$(head -c 4 "$f")" = psbt ]; then q=$(base64 -w0 < "$f"); else q=$(tr -d ' \n\r' < "$f"); fi
                    record "sign:$n" - "$fp"
                else record "sign:$n" - "$fp" refused "$route: $why"; fi
            fi
        fi
        if [ -n "$q" ]; then parts+=("\"$q\""); else failed+=("$fp"); fi
    done
    if [ "${#parts[@]}" -eq 0 ]; then
        [ -z "${EXPECT_INCOMPLETE:-}" ] || record "control:$n" - - FAIL "no signer signed; incomplete proves nothing"
        die "$n: no signer signed"
    fi
    local c hex; c=$(cli combinepsbt "[$(IFS=,; echo "${parts[*]}")]")
    hex=$(cli finalizepsbt "$c" | jq -r 'if .complete then .hex else empty end')
    # EXPECT_INCOMPLETE (spend_control): the same spend without the nSequence that
    # the older(N) path needs must NOT finalize; it is a control, never broadcast.
    if [ -n "${EXPECT_INCOMPLETE:-}" ]; then
        # The control proves older() only if every signer signed and the
        # finalizer still refused: a failed signer, or an input with no
        # signature, also leaves the PSBT incomplete, for the wrong reason.
        if [ "${#failed[@]}" -gt 0 ]; then
            record "control:$n" - - FAIL "signer(s) did not sign: ${failed[*]}; incomplete proves nothing"
            die "$n control: signer(s) ${failed[*]} did not sign"
        fi
        # Every key of each fingerprint must have signed every input that lists it
        # (wsh: partial_signatures; tr: a script-path signature by each of its x-only
        # leaf keys, or a key-path one): a signature from another key leaves the PSBT
        # incomplete for the wrong reason. Keys come from the wallet's own PSBT ($p),
        # signatures from the combined signer outputs ($c). A tr internal key has no
        # leaf hash and is nobody's signer. CONTROL_FPS narrows the fingerprints that
        # must have signed (e.g. only the holder of the older() branch key).
        local dec decp nosig=() note=
        decp=$(cli decodepsbt "$p") || { record "control:$n" - - FAIL "decodepsbt of the wallet PSBT failed; nothing proven"; die "$n control: decodepsbt failed"; }
        dec=$(cli decodepsbt "$c") || { record "control:$n" - - FAIL "decodepsbt of the signed PSBT failed; nothing proven"; die "$n control: decodepsbt failed"; }
        # The fingerprints with a signing key in the wallet PSBT. Every fingerprint
        # checked must be one of them, and there must be at least one: a name with
        # no key here (a typo, wrong case, another card's) or an empty set would
        # pass the per-key check below vacuously.
        local allfps fps fp
        allfps=$(jq -r '[.inputs[] | (.bip32_derivs[]?, (.taproot_bip32_derivs[]? | select((.leaf_hashes // []) | length > 0))) | .master_fingerprint] | unique[]' <<<"$decp") \
            || { record "control:$n" - - FAIL "the wallet PSBT's key fingerprints could not be read; nothing proven"; die "$n control: unreadable wallet PSBT"; }
        if [ -n "${CONTROL_FPS:-}" ]; then
            fps=$(tr 'A-F,' 'a-f ' <<<"$CONTROL_FPS"); note=" (CONTROL_FPS=$CONTROL_FPS: only these keys were required to sign)"
            for fp in $fps; do
                if ! [[ "$fp" =~ ^[0-9a-f]{8}$ ]] || ! grep -qx "$fp" <<<"$allfps"; then
                    record "control:$n" - - FAIL "CONTROL_FPS fingerprint $fp is malformed or has no signing key in this PSBT (keys: $(echo $allfps)); nothing proven"
                    die "$n control: CONTROL_FPS names $fp, which has no key in this PSBT"
                fi
            done
        else fps=$allfps; fi
        # Both sources: a fingerprint must be 8 lowercase hex digits ("null" from a
        # derivation without master_fingerprint would pass the per-key check vacuously).
        for fp in $fps; do
            if ! [[ "$fp" =~ ^[0-9a-f]{8}$ ]]; then
                record "control:$n" - - FAIL "fingerprint '$fp' in the wallet PSBT is not 8 hex digits; nothing proven"
                die "$n control: malformed fingerprint '$fp'"
            fi
        done
        if [ -z "${fps//[[:space:]]/}" ]; then
            record "control:$n" - - FAIL "no key fingerprint to check in the wallet PSBT; nothing proven"
            die "$n control: no key fingerprint to check"
        fi
        for fp in $fps; do
            # shellcheck disable=SC2016
            [ "$(jq -n --arg fp "$fp" --argjson p "$decp" --argjson c "$dec" '
                [range(0; ($p.inputs | length)) as $i | $p.inputs[$i] as $pi | ($c.inputs[$i] // {}) as $ci
                 | ([$pi.bip32_derivs[]? | select(.master_fingerprint == $fp) | .pubkey]) as $w
                 | ([$pi.taproot_bip32_derivs[]? | select(.master_fingerprint == $fp and ((.leaf_hashes // []) | length) > 0) | .pubkey]) as $t
                 | select((($w | length) > 0 and ([$w[] as $k | ($ci.partial_signatures // {}) | has($k)] | all | not))
                       or (($t | length) > 0 and $ci.taproot_key_path_sig == null
                           and ([$t[] as $k | ($ci.taproot_script_path_sigs // []) | map(.pubkey) | index($k) != null] | all | not)))]
                | length')" = 0 ] || nosig+=("$fp")
        done
        if [ "${#nosig[@]}" -gt 0 ]; then
            record "control:$n" - - FAIL "key(s) of ${nosig[*]} did not sign; incomplete proves nothing"
            die "$n control: no signature from the key(s) of ${nosig[*]}"
        fi
        local unsigned
        unsigned=$(jq <<<"$dec" '[.inputs[] | select(((.partial_signatures // {}) | length) + ((.taproot_script_path_sigs // []) | length) + (if .taproot_key_path_sig then 1 else 0 end) == 0)] | length')
        if [ "$unsigned" != 0 ]; then
            record "control:$n" - - FAIL "$unsigned input(s) carry no signature; incomplete proves nothing"
            die "$n control: $unsigned input(s) unsigned"
        fi
        if [ -z "$hex" ]; then
            record "control:$n" - - ok "finalizer: incomplete without the required nSequence$note"
            BCAST_RC=98; BCAST_OUT="control: incomplete as expected, not broadcast"; return 0
        fi
        record "control:$n" - - FAIL "finalized without the required nSequence: the script does not enforce older()"
        die "$n control: PSBT finalized without the nSequence it should need"
    fi
    [ -n "$hex" ] || die "$n: PSBT incomplete after signing"
    echo "$hex" > "$D/psbt/$n.hex"
    # NOT_AFTER_HEIGHT (heir_early): signing took time; at tip >= L the spend would be
    # accepted, so do not send it (BCAST_RC 99).
    if [ -n "${NOT_AFTER_HEIGHT:-}" ] && [ "$(cli getblockcount)" -ge "$NOT_AFTER_HEIGHT" ]; then
        BCAST_RC=99; BCAST_OUT="tip reached $NOT_AFTER_HEIGHT while signing: not broadcast"
    else
        BCAST_RC=0; BCAST_OUT=$(cli sendrawtransaction "$hex" 2>&1) || BCAST_RC=$?
    fi
    echo "$n broadcast (rc $BCAST_RC): $BCAST_OUT" | log
}
utxos() { # address... -> [{txid,vout}] of confirmed UTXOs
    local a=("$@"); w listunspent 1 9999999 "$(printf '%s\n' "${a[@]}" | jq -R . | jq -sc .)" | jq -c '[.[] | {txid,vout}]'
}

# ---- stage spend: owner spend at a member != (0,0), change to its change chain --
stage_spend() {
    guard
    local m=${SPEND_MEMBER:?set SPEND_MEMBER=E:S (not 0:0)} e s from ch u p cn
    e=${m%:*}; s=${m#*:}; [ "$m" != 0:0 ] || die "SPEND_MEMBER must not be 0:0 (TRACE m15_signet_rehearsal)"
    from=$(maddr "$e" "$s" 0); ch=$(maddr "$e" "$s" 0 --change)
    u=$(utxos "$from"); [ "$(jq length <<<"$u")" -gt 0 ] || die "no confirmed UTXO at $from"
    # SEQUENCE: the input's nSequence, for a path with older(N) (Q13 addwait: 3);
    # the UTXO needs N confirmations before it is valid.
    if [ -n "${SEQUENCE:-}" ]; then u=$(jq -c --argjson q "$SEQUENCE" '[.[0] | .sequence = $q]' <<<"$u"); else u=$(jq -c '[.[0]]' <<<"$u"); fi
    p=$(w walletcreatefundedpsbt "$u" "[{\"${DEST:?set DEST}\":${AMOUNT:-0.0001}}]" 0 "{\"changeAddress\":\"$ch\",\"add_inputs\":false}" | jq -r .psbt)
    cn=$(cc_name_for "$e" "$s") || exit 1
    CC_NAME=$cn sign_send spend "$p"
    [ -z "${EXPECT_INCOMPLETE:-}" ] || return 0   # spend_control: sign_send recorded the control row
    if [ "$BCAST_RC" -eq 0 ]; then record spend "$e,$s" - ok "sequence ${SEQUENCE:-default}: $BCAST_OUT"
    else record spend "$e,$s" - FAIL "sequence ${SEQUENCE:-default}, rc $BCAST_RC: $BCAST_OUT"; die "spend not accepted: $BCAST_OUT"; fi
}
# The negative control for an older(N) member (Q13 addwait): the same spend, built
# without SEQUENCE, must not finalize. Run it with the same SPEND_MEMBER, DEST and
# a funded UTXO, before or after the real spend (it broadcasts nothing).
stage_spend_control() { ( SEQUENCE=; EXPECT_INCOMPLETE=1; stage_spend ); }

# ---- stage migrate: sendall of a member's UTXOs to a member of the next epoch ---
stage_migrate() {
    guard
    local f=${MIGRATE_FROM:?set MIGRATE_FROM=E:S} t=${MIGRATE_TO:?set MIGRATE_TO=E:S} u p to fr fc cn
    [ "${t%:*}" -eq $(( ${f%:*} + 1 )) ] || die "MIGRATE_TO must be in epoch $(( ${f%:*} + 1 ))"
    fr=$(maddr "${f%:*}" "${f#*:}" 0); fc=$(maddr "${f%:*}" "${f#*:}" 0 --change)
    u=$(utxos "$fr" "$fc")
    [ "$(jq length <<<"$u")" -gt 0 ] || die "no confirmed UTXO on member ($f)"
    to=$(maddr "${t%:*}" "${t#*:}" 0)
    p=$(w -named sendall recipients="[\"$to\"]" options="{\"inputs\":$u,\"psbt\":true}" | jq -r .psbt)
    cn=$(cc_name_for "${f%:*}" "${f#*:}") || exit 1
    CC_NAME=$cn sign_send migrate "$p"; [ "$BCAST_RC" -eq 0 ] || die "migration not accepted"
}

# ---- heir path with nLockTime (its own case: the presets' after(1260000) is out
#      of reach on signet, so the heir card's deadline is tip + HEIR_BLOCKS) -----
in_case() { # case stage... : run stages in another case's directory
    local c=$1; shift
    ( CASE=$c; D=$WORK/$c; WALLET=${WALLET_HEIR:-m15-$c}; mkdir -p "$D"; for st in "$@"; do say "stage $st"; "stage_$st"; done )
}
stage_heir_card() {
    guard
    local h L; h=$(cli getblockcount); L=$(( h + ${HEIR_BLOCKS:-20} ))
    mkdir -p "$WORK/heir"; echo "$L" > "$WORK/heir/L"
    say "heir card: owner-heir with after($L), tip $h"
    # delta_blocks 16384 is mr's minimum epoch; the deadline is inside --min-lead.
    ( unset CREATE_ARGS LABELS ROLESPEC
      PRESET=owner-heir TEMPLATE="wsh(or_d(pk(@0),and_v(v:pkh(@1),after($L))))" SLOTS="--preset none --delta-blocks 16384 --small-delta" \
        HAND_ARGS=--accept-deadline MEMBERS=0:0 KEYS_FROM=${KEYS_FROM:-$WORK/main/keys-coin1.txt} \
        in_case heir xpubs card addresses watch register display )
}
stage_heir_early() { # before L: Core must refuse -26 non-final
    guard
    local L h u p cn; L=$(cat "$WORK/heir/L"); h=$(cli getblockcount)
    [ "$h" -lt "$L" ] || die "tip $h is already >= L $L: the early half cannot be shown; run heir_card again"
    ( CASE=heir; D=$WORK/heir; WALLET=${WALLET_HEIR:-m15-heir}; HAND_ARGS=--accept-deadline
      local a ch; a=$(maddr 0 0 0); ch=$(maddr 0 0 0 --change)
      u=$(utxos "$a"); [ "$(jq length <<<"$u")" -gt 0 ] || die "fund the heir card first"
      p=$(w walletcreatefundedpsbt "$(jq -c '[.[0]]' <<<"$u")" "[{\"${DEST:?set DEST}\":${AMOUNT:-0.0001}}]" "$L" "{\"changeAddress\":\"$ch\",\"add_inputs\":false}" | jq -r .psbt)
      cn=$(cc_name_for 0 0) || exit 1
      NOT_AFTER_HEIGHT=$L CC_NAME=$cn SIGNERS=${HEIR_FP:?set HEIR_FP to the heir device fingerprint} sign_send heir "$p"
      if [ "$BCAST_RC" -eq 99 ]; then record heir-early 0,0 "$HEIR_FP" n.a. "$BCAST_OUT"; die "tip reached L=$L before the early broadcast: run heir_card again"; fi
      if [ "$BCAST_RC" -ne 0 ] && grep -q non-final <<<"$BCAST_OUT"; then record heir-early 0,0 "$HEIR_FP" ok "refused non-final before L=$L"
      else record heir-early 0,0 "$HEIR_FP" FAIL "rc $BCAST_RC: $BCAST_OUT"; die "heir spend before L was not refused non-final"; fi )
}
stage_heir_final() { # at tip >= L: the same transaction must be accepted
    guard
    local L h out; L=$(cat "$WORK/heir/L"); h=$(cli getblockcount)
    # before any mining: without the signed tx the lock would pass for nothing
    [ -s "$WORK/heir/psbt/heir.hex" ] || die "no $WORK/heir/psbt/heir.hex: run heir_early first (nothing was mined)"
    # the row's note names L, so a row from an earlier heir card does not count
    grep -q "heir-early.*	ok	refused non-final before L=$L\$" "$WORK/results.tsv" 2>/dev/null || die "no heir-early ok row for L=$L in $WORK/results.tsv: run heir_early first (nothing was mined)"
    if [ "$h" -lt "$L" ] && [ "$PRIV" = 1 ]; then mine $(( L - h )); h=$(cli getblockcount); fi
    [ "$h" -ge "$L" ] || die "tip $h < L $L: wait $(( L - h )) block(s)"
    if out=$(cli sendrawtransaction "$(cat "$WORK/heir/psbt/heir.hex")" 2>&1); then record heir-final 0,0 "${HEIR_FP:--}" ok "$out"
    else record heir-final 0,0 "${HEIR_FP:--}" FAIL "$out"; die "heir spend at L not accepted: $out"; fi
}

# ---- stage q13 (TRACE m15_signet_q13_pruned_addwait_multiseat) ------------------
# One case per run; the tested member is slot 1 (slot 0 is implicit in a rows
# file, so the file holds only slot 1's row):
#   pruned   owner-heir, slot 1 `keep off` (heir branch removed)
#   addwait  owner-heir, slot 1 `add-wait:3 keep` (a lock-up slot: --lockup-slot
#            at create and on every member call; spending needs nSequence 3)
#   twoseat  2of3-heir with bacon in seats @0 and @1 (accounts 0 and 1 of one
#            seed, --same-seed), --preset classic; FPS needs 4 entries
# FPS per case: FPS_pruned, FPS_addwait, FPS_twoseat (else FPS).
stage_q13() {
    local c v
    for c in ${Q13_CASES:-pruned addwait twoseat}; do
        v="FPS_$c"; mkdir -p "$WORK/q13-$c"
        # A fresh environment per case: the operator's main-case flags must not leak in.
        ( unset TEMPLATE HAND_ARGS CREATE_ARGS LABELS ROLESPEC SLOTS KEYS_FROM
        case $c in
            pruned)  echo "keep off" > "$WORK/q13-$c/slots.txt"
                     PRESET=owner-heir SLOTS="--slots $WORK/q13-$c/slots.txt" FPS=${!v:-${FPS:-}} MEMBERS=0:1 \
                         in_case "q13-$c" xpubs card addresses watch register display ;;
            addwait) echo "add-wait:3 keep" > "$WORK/q13-$c/slots.txt"
                     PRESET=owner-heir SLOTS="--slots $WORK/q13-$c/slots.txt" CREATE_ARGS=--lockup-slot HAND_ARGS=--lockup-slot \
                         FPS=${!v:-${FPS:-}} MEMBERS=0:1 in_case "q13-$c" xpubs card addresses watch register display ;;
            twoseat) PRESET=2of3-heir LABELS="bacon bacon gas zebra" ROLESPEC="owner=creator:B,G heir=heir:P" \
                         CREATE_ARGS=--same-seed FPS=${!v:-${FPS:-}} MEMBERS=0:1 \
                         in_case "q13-$c" xpubs card addresses watch register display ;;
            *) die "q13: unknown case $c" ;;
        esac )
    done
}

# Default: everything up to funding. The later stages need funded members and
# their own variables (README), so they run by name.
DEFAULT=(xpubs card addresses watch register display fund)
ALL=" xpubs card addresses watch register display fund mine spend spend_control migrate heir_card heir_early heir_final q13 "
# selftest.sh sources this file for its functions only.
if [ "${RUN_SH_SOURCED:-}" = 1 ]; then return 0; fi
STAGES=("$@"); [ $# -gt 0 ] || STAGES=("${DEFAULT[@]}")
for st in "${STAGES[@]}"; do
    [[ "$ALL" == *" $st "* ]] || die "unknown stage $st (stages:$ALL)"
    guard
    # a leaked EXPECT_INCOMPLETE must not turn another stage into a never-broadcast control
    [ "$st" = spend_control ] || unset EXPECT_INCOMPLETE
    say "stage $st"; "stage_$st"
done
