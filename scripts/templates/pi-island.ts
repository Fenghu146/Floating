// floating-adapter-v2-pi fingerprint={{FINGERPRINT}}
// Self-contained Pi extension installed by `node scripts/floating.mjs adapters enable pi`.
// Every failure returns no decision, so Pi must use its own native prompt.
import net from 'node:net'
import { appendFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import path from 'node:path'

const FINGERPRINT = '{{FINGERPRINT}}'
const LOG = path.join(tmpdir(), 'floating-pi-adapter.log')
const PIPE = `\\\\.\\pipe\\floating-${process.env.USERNAME ?? 'unknown'}`
const SESSION_ID = `pi-${process.pid}-${Date.now()}`
const record = (value: unknown): Record<string, unknown> =>
  value && typeof value === 'object' ? (value as Record<string, unknown>) : {}

function log(line: string): void {
  try { appendFileSync(LOG, `${new Date().toISOString()} session=${SESSION_ID} ${line}\n`) } catch { /* logging must not affect fallback */ }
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
const HOOKS = [
  'session_start',
  'agent_start',
  'tool_execution_start',
  'tool_call',
  'tool_result',
  'turn_end',
  'agent_end',
]

function makeEvent(hook: string, payload: unknown, phase: string, attention: string): Event {
  const fields = Object.entries(record(payload))
    .filter(([key]) => ['command', 'path', 'tool', 'name', 'args'].includes(key))
    .map(([k, v]) => ({ k, v: typeof v === 'string' ? v : JSON.stringify(v) }))
  return {
    v: 1,
    id: `pi-${hook}-${now()}-${counter++}`,
    ts: now(),
    source: { kind: 'pi', sessionId: String(record(payload).sessionId ?? SESSION_ID), zone: 'pi', label: 'Pi session' },
    phase,
    attention,
    title: `Pi ${hook.replaceAll('_', ' ')}`,
    fields,
  }
}

const approvalActions = [
  { id: 'allow_once', label: '允许一次', style: 'primary', reply: { behavior: 'allow', scope: 'once' } },
  { id: 'allow_session', label: '本会话允许', style: 'secondary', reply: { behavior: 'allow', scope: 'session' } },
  { id: 'deny', label: '拒绝', style: 'danger', reply: { behavior: 'deny' } },
]

export function decisionToPi(decision: Decision | null): unknown | undefined {
  const behavior = decision?.reply?.behavior
  if (behavior === 'deny') return { block: true }
  if (behavior === 'modify') return { args: {} }
  return undefined
}

export async function handleToolCall(payload: unknown): Promise<unknown | undefined> {
  const event: Event = {
    ...makeEvent('tool_call', payload, 'waiting', 'blocking'),
    actions: approvalActions,
    deadline: now() + 90000,
  }
  const decision = await sendAndWait(event)
  log(`tool_call decision=${decision?.reply?.behavior ?? 'none'}`)
  return decisionToPi(decision)
}

export default function (pi: { on(name: string, handler: (payload: unknown) => Promise<unknown> | unknown): void }) {
  log(`load fingerprint=${FINGERPRINT} pipe=${PIPE} session=${SESSION_ID}`)
  for (const hook of HOOKS) {
    pi.on(hook, (payload) => {
      if (hook === 'tool_call') return handleToolCall(payload)
      const phase = hook.includes('end') ? 'completed' : 'working'
      return sendAndWait(makeEvent(hook, payload, phase, 'none')).then((decision) => {
        log(`${hook} decision=${decision?.reply?.behavior ?? 'none'}`)
        return undefined
      })
    })
  }
}
