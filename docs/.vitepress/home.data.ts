// What the home page (theme/components/HomePage.vue) reads from the docs at build time, so that it cannot go stale:
//
//   - the findings of the demo, parsed from the <!-- demo:output --> block of index.md;
//   - the page of each check in those findings, looked up in rules/*.md;
//   - the number of checks, from the generated text of rules.md.
import { readFileSync } from 'node:fs'
import { basename } from 'node:path'

export type Severity = 'error' | 'warning' | 'info'

export interface DemoFinding {
  line: number
  column: number
  /** The length of the token at the position: malt reports where a finding starts, not where it ends. */
  length: number
  severity: Severity
  rule: string
  message: string
  link: string
}

export interface HomeData {
  findings: DemoFinding[]
  checks: number
}

declare const data: HomeData
export { data }

const severities: Record<string, Severity> = { E: 'error', W: 'warning', I: 'info' }

/** The content of the code fence on the line after "<!-- marker -->". */
function demoBlock(md: string, marker: string): string[] {
  const lines = md.split('\n')
  const at = lines.findIndex((l) => l.trim() === `<!-- ${marker} -->`)
  const end = lines.findIndex((l, i) => i > at + 1 && l.startsWith('```'))
  if (at < 0 || end < 0 || !lines[at + 1].startsWith('```')) {
    throw new Error(`home.data.ts: index.md has no <!-- ${marker} --> block`)
  }
  return lines.slice(at + 2, end)
}

export default {
  watch: ['../index.md', '../rules.md', '../rules/*.md'],
  load(files: string[]): HomeData {
    const pages = new Map(
      files.map((f) => [
        /[\\/]rules[\\/][^\\/]+$/.test(f) ? `rules/${basename(f, '.md')}` : basename(f, '.md'),
        readFileSync(f, 'utf8').replace(/\r\n/g, '\n'),
      ]),
    )
    const index = pages.get('index') ?? ''
    const source = demoBlock(index, 'demo:input')

    const findings = demoBlock(index, 'demo:output').flatMap((text): DemoFinding[] => {
      const m = /^[^:]+:(\d+):(\d+) \[([EWI])\] ([A-Z][A-Z0-9_]*): (.*)$/.exec(text)
      if (!m) return []
      const [, line, column, severity, rule, message] = m
      const rest = source[Number(line) - 1]?.slice(Number(column) - 1)
      if (!rest) throw new Error(`home.data.ts: demo:output has a finding outside demo:input: ${text}`)
      const page = [...pages].find(([name, md]) => name.startsWith('rules/') && md.includes(`\n### ${rule}\n`))
      if (!page) throw new Error(`home.data.ts: no page of docs/rules documents ${rule}`)
      return [
        {
          line: Number(line),
          column: Number(column),
          length: /^\w+/.exec(rest)?.[0].length ?? 1,
          severity: severities[severity],
          rule,
          message,
          link: `/${page[0]}#${rule.toLowerCase()}`,
        },
      ]
    })
    if (findings.length === 0) throw new Error('home.data.ts: found no finding in demo:output of index.md')

    const checks = /(\d+) unique check IDs/.exec(pages.get('rules') ?? '')
    if (!checks) throw new Error('home.data.ts: found no check count in rules.md')
    return { findings, checks: Number(checks[1]) }
  },
}
