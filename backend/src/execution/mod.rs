//! Paper execution engine (Phase 4). Will simulate fills against the bonding
//! curve math in `protocol::bonding_curve` (never at the displayed price) with
//! the fee, slippage, delay and failure assumptions in
//! `config::SimulationConfig`. There is no live execution path, by design.
