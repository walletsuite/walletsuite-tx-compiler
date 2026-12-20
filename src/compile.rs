//! Main compilation entry point — dispatches on `fee.mode` to the EVM or
//! Tron compiler.

use crate::error::TxCompilerError;
use crate::evm::compile_evm;
use crate::tron::compile_tron;
use crate::types::{CompilationResult, CompileOptions, FeeMode, PreparedTransaction};

/// Compile a validated prepared transaction into unsigned signer-ready
/// artifacts.
///
/// `fee.mode` selects the encoder: `EIP1559` and `LEGACY` build an EVM
/// transaction, `TRON` builds a Tron transaction.
///
/// The input must have already passed through [`crate::validate`]. Pass
/// `CompileOptions::default()` if no per-call overrides are needed, or
/// use the `CompileOptions::new().with_now(...)` builder to pin the
/// Tron `timestamp` / `expiration` for reproducible output.
pub fn compile(
    prepared: &PreparedTransaction,
    options: CompileOptions,
) -> Result<CompilationResult, TxCompilerError> {
    match prepared.fee.mode {
        FeeMode::Eip1559 | FeeMode::Legacy => compile_evm(prepared),
        FeeMode::Tron => compile_tron(prepared, options),
    }
}
