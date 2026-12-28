// The size of the conformance suite, counted at build time in the files that its tests read, so that the docs
// cannot go stale:
//
//   - fixtures: the list of files (listed_files in crates/malt_cli/tests/common/fixtures.rs);
//   - findings: the findings of MATLAB recorded for them.
import { readFileSync } from 'node:fs'
import { basename } from 'node:path'

/** The counts as text, such as "1,133". */
export interface FixtureData {
  fixtures: string
  findings: string
}

declare const data: FixtureData
export { data }

export default {
  watch: [
    '../../crates/malt_cli/tests/fixtures/matlab_files.txt',
    '../../crates/malt_cli/tests/fixtures/matlab_expected.tsv',
  ],
  load(files: string[]): FixtureData {
    const rows = (name: string): string[] => {
      const file = files.find((f) => basename(f) === name)
      const found = (file ? readFileSync(file, 'utf8') : '')
        .split('\n')
        .map((line) => line.trim())
        .filter((line) => line && !line.startsWith('#'))
      if (found.length === 0) throw new Error(`fixtures.data.ts: ${name} is missing or empty`)
      return found
    }
    const text = (n: number) => n.toLocaleString('en-US')
    return {
      fixtures: text(new Set(rows('matlab_files.txt')).size),
      findings: text(rows('matlab_expected.tsv').length),
    }
  },
}
