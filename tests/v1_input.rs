//! Tests for the `WalletSuite` API v1 prepare-sign input and the review
//! field names.

use serde_json::{json, Value};
use walletsuite_tx_compiler::{
    compile, review, validate, CompilationResult, CompileOptions, PreparedTransaction,
    TxCompilerErrorCode,
};

const TRON_NOW_MS: u64 = 1_710_000_060_000;

/// EIP-1559 signing pre-image of `evm_native("base", 8453)`.
const BASE_UNSIGNED_TX: &str = "0x02f3822105820671843b9aca008448644118825f12940000000000000000000000000000000000000001880de0b6b3a764000080c0";
const BASE_TX_HASH: &str = "0xa60bc224c9f4c82d7288c7adf3196a879e2edae8062af7a9fbf37895b1a9fb85";

fn evm_native(chain: &str, chain_id: u64) -> Value {
    json!({
        "chain": chain,
        "chainId": chain_id,
        "from": "0xd8da6bf26964af9d7eed9e03e53415d37aa96045",
        "to": "0x0000000000000000000000000000000000000001",
        "value": "1000000000000000000",
        "txType": "TRANSFER_NATIVE",
        "nonce": "1649",
        "fee": {
            "mode": "EIP1559",
            "gasLimit": "24338",
            "maxPriorityFeePerGas": "1000000000",
            "maxFeePerGas": "1214529816"
        }
    })
}

fn tron_native() -> Value {
    json!({
        "chain": "tron",
        "from": "41d8da6bf26964af9d7eed9e03e53415d37aa96045",
        "to": "410000000000000000000000000000000000000001",
        "value": "5000000",
        "txType": "TRANSFER_NATIVE",
        "fee": {
            "mode": "TRON",
            "tronBlockHeader": {
                "blockId": "0000000003b8e4b2a1b2c3d4e5f6a7b8c9d0e1f2a3b4c5d6e7f8a9b0c1d2e3f4",
                "number": 62_522_546,
                "timestamp": "2024-03-09T16:00:00Z",
                "version": 30
            }
        }
    })
}

fn compile_input(input: &Value) -> CompilationResult {
    let prepared = validate(input).unwrap();
    compile(&prepared, CompileOptions::new().with_now(TRON_NOW_MS)).unwrap()
}

fn review_json(input: &Value) -> Value {
    let prepared = validate(input).unwrap();
    serde_json::to_value(review(&prepared).unwrap()).unwrap()
}

#[test]
fn compiles_base_with_chain_id_8453() {
    let result = compile_input(&evm_native("base", 8453));
    assert_eq!(result.chain, "base");
    assert_eq!(result.unsigned_tx, BASE_UNSIGNED_TX);
    assert_eq!(result.tx_hash, BASE_TX_HASH);

    let summary = review_json(&evm_native("base", 8453));
    assert_eq!(summary["chain"], "base");
    assert_eq!(summary["chainId"], 8453);
}

#[test]
fn chain_name_does_not_change_bytes() {
    let base = compile_input(&evm_native("base", 8453));
    let renamed = compile_input(&evm_native("any-evm-network", 8453));
    assert_eq!(renamed.chain, "any-evm-network");
    assert_eq!(base.unsigned_tx, renamed.unsigned_tx);
    assert_eq!(base.tx_hash, renamed.tx_hash);
}

#[test]
fn chain_id_selects_the_evm_network() {
    let ethereum = compile_input(&evm_native("ethereum", 1));
    let base = compile_input(&evm_native("ethereum", 8453));
    assert_ne!(ethereum.unsigned_tx, base.unsigned_tx);
}

#[test]
fn review_uses_v1_names() {
    let summary = review_json(&evm_native("base", 8453));
    assert_eq!(summary["value"], "1000000000000000000");
    assert!(summary.get("amount").is_none());
    assert!(summary.get("tokenContract").is_none());
    assert!(summary["fee"].get("baseFeePerGas").is_none());
    assert_eq!(summary["fee"]["estimatedMaxCost"], "29559226661808");
}

#[test]
fn review_leaves_out_fields_without_value() {
    let summary = review_json(&tron_native());
    assert_eq!(
        summary,
        json!({
            "chain": "tron",
            "txType": "TRANSFER_NATIVE",
            "from": "41d8da6bf26964af9d7eed9e03e53415d37aa96045",
            "recipient": "410000000000000000000000000000000000000001",
            "value": "5000000",
            "fee": { "mode": "TRON" }
        })
    );
}

#[test]
fn tron_timestamp_offset_reads_the_same_instant() {
    let mut shifted = tron_native();
    shifted["fee"]["tronBlockHeader"]["timestamp"] = json!("2024-03-09T18:00:00+02:00");

    let utc = validate(&tron_native()).unwrap();
    let offset = validate(&shifted).unwrap();
    let utc_header = utc.fee.tron_block_header.as_ref().unwrap();
    let offset_header = offset.fee.tron_block_header.as_ref().unwrap();
    assert_eq!(utc_header.timestamp, 1_710_000_000_000);
    assert_eq!(offset_header.timestamp, utc_header.timestamp);

    let options = CompileOptions::new().with_now(TRON_NOW_MS);
    let utc_result = compile(&utc, options).unwrap();
    let offset_result = compile(&offset, options).unwrap();
    assert_eq!(utc_result.unsigned_tx, offset_result.unsigned_tx);
}

#[test]
fn tron_fee_limit_is_the_estimated_max_cost() {
    let mut input = tron_native();
    input["fee"]["tronFeeLimit"] = json!("30000000");
    let summary = review_json(&input);
    assert_eq!(summary["fee"]["estimatedMaxCost"], "30000000");
    assert_eq!(summary["fee"]["tronFeeLimit"], "30000000");
}

#[test]
fn accepts_unknown_fields() {
    let mut input = tron_native();
    input["status"] = json!("PREPARED");
    input["fee"]["estimatedFee"] = json!("1100000");
    input["fee"]["tronBlockHeader"]["extra"] = json!({ "any": true });
    let plain = compile_input(&tron_native());
    let extended = compile_input(&input);
    assert_eq!(plain.unsigned_tx, extended.unsigned_tx);
}

#[test]
fn rejects_pre_v1_field_names() {
    let mut input = evm_native("ethereum", 1);
    let value = input.as_object_mut().unwrap().remove("value").unwrap();
    input["valueWei"] = value;
    let err = validate(&input).unwrap_err();
    assert_eq!(err.code, TxCompilerErrorCode::InvalidAmount);

    let mut input = tron_native();
    let fee = input["fee"].as_object_mut().unwrap();
    let header = fee.remove("tronBlockHeader").unwrap();
    fee.insert("rp".to_string(), header);
    let err = validate(&input).unwrap_err();
    assert_eq!(err.code, TxCompilerErrorCode::InvalidBlockHeader);
    assert!(err.message.contains("tronBlockHeader"));
}

#[test]
fn serde_reads_and_writes_the_v1_shape() {
    let prepared: PreparedTransaction = serde_json::from_value(tron_native()).unwrap();
    let header = prepared.fee.tron_block_header.as_ref().unwrap();
    assert_eq!(header.timestamp, 1_710_000_000_000);
    assert!(prepared.chain_id.is_none());

    let written = serde_json::to_value(&prepared).unwrap();
    assert_eq!(written, tron_native());
}

#[test]
fn serde_rejects_epoch_millisecond_timestamp() {
    let mut input = tron_native();
    input["fee"]["tronBlockHeader"]["timestamp"] = json!(1_710_000_000_000_u64);
    assert!(serde_json::from_value::<PreparedTransaction>(input).is_err());
}

#[test]
fn serde_and_validate_compile_the_same_bytes() {
    let input = evm_native("base", 8453);
    let from_serde: PreparedTransaction = serde_json::from_value(input.clone()).unwrap();
    let options = CompileOptions::default();
    let serde_result = compile(&from_serde, options).unwrap();
    assert_eq!(serde_result.unsigned_tx, compile_input(&input).unsigned_tx);
}
