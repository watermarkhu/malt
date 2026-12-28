<script setup lang="ts">
// The landing page (docs/index.md). The code blocks stay in index.md and fill the slots of this component.
// home.data.ts reads the findings of the demo and the number of checks at build time.
import { computed, onUnmounted, ref } from 'vue'
import { withBase } from 'vitepress'
import { data as home, type Severity } from '../../home.data'

const installCommand = 'uv tool install malt'
const copied = ref<'' | 'hero' | 'cta'>('')
const copyFailed = ref(false)
let copyTimer: ReturnType<typeof setTimeout> | undefined

async function copyInstall(where: 'hero' | 'cta') {
  clearTimeout(copyTimer)
  try {
    await navigator.clipboard.writeText(installCommand)
    copyFailed.value = false
  } catch {
    copyFailed.value = true
  }
  copied.value = where
  copyTimer = setTimeout(() => {
    copied.value = ''
  }, 3000)
}

onUnmounted(() => clearTimeout(copyTimer))

const copyLabel = (where: 'hero' | 'cta') => (copied.value === where && !copyFailed.value ? 'Copied' : 'Copy')
const copyNote = computed(() =>
  copyFailed.value ? 'Select the command to copy it by hand.' : 'Copied to the clipboard.',
)

const tab = ref<'problems' | 'terminal'>('problems')

// The arrow keys move between the two tabs, as in the tabs pattern of WAI-ARIA.
function onTabKey(e: KeyboardEvent) {
  if (e.key !== 'ArrowLeft' && e.key !== 'ArrowRight') return
  e.preventDefault()
  tab.value = tab.value === 'problems' ? 'terminal' : 'problems'
  document.getElementById(`mh-tab-${tab.value}`)?.focus()
}

/** The finding under the pointer or the keyboard focus, which the source highlights. */
const active = ref<number | null>(null)

const severityNames: Record<Severity, string> = { error: 'Error', warning: 'Warning', info: 'Info' }
const severities = Object.keys(severityNames) as Severity[]
const moreSevere = (a: Severity, b: Severity) => severities.indexOf(a) < severities.indexOf(b)

/** The lines that have a finding, with the most severe of their findings. */
const flaggedLines = computed(() => {
  const lines = new Map<number, Severity>()
  for (const f of home.findings) {
    const current = lines.get(f.line)
    if (!current || moreSevere(f.severity, current)) lines.set(f.line, f.severity)
  }
  return [...lines].map(([line, severity]) => ({ line, severity }))
})

const activeLine = computed(() => (active.value === null ? null : home.findings[active.value].line))
const severitiesInDemo = severities.filter((s) => home.findings.some((f) => f.severity === s))
const ruleWidth = Math.max(...home.findings.map((f) => f.rule.length))

const ruleGroups = [
  {
    severity: 'error',
    name: 'Errors',
    text: 'Code that MATLAB refuses to run or that cannot do what it says: syntax errors, broken language rules and likely bugs.',
    pages: [
      ['Syntax errors', '/rules/syntax-errors'],
      ['Language specification', '/rules/language-spec'],
      ['Bugs', '/rules/bugs'],
    ],
  },
  {
    severity: 'warning',
    name: 'Warnings',
    text: 'Code that runs today and bites later: unused and unset variables, removed functions and practices to avoid.',
    pages: [
      ['Unused constructions', '/rules/unused'],
      ['Unset variables', '/rules/unset-variables'],
      ['Compatibility', '/rules/compatibility'],
      ['Good practices', '/rules/good-practices'],
    ],
  },
  {
    severity: 'info',
    name: 'Suggestions',
    text: 'Code that could be faster, clearer or more modern: slow patterns, needless syntax and functions with a better replacement.',
    pages: [
      ['Performance', '/rules/performance'],
      ['Readability', '/rules/readability'],
      ['Formatting', '/rules/formatting'],
      ['Suggested improvements', '/rules/suggested-improvements'],
    ],
  },
]
</script>

<template>
  <div class="mh">
    <section class="mh-hero" aria-labelledby="mh-title">
      <div class="mh-hero-copy">
        <h1 id="mh-title">Lint and fix your MATLAB code <span class="mh-gradient">without MATLAB</span></h1>
        <p class="mh-lede">
          malt finds bugs, unused code and slow patterns, and provides automatic fixes when it can. By default, it reports what MATLAB
          R2026b's Code Analyzer reports. Run it fast in git-hooks and CI before initializing MATLAB.
        </p>
        <div class="mh-actions">
          <a class="malt-button malt-button-brand" :href="withBase('/getting-started/quickstart')">Get started <span aria-hidden="true">→</span></a>
          <a class="malt-button" :href="withBase('/playground')">Try the playground</a>
        </div>
        <div id="install" class="mh-install">
          <span class="mh-prompt" aria-hidden="true">$</span>
          <code>{{ installCommand }}</code>
          <button type="button" aria-label="Copy the command that installs malt with uv" @click="copyInstall('hero')">
            {{ copyLabel('hero') }}
          </button>
        </div>
        <p class="mh-install-note" role="status">
          <template v-if="copied === 'hero'">{{ copyNote }}</template>
          <template v-else>
            Install with uv, or with pipx, pip or Cargo.
            <a :href="withBase('/getting-started/installation')">All methods →</a>
          </template>
        </p>
      </div>

      <div class="malt-window malt-window-dark mh-demo">
        <div class="malt-window-bar">
          <span class="malt-dots" aria-hidden="true"><i></i><i></i><i></i></span>
          <span class="malt-window-title">analyze.m</span>
          <div class="mh-tabs" role="tablist" aria-label="What malt reports for analyze.m" @keydown="onTabKey">
            <button
              id="mh-tab-problems"
              type="button"
              role="tab"
              class="mh-tab"
              aria-controls="mh-panel-problems"
              :aria-selected="tab === 'problems'"
              :tabindex="tab === 'problems' ? 0 : -1"
              @click="tab = 'problems'"
            >
              Problems <span class="mh-count">{{ home.findings.length }}</span>
            </button>
            <button
              id="mh-tab-terminal"
              type="button"
              role="tab"
              class="mh-tab"
              aria-controls="mh-panel-terminal"
              :aria-selected="tab === 'terminal'"
              :tabindex="tab === 'terminal' ? 0 : -1"
              @click="tab = 'terminal'"
            >
              Terminal
            </button>
          </div>
        </div>
        <div class="mh-panels">
          <div
            id="mh-panel-problems"
            role="tabpanel"
            aria-labelledby="mh-tab-problems"
            class="mh-problems"
            :class="{ 'is-covered': tab !== 'problems' }"
          >
            <div class="mh-editor">
              <div class="mh-editor-inner">
                <slot name="source" />
                <div class="mh-marks" aria-hidden="true">
                  <span v-if="activeLine !== null" class="mh-band" :style="{ '--l': activeLine }"></span>
                  <span
                    v-for="f in flaggedLines"
                    :key="f.line"
                    class="mh-gutter-dot"
                    :class="`is-${f.severity}`"
                    :style="{ '--l': f.line }"
                  ></span>
                  <span
                    v-for="(f, i) in home.findings"
                    :key="i"
                    class="mh-mark"
                    :class="[`is-${f.severity}`, { 'is-active': active === i }]"
                    :style="{ '--l': f.line, '--c': f.column, '--n': f.length }"
                    @mouseenter="active = i"
                    @mouseleave="active = null"
                  ></span>
                </div>
              </div>
            </div>
            <ol class="mh-findings" :style="{ '--mh-rule-width': ruleWidth }">
              <li
                v-for="(f, i) in home.findings"
                :key="i"
                class="mh-finding"
                :class="[`is-${f.severity}`, { 'is-active': active === i }]"
                @mouseenter="active = i"
                @mouseleave="active = null"
              >
                <span class="mh-finding-dot" :title="severityNames[f.severity]"></span>
                <span class="mh-finding-pos">{{ f.line }}:{{ f.column }}</span>
                <a class="mh-finding-rule" :href="withBase(f.link)" @focus="active = i" @blur="active = null">{{
                  f.rule
                }}</a>
                <span class="mh-finding-msg" :title="f.message">{{ f.message }}</span>
              </li>
            </ol>
          </div>
          <div
            id="mh-panel-terminal"
            role="tabpanel"
            aria-labelledby="mh-tab-terminal"
            class="mh-terminal"
            tabindex="0"
            :hidden="tab !== 'terminal'"
          >
            <p class="mh-term-command"><span aria-hidden="true">$ </span>malt analyze.m</p>
            <slot name="output" />
          </div>
        </div>
        <div class="mh-window-foot">
          <ul class="mh-legend" aria-label="Severities">
            <li v-for="s in severitiesInDemo" :key="s" :class="`is-${s}`">{{ severityNames[s] }}</li>
          </ul>
          <a :href="withBase('/playground')">Try it in the playground →</a>
        </div>
      </div>
    </section>

    <nav class="mh-verbs" aria-label="What malt does">
      <ol>
        <li>
          <a href="#check">
            <span class="mh-verb-name">Check</span>
            <code class="mh-verb-command">malt</code>
            <span class="mh-verb-text">{{ home.checks }} checks for bugs, dead code and slow patterns.</span>
          </a>
        </li>
        <li>
          <a href="#fix">
            <span class="mh-verb-name">Fix</span>
            <code class="mh-verb-command">malt --fix</code>
            <span class="mh-verb-text">Safe fixes are applied for you, the rest only when you ask.</span>
          </a>
        </li>
        <li>
          <a href="#configure">
            <span class="mh-verb-name">Configure</span>
            <code class="mh-verb-command">.malt.toml</code>
            <span class="mh-verb-text">Presets, categories and rules, or the config file of MATLAB.</span>
          </a>
        </li>
        <li>
          <a href="#pre-commit">
            <span class="mh-verb-name">Guard</span>
            <code class="mh-verb-command">git commit</code>
            <span class="mh-verb-text">A gate on every commit, whether you or an agent wrote it.</span>
          </a>
        </li>
      </ol>
    </nav>

    <section id="check" class="mh-section" aria-labelledby="mh-check-title">
      <p class="mh-kicker mh-kicker-command">malt</p>
      <h2 id="mh-check-title">The checks you know from MATLAB</h2>
      <p class="mh-section-lede">
        The check IDs and messages are those of the Code Analyzer. Nearly 800 fixtures with recorded R2026b results
        hold malt to them, and CI compares it with a live <code>checkcode</code>. The docs say
        <a :href="withBase('/verification')">which checks are verified and which are best-effort</a>.
      </p>
      <div class="mh-cards mh-cards-3">
        <article v-for="g in ruleGroups" :key="g.name" class="mh-card" :class="`is-${g.severity}`">
          <h3><span class="mh-card-dot" aria-hidden="true"></span>{{ g.name }}</h3>
          <p>{{ g.text }}</p>
          <ul class="mh-chips" :aria-label="`Rule pages: ${g.name}`">
            <li v-for="[name, link] in g.pages" :key="link">
              <a class="malt-chip" :href="withBase(link)">{{ name }}</a>
            </li>
          </ul>
        </article>
      </div>
      <p class="mh-links">
        <a :href="withBase('/rules')">See every rule →</a>
        <a :href="withBase('/monkeyproof')">The MonkeyProof coding standard →</a>
      </p>
    </section>

    <section id="fix" class="mh-section mh-split" aria-labelledby="mh-fix-title">
      <div class="mh-split-copy">
        <p class="mh-kicker mh-kicker-command">malt --fix</p>
        <h2 id="mh-fix-title">Fixes, not just findings</h2>
        <p class="mh-section-lede">
          <code>malt --fix</code> repairs the findings that have a safe fix, and repeats until nothing changes. What it
          cannot fix, it reports.
        </p>
        <ul class="mh-points">
          <li>Safe fixes keep the meaning of the code.</li>
          <li><code>--unsafe-fixes</code> adds the ones that may change behaviour, such as <code>str2num</code> to <code>str2double</code>.</li>
          <li>A file is rewritten only when something was fixed.</li>
        </ul>
        <a class="mh-more" :href="withBase('/usage/cli#apply-fixes')">How fixes work →</a>
      </div>
      <div class="malt-window malt-window-dark mh-code-window">
        <div class="malt-window-bar">
          <span class="malt-dots" aria-hidden="true"><i></i><i></i><i></i></span>
          <span class="malt-window-title">Terminal</span>
        </div>
        <div class="mh-code mh-diff">
          <p class="mh-term-command"><span aria-hidden="true">$ </span>malt --fix analyze.m</p>
          <slot name="fix" />
          <p class="mh-term-command"><span aria-hidden="true">$ </span>git diff analyze.m</p>
          <slot name="diff" />
        </div>
      </div>
    </section>

    <section id="configure" class="mh-section mh-split" aria-labelledby="mh-configure-title">
      <div class="mh-split-copy">
        <p class="mh-kicker">.malt.toml</p>
        <h2 id="mh-configure-title">As strict as your project</h2>
        <p class="mh-section-lede">
          malt works without a configuration. Add a <code>.malt.toml</code> to pick a preset, turn categories and
          rules up, down or off, and leave files out.
        </p>
        <ul class="mh-points">
          <li>Four presets: <code>mathworks</code>, <code>recommended</code>, <code>all</code> and <code>monkeyproof</code>.</li>
          <li>It also reads MATLAB's own <code>codeAnalyzerConfiguration.json</code>.</li>
          <li><code>--strict-config</code> makes a misspelled rule an error.</li>
        </ul>
        <a class="mh-more" :href="withBase('/configuration')">Every option →</a>
      </div>
      <div class="malt-window malt-window-dark mh-code-window">
        <div class="malt-window-bar">
          <span class="malt-dots" aria-hidden="true"><i></i><i></i><i></i></span>
          <span class="malt-window-title">Terminal</span>
        </div>
        <div class="mh-code">
          <p class="mh-term-command"><span aria-hidden="true">$ </span>cat .malt.toml</p>
          <slot name="config" />
          <p class="mh-term-command"><span aria-hidden="true">$ </span>malt analyze.m</p>
          <slot name="configured" />
        </div>
      </div>
    </section>

    <section id="pre-commit" class="mh-section mh-split" aria-labelledby="mh-pre-commit-title">
      <div class="mh-split-copy">
        <p class="mh-kicker mh-kicker-command">git commit</p>
        <h2 id="mh-pre-commit-title">Your agent writes the code. The hook checks it.</h2>
        <p class="mh-section-lede">
          Coding agents write more code than anyone can read line by line. A pre-commit hook lints all of it, at the
          moment when a mistake is still cheap to fix.
        </p>
        <ul class="mh-points">
          <li>A prompt is a request. A hook runs on every commit, whatever the agent remembers.</li>
          <li>A blocked commit names the line, the rule and the reason, so the agent can fix it and try again.</li>
          <li>Safe fixes are applied without spending a model call on a missing semicolon.</li>
          <li>Reviewers get to read for design and correctness, not for lint.</li>
        </ul>
        <a class="mh-more" :href="withBase('/usage/pre-commit')">Set up pre-commit, prek or hk →</a>
      </div>
      <div class="malt-window malt-window-dark mh-code-window">
        <div class="malt-window-bar">
          <span class="malt-dots" aria-hidden="true"><i></i><i></i><i></i></span>
          <span class="malt-window-title">Terminal</span>
        </div>
        <div class="mh-code">
          <p class="mh-term-command"><span aria-hidden="true">$ </span>git commit -m "Add average"</p>
          <slot name="blocked" />
          <p class="mh-term-command mh-term-comment"># the agent removes the unused line and stages the file</p>
          <p class="mh-term-command"><span aria-hidden="true">$ </span>git commit -m "Add average"</p>
          <slot name="passed" />
        </div>
      </div>
    </section>

    <section id="automate" class="mh-section mh-split" aria-labelledby="mh-automate-title">
      <div class="mh-split-copy">
        <p class="mh-kicker">Integrations</p>
        <h2 id="mh-automate-title">And again in CI</h2>
        <p class="mh-section-lede">
          A local hook can be skipped, a required check cannot. The malt action annotates the changed lines of a pull request and writes a job summary. It needs no install
          step and no MATLAB on the runner.
        </p>
        <ul class="mh-points">
          <li><a :href="withBase('/usage/ci-cd')">GitLab</a> gets a Code Quality report from <code>--output gitlab</code>.</li>
          <li><a :href="withBase('/usage/wasm')">malt-wasm</a> runs the linter in the browser and in Node.js.</li>
        </ul>
        <a class="mh-more" :href="withBase('/usage/github-action')">The GitHub Action →</a>
      </div>
      <div class="malt-window malt-window-dark mh-code-window">
        <div class="malt-window-bar">
          <span class="malt-dots" aria-hidden="true"><i></i><i></i><i></i></span>
          <span class="malt-window-title">.github/workflows/lint.yml</span>
        </div>
        <div class="mh-code"><slot name="ci" /></div>
      </div>
    </section>

    <section id="path-index" class="mh-section mh-split" aria-labelledby="mh-index-title">
      <div class="mh-split-copy">
        <p class="mh-kicker">malt-index</p>
        <h2 id="mh-index-title">Read your MATLAB path from Python</h2>
        <p class="mh-section-lede">
          <code>malt-index</code> resolves functions, classes and packages the way MATLAB does, and reads their
          signatures, arguments and docstrings. Use it to build documentation and tools.
        </p>
        <ul class="mh-points">
          <li>Nothing is evaluated: every value is read from the source.</li>
          <li>The same library is a <a :href="withBase('/api/rust')">Rust crate</a>.</li>
        </ul>
        <a class="mh-more" :href="withBase('/api/')">The path index →</a>
      </div>
      <div class="malt-window malt-window-dark mh-code-window">
        <div class="malt-window-bar">
          <span class="malt-dots" aria-hidden="true"><i></i><i></i><i></i></span>
          <span class="malt-window-title">signature.py</span>
        </div>
        <div class="mh-code"><slot name="index" /></div>
      </div>
    </section>

    <section class="mh-cta" aria-labelledby="mh-cta-title">
      <h2 id="mh-cta-title">Try it on your code</h2>
      <p>One command installs it. Without arguments, <code>malt</code> lints the current folder and everything below it.</p>
      <div class="mh-install">
        <span class="mh-prompt" aria-hidden="true">$</span>
        <code>{{ installCommand }}</code>
        <button type="button" aria-label="Copy the command that installs malt with uv" @click="copyInstall('cta')">
          {{ copyLabel('cta') }}
        </button>
      </div>
      <p class="mh-install-note" role="status">
        <template v-if="copied === 'cta'">{{ copyNote }}</template>
        <template v-else>
          Install with uv, or with pipx, pip or Cargo.
          <a :href="withBase('/getting-started/installation')">All methods →</a>
        </template>
      </p>
      <div class="mh-actions">
        <a class="malt-button malt-button-brand" :href="withBase('/getting-started/quickstart')">Get started <span aria-hidden="true">→</span></a>
        <a class="malt-button" :href="withBase('/rules')">Browse the rules</a>
        <a class="malt-button" href="https://github.com/watermarkhu/malt">GitHub</a>
      </div>
    </section>
  </div>
</template>
