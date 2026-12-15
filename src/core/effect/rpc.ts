import { Cause, Effect, Exit, Schema } from 'effect'
import type { AppFailure } from '@/bindings'

export class RpcCallError extends Schema.TaggedError<RpcCallError>()('RpcCallError', {
  operation: Schema.String,
  message: Schema.String,
  cause: Schema.Defect(),
}) {}

function isAppFailure(value: unknown): value is AppFailure {
  return Boolean(value && typeof value === 'object' && 'code' in value && typeof value.code === 'string')
}

export function formatFailure(cause: unknown): string {
  if (cause instanceof RpcCallError) return cause.message
  if (isAppFailure(cause)) {
    switch (cause.code) {
      case 'validation':
        return cause.issues.map(issue => issue.message).join('; ') || 'Validation failed'
      case 'conflict':
        return `Revision conflict (current: ${cause.current_revision}). Refresh or merge before saving.`
      case 'notFound':
        return `Not found: ${cause.entity_id}`
      case 'io':
        return cause.operation
      case 'unsupportedFormat':
        return `Unsupported format: ${cause.format_version}`
    }
  }
  if (cause instanceof Error) return cause.message
  return String(cause)
}

export function rpcEffect<A>(operation: string, execute: () => Promise<A>): Effect.Effect<A, RpcCallError> {
  return Effect.tryPromise({
    try: execute,
    catch: cause =>
      new RpcCallError({
        operation,
        message: formatFailure(cause),
        cause,
      }),
  })
}

export async function runRpc<A>(operation: string, execute: () => Promise<A>): Promise<A> {
  const exit = await Effect.runPromiseExit(rpcEffect(operation, execute))
  if (Exit.isSuccess(exit)) return exit.value
  const squashed = Cause.squash(exit.cause)
  throw squashed instanceof Error ? squashed : new Error(formatFailure(squashed))
}
