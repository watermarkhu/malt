// Syntax highlighting for the output of malt and for diffs, on the home page and in the docs.
// Adapted from arbitre (https://github.com/jdx/arbitre), MIT License, Copyright (c) 2026 jdx.
import type { MarkdownOptions } from 'vitepress'

type Language = NonNullable<MarkdownOptions['languages']>[number]
type Transformer = NonNullable<MarkdownOptions['codeTransformers']>[number]

const finding = (severity: string, scope: string) => ({
  match: `^(.+?:\\d+:\\d+) (\\[${severity}\\]) ([A-Z][A-Z0-9_]*)(:) (.*)$`,
  captures: {
    1: { name: 'comment.position.malt-output' },
    2: { name: `${scope}.malt-output` },
    3: { name: 'markup.bold.rule.malt-output' },
    4: { name: 'comment.separator.malt-output' },
  },
})

/**
 * The text output of malt, colored like a terminal shows it. Use it as ```malt-output.
 *
 *   src/compute.m:2:5 [I] NOPTS: Add a semicolon after the statement ...
 */
export const maltOutput: Language = {
  name: 'malt-output',
  scopeName: 'text.malt-output',
  patterns: [
    finding('E', 'keyword.error'),
    finding('W', 'variable.warning'),
    finding('I', 'constant.numeric.info'),
    { match: '^(Found|Fixed) \\d+ issues? in .*$', name: 'markup.bold.summary.malt-output' },
    { match: '^.*?\\.{3,}(Passed)$', captures: { 1: { name: 'entity.name.tag.passed.malt-output' } } },
    { match: '^.*?\\.{3,}(Failed)$', captures: { 1: { name: 'keyword.failed.malt-output' } } },
    { match: '^- .*$', name: 'comment.hook.malt-output' },
    { match: '^\\d+ (fixable|more) with .*$', name: 'comment.hint.malt-output' },
  ],
}

/** Marks the added and removed lines of a ```diff block, so that CSS can color the whole line. */
export const diffLines: Transformer = {
  name: 'malt:diff-lines',
  line(node, line) {
    if (this.options.lang !== 'diff') return
    const text = this.source.split('\n')[line - 1] ?? ''
    if (text.startsWith('+++') || text.startsWith('---')) return
    if (text.startsWith('+')) this.addClassToHast(node, 'diff-line-add')
    else if (text.startsWith('-')) this.addClassToHast(node, 'diff-line-remove')
  },
}
