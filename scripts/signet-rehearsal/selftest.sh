#!/usr/bin/env bash
# Offline self-test for run.sh and jade.py: stubs stand in for Core, mr, the
# Jade and jadepy, so nothing touches a node or a device. `bash selftest.sh`.
set -uo pipefail
HERE=$(cd "$(dirname "$0")" && pwd)
T=$(mktemp -d); trap 'rm -rf "$T"' EXIT
FAILS=0; N=0

mkdir -p "$T/core" "$T/pylib/jadepy" "$T/empty"
# bitcoin-cli stub: just enough RPCs for the stages under test.
cat > "$T/core/bitcoin-cli" <<'EOF'
#!/usr/bin/env bash
for a in "$@"; do case $a in
  getblockcount)
    if [ -n "${STUB_GBC_FAIL_AFTER:-}" ]; then   # the node dies after N calls
      c=$(cat "$STUB_CNT" 2>/dev/null || echo 0); echo $((c+1)) > "$STUB_CNT"; [ "$c" -lt "$STUB_GBC_FAIL_AFTER" ] || exit 1
    fi
    if [ -n "${STUB_TIPFILE:-}" ]; then cat "$STUB_TIPFILE"; else echo "${STUB_TIP:-100}"; fi; exit 0;;
  generatetoaddress) n=0; prev=; for x in "$@"; do [ "$prev" = generatetoaddress ] && n=$x; prev=$x; done
    echo $(( $(cat "$STUB_TIPFILE") + n )) > "$STUB_TIPFILE"; echo '[]'; exit 0;;
  getnewaddress) echo tb1qmine; exit 0;;
  sendtoaddress) [ "${STUB_SEND_RC:-0}" -eq 0 ] && echo sendtxid; exit "${STUB_SEND_RC:-0}";;
  getbalances) echo '{}'; exit 0;;
  getblockchaininfo) echo '{"chain":"signet","initialblockdownload":false,"mediantime":1,"blocks":1,"headers":1,"signet_challenge":"'"${STUB_CHALLENGE:-512103ad5e0edad18cb1f0fc0d28a3d4f1f3e445640337489abb10404f2d1e086be430210359ef5021964fe22d6f8e05b2463c9540ce96883fe3b278760f048f5189f2e6c452ae}"'"}'; exit 0;;
  getconnectioncount) echo "${STUB_PEERS:-0}"; exit 0;;
  deriveaddresses) # STUB_DERIVE_DIFF: a descriptor with the sugared text derives another address
    if [ -n "${STUB_DERIVE_DIFF:-}" ]; then for x in "$@"; do [[ "$x" == *tv:older* ]] && { echo '["tb1qother"]'; exit 0; }; done; fi
    echo '["tb1qx"]'; exit 0;;
  combinepsbt) echo cHNi; exit 0;;
  decodepsbt) [ -z "${STUB_DECODE_FAIL:-}" ] || exit 1
    # the wallet's own PSBT (STUB_P) and the combined signer outputs decode differently
    if [ -n "${STUB_P:-}" ] && [ "${@: -1}" = "$STUB_P" ]; then echo "$STUB_DECODE_P"; exit 0; fi
    if [ -n "${STUB_DECODE:-}" ]; then echo "$STUB_DECODE"; exit 0; fi
    if [ "${STUB_SIGS:-1}" = 0 ]; then echo '{"inputs":[{}]}'; else echo '{"inputs":[{"partial_signatures":{"02ab":"30"}}]}'; fi; exit 0;;
  finalizepsbt) if [ -n "${STUB_INCOMPLETE:-}" ]; then echo '{"complete":false}'; else echo '{"complete":true,"hex":"00"}'; fi; exit 0;;
  sendrawtransaction) touch "$STUB_SENT"; echo txid; exit 0;;
  getdescriptorinfo) [ -n "${STUB_GDI:-}" ] || exit 1
    # STUB_GDI_REJECT=TEXT: refuse any descriptor containing TEXT
    if [ -n "${STUB_GDI_REJECT:-}" ]; then for x in "$@"; do [[ "$x" == *"$STUB_GDI_REJECT"* ]] && exit 1; done; fi
    echo '{"checksum": "abcd1234"}'; exit 0;;
esac; done
exit 1
EOF
chmod +x "$T/core/bitcoin-cli"
# mr stub: a policy with one seat, and an address.
cat > "$T/mr" <<'EOF'
#!/usr/bin/env bash
case $1 in
  member)
    # addwait: mr's current added wait (spec PR 39): older(N) in both texts.
    if [ "${STUB_MR_MEMBER:-}" = addwait ]; then
      if [[ " $* " == *" descriptor "* ]]; then
        echo 'receive: wsh(andor(pk([a0000000/270028h/1h/0h]tpubCA/6/*),older(3),and_v(v:pkh([b0000000/270028h/1h/1h]tpubCB/6/*),after(1325536))))#rrrrrrrr'
        echo 'change: wsh(andor(pk([a0000000/270028h/1h/0h]tpubCA/7/*),older(3),and_v(v:pkh([b0000000/270028h/1h/1h]tpubCB/7/*),after(1325536))))#cccccccc'
      else
        echo 'policy template: wsh(andor(pk(@0/<6;7>/*),older(3),and_v(v:pkh(@1/<6;7>/*),after(1325536))))'
        echo "policy key @0: [a0000000/270028'/1'/0']tpubDA"; echo "policy key @1: [b0000000/270028'/1'/1']tpubDB"
      fi
    # tsugar: pre-PR-39 mr output, kept as a synthetic case: a policy text that
    # spells a wrapper with a bare 1 (and_v(X,1)) beside a descriptor text that
    # is the sugared t:X. mr at HEAD writes neither text with a bare 0/1 (a typed
    # template's t:/l:/u: stay sugared in both), so this exercises coldcard_file's
    # defensive paths (conversion, warnings, fallbacks) and the bare-0/1 tests use it.
    elif [ "${STUB_MR_MEMBER:-}" = tsugar ]; then
      if [[ " $* " == *" descriptor "* ]]; then
        echo 'receive: wsh(andor(pk([a0000000/270028h/1h/0h]tpubCA/6/*),tv:older(3),and_v(v:pkh([b0000000/270028h/1h/1h]tpubCB/6/*),after(1325536))))#rrrrrrrr'
        echo 'change: wsh(andor(pk([a0000000/270028h/1h/0h]tpubCA/7/*),tv:older(3),and_v(v:pkh([b0000000/270028h/1h/1h]tpubCB/7/*),after(1325536))))#cccccccc'
      else
        echo 'policy template: wsh(andor(pk(@0/<6;7>/*),and_v(v:older(3),1),and_v(v:pkh(@1/<6;7>/*),after(1325536))))'
        echo "policy key @0: [a0000000/270028'/1'/0']tpubDA"; echo "policy key @1: [b0000000/270028'/1'/1']tpubDB"
      fi
    elif [[ " $* " == *" descriptor "* ]]; then
      echo 'receive: wsh(pk([a0000000/270028h/1h/0h]tpubCX/0/*))#rrrrrrrr'; echo 'change: wsh(pk([a0000000/270028h/1h/0h]tpubCX/1/*))#cccccccc'
    else echo 'policy template: wsh(pk(@0/<0;1>/*))'; echo "policy key @0: [a0000000/270028'/1'/0']tpubX"; fi;;
  address) echo 'address (receive, index 0): tb1qx';;
esac
EOF
chmod +x "$T/mr"
# JADE stub: `$JADE jade.py CMD ...`; exit status from STUB_JRC; sign writes the out file.
# hwi stub: enumerate from STUB_ENUM; signtx signs and leaves a mark.
cat > "$T/hwi-stub" <<'EOF'
#!/usr/bin/env bash
for a in "$@"; do case $a in
  enumerate) if [ -n "${STUB_ENUM_FILE:-}" ]; then cat "$STUB_ENUM_FILE"; else echo "${STUB_ENUM:-[]}"; fi; exit 0;;
  signtx) touch "$STUB_HWI_MARK"; echo '{"psbt": "HWISIGNED", "signed": true}'; exit 0;;
esac; done
echo '{"error": "stub: unsupported"}'
EOF
chmod +x "$T/hwi-stub"
# cc_named_sign.py stub (run as "$CC_PY" cc_named_sign.py ARGS): records its args; STUB_CC picks the answer.
cat > "$T/cc-stub" <<'EOF'
#!/usr/bin/env bash
shift; echo "$*" > "$STUB_CC_ARGS"
case " $* " in *" --list "*) l=${STUB_CC_LIST:-}; [ -n "$l" ] || l='{"wallets": []}'; echo "$l"; exit 0;; esac
case ${STUB_CC:-ok} in
  ok) echo '{"psbt": "CCSIGNED", "signed": true}';;
  notfound) echo '{"error": "Miniscript wallet not found"}';;
  othernotfound) echo '{"error": "key not found in the cache"}';;
  refused) echo '{"error": "refused on the device"}';;
  empty) ;;
  garbage) echo 'Traceback (most recent call last): ModuleNotFoundError: hwilib'; exit 1;;
esac
EOF
chmod +x "$T/cc-stub"
cat > "$T/jade-stub" <<'EOF'
#!/usr/bin/env bash
# STUB_JFAIL=FP: that signer refuses (its out file names the fingerprint).
if [ "$2" = sign ] && [ -n "${STUB_JFAIL:-}" ] && [[ "$4" == *"$STUB_JFAIL"* ]]; then exit 1; fi
[ "$2" = sign ] && echo cHNi > "$4"
[ "$2" = address ] && echo tb1qx
exit "${STUB_JRC:-0}"
EOF
chmod +x "$T/jade-stub"
# jadepy stub for jade.py: STUB_MODE picks the failure.
cat > "$T/pylib/jadepy/__init__.py" <<'EOF'
import os
class _Api:
    def __enter__(self):
        if os.environ.get('STUB_MODE') == 'noport': raise OSError('no serial port')
        return self
    def __exit__(self, *a): return False
    def auth_user(self, net): return os.environ.get('STUB_MODE') != 'locked'
    def get_xpub(self, net, path):
        assert net == 'testnet' and path == []
        # BIP32 test vector 1 master on testnet, fingerprint 3442193e.
        return 'tpubD6NzVbkrYhZ4XgiXtGrdW5XDAPFCL9h7we1vwNCpn8tGbBcgfVYjXyhWo4E1xkh56hjod1RhGjxbaTLV3X4FyWuejifB9jusQ46QzG87VKp' if os.environ.get('STUB_MODE') != 'badkey' else 'invalid'
    def register_descriptor(self, *a): raise RuntimeError('refused: bad descriptor')
    def get_registered_descriptors(self): return {}
class JadeAPI:
    @staticmethod
    def create_serial(): return _Api()
EOF

# ok NAME COMMAND...: run COMMAND in a subshell sourcing run.sh; fn returns via exit status.
check() { # name; body on stdin of bash -c via function t_<name>
    N=$((N+1))
    # 30 s watchdog: a stage stuck in a loop must fail, not hang the run.
    ( "$1" ) >"$T/out.$1" 2>&1 & local pid=$!
    ( sleep 30; kill -9 "$pid" 2>/dev/null ) & local wd=$!
    if wait "$pid"; then echo "ok   $1"; else echo "FAIL $1"; sed 's/^/     | /' "$T/out.$1"; FAILS=$((FAILS+1)); fi
    kill "$wd" 2>/dev/null; wait "$wd" 2>/dev/null
}
src() { # fresh WORK per test, then source run.sh without running stages
    export WORK=$T/work-$1 CORE=$T/core MR=$T/mr JADE=$T/jade-stub DATADIR=x RUN_SH_SOURCED=1 STUB_SENT=$T/sent-$1
    rm -f "$STUB_SENT"
    # shellcheck source=run.sh
    source "$HERE/run.sh"
    mkdir -p "$D/reg"; echo "mr1abc" > "$D/card.mr1"; echo "@0=mk1abc" > "$D/plates.txt"
}

t_record_reprompts() {
    src record_reprompts
    printf 'maybe\n\nok\nnote\n' | record register 0,0 fp
    [ "$(cut -f6 "$WORK/results.tsv")" = ok ]
}
t_record_eof_dies() {
    src record_eof
    ! (record register 0,0 fp </dev/null)
}
t_register_disjoint_fps_dies() {
    src register_disjoint
    out=$(FPS="b0000000" MEMBERS=0:0 stage_register 2>&1) && return 1
    grep -q "holds a seat" <<<"$out"
}
t_display_disjoint_fps_dies() {
    src display_disjoint
    echo '[{"desc":"d"}]' > "$D/import-0-0.json"
    cp /dev/null "$D/reg/policy-0-0.txt"; mr member | sed -n 1,2p > "$D/reg/policy-0-0.txt"
    out=$(FPS="b0000000" MEMBERS=0:0 stage_display 2>&1) && return 1
    grep -q "holds a seat" <<<"$out"
}
t_jade_transport_is_error_not_refused() {
    src jade_transport
    echo > "$T/enter"
    # register dies after writing the rows: an error is not an answer
    out=$( (STUB_JRC=2 FPS=a0000000 JADE_FPS=a0000000 MEMBERS=0:0 stage_register < "$T/enter") 2>&1) && return 1
    grep -q "not attempted" <<<"$out" || return 1
    [ "$(cut -f6 "$WORK/results.tsv")" = error ] && [ "$(cat "$D/reg/jade-a0000000-0-0")" = error ]
}
t_jade_refusal_is_refused() {
    src jade_refusal
    echo > "$T/enter"
    STUB_JRC=1 FPS=a0000000 JADE_FPS=a0000000 MEMBERS=0:0 stage_register < "$T/enter" || return 1
    [ "$(cut -f6 "$WORK/results.tsv")" = refused ]
}
t_heir_early_skips_broadcast_at_tip() {
    src heir_skip
    echo > "$T/enter"
    STUB_TIP=100 NOT_AFTER_HEIGHT=100 SIGNERS=a0000000 JADE_FPS=a0000000 sign_send heir cHNi < "$T/enter" || return 1
    [ "$BCAST_RC" -eq 99 ] && [ ! -e "$STUB_SENT" ]
}
t_sign_broadcasts_before_limit() {
    src sign_before
    echo > "$T/enter"
    STUB_TIP=99 NOT_AFTER_HEIGHT=100 SIGNERS=a0000000 JADE_FPS=a0000000 sign_send heir cHNi < "$T/enter" || return 1
    [ "$BCAST_RC" -eq 0 ] && [ -e "$STUB_SENT" ]
}
t_jade_py_exit_codes() {
    local py=python3 s="$HERE/jade.py"
    export PYTHONPATH=$T/pylib
    STUB_MODE=noport $py "$s" list 2>/dev/null; [ $? -eq 2 ] || { echo "noport rc"; return 1; }
    STUB_MODE=locked $py "$s" list 2>/dev/null; [ $? -eq 2 ] || { echo "locked rc"; return 1; }
    printf "policy template: wsh(pk(@0))\npolicy key @0: [a0000000/1h]tpubX\n" > "$T/pol"
    export EXPECTED_JADE_FP=12345678
    for args in "register n $T/pol" "address n 0 0" "sign $T/pol $T/unused"; do
        $py "$s" $args 2>"$T/wrong-unit"; [ $? -eq 2 ] || { echo "wrong Jade reached $args"; return 1; }
        grep -q 'fingerprint mismatch' "$T/wrong-unit" || return 1
    done
    EXPECTED_JADE_FP= $py "$s" register n "$T/pol" 2>/dev/null; [ $? -eq 64 ] || return 1
    export EXPECTED_JADE_FP=3442193E
    STUB_MODE=badkey $py "$s" register n "$T/pol" 2>/dev/null; [ $? -eq 2 ] || return 1
    $py "$s" register n "$T/pol" 2>/dev/null; [ $? -eq 1 ] || { echo "refusal rc"; return 1; }
    PYTHONPATH=$T/empty $py "$s" list 2>/dev/null; [ $? -eq 2 ] || { echo "import rc"; return 1; }
    $py "$s" bogus 2>/dev/null; [ $? -eq 64 ] || { echo "usage rc (unknown)"; return 1; }
    $py "$s" address only-one 2>/dev/null; [ $? -eq 64 ] || { echo "usage rc (arity)"; return 1; }
}
t_guard_public_refuses_private() {
    src guard_pub
    out=$( (STUB_CHALLENGE=51 guard) 2>&1) && return 1
    grep -q "not the public signet" <<<"$out"
}
t_guard_private_refuses_public() {
    src guard_priv
    out=$( (PRIV=1 guard) 2>&1) && return 1
    grep -q "not the private signet" <<<"$out"
}
t_guard_private_refuses_peers() {
    src guard_peers
    out=$( (PRIV=1 STUB_CHALLENGE=51 STUB_PEERS=3 guard) 2>&1) && return 1
    grep -q "must stay isolated" <<<"$out"
}
t_guard_private_ok_and_mine_refused_on_public() {
    src guard_ok
    (PRIV=1 STUB_CHALLENGE=51 guard) || return 1
    out=$( (mine 1) 2>&1) && return 1
    grep -q "only on the private signet" <<<"$out"
}
priv() { export STUB_CHALLENGE=51 STUB_CNT=$T/cnt STUB_TIPFILE=$T/tip; echo 100 > "$STUB_TIPFILE"; rm -f "$STUB_CNT"; }
t_fund_dies_when_send_fails() {
    priv; export PRIV=1; src fund_send
    out=$( (STUB_SEND_RC=1 MEMBERS=0:0 stage_fund) 2>&1) && return 1
    ! grep -q "mined" <<<"$out" && [ "$(cat "$STUB_TIPFILE")" = 100 ]
}
t_fund_mines_after_send() {
    priv; export PRIV=1; src fund_ok
    MEMBERS=0:0 stage_fund >/dev/null && [ "$(cat "$STUB_TIPFILE")" = 101 ]
}
t_mine_dies_when_node_dies() {
    priv; export PRIV=1 STUB_GBC_FAIL_AFTER=1; src mine_dies
    out=$( (mine 2) 2>&1) && return 1
    ! grep -q "mined" <<<"$out"
}
t_mine_advances() {
    priv; export PRIV=1; src mine_ok
    mine 3 >/dev/null && [ "$(cat "$STUB_TIPFILE")" = 103 ]
}
# heir_final: the messages are matched as fixed strings (a regex `heir.hex`
# also matched this test's own WORK path, work-heir_hex, so it proved nothing).
heir_ready() { # L [early-row]: L file, and optionally the signed tx and its heir-early row
    mkdir -p "$WORK/heir/psbt"; echo "$1" > "$WORK/heir/L"
    [ -z "${2:-}" ] && return 0
    echo 00 > "$WORK/heir/psbt/heir.hex"
    printf '%s\their\their-early\t0,0\t-\tok\trefused non-final before L=%s\n' 2026 "$1" >> "$WORK/results.tsv"
}
t_heir_final_checks_hex_before_mining() {
    priv; export PRIV=1; src heir_hex
    heir_ready 110
    out=$( (stage_heir_final) 2>&1) && return 1
    grep -qF "no $WORK/heir/psbt/heir.hex: run heir_early first (nothing was mined)" <<<"$out" || return 1
    [ "$(cat "$STUB_TIPFILE")" = 100 ] && [ ! -e "$STUB_SENT" ]
}
t_heir_final_checks_early_row_before_mining() {
    priv; export PRIV=1; src heir_row
    heir_ready 110; echo 00 > "$WORK/heir/psbt/heir.hex"
    out=$( (stage_heir_final) 2>&1) && return 1
    grep -qF "no heir-early ok row for L=110 in $WORK/results.tsv" <<<"$out" || return 1
    [ "$(cat "$STUB_TIPFILE")" = 100 ] && [ ! -e "$STUB_SENT" ]
}
t_heir_final_mines_to_l_and_records_acceptance() {
    priv; export PRIV=1; src heir_final_ok
    heir_ready 110 row
    (HEIR_FP=a0000000 stage_heir_final) >/dev/null 2>&1 || return 1
    [ "$(cat "$STUB_TIPFILE")" = 110 ] && [ -e "$STUB_SENT" ] || return 1
    awk -F'\t' '$3=="heir-final" && $4=="0,0" && $5=="a0000000" && $6=="ok" && $7=="txid"' "$WORK/results.tsv" | grep -q .
}
t_spend_control_incomplete_is_the_expected_result() {
    src control_ok
    echo > "$T/enter"
    # the PSBT lists the signer's key and carries its signature (a PSBT with no
    # key derivations proves nothing: see t_spend_control_empty_fps_fails)
    local dec='{"inputs":[{"bip32_derivs":[{"pubkey":"02aa","master_fingerprint":"a0000000","path":"m/0"}],"partial_signatures":{"02aa":"30"}}]}'
    STUB_INCOMPLETE=1 STUB_DECODE=$dec EXPECT_INCOMPLETE=1 SIGNERS=a0000000 JADE_FPS=a0000000 sign_send spend cHNi < "$T/enter" || return 1
    [ "$BCAST_RC" -eq 98 ] && [ ! -e "$STUB_SENT" ] && grep -q "control:spend.*ok" "$WORK/results.tsv"
}
t_spend_control_complete_spend_fails() {
    src control_fail
    echo > "$T/enter"
    out=$( (EXPECT_INCOMPLETE=1 SIGNERS=a0000000 JADE_FPS=a0000000 sign_send spend cHNi < "$T/enter") 2>&1) && return 1
    [ ! -e "$STUB_SENT" ] && grep -q "control:spend.*FAIL" "$WORK/results.tsv"
}
t_spend_control_signer_failure_is_fail() {
    src control_signer
    printf '\n\n' > "$T/enter"
    out=$( (STUB_INCOMPLETE=1 STUB_JFAIL=b0000000 EXPECT_INCOMPLETE=1 SIGNERS="a0000000 b0000000" JADE_FPS="a0000000 b0000000" sign_send spend cHNi < "$T/enter") 2>&1) && return 1
    [ ! -e "$STUB_SENT" ] && grep -q "control:spend.*FAIL" "$WORK/results.tsv" && ! grep -q "control:spend.*	ok	" "$WORK/results.tsv"
}
t_spend_control_unsigned_incomplete_is_fail() {
    src control_unsigned
    echo > "$T/enter"
    out=$( (STUB_INCOMPLETE=1 STUB_SIGS=0 EXPECT_INCOMPLETE=1 SIGNERS=a0000000 JADE_FPS=a0000000 sign_send spend cHNi < "$T/enter") 2>&1) && return 1
    [ ! -e "$STUB_SENT" ] && grep -q "control:spend.*FAIL" "$WORK/results.tsv" && ! grep -q "control:spend.*	ok	" "$WORK/results.tsv"
}
# Both signers return a PSBT, but only b0000000's key signed: the control must
# FAIL naming a0000000 (the older() branch's key is the one that did not sign).
t_spend_control_other_key_only_is_fail() {
    src control_otherkey
    printf '\n\n' > "$T/enter"
    local dec='{"inputs":[{"bip32_derivs":[{"pubkey":"02aa","master_fingerprint":"a0000000","path":"m/0"},{"pubkey":"02bb","master_fingerprint":"b0000000","path":"m/1"}],"partial_signatures":{"02bb":"30"}}]}'
    out=$( (STUB_INCOMPLETE=1 STUB_DECODE=$dec EXPECT_INCOMPLETE=1 SIGNERS="a0000000 b0000000" JADE_FPS="a0000000 b0000000" sign_send spend cHNi < "$T/enter") 2>&1) && return 1
    [ ! -e "$STUB_SENT" ] && grep -q "control:spend.*FAIL.*a0000000" "$WORK/results.tsv" && ! grep -q "control:spend.*	ok	" "$WORK/results.tsv"
}
t_spend_control_other_key_only_is_fail_tr() {
    src control_otherkey_tr
    printf '\n\n' > "$T/enter"
    local dec='{"inputs":[{"taproot_bip32_derivs":[{"pubkey":"aa","master_fingerprint":"a0000000","path":"m/0","leaf_hashes":["11"]},{"pubkey":"bb","master_fingerprint":"b0000000","path":"m/1","leaf_hashes":["22"]}],"taproot_script_path_sigs":[{"pubkey":"bb","leaf_hash":"22","sig":"30"}]}]}'
    out=$( (STUB_INCOMPLETE=1 STUB_DECODE=$dec EXPECT_INCOMPLETE=1 SIGNERS="a0000000 b0000000" JADE_FPS="a0000000 b0000000" sign_send spend cHNi < "$T/enter") 2>&1) && return 1
    [ ! -e "$STUB_SENT" ] && grep -q "control:spend.*FAIL.*a0000000" "$WORK/results.tsv"
}
# Only the heir is asked and signs; the owner's key (in the PSBT) never signed.
t_spend_control_unlisted_key_is_fail() {
    src control_unlisted
    printf '\n' > "$T/enter"
    local dec='{"inputs":[{"bip32_derivs":[{"pubkey":"02aa","master_fingerprint":"a0000000","path":"m/0"},{"pubkey":"02bb","master_fingerprint":"b0000000","path":"m/1"}],"partial_signatures":{"02bb":"30"}}]}'
    out=$( (STUB_INCOMPLETE=1 STUB_DECODE=$dec EXPECT_INCOMPLETE=1 SIGNERS=b0000000 JADE_FPS="a0000000 b0000000" sign_send spend cHNi < "$T/enter") 2>&1) && return 1
    [ ! -e "$STUB_SENT" ] && grep -q "control:spend.*FAIL.*a0000000" "$WORK/results.tsv"
}
# Every listed key signed and it is still incomplete: the expected control.
t_spend_control_all_keys_signed_is_ok() {
    src control_allkeys
    printf '\n\n' > "$T/enter"
    local dec='{"inputs":[{"bip32_derivs":[{"pubkey":"02aa","master_fingerprint":"a0000000","path":"m/0"},{"pubkey":"02bb","master_fingerprint":"b0000000","path":"m/1"}],"partial_signatures":{"02aa":"30","02bb":"30"}}]}'
    STUB_INCOMPLETE=1 STUB_DECODE=$dec EXPECT_INCOMPLETE=1 SIGNERS="a0000000 b0000000" JADE_FPS="a0000000 b0000000" sign_send spend cHNi < "$T/enter" || return 1
    [ "$BCAST_RC" -eq 98 ] && grep -q "control:spend.*	ok	" "$WORK/results.tsv"
}
# m-1 (r2): a tr internal key (no leaf hash) is not a signer: every script key signed -> ok.
t_spend_control_tr_internal_key_is_not_a_signer() {
    src control_tr_internal
    printf '\n\n' > "$T/enter"
    local dec='{"inputs":[{"taproot_bip32_derivs":[{"pubkey":"cc","master_fingerprint":"c0000000","path":"m/2/0","leaf_hashes":[]},{"pubkey":"aa","master_fingerprint":"a0000000","path":"m/0","leaf_hashes":["11"]},{"pubkey":"bb","master_fingerprint":"b0000000","path":"m/1","leaf_hashes":["22"]}],"taproot_script_path_sigs":[{"pubkey":"aa","leaf_hash":"11","sig":"30"},{"pubkey":"bb","leaf_hash":"22","sig":"30"}]}]}'
    STUB_INCOMPLETE=1 STUB_DECODE=$dec EXPECT_INCOMPLETE=1 SIGNERS="a0000000 b0000000" JADE_FPS="a0000000 b0000000" sign_send spend cHNi < "$T/enter" || return 1
    [ "$BCAST_RC" -eq 98 ] && grep -q "control:spend.*	ok	" "$WORK/results.tsv"
}
# A key-path signature counts for every key of the input (and would finalize in practice).
t_spend_control_tr_key_path_sig_counts() {
    src control_tr_keypath
    printf '\n\n' > "$T/enter"
    local dec='{"inputs":[{"taproot_bip32_derivs":[{"pubkey":"aa","master_fingerprint":"a0000000","path":"m/0","leaf_hashes":["11"]},{"pubkey":"bb","master_fingerprint":"b0000000","path":"m/1","leaf_hashes":["22"]}],"taproot_key_path_sig":"30","taproot_script_path_sigs":[{"pubkey":"bb","leaf_hash":"22","sig":"30"}]}]}'
    STUB_INCOMPLETE=1 STUB_DECODE=$dec EXPECT_INCOMPLETE=1 SIGNERS="a0000000 b0000000" JADE_FPS="a0000000 b0000000" sign_send spend cHNi < "$T/enter" || return 1
    [ "$BCAST_RC" -eq 98 ]
}
# m-2 (r2): CONTROL_FPS narrows the required signers to the older() key's holder; the note says so.
t_spend_control_control_fps_narrows() {
    src control_fps
    printf '\n' > "$T/enter"
    local dec='{"inputs":[{"bip32_derivs":[{"pubkey":"02aa","master_fingerprint":"a0000000","path":"m/0"},{"pubkey":"02bb","master_fingerprint":"b0000000","path":"m/1"}],"partial_signatures":{"02aa":"30"}}]}'
    STUB_INCOMPLETE=1 STUB_DECODE=$dec EXPECT_INCOMPLETE=1 CONTROL_FPS=a0000000 SIGNERS=a0000000 JADE_FPS="a0000000 b0000000" sign_send spend cHNi < "$T/enter" || return 1
    [ "$BCAST_RC" -eq 98 ] && grep -q "control:spend.*	ok	.*CONTROL_FPS=a0000000" "$WORK/results.tsv"
}
# ... but narrowing to a key that did not sign still FAILs.
t_spend_control_control_fps_unsigned_key_fails() {
    src control_fps_bad
    printf '\n' > "$T/enter"
    local dec='{"inputs":[{"bip32_derivs":[{"pubkey":"02aa","master_fingerprint":"a0000000","path":"m/0"},{"pubkey":"02bb","master_fingerprint":"b0000000","path":"m/1"}],"partial_signatures":{"02bb":"30"}}]}'
    out=$( (STUB_INCOMPLETE=1 STUB_DECODE=$dec EXPECT_INCOMPLETE=1 CONTROL_FPS=a0000000 SIGNERS=b0000000 JADE_FPS="a0000000 b0000000" sign_send spend cHNi < "$T/enter") 2>&1) && return 1
    grep -q "control:spend.*FAIL.*a0000000" "$WORK/results.tsv"
}
# n-1 (r1): every signer failing still writes the control row.
t_spend_control_all_signers_failed_writes_row() {
    src control_allfail
    printf '\n\n' > "$T/enter"
    out=$( (STUB_JRC=1 EXPECT_INCOMPLETE=1 SIGNERS="a0000000 b0000000" JADE_FPS="a0000000 b0000000" sign_send spend cHNi < "$T/enter") 2>&1) && return 1
    grep -q "control:spend.*FAIL" "$WORK/results.tsv"
}
# n-2 (r1): a failing decodepsbt writes the control row.
t_spend_control_decode_failure_writes_row() {
    src control_decfail
    echo > "$T/enter"
    out=$( (STUB_INCOMPLETE=1 STUB_DECODE_FAIL=1 EXPECT_INCOMPLETE=1 SIGNERS=a0000000 JADE_FPS=a0000000 sign_send spend cHNi < "$T/enter") 2>&1) && return 1
    grep -q "control:spend.*FAIL.*decodepsbt" "$WORK/results.tsv"
}
# n-1 (r2): the keys come from the wallet's PSBT, so a signer output that strips
# the derivations cannot hide the owner's key.
t_spend_control_fingerprints_from_wallet_psbt() {
    src control_walletp
    printf '\n\n' > "$T/enter"
    local p='{"inputs":[{"bip32_derivs":[{"pubkey":"02aa","master_fingerprint":"a0000000","path":"m/0"},{"pubkey":"02bb","master_fingerprint":"b0000000","path":"m/1"}]}]}'
    local c='{"inputs":[{"partial_signatures":{"02bb":"30"}}]}'
    out=$( (STUB_INCOMPLETE=1 STUB_P=WALLETPSBT STUB_DECODE_P=$p STUB_DECODE=$c EXPECT_INCOMPLETE=1 SIGNERS="a0000000 b0000000" JADE_FPS="a0000000 b0000000" sign_send spend WALLETPSBT < "$T/enter") 2>&1) && return 1
    grep -q "control:spend.*FAIL.*a0000000" "$WORK/results.tsv"
}
# n-2 (r2): one device holding two of the input's keys must sign both.
t_spend_control_every_key_of_a_fingerprint_must_sign() {
    src control_twokeys
    printf '\n\n' > "$T/enter"
    local dec='{"inputs":[{"bip32_derivs":[{"pubkey":"02aa","master_fingerprint":"a0000000","path":"m/0"},{"pubkey":"02ac","master_fingerprint":"a0000000","path":"m/1"},{"pubkey":"02bb","master_fingerprint":"b0000000","path":"m/2"}],"partial_signatures":{"02aa":"30","02bb":"30"}}]}'
    out=$( (STUB_INCOMPLETE=1 STUB_DECODE=$dec EXPECT_INCOMPLETE=1 SIGNERS="a0000000 b0000000" JADE_FPS="a0000000 b0000000" sign_send spend cHNi < "$T/enter") 2>&1) && return 1
    grep -q "control:spend.*FAIL.*a0000000" "$WORK/results.tsv"
}
# tr: one device holding two leaf keys must sign both (pins `all` in the tr clause).
t_spend_control_tr_every_leaf_key_must_sign() {
    src control_tr_twokeys
    printf '\n\n' > "$T/enter"
    local dec='{"inputs":[{"taproot_bip32_derivs":[{"pubkey":"aa","master_fingerprint":"a0000000","path":"m/0","leaf_hashes":["11"]},{"pubkey":"ac","master_fingerprint":"a0000000","path":"m/1","leaf_hashes":["12"]},{"pubkey":"bb","master_fingerprint":"b0000000","path":"m/2","leaf_hashes":["22"]}],"taproot_script_path_sigs":[{"pubkey":"aa","leaf_hash":"11","sig":"30"},{"pubkey":"bb","leaf_hash":"22","sig":"30"}]}]}'
    out=$( (STUB_INCOMPLETE=1 STUB_DECODE=$dec EXPECT_INCOMPLETE=1 SIGNERS="a0000000 b0000000" JADE_FPS="a0000000 b0000000" sign_send spend cHNi < "$T/enter") 2>&1) && return 1
    grep -q "control:spend.*FAIL.*a0000000" "$WORK/results.tsv"
}
# CONTROL_FPS may be comma- or space-separated.
t_spend_control_control_fps_commas() {
    src control_fps_commas
    printf '\n\n' > "$T/enter"
    local dec='{"inputs":[{"bip32_derivs":[{"pubkey":"02aa","master_fingerprint":"a0000000","path":"m/0"},{"pubkey":"02bb","master_fingerprint":"b0000000","path":"m/1"}],"partial_signatures":{"02aa":"30"}}]}'
    out=$( (STUB_INCOMPLETE=1 STUB_DECODE=$dec EXPECT_INCOMPLETE=1 CONTROL_FPS=a0000000,b0000000 SIGNERS=a0000000 JADE_FPS="a0000000 b0000000" sign_send spend cHNi < "$T/enter") 2>&1) && return 1
    grep -q "control:spend.*FAIL.*b0000000" "$WORK/results.tsv"
}
# Important (Sonnet review): a CONTROL_FPS fingerprint with no key in the
# wallet PSBT, or an empty fingerprint set, made the per-key check vacuous.
ctl_dec='{"inputs":[{"bip32_derivs":[{"pubkey":"02aa","master_fingerprint":"a0000000","path":"m/0"},{"pubkey":"02bb","master_fingerprint":"b0000000","path":"m/1"}],"partial_signatures":{"02bb":"30"}}]}'
t_spend_control_control_fps_absent_fp_fails() {
    src control_fps_absent
    printf '\n' > "$T/enter"
    out=$( (STUB_INCOMPLETE=1 STUB_DECODE=$ctl_dec EXPECT_INCOMPLETE=1 CONTROL_FPS=deadbeef SIGNERS=b0000000 JADE_FPS="a0000000 b0000000" sign_send spend cHNi < "$T/enter") 2>&1) && return 1
    [ ! -e "$STUB_SENT" ] && grep -q "control:spend.*FAIL.*deadbeef" "$WORK/results.tsv" && ! grep -q "control:spend.*	ok	" "$WORK/results.tsv"
}
t_spend_control_control_fps_wrong_case_fails() {
    src control_fps_case
    printf '\n' > "$T/enter"
    out=$( (STUB_INCOMPLETE=1 STUB_DECODE=$ctl_dec EXPECT_INCOMPLETE=1 CONTROL_FPS=A0000000 SIGNERS=b0000000 JADE_FPS="a0000000 b0000000" sign_send spend cHNi < "$T/enter") 2>&1) && return 1
    [ ! -e "$STUB_SENT" ] && grep -q "control:spend.*FAIL" "$WORK/results.tsv" && ! grep -q "control:spend.*	ok	" "$WORK/results.tsv"
}
t_spend_control_empty_fps_fails() {
    src control_fps_empty
    printf '\n' > "$T/enter"
    local dec='{"inputs":[{"partial_signatures":{"02bb":"30"}}]}'
    out=$( (STUB_INCOMPLETE=1 STUB_DECODE=$dec EXPECT_INCOMPLETE=1 SIGNERS=b0000000 JADE_FPS="a0000000 b0000000" sign_send spend cHNi < "$T/enter") 2>&1) && return 1
    [ ! -e "$STUB_SENT" ] && grep -q "control:spend.*FAIL" "$WORK/results.tsv" && ! grep -q "control:spend.*	ok	" "$WORK/results.tsv"
}
t_spend_control_unparseable_wallet_psbt_writes_row() {
    src control_fps_jq
    printf '\n' > "$T/enter"
    out=$( (STUB_INCOMPLETE=1 STUB_P=WALLETPSBT STUB_DECODE_P='not json' STUB_DECODE=$ctl_dec EXPECT_INCOMPLETE=1 SIGNERS=b0000000 JADE_FPS="a0000000 b0000000" sign_send spend WALLETPSBT < "$T/enter") 2>&1) && return 1
    [ ! -e "$STUB_SENT" ] && grep -q "control:spend.*FAIL" "$WORK/results.tsv"
}
# N1: a derivation without master_fingerprint must not put "null" in the default set.
t_spend_control_null_fingerprint_is_fail() {
    src control_nullfp
    printf '\n' > "$T/enter"
    local p='{"inputs":[{"bip32_derivs":[{"pubkey":"02aa","path":"m/0"}]}]}'
    local c='{"inputs":[{"partial_signatures":{"02aa":"30"}}]}'
    out=$( (STUB_INCOMPLETE=1 STUB_P=WALLETPSBT STUB_DECODE_P=$p STUB_DECODE=$c EXPECT_INCOMPLETE=1 SIGNERS=a0000000 JADE_FPS=a0000000 sign_send spend WALLETPSBT < "$T/enter") 2>&1) && return 1
    grep -q "control:spend.*FAIL.*null" "$WORK/results.tsv" && ! grep -q "control:spend.*	ok	" "$WORK/results.tsv"
}
t_spend_control_malformed_control_fps_is_fail() {
    src control_fps_zz
    printf '\n' > "$T/enter"
    local dec='{"inputs":[{"bip32_derivs":[{"pubkey":"02aa","master_fingerprint":"a0000000","path":"m/0"}],"partial_signatures":{"02aa":"30"}}]}'
    out=$( (STUB_INCOMPLETE=1 STUB_DECODE=$dec EXPECT_INCOMPLETE=1 CONTROL_FPS=zz SIGNERS=a0000000 JADE_FPS=a0000000 sign_send spend cHNi < "$T/enter") 2>&1) && return 1
    grep -q "control:spend.*FAIL.*malformed" "$WORK/results.tsv"
}
# Name-aware Coldcard signing (cc_named_sign.py): a Coldcard with a wallet name
# signs by name; anything else, or a name the device lacks, goes through hwi.
ccsrc() { export HWI=$T/hwi-stub CC_PY=$T/cc-stub STUB_HWI_MARK=$T/hwi-$1 STUB_CC_ARGS=$T/ccargs-$1; rm -f "$T/hwi-$1" "$T/ccargs-$1"; src "$1"; }
cc_enum='[{"type": "coldcard", "model": "coldcard_edge", "fingerprint": "a0000000"}]'
t_sign_cc_named_route() {
    ccsrc cc_named
    STUB_ENUM=$cc_enum CC_NAME=m15-abcd-1.0 SIGNERS=a0000000 sign_send spend cHNi < /dev/null || return 1
    grep -q -- "--fingerprint a0000000 --name m15-abcd-1.0 cHNi" "$T/ccargs-cc_named" && [ ! -e "$T/hwi-cc_named" ] || return 1
    awk -F'\t' '$3=="sign:spend" && $5=="a0000000" && $6=="ok" && $7=="cc-named:m15-abcd-1.0"' "$WORK/results.tsv" | grep -q .
}
t_sign_cc_without_name_uses_hwi() {
    ccsrc cc_noname
    STUB_ENUM=$cc_enum CC_NAME= SIGNERS=a0000000 sign_send spend cHNi < /dev/null || return 1
    [ -e "$T/hwi-cc_noname" ] && [ ! -e "$T/ccargs-cc_noname" ] || return 1
    awk -F'\t' '$3=="sign:spend" && $6=="ok" && $7=="hwi"' "$WORK/results.tsv" | grep -q .
}
t_sign_software_signer_uses_hwi() {
    ccsrc cc_soft
    STUB_ENUM='[{"type": "software", "fingerprint": "a0000000"}]' CC_NAME=m15-abcd-1.0 SIGNERS=a0000000 sign_send spend cHNi < /dev/null || return 1
    [ -e "$T/hwi-cc_soft" ] && [ ! -e "$T/ccargs-cc_soft" ]
}
t_sign_cc_unknown_name_falls_back_to_hwi() {
    ccsrc cc_nf
    STUB_CC=notfound STUB_ENUM=$cc_enum CC_NAME=m15-abcd-1.0 SIGNERS=a0000000 sign_send spend cHNi < /dev/null || return 1
    [ -e "$T/hwi-cc_nf" ] || return 1
    awk -F'\t' '$3=="sign:spend" && $6=="ok" && $7 ~ /^hwi/ && $7 ~ /not found/' "$WORK/results.tsv" | grep -q .
}
t_sign_cc_refusal_is_recorded_not_retried() {
    ccsrc cc_ref
    out=$( (STUB_CC=refused STUB_ENUM=$cc_enum CC_NAME=m15-abcd-1.0 SIGNERS=a0000000 sign_send spend cHNi < <(printf '\n')) 2>&1) && return 1
    [ ! -e "$T/hwi-cc_ref" ] || return 1
    awk -F'\t' '$3=="sign:spend" && $6=="refused" && $7 ~ /cc-named/ && $7 ~ /refused on the device/' "$WORK/results.tsv" | grep -q .
}
# The name hashes CASE and the member's Coldcard file: any script change, a new name
# (named signing must never pick a stale wallet that kept the name).
ccfile() { mkdir -p "$D/reg"; echo "$3" > "$D/reg/coldcard-$1-$2.txt"; }
t_cc_name_for_member() {
    ccsrc cc_namefor
    ccfile 1 0 'wsh(pk([a0000000/270028h/1h/0h]tpubA/<34;35>/*))#aaaaaaaa'
    local n; n=$(cc_name_for 1 0)
    [[ "$n" =~ ^m15-[0-9a-f]{6}-e1s0$ ]] && [ "$(CC_WALLET=mine cc_name_for 1 0)" = mine ]
}
t_cc_name_changes_with_the_script() {
    ccsrc cc_namescript
    ccfile 0 1 'wsh(pk([a0000000/270028h/1h/0h]tpubA/<2;3>/*))#aaaaaaaa'; local a; a=$(cc_name_for 0 1)
    ccfile 0 1 'wsh(pk([a0000000/499h/1h/0h]tpubA/<2;3>/*))#bbbbbbbb'; local b; b=$(cc_name_for 0 1)
    ccfile 0 1 'wsh(pk([a0000000/270028h/1h/0h]tpubA/<2;3>/*))#aaaaaaaa'; local c; c=$(cc_name_for 0 1)
    [ -n "$a" ] && [ "$a" != "$b" ] && [ "$a" = "$c" ]
}
t_cc_name_empty_without_file() {
    ccsrc cc_nofile
    rm -f "$D/reg/coldcard-5-5.txt"; local n; n=$(cc_name_for 5 5 2>/dev/null) || return 1
    [ -z "$n" ]
}
t_register_writes_cc_named_import_file() {
    ccsrc cc_regfile
    STUB_ENUM=$cc_enum FPS=a0000000 MEMBERS=0:0 stage_register < <(printf '\nok\nnote\n') >/dev/null 2>&1 || return 1
    [ -s "$D/reg/$(cc_name_for 0 0).txt" ]
}
t_cc_named_sign_py_checks_input_offline() {
    local a b c   # plain python3: the checks run before hwilib is imported, so no skip
    a=$(python3 "$HERE/cc_named_sign.py" --fingerprint a0000000 --name "" cHNi) || return 1
    b=$(python3 "$HERE/cc_named_sign.py" --fingerprint a0000000 --name "$(printf 'x%.0s' {1..31})" cHNi) || return 1
    c=$(python3 "$HERE/cc_named_sign.py" --fingerprint zz --name ok cHNi) || return 1
    jq -e '.error | test("name")' <<<"$a" >/dev/null && jq -e '.error | test("name")' <<<"$b" >/dev/null && jq -e '.error | test("fingerprint")' <<<"$c" >/dev/null
}
# The helper against a fake device (open by fingerprint, closing, a device that
# fails to open, empty serials, the exact stxn bytes, --list, the name limit).
t_cc_named_sign_py_unit() { ( cd "$HERE" && python3 -m unittest -q test_cc_named_sign ); }
# r1 C1: the Coldcard names a wallet after its import file up to the first dot
# (wallet.py:1024), so the name must have no dot; distinct members, distinct names.
t_cc_name_has_no_dot() {
    ccsrc cc_nodot
    ccfile 0 1 x; ccfile 0 10 x; ccfile 7610 0 x; ccfile 1 0 x
    local a b c; a=$(cc_name_for 0 1); b=$(cc_name_for 0 10); c=$(cc_name_for 7610 0)
    [[ "$a$b$c" != *.* ]] && [ "$a" != "$b" ] && [ "${#c}" -le 30 ] && [ "$(cc_name_for 0 1)" != "$(cc_name_for 1 0)" ]
}
# r1 I2: a Coldcard attached after the first lookup is still seen.
t_is_coldcard_sees_late_device() {
    ccsrc cc_late
    echo '[{"type": "coldcard", "fingerprint": "a0000000"}]' > "$T/enum-late"
    export STUB_ENUM_FILE=$T/enum-late
    is_coldcard a0000000 || return 1
    echo '[{"type": "coldcard", "fingerprint": "a0000000"}, {"type": "coldcard", "fingerprint": "b0000000"}]' > "$T/enum-late"
    is_coldcard b0000000
}
# r1 M2: CC_WALLET is one name for one member: no dot, no slash, at most 30 characters.
t_cc_wallet_is_validated() {
    ccsrc cc_walval
    [ "$(CC_WALLET=mine cc_name_for 0 0)" = mine ] || return 1
    local bad
    for bad in a.b a/b "a b" "$(printf 'x%.0s' {1..31})"; do
        ( CC_WALLET=$bad cc_name_for 0 0 ) >/dev/null 2>&1 && { echo "accepted CC_WALLET=$bad"; return 1; }
    done
    return 0
}
t_register_refuses_cc_wallet_for_several_members() {
    ccsrc cc_walmany
    pause() { echo "PAUSE: $*"; }   # read -p prints its prompt only on a terminal
    out=$( (STUB_ENUM=$cc_enum CC_WALLET=mine FPS=a0000000 MEMBERS="0:0 0:1" stage_register < <(printf '\nok\nnote\n\nok\nnote\n')) 2>&1) && return 1
    grep -q "CC_WALLET names one wallet" <<<"$out" && ! grep -q "PAUSE" <<<"$out"
}
# r1 M1 / M3: each signing stage hands sign_send the member's own wallet name,
# computed in a plain assignment (a refused name stops the stage).
stage_stubs() { # replace the node-facing helpers; sign_send records the name it was given
    maddr() { echo tb1qx; }; utxos() { echo '[{"txid":"a","vout":0}]'; }; w() { echo '{"psbt":"PP"}'; }
    sign_send() { echo "$CC_NAME" > "$T/name-$1"; BCAST_RC=0; BCAST_OUT=txid; }
}
t_stage_spend_signs_by_member_name() {
    ccsrc cc_stspend; stage_stubs
    ccfile 1 0 'wsh(pk(K/<34;35>/*))#spendaaa'; ccfile 2 0 'wsh(pk(K/<68;69>/*))#spendbbb'
    SPEND_MEMBER=1:0 DEST=tb1qd stage_spend >/dev/null 2>&1 || return 1
    local want; want=$(cc_name_for 1 0); [ -n "$want" ] && [ "$(cat "$T/name-spend")" = "$want" ]
}
t_stage_migrate_signs_by_source_member_name() {
    ccsrc cc_stmig; stage_stubs
    ccfile 1 0 'wsh(pk(K/<34;35>/*))#migraaaa'; ccfile 2 0 'wsh(pk(K/<68;69>/*))#migrbbbb'
    MIGRATE_FROM=1:0 MIGRATE_TO=2:0 stage_migrate >/dev/null 2>&1 || return 1
    local want; want=$(cc_name_for 1 0); [ -n "$want" ] && [ "$(cat "$T/name-migrate")" = "$want" ]
}
t_stage_heir_early_signs_by_heir_card_name() {
    ccsrc cc_stheir; stage_stubs
    mkdir -p "$WORK/heir"; echo 200 > "$WORK/heir/L"
    sign_send() { echo "$CC_NAME" > "$T/name-$1"; BCAST_RC=1; BCAST_OUT="-26 non-final"; }
    mkdir -p "$WORK/heir/reg"; echo 'wsh(pk(K/<0;1>/*))#hhhhhhhh' > "$WORK/heir/reg/coldcard-0-0.txt"
    HEIR_FP=5d388376 DEST=tb1qd stage_heir_early >/dev/null 2>&1 || return 1
    [ "$(cat "$T/name-heir")" = "m15-$( { printf 'heir\n'; cat "$WORK/heir/reg/coldcard-0-0.txt"; } | sha256sum | cut -c1-6)-e0s0" ]
}
t_stage_dies_when_the_wallet_name_is_refused() {
    ccsrc cc_stbad; stage_stubs
    out=$( (CC_WALLET=a.b SPEND_MEMBER=1:0 DEST=tb1qd stage_spend) 2>&1) && return 1
    grep -q "Coldcard wallet name 'a.b'" <<<"$out" && [ ! -e "$T/name-spend" ]
}
# r2 m3: a Coldcard name is set but the signer is not enumerated as a Coldcard:
# the row says the named route was skipped.
t_sign_cc_not_enumerated_is_labelled() {
    ccsrc cc_noenum
    STUB_ENUM='[]' CC_NAME=m15-abcd-e1s0 SIGNERS=a0000000 sign_send spend cHNi < /dev/null || return 1
    awk -F'\t' '$3=="sign:spend" && $6=="ok" && $7 ~ /not enumerated as a Coldcard/ && $7 ~ /a0000000/' "$WORK/results.tsv" | grep -q .
}
# r1 M6: a missing/broken CC_PY (no JSON) falls back to hwi, labelled.
cc_nojson_check() { # mode: one source per test (run.sh cd's relative to $0)
    ccsrc "cc_nojson_$1"
    STUB_CC=$1 STUB_ENUM=$cc_enum CC_NAME=m15-abcd-e1s0 SIGNERS=a0000000 sign_send spend cHNi < /dev/null || return 1
    [ -e "$T/hwi-cc_nojson_$1" ] || { echo "$1: hwi not used"; return 1; }
    awk -F'\t' '$3=="sign:spend" && $6=="ok" && $7 ~ /^hwi/ && $7 ~ /cc_named_sign/' "$WORK/results.tsv" | grep -q . || { echo "$1: route not labelled"; return 1; }
}
t_sign_cc_py_empty_output_falls_back_to_hwi() { cc_nojson_check empty; }
t_sign_cc_py_garbage_output_falls_back_to_hwi() { cc_nojson_check garbage; }
# r1 N4: only the device's "Miniscript wallet not found" means "unknown name".
t_sign_cc_other_not_found_error_is_a_refusal() {
    ccsrc cc_othernf
    out=$( (STUB_CC=othernotfound STUB_ENUM=$cc_enum CC_NAME=m15-abcd-e1s0 SIGNERS=a0000000 sign_send spend cHNi < <(printf '\n')) 2>&1) && return 1
    [ ! -e "$T/hwi-cc_othernf" ] && awk -F'\t' '$3=="sign:spend" && $6=="refused"' "$WORK/results.tsv" | grep -q .
}
# r2 m2 / r1 M4 / M7: the register pause says SD only, and to delete an earlier enrollment of
# the policy; wallets already on the device are listed first.
t_register_pause_warns_about_earlier_enrollments() {
    ccsrc cc_regwarn
    pause() { echo "PAUSE: $*"; }   # read -p prints its prompt only on a terminal
    out=$( (STUB_CC_LIST='{"wallets": ["old-name", "m15-zz"]}' STUB_ENUM=$cc_enum FPS=a0000000 MEMBERS=0:0 stage_register < <(printf '\nok\nnote\n')) 2>&1) || { echo "$out"; return 1; }
    grep -q "old-name" <<<"$out" && grep -q "m15-zz" <<<"$out" && grep -qi "delete" <<<"$out" && grep -q "SD only" <<<"$out"
}
t_register_warns_when_the_name_is_taken() {
    ccsrc cc_regdup
    # a first register writes the member's file, which fixes its name
    (STUB_ENUM=$cc_enum FPS=a0000000 MEMBERS=0:0 stage_register < <(printf '\nok\nnote\n')) >/dev/null 2>&1 || return 1
    local n; n=$(cc_name_for 0 0); [ -n "$n" ] || return 1
    out=$( (STUB_CC_LIST="{\"wallets\": [\"$n\"]}" STUB_ENUM=$cc_enum FPS=a0000000 MEMBERS=0:0 stage_register < <(printf '\nok\nnote\n')) 2>&1) || { echo "$out"; return 1; }
    grep -q "already enrolled" <<<"$out"
}
t_register_survives_a_failing_wallet_listing() {
    ccsrc cc_reglistfail
    out=$( (STUB_CC_LIST='not json' STUB_ENUM=$cc_enum FPS=a0000000 MEMBERS=0:0 stage_register < <(printf '\nok\nnote\n')) 2>&1) || { echo "$out"; return 1; }
    grep -q "could not list" <<<"$out"
}
# The Coldcard file is built from mr's --as descriptor text (rust-miniscript's
# sugared form, e.g. tv:older), with the device-form keys from --as policy:
# Coldcard 6.6.1X has no bare 0/1 terminals (miniscript.py:875-900).
no_bare_01() { ! grep -qE ',[01][),]' "$1"; }
t_cc_file_sugared_wrapper_has_no_bare_01() {
    src cc_sugar
    STUB_MR_MEMBER=tsugar mr member mr1abc --as policy > "$D/reg/policy-1-1.txt"
    STUB_MR_MEMBER=tsugar mr member mr1abc --as descriptor > "$D/reg/desc-1-1.txt"
    STUB_GDI=1 coldcard_file 1 1 >/dev/null 2>&1 || return 1
    local f="$D/reg/coldcard-1-1.txt"
    no_bare_01 "$f" && grep -qF 'tv:older(3)' "$f" \
      && grep -qF "pk([a0000000/270028'/1'/0']tpubDA/<6;7>/*)" "$f" && grep -qF "pkh([b0000000/270028'/1'/1']tpubDB/<6;7>/*)" "$f" \
      && ! grep -qE 'tpubC[AB]' "$f" && grep -qE '#abcd1234$' "$f"
}
# r1 I-1: a descriptor text that cannot be converted (wrong chain, no receive
# line, an unmapped key) stops the run; it never falls back to the 0/1 spelling.
t_cc_file_bad_descriptor_dies() {
    src cc_sugar_bad
    STUB_MR_MEMBER=tsugar mr member mr1abc --as policy > "$D/reg/policy-1-1.txt"
    local bad
    for bad in 'receive: wsh(andor(pk([a0000000/270028h/1h/0h]tpubCA/8/*),tv:older(3),and_v(v:pkh([b0000000/270028h/1h/1h]tpubCB/8/*),after(1325536))))#x' \
               'change: wsh(pk([a0000000/270028h/1h/0h]tpubCA/7/*))#x' \
               'receive: wsh(andor(pk([c0000000/270028h/1h/0h]tpubCA/6/*),tv:older(3),and_v(v:pkh([b0000000/270028h/1h/1h]tpubCB/6/*),after(1325536))))#x'; do
        echo "$bad" > "$D/reg/desc-1-1.txt"; rm -f "$D/reg/coldcard-1-1.txt"
        ( STUB_GDI=1 coldcard_file 1 1 ) >/dev/null 2>&1 && return 1
        [ ! -e "$D/reg/coldcard-1-1.txt" ] || return 1
    done
}
# r2 I-r2-1: Core rejects the converted (sugared) text but parses the policy
# text: stop; never write the BIP 388 / policy 0/1 spelling instead.
t_cc_file_core_rejects_sugared_dies() {
    src cc_sugar_rej
    STUB_MR_MEMBER=tsugar mr member mr1abc --as policy > "$D/reg/policy-1-1.txt"
    STUB_MR_MEMBER=tsugar mr member mr1abc --as descriptor > "$D/reg/desc-1-1.txt"
    rm -f "$D/reg/coldcard-1-1.txt"
    ( STUB_GDI=1 STUB_GDI_REJECT=tv:older coldcard_file 1 1 ) >/dev/null 2>&1 && return 1
    [ ! -e "$D/reg/coldcard-1-1.txt" ]
}
# sugared-review r1 M-1: a wrong key in a seat derives another address: the run stops.
t_cc_file_address_mismatch_dies() {
    src cc_sugar_addr
    cc_sugar_inputs
    out=$( (STUB_GDI=1 STUB_DERIVE_DIFF=1 coldcard_file 1 1) 2>&1) && return 1
    grep -q "receive 0" <<<"$out" && [ ! -e "$D/reg/coldcard-1-1.txt" ]
}
cc_sugar_inputs() { # tsugar policy and descriptor files (not mr's current output); no stale output
    STUB_MR_MEMBER=tsugar mr member mr1abc --as policy > "$D/reg/policy-1-1.txt"
    STUB_MR_MEMBER=tsugar mr member mr1abc --as descriptor > "$D/reg/desc-1-1.txt"
    rm -f "$D/reg/coldcard-1-1.txt"
}
# r1 M-2: if Core cannot parse the policy text, the sugared text is not checked: stop.
t_cc_file_unchecked_sugared_dies() {
    src cc_sugar_unchk
    cc_sugar_inputs
    out=$( (STUB_GDI=1 STUB_GDI_REJECT='v:older(3),1' coldcard_file 1 1) 2>&1) && return 1
    grep -q "cannot check" <<<"$out" && [ ! -e "$D/reg/coldcard-1-1.txt" ]
}
# r1 M-3 / r2 m-r2-1: the BIP 388 text and the policy's 0/1 spelling are written only with a warning.
t_cc_file_bip388_fallback_warns() {
    src cc_sugar_388
    cc_sugar_inputs
    out=$( (coldcard_file 1 1) 2>&1) || { echo "$out"; return 1; }   # Core parses nothing
    grep -q "WARNING.*BIP 388" <<<"$out" && grep -q '^template: ' "$D/reg/coldcard-1-1.txt"
}
t_cc_file_policy_spelling_warns() {
    src cc_sugar_pol
    cc_sugar_inputs; rm -f "$D/reg/desc-1-1.txt"
    out=$( (STUB_GDI=1 coldcard_file 1 1) 2>&1) || { echo "$out"; return 1; }
    grep -q "WARNING.*0/1" <<<"$out" && [ -s "$D/reg/coldcard-1-1.txt" ]
}
# r2 m-r2-1: a present but empty descriptor file is an error, not "absent".
t_cc_file_empty_descriptor_file_dies() {
    src cc_sugar_empty
    cc_sugar_inputs; : > "$D/reg/desc-1-1.txt"
    out=$( (STUB_GDI=1 coldcard_file 1 1) 2>&1) && return 1
    grep -q "empty" <<<"$out" && [ ! -e "$D/reg/coldcard-1-1.txt" ]
}
# r2 n-r2-1: a failed run leaves no earlier Coldcard file behind.
t_cc_file_failure_removes_stale_output() {
    src cc_sugar_stale
    cc_sugar_inputs; echo STALE > "$D/reg/coldcard-1-1.txt"
    echo 'receive: wsh(andor(pk([a0000000/270028h/1h/0h]tpubCA/8/*),tv:older(3),and_v(v:pkh([b0000000/270028h/1h/1h]tpubCB/8/*),after(1325536))))#x' > "$D/reg/desc-1-1.txt"
    out=$( (STUB_GDI=1 coldcard_file 1 1) 2>&1) && return 1
    grep -q "receive chain 8" <<<"$out" && [ ! -e "$D/reg/coldcard-1-1.txt" ]
}
# r1 N-1: no key swapped for a device-form record (not tpub): stop, never card-form keys.
t_cc_file_unswapped_keys_die() {
    src cc_sugar_noswap
    cc_sugar_inputs
    local bad
    for bad in 'xpubCA/6/*' "tpubCA/6'/*"; do   # not a tpub record; a hardened chain
        echo "receive: wsh(andor(pk([a0000000/270028h/1h/0h]xpubCA/6/*),tv:older(3),and_v(v:pkh([b0000000/270028h/1h/1h]tpubCB/6/*),after(1325536))))#x" | sed "s#xpubCA/6/\*#$bad#" > "$D/reg/desc-1-1.txt"
        out=$( (STUB_GDI=1 coldcard_file 1 1) 2>&1) && { echo "accepted $bad"; return 1; }
        grep -q "not swapped" <<<"$out" || { echo "$bad: $out"; return 1; }
        [ ! -e "$D/reg/coldcard-1-1.txt" ] || return 1
    done
}
# a 1-of-N / older(1) / after(1) template is not a bare terminal
t_cc_file_one_of_n_does_not_warn() {
    src cc_sugar_oneof
    cc_sugar_inputs
    echo 'receive: wsh(andor(pk([a0000000/270028h/1h/0h]tpubCA/6/*),tv:older(1),and_v(v:multi(1,[b0000000/270028h/1h/1h]tpubCB/6/*,[a0000000/270028h/1h/0h]tpubCA/6/*),after(1))))#x' > "$D/reg/desc-1-1.txt"
    out=$( (STUB_GDI=1 coldcard_file 1 1) 2>&1) || { echo "$out"; return 1; }
    ! grep -q "WARNING" <<<"$out"
}
# r1 N-2: a written file with a bare 0/1 terminal draws a warning (the device refuses it).
t_cc_file_bare_terminal_warns() {
    src cc_sugar_bare
    cc_sugar_inputs
    echo 'receive: wsh(andor(pk([a0000000/270028h/1h/0h]tpubCA/6/*),and_v(v:older(3),1),and_v(v:pkh([b0000000/270028h/1h/1h]tpubCB/6/*),after(1325536))))#x' > "$D/reg/desc-1-1.txt"
    out=$( (STUB_GDI=1 coldcard_file 1 1) 2>&1) || { echo "$out"; return 1; }
    grep -q "WARNING.*bare" <<<"$out"
}
# r3 n-r3-2: the Core-disagrees die names the BIP 388 text, not "the 0/1 spelling" of every template.
t_cc_file_core_rejects_message_names_bip388() {
    src cc_sugar_msg
    cc_sugar_inputs
    out=$( (STUB_GDI=1 STUB_GDI_REJECT=tv:older coldcard_file 1 1) 2>&1) && return 1
    grep -q "refusing to fall back to the BIP 388 text" <<<"$out"
}
# mr's current added wait (older(N), no 0/1 in either text) passes through as is.
t_cc_file_added_wait_current_form() {
    src cc_addwait_now
    STUB_MR_MEMBER=addwait mr member mr1abc --as policy > "$D/reg/policy-1-1.txt"
    STUB_MR_MEMBER=addwait mr member mr1abc --as descriptor > "$D/reg/desc-1-1.txt"
    STUB_GDI=1 coldcard_file 1 1 >/dev/null 2>&1 || return 1
    local f="$D/reg/coldcard-1-1.txt"
    no_bare_01 "$f" && grep -qF "andor(pk([a0000000/270028'/1'/0']tpubDA/<6;7>/*),older(3),and_v(v:pkh([b0000000/270028'/1'/1']tpubDB/<6;7>/*),after(1325536))))#" "$f"   # through the deadline: a wrong after() fails
}
t_register_writes_descriptor_text() {
    ccsrc cc_regdesc
    STUB_GDI=1 STUB_MR_MEMBER=tsugar STUB_ENUM=$cc_enum FPS=a0000000 MEMBERS=1:1 HAND_ARGS= stage_register < <(printf '\nok\nnote\n') >/dev/null 2>&1 || return 1
    grep -q '^receive: ' "$D/reg/desc-1-1.txt" && no_bare_01 "$D/reg/coldcard-1-1.txt" && no_bare_01 "$D/reg/$(cc_name_for 1 1).txt"
}
t_relative_paths_made_absolute() {
    mkdir -p "$T/rel"; echo "@0=x" > "$T/rel/keys.txt"
    ( cd "$T/rel" && WORK=w KEYS_FROM=keys.txt CORE=$T/core MR=$T/mr JADE=$T/jade-stub RUN_SH_SOURCED=1 \
        bash -c "source '$HERE/run.sh'; [[ \$WORK = /* && \$KEYS_FROM = /* ]] && [ -f \"\$KEYS_FROM\" ]" )
}

for t in $(declare -F | awk '$3 ~ /^t_/{print $3}'); do check "$t"; done
echo "$((N-FAILS))/$N passed"
[ "$FAILS" -eq 0 ]
