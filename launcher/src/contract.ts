/**
 * Canonical cross-platform RustCore contract types and epoch helpers.
 * Mirrors `crates/sonora-core/src/contract.rs` and `core/.../RustCore.kt`.
 */
export const CONTRACT_VERSION = 1 as const;

export const CORE_ERROR_CODES = [
  "invalid_input",
  "not_found",
  "unauthorized",
  "network",
  "rate_limited",
  "config",
  "database",
  "provider",
  "cancelled",
  "stale_epoch",
  "unavailable",
  "internal",
] as const;

export type CoreErrorCode = (typeof CORE_ERROR_CODES)[number];

export interface ContractError {
  code: CoreErrorCode;
  message: string;
  retryable: boolean;
  detail?: string;
}

export interface ContractEnvelope<T> {
  v: number;
  ok: boolean;
  data?: T;
  error?: string;
  error_info?: ContractError;
  epoch?: number;
}

export interface ContractDescriptor {
  version: number;
  core_version: string;
  error_codes: CoreErrorCode[];
  supports_epoch: boolean;
  supports_cancel: boolean;
}

export function isRetryableErrorCode(code: CoreErrorCode): boolean {
  return code === "network" || code === "rate_limited" || code === "unavailable";
}

/** Monotonic client-side epoch gate for discarding superseded async results. */
export function createEpochGuard() {
  let current = 0;
  return {
    next(): number {
      current += 1;
      return current;
    },
    current(): number {
      return current;
    },
    isCurrent(epoch: number): boolean {
      return epoch !== 0 && epoch === current;
    },
    reset(): void {
      current += 1;
    },
  };
}
