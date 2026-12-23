#!/usr/bin/env bash
# Regtest spend test for Refugium members beyond <0;1> (spec §9 Q4/Q5, Core side only).
set -euo pipefail
SP=${SP:?set SP to a fresh regtest datadir with bitcoin.conf}
B=${B:-/scratch/code/bitcoin/build/bin}
cli() { $B/bitcoin-cli -datadir=$SP "$@"; }
w() { local n=$1; shift; cli -rpcwallet=$n "$@"; }
say() { echo "== $*"; }

cli createwallet miner >/dev/null
MINE=$(w miner getnewaddress)
cli generatetoaddress 110 "$MINE" >/dev/null

# Three signers: owners A, B and heir H. Account key = the wallet's own wpkh account tprv.
declare -A PRV PUB
for k in A B H; do
  cli createwallet $k >/dev/null
  d=$(w $k listdescriptors true | jq -r '.descriptors[] | select(.desc|startswith("wpkh(")) | select(.internal==false) | .desc')
  PRV[$k]=$(echo "$d" | sed -E 's/^wpkh\((.*)\/0\/\*\)#.*$/\1/')
  PUB[$k]=$(w $k listdescriptors false | jq -r '.descriptors[] | select(.desc|startswith("wpkh(")) | select(.internal==false) | .desc' | sed -E 's/^wpkh\((.*)\/0\/\*\)#.*$/\1/')
done

# Member template: wsh(or_d(multi(2,A,B),and_v(v:pk(H),after(L)))) on chain c.
desc() { # $1 chain $2 locktime $3 which key is private (A|B|H|none)
  local a=${PUB[A]} b=${PUB[B]} h=${PUB[H]}
  case $3 in A) a=${PRV[A]};; B) b=${PRV[B]};; H) h=${PRV[H]};; esac
  local s="wsh(or_d(multi(2,$a/$1/*,$b/$1/*),and_v(v:pk($h/$1/*),after($2))))"
  echo "$s#$(cli getdescriptorinfo "$s" | jq -r .checksum)"
}
imp() { # wallet chain lock privkey
  local r=$(desc $2 $3 $4) c=$(desc $(( $2 + 1 )) $3 $4)
  w $1 importdescriptors "[{\"desc\":\"$r\",\"timestamp\":\"now\",\"active\":false,\"range\":[0,20]},{\"desc\":\"$c\",\"timestamp\":\"now\",\"active\":false,\"range\":[0,20]}]" | jq -c '[.[].success]'
}

H0=300; D=100
# members: (0,0) c=0 after(300); (1,0) c=64 after(400); (2,16) c=160, heir branch opened -> after(1)
MEMBERS=("0 $H0" "64 $((H0+D))" "160 1")
for wn in W A B H; do
  pw=p$wn
  cli -named createwallet wallet_name=$pw disable_private_keys=$([ $wn = W ] && echo true || echo false) blank=true >/dev/null
  for m in "${MEMBERS[@]}"; do set -- $m; say "import $pw chain <$1;$(($1+1))> after($2): $(imp $pw $1 $2 $([ $wn = W ] && echo none || echo $wn))"; done
done

addr() { cli deriveaddresses "$(desc $1 $2 none)" "[$3,$3]" | jq -r '.[0]'; }
A0=$(addr 0 $H0 0); A64=$(addr 64 $((H0+D)) 0); A160=$(addr 160 1 0); A160b=$(addr 160 1 1)
say "addresses (0,0)=$A0 (1,0)=$A64 (2,16)=$A160"
for a in $A0 $A64 $A160 $A160b; do w miner sendtoaddress $a 1.0 >/dev/null; done
cli generatetoaddress 1 "$MINE" >/dev/null
say "watch-only W balances: $(w pW getbalances | jq -c .)"
w pW listunspent | jq -c '[.[] | {address, amount, desc:(.desc|split("(")[0:3]|join("(")) }]'

sign() { # psbt -> signs with A then B (or given list), finalizes
  local p=$1; shift
  for k in "$@"; do p=$(w p$k walletprocesspsbt "$p" | jq -r .psbt); done
  cli finalizepsbt "$p" | jq -r 'if .complete then .hex else "INCOMPLETE" end'
}

say "1) owners 2-of-2 spend from (1,0) <64;65> to miner, change to (1,0) chain 65"
CH=$(addr 65 $((H0+D)) 0)
U=$(w pW listunspent 1 9999 "[\"$A64\"]" | jq -c '[.[0] | {txid,vout}]')
P=$(w pW walletcreatefundedpsbt "$U" "[{\"$MINE\":0.4}]" 0 "{\"changeAddress\":\"$CH\",\"add_inputs\":false}" | jq -r .psbt)
HEX=$(sign "$P" A B); echo "final: ${HEX:0:16}..."; TX1=$(cli sendrawtransaction $HEX); echo "broadcast $TX1"

say "2) migration: sendall every UTXO of epoch 0 (0,0) to epoch 1 (1,0), no change"
DEST=$(addr 64 $((H0+D)) 1)
U0=$(w pW listunspent 0 9999 "[\"$A0\"]" | jq -c '[.[] | {txid,vout}]')
P=$(w pW -named sendall recipients="[\"$DEST\"]" options="{\"inputs\":$U0,\"psbt\":true}" | jq -r .psbt)
HEX=$(sign "$P" A B); TX2=$(cli sendrawtransaction $HEX); echo "broadcast $TX2"
cli generatetoaddress 1 "$MINE" >/dev/null
w pW gettransaction $TX2 true true | jq -c '{confirmations, vin:(.decoded.vin|length), vout:[.decoded.vout[] | {value, address:.scriptPubKey.address}]}'
echo "dest was $DEST"

say "3) heir alone on (2,16), branch opened to after(1): spend now at height $(cli getblockcount)"
U=$(w pW listunspent 1 9999 "[\"$A160\"]" | jq -c '[.[0] | {txid,vout}]')
P=$(w pW walletcreatefundedpsbt "$U" "[{\"$MINE\":0.5}]" 1 "{\"changeAddress\":\"$A160b\",\"add_inputs\":false}" | jq -r .psbt)
HEX=$(sign "$P" H); echo "final: ${HEX:0:16}"; cli sendrawtransaction $HEX && echo "heir spend of opened slot accepted"

say "4) heir alone on (1,0) after(400) before height 400 (expect failure), then after"
U=$(w pW listunspent 1 9999 "[\"$DEST\"]" | jq -c '[.[0] | {txid,vout}]')
P=$(w pW walletcreatefundedpsbt "$U" "[{\"$MINE\":0.3}]" $((H0+D)) "{\"changeAddress\":\"$CH\",\"add_inputs\":false}" | jq -r .psbt)
HEX=$(sign "$P" H)
cli sendrawtransaction $HEX 2>&1 | head -1 || true
cli generatetoaddress $(( H0 + D - $(cli getblockcount) )) "$MINE" >/dev/null
echo "height now $(cli getblockcount)"; cli sendrawtransaction $HEX && echo "heir spend after deadline accepted"

say "5) multipath spelling <64;65> accepted by this Core?"
MP=$(echo "$(desc 64 $((H0+D)) none)" | sed -E 's#/64/\*#/<64;65>/*#g; s/#.*$//')
cli getdescriptorinfo "$MP" | jq -c '{isrange, checksum}'
cli -named createwallet wallet_name=M disable_private_keys=true blank=true >/dev/null
w M importdescriptors "[{\"desc\":\"$MP#$(cli getdescriptorinfo "$MP" | jq -r .checksum)\",\"timestamp\":0,\"active\":false,\"range\":[0,5]}]" | jq -c '[.[].success]'
