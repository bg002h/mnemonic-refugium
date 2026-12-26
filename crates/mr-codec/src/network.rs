//! `--network` and the SLIP-44 coin type it puts in every rebuilt path.

use crate::Error;

/// The chain a card's members are derived for (spec §7 `--network`: "mainnet
/// by default, or signet, testnet, regtest"). It selects the address format,
/// the xpub/tpub serialisation, the tip anchor and the coin type of every
/// rebuilt path.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Network {
    /// Bitcoin mainnet (the default).
    #[default]
    Main,
    /// Signet.
    Signet,
    /// Testnet.
    Testnet,
    /// Regtest.
    Regtest,
}

impl Network {
    /// Every network, in `--network` order.
    pub const ALL: [Network; 4] = [
        Network::Main,
        Network::Signet,
        Network::Testnet,
        Network::Regtest,
    ];

    /// The SLIP-44 coin type in `m/Pr'/coin'/(32·r + i)'` (spec §3: "0 on
    /// mainnet, 1 on signet, testnet and regtest").
    ///
    /// ```
    /// use mr_codec::Network;
    /// let n: Network = "signet".parse().unwrap();
    /// assert_eq!(n.coin_type(), 1);
    /// assert_eq!(Network::default().coin_type(), 0);
    /// ```
    pub fn coin_type(self) -> u32 {
        match self {
            Network::Main => 0,
            Network::Signet | Network::Testnet | Network::Regtest => 1,
        }
    }

    /// The rust-bitcoin network (address format, xpub vs tpub).
    pub fn to_bitcoin(self) -> bitcoin::Network {
        match self {
            Network::Main => bitcoin::Network::Bitcoin,
            Network::Signet => bitcoin::Network::Signet,
            Network::Testnet => bitcoin::Network::Testnet,
            Network::Regtest => bitcoin::Network::Regtest,
        }
    }

    /// The `--network` spelling.
    pub fn as_str(self) -> &'static str {
        match self {
            Network::Main => "main",
            Network::Signet => "signet",
            Network::Testnet => "testnet",
            Network::Regtest => "regtest",
        }
    }

    /// What a printed command adds for this network: nothing on mainnet, the
    /// default, else " --network signet" (errata E119).
    pub(crate) fn off_main_flag(self) -> String {
        match self {
            Network::Main => String::new(),
            _ => format!(" --network {self}"),
        }
    }
}

/// The sibling tools' spelling of mainnet, accepted by `--network` as an alias
/// of `main`.
pub const MAINNET_ALIAS: &str = "mainnet";

impl std::fmt::Display for Network {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

impl std::str::FromStr for Network {
    type Err = Error;

    /// Accepts the four [`Network::as_str`] spellings, plus `mainnet` as an
    /// alias of `main`: md-cli and ms-cli spell it `mainnet`, and the spec's
    /// §7 prose says "mainnet by default". `main` stays the canonical form
    /// (plan D7) and is what [`Network::as_str`] prints (*default*, pinned
    /// for the Go port; FOLLOWUPS `mr-network-mainnet-alias`).
    fn from_str(s: &str) -> Result<Self, Error> {
        if s == MAINNET_ALIAS {
            return Ok(Network::Main);
        }
        Network::ALL
            .into_iter()
            .find(|n| n.as_str() == s)
            .ok_or_else(|| Error::UnknownNetwork(s.to_owned()))
    }
}

/// The network check of a card read on `network` (errata E51 item 10;
/// journeys J1 #4/#12, J3, J5 F12, J7 F11), `given` when `--network` was
/// typed. A card read with no `--network` is a mainnet read (spec §7
/// `--network`, spec PR 35: the purpose number is on the card, so the
/// mainnet gate and the refusal of a card read with `--network` not given
/// are retired). A card with explicit origin paths whose paths all carry
/// one coin type (their second step `0'` or `1'`, spec §3) other than
/// `network`'s is read on `network` all the same, with a warning
/// ([`crate::card::Warning::CoinType`]): the card's paths are kept as
/// written (§3), and §7 leaves a card's network to a seed, a plate or an
/// address checked by the user; a second step `0'` or `1'` need not be a
/// coin type at all (Core's `m/0'/0'/k'`) (review r1-I-2). A hand-out's own
/// rule for a card keyed by its Pubkeys TLV is [`check_tlv_handout`].
pub fn check_card_network(
    card: &crate::card::Card,
    network: Network,
    given: bool,
    rerun: crate::plates::Rerun,
) -> Result<Option<crate::card::Warning>, Error> {
    if card.header.path_convention {
        return Ok(None);
    }
    let paths: Vec<bitcoin::bip32::DerivationPath> =
        crate::card::resolved_paths(card.descriptor())?
            .iter()
            .map(crate::hot::derivation_path)
            .collect();
    Ok(paths_coin(&paths)
        .filter(|coin| *coin != network.coin_type())
        .map(|coin| crate::card::Warning::CoinType {
            coin,
            network,
            given,
            rerun,
        }))
}

/// Spec §7 `--network` (spec PR 35, *default*, review r132 I-1, r133 M-3;
/// spec PR 39, §9 Q47, r147 M-2): a hand-out (`address`, or `member` without
/// `--for-spend`), a `member --for-spend` (whose descriptor a wallet imports
/// to spend) or an `export` (whose descriptors a watch-only wallet imports,
/// inactive, to watch) from a card with the path-convention flag that fills
/// a seat from its Pubkeys TLV is refused when `--network` was not given
/// ([`Error::TlvHandoutNetworkNotGiven`]),
/// before any seat is filled: a TLV entry is chain code ‖ key with no
/// version bytes, and the card records no network, so the default must not
/// choose mainnet for it. A card with explicit paths is not refused (its
/// TLV seats' origins are on the card, and the coin-type warning covers
/// it); `given` passes every card.
pub fn check_tlv_handout(card: &crate::card::Card, given: bool) -> Result<(), Error> {
    if given || !card.header.path_convention {
        return Ok(());
    }
    // Every shape's Pubkeys TLV (spec §3 *Shapes*: each shape carries its
    // own), each entry's local `@j` named by its card seat.
    let mut seats: Vec<u8> = Vec::new();
    for k in 0..card.shape_count() {
        let shape = card.shape(k)?;
        let (d, map) = (shape.descriptor(), shape.seats());
        if let Some(p) = d.tlv.pubkeys.as_ref() {
            seats.extend(
                p.iter()
                    .filter(|(j, _)| *j < d.n)
                    .filter_map(|(j, _)| map.get(usize::from(*j)).copied()),
            );
        }
    }
    seats.sort_unstable();
    seats.dedup();
    if seats.is_empty() {
        return Ok(());
    }
    Err(Error::TlvHandoutNetworkNotGiven { seats })
}

/// The coin type every one of `paths` carries, when they all carry one
/// (their second step `0'` or `1'`, spec §3 L3804).
pub fn paths_coin(paths: &[bitcoin::bip32::DerivationPath]) -> Option<u32> {
    let coins: std::collections::BTreeSet<Option<u32>> =
        paths.iter().map(crate::plates::coin_of).collect();
    match coins.into_iter().collect::<Vec<_>>()[..] {
        [Some(coin)] => Some(coin),
        _ => None,
    }
}

/// The purposes whose second step is a SLIP-44 coin type (BIPs 44, 48, 49,
/// 84, 86, 87 and 352, and the Refugium path convention).
const COIN_PURPOSES: [u32; 8] = [44, 48, 49, 84, 86, 87, 352, crate::layout::PURPOSE_NUMBER];

/// The coin type of a path whose purpose has one (`COIN_PURPOSES`): the path
/// that `md` and `mk` compare with their run's network.
fn purpose_coin(p: &bitcoin::bip32::DerivationPath) -> Option<u32> {
    use bitcoin::bip32::ChildNumber;
    crate::plates::coin_of(p).filter(|_| {
        matches!(p.as_ref().first(), Some(ChildNumber::Hardened { index }) if COIN_PURPOSES.contains(index))
    })
}

/// The end of a printed `md` or `mk` command: the flag without which `md` and
/// `mk` refuse a path of `paths` that carries the coin type `network` does not
/// use, else nothing.
pub fn coin_flag<'a>(
    paths: impl IntoIterator<Item = &'a bitcoin::bip32::DerivationPath>,
    network: bitcoin::NetworkKind,
) -> &'static str {
    let other = u32::from(network.is_mainnet());
    if paths.into_iter().any(|p| purpose_coin(p) == Some(other)) {
        " --accept-coin-type-mismatch"
    } else {
        ""
    }
}

/// The warnings on origin paths that do not all carry one coin type (errata
/// E118): one for each seat, ascending, whose path has a purpose with a coin
/// type (`COIN_PURPOSES`) and the coin type `network` does not use. None
/// when every path carries one coin type, which [`paths_coin`]'s warning says.
pub fn mixed_coin_seats(
    paths: &[bitcoin::bip32::DerivationPath],
    network: Network,
) -> Vec<crate::card::Warning> {
    if paths_coin(paths).is_some() {
        return Vec::new();
    }
    let coin = 1 - network.coin_type();
    (0u8..)
        .zip(paths)
        .filter(|(_, p)| purpose_coin(p) == Some(coin))
        .map(|(seat, _)| crate::card::Warning::CoinTypeSeat {
            seat,
            coin,
            network,
        })
        .collect()
}

/// The SLIP-44 coin type's networks, as the coin-type warnings name them.
pub fn coin_networks(coin: u32) -> &'static str {
    if coin == 0 {
        "mainnet"
    } else {
        "signet, testnet and regtest"
    }
}
