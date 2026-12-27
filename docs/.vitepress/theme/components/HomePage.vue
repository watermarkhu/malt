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
        <p class="mh-eyebrow"><span class="mh-eyebrow-dot" aria-hidden="true"></span>MATLAB linter, written in Rust</p>
        <h1 id="mh-title">Lint and fix your MATLAB code <span class="mh-gradient">without MATLAB</span></h1>
        <p class="mh-lede">
          malt finds bugs, unused code and slow patterns, and fixes what it can. By default it reports what MATLAB
          R2026b's Code Analyzer reports, from one fast binary that needs no license.
        </p>
        <div class="mh-actions">
          <a class="mh-button mh-button-brand" :href="withBase('/getting-started/quickstart')">Get started <span aria-hidden="true">→</span></a>
          <a class="mh-button" :href="withBase('/playground')">Try the playground</a>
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

      <div class="mh-window mh-demo">
        <div class="mh-window-bar">
          <span class="mh-dots" aria-hidden="true"><i></i><i></i><i></i></span>
          <span class="mh-window-title">analyze.m</span>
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
              <a :href="withBase(link)">{{ name }}</a>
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
      <div class="mh-window mh-code-window">
        <div class="mh-window-bar">
          <span class="mh-dots" aria-hidden="true"><i></i><i></i><i></i></span>
          <span class="mh-window-title">Terminal</span>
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
      <div class="mh-window mh-code-window">
        <div class="mh-window-bar">
          <span class="mh-dots" aria-hidden="true"><i></i><i></i><i></i></span>
          <span class="mh-window-title">Terminal</span>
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
      <div class="mh-window mh-code-window">
        <div class="mh-window-bar">
          <span class="mh-dots" aria-hidden="true"><i></i><i></i><i></i></span>
          <span class="mh-window-title">Terminal</span>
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
      <div class="mh-window mh-code-window">
        <div class="mh-window-bar">
          <span class="mh-dots" aria-hidden="true"><i></i><i></i><i></i></span>
          <span class="mh-window-title">.github/workflows/lint.yml</span>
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
      <div class="mh-window mh-code-window">
        <div class="mh-window-bar">
          <span class="mh-dots" aria-hidden="true"><i></i><i></i><i></i></span>
          <span class="mh-window-title">signature.py</span>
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
        <a class="mh-button mh-button-brand" :href="withBase('/getting-started/quickstart')">Get started <span aria-hidden="true">→</span></a>
        <a class="mh-button" :href="withBase('/rules')">Browse the rules</a>
        <a class="mh-button" href="https://github.com/watermarkhu/malt">GitHub</a>
      </div>
    </section>
  </div>
</template>

<style>
/* Adapted from the landing page of arbitre (https://github.com/jdx/arbitre), MIT License, Copyright (c) 2026 jdx. */
.mh {
  --mh-max: 1152px;
  --mh-gutter: 24px;
  --mh-border: var(--vp-c-divider);
  --mh-error: #d02f35;
  --mh-warning: #b45309;
  --mh-info: #1f6fd1;

  overflow-x: clip;
}

.dark .mh {
  --vp-c-brand-1: #64b5f6;
  --vp-c-brand-soft: rgba(100, 181, 246, 0.16);
  --mh-error: #ff7b7b;
  --mh-warning: #f5b544;
  --mh-info: #6aa8ff;
}

.mh .is-error {
  --mh-group: var(--mh-error);
}

.mh .is-warning {
  --mh-group: var(--mh-warning);
}

.mh .is-info {
  --mh-group: var(--mh-info);
}

.mh :not(pre) > code {
  padding: 0.1em 0.35em;
  border-radius: 4px;
  background: var(--vp-code-bg);
  color: var(--vp-code-color);
  font-family: var(--vp-font-family-mono);
  font-size: 0.86em;
  white-space: nowrap;
}

/* Hero */

.mh-hero {
  position: relative;
  isolation: isolate;
  display: grid;
  gap: 48px;
  max-width: var(--mh-max);
  margin: 0 auto;
  padding: 40px var(--mh-gutter) 56px;
}

.mh-hero::before {
  content: "";
  position: absolute;
  z-index: -1;
  inset: -96px -30% auto;
  height: 720px;
  background:
    radial-gradient(42% 46% at 72% 42%, rgba(25, 118, 210, 0.2), transparent 70%),
    radial-gradient(30% 34% at 12% 8%, rgba(245, 127, 23, 0.12), transparent 70%);
  pointer-events: none;
}

.dark .mh-hero::before {
  background:
    radial-gradient(42% 46% at 72% 42%, rgba(25, 118, 210, 0.13), transparent 70%),
    radial-gradient(30% 34% at 12% 8%, rgba(245, 127, 23, 0.2), transparent 70%);
}

@media (min-width: 960px) {
  .mh-hero {
    grid-template-columns: minmax(0, 1fr) minmax(0, 1.06fr);
    align-items: center;
    gap: 56px;
    padding: 64px var(--mh-gutter) 80px;
  }
}

.mh-eyebrow {
  display: inline-flex;
  align-items: center;
  gap: 10px;
  margin: 0 0 22px;
  padding: 5px 14px 5px 10px;
  border: 1px solid var(--mh-border);
  border-radius: 999px;
  background: var(--vp-c-bg);
  color: var(--vp-c-text-2);
  font-size: 13px;
  font-weight: 500;
  line-height: 20px;
}

.mh-eyebrow-dot {
  width: 8px;
  height: 8px;
  border-radius: 50%;
  background: var(--vp-c-brand-1);
  box-shadow: 0 0 0 4px var(--vp-c-brand-soft);
}

.mh-hero h1 {
  margin: 0;
  color: var(--vp-c-text-1);
  font-size: clamp(38px, 4.9vw, 56px);
  font-weight: 750;
  line-height: 1.04;
  letter-spacing: -0.035em;
  text-wrap: balance;
}

.mh-gradient {
  background: linear-gradient(110deg, #0d47a1 0%, #1976d2 50%, #f57f17 100%);
  -webkit-background-clip: text;
  background-clip: text;
  color: transparent;
}

.dark .mh-gradient {
  background-image: linear-gradient(110deg, #64b5f6 0%, #90caf9 45%, #ffb74d 100%);
}

.mh-lede {
  max-width: 34em;
  margin: 22px 0 0;
  color: var(--vp-c-text-2);
  font-size: 18px;
  line-height: 1.65;
}

.mh-actions {
  display: flex;
  flex-wrap: wrap;
  gap: 12px;
  margin-top: 30px;
}

.mh-button {
  display: inline-flex;
  align-items: center;
  gap: 8px;
  height: 44px;
  padding: 0 20px;
  border: 1px solid var(--mh-border);
  border-radius: 10px;
  background: var(--vp-c-bg);
  color: var(--vp-c-text-1);
  font-size: 15px;
  font-weight: 600;
  white-space: nowrap;
  transition:
    border-color 0.2s,
    color 0.2s,
    background-color 0.2s;
}

.mh-button:hover {
  border-color: var(--vp-c-brand-1);
  color: var(--vp-c-brand-1);
}

.mh-button-brand,
.mh-button-brand:hover {
  border-color: var(--vp-button-brand-bg);
  background: var(--vp-button-brand-bg);
  color: var(--vp-button-brand-text);
}

.mh-button-brand:hover {
  border-color: var(--vp-button-brand-hover-bg);
  background: var(--vp-button-brand-hover-bg);
}

.mh-install {
  display: flex;
  align-items: center;
  gap: 12px;
  max-width: 400px;
  margin-top: 24px;
  padding: 6px 6px 6px 16px;
  border: 1px solid var(--mh-border);
  border-radius: 10px;
  background: var(--vp-c-bg-soft);
  font-family: var(--vp-font-family-mono);
  font-size: 14px;
}

.mh .mh-install code {
  flex: 1;
  min-width: 0;
  padding: 0;
  overflow-x: auto;
  background: none;
  color: var(--vp-c-text-1);
  font-size: inherit;
  white-space: nowrap;
}

.mh-prompt {
  color: var(--vp-c-brand-1);
  user-select: none;
}

.mh-install button {
  flex: none;
  min-width: 64px;
  padding: 6px 12px;
  border: 1px solid var(--mh-border);
  border-radius: 7px;
  background: var(--vp-c-bg);
  color: var(--vp-c-text-2);
  font-family: var(--vp-font-family-base);
  font-size: 13px;
  font-weight: 500;
  transition:
    border-color 0.2s,
    color 0.2s;
}

.mh-install button:hover {
  border-color: var(--vp-c-brand-1);
  color: var(--vp-c-brand-1);
}

.mh-install-note {
  min-height: 20px;
  margin: 10px 0 0;
  color: var(--vp-c-text-3);
  font-size: 13px;
  line-height: 20px;
}

.mh-install-note a {
  color: var(--vp-c-brand-1);
  font-weight: 500;
  white-space: nowrap;
}

/* Windows: an editor or a terminal, dark in both themes */

.mh-window {
  --mh-error: #ff7b7b;
  --mh-warning: #f5b544;
  --mh-info: #6aa8ff;
  --mh-win-bg: #0f141c;
  --mh-win-bar: #161d28;
  --mh-win-line: rgba(255, 255, 255, 0.08);
  --mh-win-text: #e3e8ef;
  --mh-win-muted: #8d98a8;

  display: flex;
  flex-direction: column;
  min-width: 0;
  overflow: hidden;
  border: 1px solid #1e2733;
  border-radius: 14px;
  background: var(--mh-win-bg);
  color: var(--mh-win-text);
  box-shadow:
    0 1px 0 rgba(255, 255, 255, 0.06) inset,
    0 28px 56px -24px rgba(8, 28, 58, 0.5),
    0 12px 24px -16px rgba(8, 28, 58, 0.35);
}

.dark .mh-window {
  border-color: #263142;
  box-shadow:
    0 1px 0 rgba(255, 255, 255, 0.05) inset,
    0 28px 64px -24px rgba(0, 0, 0, 0.8);
}

.mh-window-bar {
  display: flex;
  align-items: center;
  gap: 12px;
  min-height: 44px;
  padding: 0 8px 0 14px;
  border-bottom: 1px solid var(--mh-win-line);
  background: var(--mh-win-bar);
}

.mh-dots {
  display: flex;
  flex: none;
  gap: 6px;
}

.mh-dots i {
  width: 10px;
  height: 10px;
  border-radius: 50%;
  background: rgba(255, 255, 255, 0.16);
}

.mh-window-title {
  min-width: 0;
  overflow: hidden;
  color: var(--mh-win-muted);
  font-family: var(--vp-font-family-mono);
  font-size: 12.5px;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.mh-tabs {
  display: flex;
  flex: none;
  gap: 2px;
  margin-left: auto;
  padding: 3px;
  border-radius: 8px;
  background: rgba(255, 255, 255, 0.05);
}

.mh-tab {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  padding: 3px 10px;
  border-radius: 6px;
  color: var(--mh-win-muted);
  font-size: 12.5px;
  font-weight: 500;
  line-height: 20px;
  transition:
    background-color 0.2s,
    color 0.2s;
}

.mh-tab:hover {
  color: var(--mh-win-text);
}

.mh-tab[aria-selected="true"] {
  background: rgba(255, 255, 255, 0.1);
  color: var(--mh-win-text);
}

.mh-count {
  padding: 0 6px;
  border-radius: 999px;
  background: rgba(245, 181, 68, 0.16);
  color: #f8cd80;
  font-size: 11px;
  font-weight: 600;
  line-height: 16px;
}

/* Code in a window: the blocks of index.md, colored with the dark theme of Shiki in both themes of the site */

.mh .mh-window .vp-code span {
  color: var(--shiki-dark, inherit);
  font-weight: var(--shiki-dark-font-weight, inherit);
}

.mh-window div[class*="language-"] {
  position: relative;
  margin: 0;
  background: transparent;
}

.mh-window div[class*="language-"] > .lang {
  display: none;
}

.mh-window pre {
  margin: 0;
  padding: 0;
  background: transparent !important;
}

.mh-window code {
  display: block;
  width: max-content;
  min-width: 100%;
  font-family: var(--vp-font-family-mono);
}

.mh-window div[class*="language-"] > button.copy {
  position: absolute;
  top: -6px;
  right: 10px;
  z-index: 2;
  width: 34px;
  height: 34px;
  border: 1px solid var(--mh-win-line);
  border-radius: 6px;
  background: var(--mh-win-bar) var(--vp-icon-copy) 50% / 18px no-repeat;
  opacity: 0;
  cursor: pointer;
  transition: opacity 0.2s;
}

.mh-window div[class*="language-"]:hover > button.copy,
.mh-window div[class*="language-"] > button.copy:focus,
.mh-window div[class*="language-"] > button.copy.copied {
  opacity: 1;
}

.mh-window div[class*="language-"] > button.copy.copied {
  background-image: var(--vp-icon-copied);
}

.mh-term-command {
  margin: 0 0 6px;
  color: var(--mh-win-text);
  font-family: var(--vp-font-family-mono);
  font-size: 12.5px;
  line-height: 1.7;
}

.mh-term-command span {
  color: #64b5f6;
  user-select: none;
}

/* The demo: the workflow with its findings marked, and the list of findings */

.mh-panels {
  position: relative;
}

.mh-problems.is-covered {
  visibility: hidden;
}

.mh-editor {
  --mh-fs: 13px;
  --mh-lh: 1.75;
  --mh-pad-x: 24px;
  --mh-pad-y: 14px;
  --mh-num: 2ch;
  --mh-num-gap: 18px;

  overflow-x: auto;
  border-bottom: 1px solid var(--mh-win-line);
}

.mh-editor-inner {
  position: relative;
  width: max-content;
  min-width: 100%;
}

.mh-editor div[class*="language-"] > button.copy,
.mh-terminal div[class*="language-"] > button.copy {
  display: none;
}

.mh-editor pre {
  padding: var(--mh-pad-y) 0;
  overflow: visible;
}

.mh-editor code {
  padding: 0 var(--mh-pad-x);
  font-size: var(--mh-fs);
  line-height: var(--mh-lh);
  counter-reset: mh-line;
}

.mh-editor .line::before {
  content: counter(mh-line);
  counter-increment: mh-line;
  display: inline-block;
  width: var(--mh-num);
  margin-right: var(--mh-num-gap);
  color: var(--mh-win-muted);
  opacity: 0.55;
  text-align: right;
}

.mh-marks {
  position: absolute;
  inset: 0;
  font-family: var(--vp-font-family-mono);
  font-size: var(--mh-fs);
  line-height: var(--mh-lh);
  pointer-events: none;
}

.mh-band,
.mh-mark,
.mh-gutter-dot {
  position: absolute;
  top: calc(var(--mh-pad-y) + (var(--l) - 1) * var(--mh-lh) * 1em);
  height: calc(var(--mh-lh) * 1em);
}

.mh-band {
  left: 0;
  right: 0;
  background: rgba(255, 255, 255, 0.05);
}

.mh-gutter-dot {
  left: 10px;
  width: 6px;
  height: 6px;
  margin-top: calc((var(--mh-lh) * 1em - 6px) / 2);
  border-radius: 50%;
  background: var(--mh-group);
}

.mh-mark {
  left: calc(var(--mh-pad-x) + var(--mh-num) + var(--mh-num-gap) + (var(--c) - 1) * 1ch);
  width: calc(var(--n) * 1ch);
  border-radius: 3px;
  pointer-events: auto;
  transition: background-color 0.15s;
}

.mh-mark::after {
  content: "";
  position: absolute;
  right: 0;
  bottom: 0;
  left: 0;
  height: 4px;
  background: var(--mh-group);
  -webkit-mask: url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' width='6' height='4'%3E%3Cpath d='M0 3.2 1.5 1 3 3.2 4.5 1 6 3.2' fill='none' stroke='%23000' stroke-width='1.2'/%3E%3C/svg%3E")
    0 0 / 6px 4px repeat-x;
  mask: url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' width='6' height='4'%3E%3Cpath d='M0 3.2 1.5 1 3 3.2 4.5 1 6 3.2' fill='none' stroke='%23000' stroke-width='1.2'/%3E%3C/svg%3E")
    0 0 / 6px 4px repeat-x;
}

.mh-mark.is-active {
  background: color-mix(in srgb, var(--mh-group) 22%, transparent);
}

.mh-findings {
  margin: 0;
  padding: 8px 0;
  list-style: none;
  font-size: 13px;
  line-height: 20px;
}

/* The columns are measured in the monospace font of the position and the rule */
.mh-finding {
  display: grid;
  grid-template-columns: 8px 5ch calc(var(--mh-rule-width) * 1ch) minmax(0, 1fr);
  align-items: center;
  gap: 12px;
  padding: 4px 18px;
  font-family: var(--vp-font-family-mono);
  font-size: 12.5px;
  transition: background-color 0.15s;
}

.mh-finding.is-active {
  background: rgba(255, 255, 255, 0.05);
}

.mh-finding-dot {
  width: 8px;
  height: 8px;
  border-radius: 50%;
  background: var(--mh-group);
}

.mh-finding-pos {
  color: var(--mh-win-muted);
  text-align: right;
}

.mh-finding-rule {
  color: var(--mh-group);
  font-weight: 500;
  white-space: nowrap;
}

.mh-finding-rule:hover {
  text-decoration: underline;
}

.mh-finding-msg {
  overflow: hidden;
  color: var(--mh-win-text);
  font-family: var(--vp-font-family-base);
  font-size: 13px;
  opacity: 0.8;
  text-overflow: ellipsis;
  white-space: nowrap;
}

@media (max-width: 639px) {
  .mh-finding {
    grid-template-columns: 8px auto minmax(0, 1fr);
    row-gap: 0;
  }

  .mh-finding-msg {
    grid-column: 2 / -1;
  }
}

.mh-terminal {
  position: absolute;
  inset: 0;
  overflow: auto;
  padding: 14px 18px;
}

.mh-terminal pre {
  white-space: pre-wrap;
  overflow-wrap: anywhere;
}

.mh-terminal code {
  width: auto;
  font-size: 12.5px;
  line-height: 1.7;
}

.mh-window-foot {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 8px 16px;
  padding: 10px 18px;
  border-top: 1px solid var(--mh-win-line);
  background: var(--mh-win-bar);
  font-size: 12.5px;
}

.mh-window-foot a {
  color: #90caf9;
  font-weight: 500;
}

.mh-window-foot a:hover {
  text-decoration: underline;
}

.mh-legend {
  display: flex;
  flex-wrap: wrap;
  gap: 14px;
  margin: 0;
  padding: 0;
  color: var(--mh-win-muted);
  list-style: none;
}

.mh-legend li::before {
  content: "";
  display: inline-block;
  width: 8px;
  height: 8px;
  margin-right: 7px;
  border-radius: 50%;
  background: var(--mh-group);
}

/* What malt does, each a link to its section */

.mh-verbs {
  max-width: var(--mh-max);
  margin: 0 auto;
  padding: 0 var(--mh-gutter);
}

.mh-verbs ol {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 1px;
  margin: 0;
  padding: 0;
  overflow: hidden;
  border: 1px solid var(--mh-border);
  border-radius: 14px;
  background: var(--mh-border);
  list-style: none;
}

@media (max-width: 479px) {
  .mh-verbs ol {
    grid-template-columns: minmax(0, 1fr);
  }
}

@media (min-width: 960px) {
  .mh-verbs ol {
    grid-template-columns: repeat(4, minmax(0, 1fr));
  }
}

.mh-verbs li {
  background: var(--vp-c-bg);
}

.mh-verbs a {
  display: block;
  height: 100%;
  padding: 20px 22px 22px;
  transition: background-color 0.2s;
}

.mh-verbs a:hover {
  background: var(--vp-c-bg-soft);
}

.mh-verb-name {
  display: block;
  color: var(--vp-c-text-1);
  font-size: 22px;
  font-weight: 700;
  line-height: 1.2;
  letter-spacing: -0.02em;
  transition: color 0.2s;
}

.mh-verb-name::after {
  content: " →";
  color: var(--vp-c-brand-1);
  opacity: 0;
  transition: opacity 0.2s;
}

.mh-verbs a:hover .mh-verb-name {
  color: var(--vp-c-brand-1);
}

.mh-verbs a:hover .mh-verb-name::after {
  opacity: 1;
}

.mh .mh-verb-command {
  display: inline-block;
  margin-top: 10px;
  padding: 2px 8px;
  border-radius: 6px;
  background: var(--vp-c-brand-soft);
  color: var(--vp-c-brand-1);
  font-size: 12.5px;
  font-weight: 500;
  line-height: 20px;
}

.mh-verb-text {
  display: block;
  margin-top: 10px;
  color: var(--vp-c-text-2);
  font-size: 14px;
  line-height: 1.5;
}

/* Sections */

.mh-section {
  max-width: var(--mh-max);
  margin: 0 auto;
  padding: 88px var(--mh-gutter) 0;
}

.mh-kicker {
  margin: 0 0 12px;
  color: var(--vp-c-brand-1);
  font-family: var(--vp-font-family-mono);
  font-size: 12.5px;
  font-weight: 600;
  letter-spacing: 0.08em;
  line-height: 20px;
  text-transform: uppercase;
}

/* A section that is named after its command */
.mh-kicker-command {
  font-size: 13.5px;
  letter-spacing: 0;
  text-transform: none;
}

.mh-kicker-command::before {
  content: "$ ";
  opacity: 0.6;
}

.mh-section h2,
.mh-cta h2 {
  margin: 0;
  color: var(--vp-c-text-1);
  font-size: clamp(28px, 3.6vw, 40px);
  font-weight: 700;
  line-height: 1.12;
  letter-spacing: -0.028em;
  text-wrap: balance;
}

.mh-section-lede {
  max-width: 44em;
  margin: 16px 0 0;
  color: var(--vp-c-text-2);
  font-size: 17px;
  line-height: 1.65;
}

.mh-section a:not(.mh-button) {
  color: var(--vp-c-brand-1);
}

.mh-section a:not(.mh-button):hover {
  text-decoration: underline;
}

.mh-section-lede a {
  font-weight: 500;
}

.mh-cards {
  display: grid;
  gap: 16px;
  margin-top: 40px;
}

@media (min-width: 960px) {
  .mh-cards-3 {
    grid-template-columns: repeat(3, minmax(0, 1fr));
  }
}

.mh-card {
  display: flex;
  flex-direction: column;
  gap: 16px;
  padding: 26px;
  border: 1px solid var(--mh-border);
  border-radius: 14px;
  background: var(--vp-c-bg-soft);
}

.mh-card h3 {
  display: flex;
  align-items: center;
  gap: 10px;
  margin: 0;
  color: var(--vp-c-text-1);
  font-size: 19px;
  font-weight: 650;
  line-height: 1.3;
}

.mh-card-dot {
  width: 10px;
  height: 10px;
  border-radius: 50%;
  background: var(--mh-group);
  box-shadow: 0 0 0 4px color-mix(in srgb, var(--mh-group) 18%, transparent);
}

.mh-card p {
  margin: 0;
  color: var(--vp-c-text-2);
  font-size: 15px;
  line-height: 1.65;
}

.mh-chips {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
  margin: 0;
  padding: 0;
  list-style: none;
}

.mh .mh-chips a {
  display: inline-block;
  padding: 1px 8px;
  border: 1px solid color-mix(in srgb, var(--mh-group) 28%, transparent);
  border-radius: 6px;
  background: color-mix(in srgb, var(--mh-group) 9%, transparent);
  color: var(--mh-group);
  font-family: var(--vp-font-family-mono);
  font-size: 12px;
  font-weight: 500;
  line-height: 22px;
}

.mh .mh-chips a:hover {
  border-color: var(--mh-group);
  text-decoration: none;
}

.mh-card-link,
.mh-more {
  margin-top: auto;
  font-size: 14.5px;
  font-weight: 600;
}

.mh-more {
  display: inline-block;
  margin-top: 24px;
}

/* A text and a window side by side */

.mh-split {
  display: grid;
  gap: 40px;
  align-items: center;
}

@media (min-width: 960px) {
  .mh-split {
    grid-template-columns: minmax(0, 0.85fr) minmax(0, 1.15fr);
    gap: 56px;
  }

}

.mh-points {
  margin: 20px 0 0;
  padding: 0;
  list-style: none;
}

.mh-points li {
  position: relative;
  margin-top: 10px;
  padding-left: 26px;
  color: var(--vp-c-text-2);
  font-size: 15px;
  line-height: 1.6;
}

.mh-points li::before {
  content: "";
  position: absolute;
  top: 0.45em;
  left: 2px;
  width: 12px;
  height: 7px;
  border-bottom: 2px solid var(--vp-c-brand-1);
  border-left: 2px solid var(--vp-c-brand-1);
  transform: rotate(-45deg);
}

.mh-code {
  padding: 16px 0 18px;
}

.mh-code > .mh-term-command {
  padding: 0 18px;
}

.mh-code pre {
  padding: 0 18px;
  overflow-x: auto;
}

.mh-code code {
  font-size: 12.5px;
  line-height: 1.7;
}

.mh-diff .line {
  display: inline-block;
  box-sizing: border-box;
  min-width: calc(100% + 36px);
  margin: 0 -18px;
  padding: 0 18px;
}

.mh-diff .line.diff-line-add {
  background: rgba(46, 160, 67, 0.16);
}

.mh-diff .line.diff-line-remove {
  background: rgba(248, 81, 73, 0.15);
}

.mh-window-note {
  margin: 0;
  padding: 10px 18px;
  border-top: 1px solid var(--mh-win-line);
  background: var(--mh-win-bar);
  color: var(--mh-win-muted);
  font-size: 12.5px;
}

.mh-links {
  display: flex;
  flex-wrap: wrap;
  gap: 8px 28px;
  margin: 28px 0 0;
  font-size: 14.5px;
  font-weight: 600;
}

/* Closing call to action */

.mh-cta {
  position: relative;
  isolation: isolate;
  max-width: calc(var(--mh-max) - 2 * var(--mh-gutter));
  margin: 96px auto;
  padding: 56px 16px;
  overflow: hidden;
  border: 1px solid var(--mh-border);
  border-radius: 20px;
  background: var(--vp-c-bg-soft);
  text-align: center;
}

@media (max-width: 1199px) {
  .mh-cta {
    margin: 96px var(--mh-gutter);
  }
}

.mh-cta::before {
  content: "";
  position: absolute;
  z-index: -1;
  inset: 0;
  background: radial-gradient(60% 80% at 50% 0%, rgba(25, 118, 210, 0.16), transparent 70%);
}

.mh-cta > p {
  max-width: 36em;
  margin: 14px auto 0;
  color: var(--vp-c-text-2);
  font-size: 17px;
  line-height: 1.6;
}

.mh-cta .mh-install {
  margin: 28px auto 0;
  text-align: left;
}

@media (max-width: 419px) {
  .mh-install {
    gap: 10px;
    padding-left: 12px;
    font-size: 13px;
  }
}

.mh-cta .mh-install-note {
  margin: 10px auto 0;
}

.mh-cta .mh-actions {
  justify-content: center;
}
.mh-code .mh-term-command:not(:first-child) {
  margin-top: 18px;
}

.mh .mh-term-comment {
  color: var(--mh-win-muted);
}

/* Output wraps, as a terminal does */
.mh-code .language-malt-output pre {
  white-space: pre-wrap;
  overflow-wrap: anywhere;
}

.mh-code .language-malt-output code {
  width: auto;
}
</style>
