import net from 'node:net'

const address = process.env.FLOATING_SOCKET ?? '\\\\.\\pipe\\floating-latency'
const count = Number(process.argv[2] ?? 50)

function sendAndWait(event, timeoutMs = 5000) {
  const started = process.hrtime.bigint()
  return new Promise((resolve) => {
    const socket = net.createConnection(address)
    let settled = false
    let buffer = ''
    let timer
    const finish = (decision) => {
      if (settled) return
      settled = true
      clearTimeout(timer)
      socket.destroy()
      resolve({ decision, micros: Number(process.hrtime.bigint() - started) / 1000 })
    }
    timer = setTimeout(() => finish(null), timeoutMs)
    socket.setEncoding('utf8')
    socket.on('connect', () => socket.write(`${JSON.stringify(event)}\n`))
    socket.on('data', (chunk) => {
      buffer += chunk
      const index = buffer.indexOf('\n')
      if (index < 0) return
      try {
        const parsed = JSON.parse(buffer.slice(0, index))
        finish(parsed.outcome === 'decided' && parsed.reply ? parsed : null)
      } catch { finish(null) }
    })
    socket.on('error', () => finish(null))
    socket.on('close', () => finish(null))
  })
}

const samples = []
for (let i = 0; i < count; i++) {
  const now = Date.now()
  const event = {
    v: 1,
    id: `lat-${now}-${i}`,
    ts: now,
    source: { kind: 'other', sessionId: `fake-lat-${now}-${i}`, zone: 'other', label: 'latency probe' },
    phase: 'waiting',
    attention: 'blocking',
    title: '允许运行 latency probe？',
    fields: [{ k: 'command', v: 'echo latency-probe' }],
    actions: [{ id: 'allow_once', label: '允许一次', style: 'primary', reply: { behavior: 'allow', scope: 'once' } }],
    deadline: now + 5000,
  }
  const result = await sendAndWait(event)
  if (!result.decision) throw new Error(`no decision at sample ${i}`)
  samples.push(result.micros)
}
samples.sort((a, b) => a - b)
const pick = (q) => samples[Math.min(samples.length - 1, Math.floor((samples.length - 1) * q))]
console.log(`ADDRESS ${address}`)
console.log(`SAMPLES n=${samples.length} min_us=${Math.round(samples[0])} median_us=${Math.round(pick(0.5))} p95_us=${Math.round(pick(0.95))} max_us=${Math.round(samples[samples.length - 1])}`)
