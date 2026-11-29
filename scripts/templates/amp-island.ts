// floating-adapter-v2-amp fingerprint={{FINGERPRINT}}
// Self-contained Amp plugin installed by `node scripts/floating.mjs adapters enable amp`.
// Every failure returns no decision, so Amp must use its own native prompt.
import net from 'node:net'
import { appendFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import path from 'node:path'

const FINGERPRINT = '{{FINGERPRINT}}'
const LOG = path.join(tmpdir(), 'floating-amp-adapter.log')
const PIPE = `\\\\.\\pipe\\floating-${process.env.USERNAME ?? 'unknown'}`
const record = (value: unknown): Record<string, unknown> =>
  value && typeof value === 'object' ? (value as Record<string, unknown>) : {}

function log(line: string): void {
  try { appendFileSync(LOG, `${new Date().toISOString()} ${line}\n`) } catch { /* logging must not affect fallback */ }
}

type Decision = { outcome?: string; reply?: { behavior?: string; scope?: string } }
type Event = Record<string, unknown>

function sendAndWait(event: Event, timeoutMs = 90000): Promise<Decision | null> {
  const deadline = typeof event.deadline === 'number' ? event.deadline - Date.now() : timeoutMs
  const wait = Math.max(0, Math.min(timeoutMs, deadline))
  if (wait === 0) return Promise.resolve(null)
  return new Promise((resolve) => {
    const socket = net.createConnection(PIPE)
    let settled = false
    let buffer = ''
    const finish = (decision: Decision | null) => {
      if (settled) return
      settled = true
      clearTimeout(timer)
      socket.destroy()
      resolve(decision)
    }
    const timer = setTimeout(() => { log('SKIP decision timeout; native prompt'); finish(null) }, wait)
    socket.setEncoding('utf8')
    socket.on('connect', () => socket.write(`${JSON.stringify(event)}\n`))
    socket.on('data', (chunk: string) => {
      buffer += chunk
      const index = buffer.indexOf('\n')
      if (index < 0) return
      try {
        const decision = JSON.parse(buffer.slice(0, index)) as Decision
        finish(decision.outcome === 'decided' && decision.reply ? decision : null)
      } catch {
        log('SKIP invalid decision envelope; native prompt')
        finish(null)
      }
    })
    socket.on('error', (error) => { log(`SKIP transport ${error.message}; native prompt`); finish(null) })
    socket.on('close', () => finish(null))
  })
}

let counter = 0
const now = () => Date.now()

function sessionId(payload: unknown, ctx: unknown): string {
  const thread = record(ctx).thread as Record<string, unknown> | undefined
  return String(record(payload).sessionId ?? thread?.id ?? record(ctx).sessionId ?? 'amp-unknown')
}

function makeEvent(sourceEvent: string, payload: unknown, ctx: unknown, phase: string, attention: string, title: string): Event {
  const fields = Object.entries(record(payload))
    .filter(([key]) => ['command', 'path', 'tool', 'name', 'input', 'args'].includes(key))
    .map(([k, v]) => ({ k, v: typeof v === 'string' ? v : JSON.stringify(v) }))
  return {
    v: 1,
    id: `amp-${sessionId(payload, ctx)}-${sourceEvent}-${now()}-${counter++}`,
    ts: now(),
    source: { kind: 'amp', sessionId: sessionId(payload, ctx), zone: 'amp', label: String(record(ctx).label ?? 'Amp session') },
    phase,
    attention,
    title,
    fields,
  }
}

const approvalActions = [
  { id: 'allow_once', label: '允许一次', style: 'primary', reply: { behavior: 'allow', scope: 'once' } },
  { id: 'allow_session', label: '本会话允许', style: 'secondary', reply: { behavior: 'allow', scope: 'session' } },
  { id: 'deny', label: '拒绝', style: 'danger', reply: { behavior: 'deny' } },
]

export function decisionToAmp(decision: Decision | null, payload: unknown): unknown | undefined {
  const behavior = decision?.reply?.behavior
  if (behavior === 'allow') return { behavior: 'allow' }
  if (behavior === 'deny') return { behavior: 'reject-and-continue' }
  if (behavior === 'modify') return { behavior: 'modify', updatedInput: record(payload).input }
  return undefined
}

export async function handleToolCall(payload: unknown, ctx: unknown): Promise<unknown | undefined> {
  const event: Event = {
    ...makeEvent('tool.call', payload, ctx, 'waiting', 'blocking', `允许运行 ${String(record(payload).name ?? record(payload).tool ?? 'tool')}？`),
    actions: approvalActions,
    deadline: now() + 90000,
  }
  const decision = await sendAndWait(event)
  log(`tool.call decision=${decision?.reply?.behavior ?? 'none'}`)
  return decisionToAmp(decision, payload)
}

async function report(name: string, payload: unknown, ctx: unknown, phase: string, title: string): Promise<void> {
  const decision = await sendAndWait(makeEvent(name, payload, ctx, phase, 'none', title))
  log(`${name} decision=${decision?.reply?.behavior ?? 'none'}`)
}

export default function (amp: { on(name: string, handler: (payload: unknown, ctx: unknown) => Promise<unknown> | unknown): void }) {
  log(`load fingerprint=${FINGERPRINT} pipe=${PIPE}`)
  amp.on('session.start', (payload, ctx) => report('session.start', payload, ctx, 'working', 'Amp 会话开始'))
  amp.on('agent.start', (payload, ctx) => report('agent.start', payload, ctx, 'working', 'Amp agent 开始'))
  amp.on('tool.call', handleToolCall)
  amp.on('tool.result', (payload, ctx) => report('tool.result', payload, ctx, 'working', 'Amp 工具完成'))
  amp.on('agent.end', (payload, ctx) => report('agent.end', payload, ctx, 'completed', 'Amp agent 完成'))
}
