# NFT test ledger

Collections, NFTs and sales on Hive, worked out by `hivedexd` from the same blocks it already follows. No keys, and
nobody holds the funds: buyers pay the seller, creator and fee accounts directly.

**Off by default.** Turn it on with `HIVEDEX_NFT_TEST=true` (or `--nft-test true`). It follows the test chain,
`hivedex-nft-test`, from Hive block 112,825,000. That is the chain running at https://hivedex.exchange/nft. The real
chain (`hivedex-nft`) can't be turned on yet. It still needs a start block that everyone agrees on.

## What it does to a HiveDEX node

- With it off, nothing runs and `/v1/nft/` doesn't exist.
- With it on, it writes only to its own file, `nft.redb`. It reads the token ledger and never writes to it, so
  HiveDEX's `state_root` and `checkpoint_root` stay the same. If it hits a problem it logs a warning, waits and
  tries again, while HiveDEX carries on.
- It fetches its own copy of each block from the same Hive endpoints with the same quorum, so a node makes about twice
  as many block requests.
- To remove it, turn it off and delete `nft.redb`.

A sale paid in a token is checked against the node's own `TX_RESULTS`. Those are pruned after `HIVEDEX_HISTORY_DAYS`
(7 by default). A node that turns this on after a payment was pruned can't tell whether it went through, so the NFT
ledger stops there and says so instead of guessing. The fix is `HIVEDEX_HISTORY_DAYS=0` and a fresh sync from genesis.

## Compare two nodes

```bash
curl -s http://127.0.0.1:8080/v1/nft/status
curl -s http://127.0.0.1:8080/v1/nft/state-root/BLOCK
```

The same `state_root` at the same block means both worked out the same NFT ledger.

`/v1/status` has `nft_ledger: true` on a node that keeps it, so a node list can show which ones do.

## Code

| File | What's in it |
|---|---|
| `src/ops.rs` | The actions people can post, and the checks on each one |
| `src/chain.rs` | Applying blocks, ownership, fees, fingerprints |
| `src/ledger.rs` | Checking token payments against the engine |
| `../node/src/nft.rs` | Following Hive |
| `../api/src/nft.rs` | The HTTP routes |

## Routes

All under `/v1/nft`, with the same limits as the rest of the API:

| Address | Answer |
|---|---|
| `/status` | How far along it is, its fingerprint, and the fees |
| `/collections`, `/collections/CODE` | Collections. Lists take `?after=` and `?limit=` (100 at most) |
| `/collections/CODE/nfts`, `/nfts/CODE/ID` | NFTs, with what their template gives them filled in |
| `/collections/CODE/templates`, `/collections/CODE/templates/NUMBER` | Templates |
| `/accounts/NAME/nfts` | What an account owns. Here `?after=` is `CODE/ID` |
| `/market` | What's for sale. Takes `?code=`, `?currency=`, `?sort=new`, `low` or `high`, `?offset=` |
| `/activity` | What went through or was refused, and why. Takes one of `?tx=`, `?account=`, `?nft=CODE/ID`, `?code=`, and `?before=SEQ` |
| `/state-root/BLOCK` | Fingerprint after a block |
| `/snapshot` | One fingerprint of the whole ledger right now. Internal listener only |

## Actions

Posted to Hive as `custom_json`, signed with one Active key. `nft.set_fields` can use a Posting key instead.
Up to 50 NFTs per action, and 8 KB. ID: `hivedex-nft`, or `hivedex-nft-test` for testing.

| Action | Who | Fields |
|---|---|---|
| `nft.create` | Whoever paid for the code | `code`, `max_supply` (1 to 1,000,000,000, or `null` for no limit), `royalty_bps` (500 = 5%), `metadata`, `fields` |
| `nft.mint` | Creator or approved minters | `code`, `items`: `to`, `name`, `image`, `image_sha256`, `fields` |
| `nft.transfer` | Owner | `nfts`: `code` and `id`, `to`, `memo` |
| `nft.burn` | Owner | `nfts` |
| `nft.list` | Owner | `nfts`, `price`, such as `10.000 HIVE`, `10.000 HBD` or `500.000000 HASHSCORE` |
| `nft.unlist` | Owner | `nfts` |
| `nft.set_fields` | Creator or the field's editors | `code`, `nfts`: `id` and `fields` |
| `nft.add_field` | Creator | `code`, `name`, `type`, `permanent`, `editors` |
| `nft.set_editors` | Creator | `code`, `name`, `editors` |
| `nft.set_meta` | Creator | `code`, `metadata` |
| `nft.lower_limits` | Creator | `code`, `max_supply`, `royalty_bps` |
| `nft.set_minter` | Creator | `code`, `account`, `allowed` |
| `nft.close_minting` | Creator | `code` |
| `nft.set_currencies` | Creator | `code`, `currencies`, such as `["HIVE", "LIMITLESS"]`, or `null` for all of them |
| `nft.create_template` | Creator, with a fee | `code`, `name`, `image`, `image_sha256`, `fields`, `max_copies` |
| `nft.set_template` | Creator, before the first copy | The same, plus `template` |
| `nft.limit_template` | Creator | `code`, `template`, `max_copies` |
| `nft.mint_template` | Creator or approved minters | `code`, `template`, `items`: `to`, `copies`, `fields` |

Before `nft.create`, pay the creation fee with the memo `hivedex-nft-test:reserve:CODE`: two transfers in one Hive
transaction, as described under "Who gets the fees". `nft.create` can go in that same transaction. The code is held for
1,000 blocks, about 50 minutes.

## Fields

Like Hive Engine data properties. The creator sets them up for the whole collection, up to 32, at creation or later:

```json
"fields": {
  "type":  {"type": "string", "permanent": true},
  "level": {"type": "number", "editors": ["gamebot"]}
}
```

- Types: `number`, `string`, `boolean`. Numbers are whole; put a decimal in a string field.
- A permanent field can be filled in once on each NFT, then never changed.
- The creator can always edit a field that isn't permanent, plus up to 10 editors.
- Names are 1 to 25 letters and digits. `Level` and `level` count as the same name.
- Not included yet: locking tokens inside NFTs, and lending.

## Maximum supply

A collection has a maximum supply, or none (`"max_supply": null`). One without a limit can be given one later with
`nft.lower_limits`. After that it can only go down, never up or away. Leaving `max_supply` out of `nft.create` is
refused. On the test chain this starts at block 112,882,000. Before that every collection needed a maximum of
10,000,000 or less.

## Templates

Set a card up once, then mint copies of it by number. `{"op": "nft.mint_template", "code": "STAR", "template": 123,
"items": [{"to": "pinkfloyd878", "copies": 3}]}` mints three. Templates are optional: `nft.mint` works as before.

- **Fee:** 0.010 HIVE, half to each fee account, in the same Hive transaction as `nft.create_template`. Both transfers
  have the memo `ID:template:CODE`. Two templates in one transaction need twice the fee in each transfer.
- **Limit:** `max_copies`, or leave it out so only the collection's maximum supply applies. It can be lowered, or
  added later, but never raised or removed. Burning a copy doesn't make room for another.
- **Locked after the first copy:** the name, image and fields. Until then the creator can replace them.
- **Fields:** a permanent field in the template is the same on every copy for good. The others are starting values,
  and each copy can change them.
- Each copy knows its `template` and its `copy` number. Its name and image are kept only in the template.

## Sales

A listed NFT can't be sent or burned until it's sold or unlisted. Buying takes two transactions from the buyer:

1. **Reserve:** pay 0.1% of the price (at least 0.001) to the fee account, memo `ID:hold:CODE/NUMBER:PRICE`.
   Nobody else can buy it for the next 60 blocks, about 3 minutes, and the seller can't change it.
   The node then lists, under `listing.hold.payments`, exactly who has to be paid what.
2. **Pay:** one transaction with every one of those payments, each with the memo `ID:buy:CODE/NUMBER`.

**Prices in HiveDEX tokens** work the same, for any token on HiveDEX, from the block after it was created. The
price is written with exactly as many decimals as the token has, and is at least 100 of its smallest unit. Reserving
costs 0.010 HIVE. The payment is one HiveDEX `token.transfer_many` that pays everyone, with the same `buy` memo.
Posting one proves nothing by itself, so the node checks its own token
ledger for whether it went through.

**Choosing currencies:** the creator can say which of HIVE, HBD and HiveDEX tokens the collection's NFTs can be sold for,
and change it at any time. When one is removed, NFTs already listed in it can't be reserved until the owner lists them in
another. A buyer who had already reserved one can still pay.

Templates, any-token prices and choosing currencies start at block 112,874,000 on the test chain. Before that it took
only HASHSCORE and SWAP. A node that updates later reads the NFT chain again from the start by itself.

Never pay before the node shows the reservation: a payment that doesn't match one has already gone to the seller.
A late payment still counts if nobody else has reserved the NFT and the seller hasn't changed the listing.

The market gets 1%, shared as below, the creator gets the royalty, and the seller gets the rest. Nobody has to pay themselves.

## Who gets the fees

| Fee | @hivedex.exchange | @hive-swap.com |
|---|---|---|
| New collection, 50 HIVE | 25 | 25 |
| 1% of each sale | half | half |
| New template, 0.010 HIVE | 0.005 | 0.005 |
| Reserving an NFT, 0.1% | all | |

The payer pays each account directly, so nobody holds the other's money or has to pay it out later. When an amount
can't be halved exactly, the odd smallest unit goes to @hivedex.exchange. An account never has to pay itself.

Creating a collection takes one transaction with both transfers, each with the memo `ID:reserve:CODE`, to
@hivedex.exchange and @hive-swap.com. `/v1/nft/status` shows the accounts and the creation fee that apply right now.

The test chain (`hivedex-nft-test`) charges 0.002 HIVE to create a collection, and has shared its fees since block
112,829,200. Before that it charged 0.001 HIVE, all to @hivedex.exchange.

## Changing a rule

Every rule here decides who owns what, so once the real chain starts a change needs a future activation block, as in
`crates/engine`. Fees are `fees` in `ChainConfig`: add a rule with a future `from_block`, and never edit an old one.
