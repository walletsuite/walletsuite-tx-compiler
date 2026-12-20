//! Input and output types for the transaction compiler.
//!
//! The serde layout of [`PreparedTransaction`] is the `data` object of the
//! `WalletSuite` API v1 `POST /api/v1/txs/prepare-sign` answer, and
//! [`TransactionReview`] uses the same field names. Fields without a value
//! are left out of the JSON, never written as `null`.
//!
//! All public structs and enums are marked `#[non_exhaustive]` so that
//! future additions (new tx types, new fee modes, new fee fields) do not
//! force a major version bump. Downstream code must construct these
//! types via serde (`serde_json::from_value`) rather than struct
//! literals, and must use `_ => ...` when matching on enums.

use serde::{Deserialize, Serialize};

/// Fee calculation mode carried by a prepared transaction. It selects the
/// encoder: `EIP1559` and `LEGACY` build an EVM transaction, `TRON` builds
/// a Tron transaction.
#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash, Serialize, Deserialize)]
#[non_exhaustive]
pub enum FeeMode {
    /// Dynamic fee market transactions (EIP-1559, type 2 envelope).
    #[serde(rename = "EIP1559")]
    Eip1559,
    /// Legacy gas-price transactions (type 0 envelope, EIP-155 signed).
    #[serde(rename = "LEGACY")]
    Legacy,
    /// Tron fee structure with fee limit and block reference.
    #[serde(rename = "TRON")]
    Tron,
}

impl FeeMode {
    /// The stable string discriminator used on the wire and in error
    /// messages (`"EIP1559"`, `"LEGACY"`, `"TRON"`).
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Eip1559 => "EIP1559",
            Self::Legacy => "LEGACY",
            Self::Tron => "TRON",
        }
    }
}

/// Intent expressed by the prepared payload.
#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash, Serialize, Deserialize)]
#[non_exhaustive]
pub enum TxType {
    /// Native token transfer (ETH, BNB, TRX, …).
    #[serde(rename = "TRANSFER_NATIVE")]
    TransferNative,
    /// Fungible token transfer (ERC-20 on EVM, TRC-20 on Tron).
    #[serde(rename = "TRANSFER_TOKEN")]
    TransferToken,
}

/// Tron block header from `fee.tronBlockHeader`, used for replay
/// protection and `Transaction.raw_data` construction.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct TronBlockHeader {
    /// Block ID (64 hex characters, no `0x` prefix). Bytes `[8..16]`
    /// become `refBlockHash` in `Transaction.raw_data`.
    pub block_id: String,
    /// Block number. The low 16 bits become `refBlockBytes` in
    /// `Transaction.raw_data`.
    pub number: u64,
    /// Block timestamp in milliseconds since the Unix epoch. In JSON it is
    /// an RFC 3339 date-time with an offset, such as
    /// `"2026-12-01T10:00:00Z"`.
    #[serde(with = "crate::timestamp::rfc3339_millis")]
    pub timestamp: u64,
    /// Parent block hash. Not used in compilation.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parent_hash: Option<String>,
    /// Transaction trie root. Not used in compilation.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tx_trie_root: Option<String>,
    /// Witness (block producer) address. Not used in compilation.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub witness_address: Option<String>,
    /// Block version.
    pub version: u32,
}

/// Mode-discriminated fee parameters. Only the fields of the active mode
/// are read.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct FeeParams {
    /// Active fee mode. It selects the encoder.
    pub mode: FeeMode,
    /// Gas unit limit (EVM only, both EIP-1559 and LEGACY).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gas_limit: Option<String>,
    /// Base fee per gas in wei (EIP-1559 only, informational).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub base_fee_per_gas: Option<String>,
    /// Priority fee (tip) per gas in wei (EIP-1559 only).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_priority_fee_per_gas: Option<String>,
    /// Maximum fee per gas in wei (EIP-1559 only).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_fee_per_gas: Option<String>,
    /// Gas price in wei (LEGACY only).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gas_price: Option<String>,
    /// Tron fee limit in SUN (Tron only, optional).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tron_fee_limit: Option<String>,
    /// Tron block header (required on the Tron path).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tron_block_header: Option<TronBlockHeader>,
}

/// Prepared transaction: the `data` object of the `WalletSuite` API v1
/// `POST /api/v1/txs/prepare-sign` answer.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct PreparedTransaction {
    /// Network id, such as `ethereum`, `base`, `bsc` or `tron`. It is
    /// carried through to the review and the compilation result; the
    /// encoder is selected by `fee.mode`.
    pub chain: String,
    /// Chain ID (EVM only).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub chain_id: Option<i64>,
    /// Sender address.
    pub from: String,
    /// On-envelope recipient address.
    ///
    /// For EVM token transfers this equals `token_contract`; the real recipient
    /// lives inside `data`.
    pub to: String,
    /// Amount in the smallest unit (wei / SUN) as a decimal string.
    pub value: String,
    /// ABI-encoded calldata (EVM token transfers).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<String>,
    /// Intent.
    pub tx_type: TxType,
    /// Token contract address (token transfers only).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub token_contract: Option<String>,
    /// Transaction nonce as a decimal string (EVM only).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub nonce: Option<String>,
    /// Fee parameters.
    pub fee: FeeParams,
}

/// Result of compiling a prepared transaction.
///
/// - For EVM: `unsigned_tx` is the EIP-2718 signing pre-image
///   (`0x02 || rlp([...])` for EIP-1559, `rlp([..., chainId, 0, 0])` for
///   legacy EIP-155). To broadcast after signing, the caller must
///   reconstruct the signed envelope by replacing the zero signature
///   fields — use `alloy_consensus::TxEnvelope` or an equivalent
///   library. `tx_hash` is `keccak256(unsigned_tx)`.
/// - For Tron: `unsigned_tx` is the protobuf-encoded
///   `Transaction.raw_data` bytes. The caller wraps `raw_data` and the
///   signature into the outer `Transaction` message to broadcast.
///   `tx_hash` is `sha256(unsigned_tx)`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct CompilationResult {
    /// Network id from the input `chain`.
    pub chain: String,
    /// Hex-encoded signing pre-image / raw-data bytes (`0x`-prefixed).
    /// See the struct-level docs for per-chain semantics.
    pub unsigned_tx: String,
    /// Hash the caller signs (`0x`-prefixed). keccak256 for EVM,
    /// SHA-256 for Tron.
    pub tx_hash: String,
    /// Metadata about the compilation choices.
    pub metadata: CompilationMetadata,
}

/// Metadata describing how a transaction was compiled.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct CompilationMetadata {
    /// Intent of the compiled transaction.
    pub tx_type: TxType,
    /// Fee mode used for compilation.
    pub fee_mode: FeeMode,
    /// EVM envelope type: `0` for legacy, `2` for EIP-1559.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub evm_tx_type: Option<u8>,
    /// Tron contract type: `1` for `TransferContract`, `31` for
    /// `TriggerSmartContract`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tron_contract_type: Option<u8>,
    /// Tron transaction expiration timestamp in milliseconds.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expiration: Option<u64>,
}

/// Human-reviewable representation of a transaction. Field names follow
/// the `WalletSuite` API v1 prepare-sign answer; fields without a value are
/// left out of the JSON.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct TransactionReview {
    /// Network id from the input `chain`.
    pub chain: String,
    /// Intent.
    pub tx_type: TxType,
    /// Sender address.
    pub from: String,
    /// Decoded recipient (from calldata for EVM token transfers).
    pub recipient: String,
    /// Transfer amount in the smallest unit (decimal string). For EVM
    /// token transfers it is decoded from the calldata.
    pub value: String,
    /// Token contract (token transfers only).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub token_contract: Option<String>,
    /// Transaction nonce (EVM only).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub nonce: Option<String>,
    /// Chain ID (EVM only).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub chain_id: Option<i64>,
    /// Fee summary.
    pub fee: FeeReview,
}

/// Fee summary sized for display to a human reviewer.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct FeeReview {
    /// Active fee mode.
    pub mode: FeeMode,
    /// Estimated maximum fee cost in smallest native units. Left out when
    /// there is no estimate (Tron without `tronFeeLimit`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub estimated_max_cost: Option<String>,
    /// Gas unit limit (EVM only).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gas_limit: Option<String>,
    /// Gas price in wei (LEGACY only).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gas_price: Option<String>,
    /// Maximum fee per gas in wei (EIP-1559 only).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_fee_per_gas: Option<String>,
    /// Priority fee per gas in wei (EIP-1559 only, when set).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_priority_fee_per_gas: Option<String>,
    /// Base fee per gas in wei (EIP-1559 only, when set).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub base_fee_per_gas: Option<String>,
    /// Tron fee limit in SUN (Tron only, when set).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tron_fee_limit: Option<String>,
}

/// Options for [`crate::compile`].
#[derive(Debug, Clone, Copy, Default)]
#[non_exhaustive]
pub struct CompileOptions {
    /// Override wall-clock time (milliseconds since epoch) for Tron
    /// transactions.
    ///
    /// **Callers that require byte-exact reproducibility MUST supply a
    /// value here.** When `None`, Tron `timestamp` and `expiration` fall
    /// back to `SystemTime::now()` and the compiled `unsigned_tx` /
    /// `tx_hash` outputs will vary across calls. EVM compilation is
    /// unaffected — this field is read only on the Tron path.
    pub now: Option<u64>,
}

impl CompileOptions {
    /// Construct a new `CompileOptions` with default values. Preferred
    /// over struct-literal construction so future fields can be added
    /// without breaking callers.
    #[must_use]
    pub const fn new() -> Self {
        Self { now: None }
    }

    /// Set the wall-clock override for Tron compilation. See the `now`
    /// field documentation for reproducibility implications.
    #[must_use]
    pub const fn with_now(mut self, now_ms: u64) -> Self {
        self.now = Some(now_ms);
        self
    }
}
