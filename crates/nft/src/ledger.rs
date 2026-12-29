//! Checks token payments against this node's own HiveDEX ledger.

use crate::{ChainError, TokenLedger};
use hivedex_engine::{Engine, EngineError};

impl From<EngineError> for ChainError {
    fn from(e: EngineError) -> Self {
        ChainError::Storage(format!("token ledger: {e}"))
    }
}

impl TokenLedger for Engine {
    fn went_through(&self, block_num: u64, tx_id: &str, op_index: u32) -> Result<bool, ChainError> {
        if self.synced_block()? < block_num {
            return Err(ChainError::LedgerBehind(block_num));
        }
        // The engine records every token op, whether it went through or was refused. No record
        // means it was pruned (`HIVEDEX_HISTORY_DAYS`), and guessing would fork the NFT ledger.
        let results = self.get_tx_results(tx_id)?.unwrap_or_default();
        let ours = results.iter().find(|r| r.block_num == block_num && r.op_index == op_index);
        ours.map(|r| r.ok).ok_or(ChainError::HistoryGone(block_num))
    }

    fn decimals(&self, block_num: u64, symbol: &str) -> Result<Option<u8>, ChainError> {
        if self.synced_block()? < block_num {
            return Err(ChainError::LedgerBehind(block_num));
        }
        // A token's decimals never change and tokens are never removed, so it doesn't matter how far
        // ahead this ledger is.
        let token = self.get_token(symbol)?;
        Ok(token.filter(|t| t.created_block < block_num).map(|t| t.precision))
    }
}
