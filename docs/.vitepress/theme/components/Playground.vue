<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from 'vue'
import { withBase } from 'vitepress'
import MonacoEditor from './MonacoEditor.vue'

interface Warning {
  rule_id: string
  severity: string
  message: string
  line: number
  column: number
  fix?: unknown
}

// The WebAssembly package is built from the same commit and embedded in the site
// (`mise run build-wasm && mise run serve-local-wasm`, done by the Docs workflow).
const WASM_URL = withBase('/assets/malt-wasm/malt_lib.js')

const EXAMPLES: Record<string, string> = {
  common: `x = 1
for i = 1:10
    results(i) = i * 2
end
disp(results)`,
  prealloc: `% Without preallocation, the array grows inside the loop.
results = [];
for i = 1:1000
    results = [results, i^2];
end

% Preallocate instead: AGROW won't fire.
results = zeros(1, 1000);
for i = 1:1000
    results(i) = i^2;
end`,
  class: `classdef MyClass < handle
    properties
        Value
    end
    methods
        function set.Value(obj, val)
            obj.Value = val;
        end
        function obj = MyClass()
            obj.Value = 0;
        end
    end
end`,
  clean: `function output = compute(input)
    % A well-formed function: semicolons, preallocation, and clear names.
    arguments
        input double
    end
    output = zeros(1, numel(input));
    for idx = 1:numel(input)
        output(idx) = input(idx) * 2;
    end
end`,
}

const loading = ref(true)
const loadError = ref('')
const version = ref('')
const input = ref('')
const warnings = ref<Warning[]>([])
const exampleKey = ref('')

const DEFAULT_TOML = `# malt playground configuration (.malt.toml).
# Everything here is optional; comments-only uses malt's defaults.
# Off by default (uncomment a block to re-enable):
#   code-generation, deployment, system-objects,
#   unsupported, and naming + custom-checks (via the default "mathworks" preset).
# preset = "all" under [lint] turns everything on.
#
# [lint.categories]
# code-generation = "error"
#
# [lint.rules.CODEGEN_ENGINE]
# severity = "error"
`

const tomlInput = ref(DEFAULT_TOML)
const showConfig = ref(false)
const configError = ref('')

const fixDisabled = computed(() => !version.value)
const charCount = computed(() => {
  const len = input.value.length
  return `${len} char${len === 1 ? '' : 's'}`
})
const warningCount = computed(() =>
  warnings.value.length === 0
    ? 'no issues'
    : `${warnings.value.length} issue${warnings.value.length === 1 ? '' : 's'}`,
)

let linter: unknown = null
let debounceTimer: ReturnType<typeof setTimeout> | undefined
let tomlDebounceTimer: ReturnType<typeof setTimeout> | undefined
let wasmMod: Record<string, any> | null = null

// Vite refuses to `import()` files served from `public/` (they're copied as-is
// during build and never pass through the module graph). Bypass Vite's static
// analysis so the browser performs a native dynamic import of the URL instead.
const nativeImport = new Function('url', 'return import(url)') as (
  url: string,
) => Promise<Record<string, any>>

async function loadWasm(): Promise<Record<string, any>> {
  try {
    return await nativeImport(WASM_URL)
  } catch (e) {
    throw new Error(
      `${WASM_URL} is missing. Build it with "mise run build-wasm && mise run serve-local-wasm".`,
    )
  }
}

async function main(): Promise<void> {
  try {
    const mod = await loadWasm()
    await mod.default()
    version.value = mod.Linter.get_version()
    wasmMod = mod
    rebuildLinter()
    input.value = EXAMPLES.common
    lint()
    loading.value = false
  } catch (err) {
    loadError.value = `Failed to load the WebAssembly module: ${(err as Error).message}`
    loading.value = false
  }
}

/// (Re)build the linter from the TOML panel content. Returns false and keeps
/// the previous linter when the TOML is invalid.
function rebuildLinter(): boolean {
  if (!wasmMod) return false
  const text = tomlInput.value.trim()
  try {
    linter = text ? wasmMod.Linter.from_toml(tomlInput.value) : new wasmMod.Linter({})
    configError.value = ''
    return true
  } catch (err) {
    configError.value = `Invalid .malt.toml: ${typeof err === 'string' ? err : (err as Error).message}`
    return false
  }
}

function onTomlChange(): void {
  clearTimeout(tomlDebounceTimer)
  tomlDebounceTimer = setTimeout(() => {
    if (rebuildLinter()) lint()
  }, 600)
}

function resetToml(): void {
  tomlInput.value = DEFAULT_TOML
  if (rebuildLinter()) lint()
}

function lint(): void {
  if (!linter) return
  warnings.value = JSON.parse((linter as any).check(input.value, null))
}

function onInput(): void {
  clearTimeout(debounceTimer)
  debounceTimer = setTimeout(lint, 300)
}

function applyFixes(): void {
  if (!linter) return
  input.value = (linter as any).fix(input.value, null)
  lint()
}

function clearAll(): void {
  input.value = ''
  exampleKey.value = ''
  lint()
}

function loadExample(): void {
  if (exampleKey.value && EXAMPLES[exampleKey.value]) {
    input.value = EXAMPLES[exampleKey.value]
    lint()
  }
}

onMounted(main)
onBeforeUnmount(() => {
  clearTimeout(debounceTimer)
  clearTimeout(tomlDebounceTimer)
})
</script>

<template>
  <div id="malt-playground">
    <div v-if="loading" class="pg-status">Loading malt-wasm…</div>
    <div v-else-if="loadError" class="pg-status pg-error is-error">{{ loadError }}</div>

    <template v-else>
      <div class="pg-toolbar">
        <span class="pg-version">malt v{{ version }}</span>
        <div class="pg-toolbar-right">
          <select v-model="exampleKey" class="malt-button malt-button-small pg-select" @change="loadExample">
            <option value="">Load an example…</option>
            <option value="common">Common issues</option>
            <option value="prealloc">Loop preallocation</option>
            <option value="class">Class design</option>
            <option value="clean">Clean document</option>
          </select>
          <button class="malt-button malt-button-small malt-button-brand" :disabled="fixDisabled" @click="applyFixes">
            Fix all
          </button>
          <button class="malt-button malt-button-small" @click="clearAll">Clear</button>
        </div>
      </div>

      <div class="pg-config">
        <button class="malt-button malt-button-small pg-config-toggle" @click="showConfig = !showConfig">
          {{ showConfig ? '▾' : '▸' }} .malt.toml configuration
        </button>
        <div v-if="showConfig" class="malt-window pg-config-body">
          <MonacoEditor
            v-model="tomlInput"
            language="toml"
            min-height="220px"
            @change="onTomlChange"
          />
          <div class="pg-config-footer">
            <span v-if="configError" class="pg-config-error is-error">{{ configError }}</span>
            <span v-else class="pg-meta">Applied automatically</span>
            <button class="malt-button malt-button-small" @click="resetToml">Reset</button>
          </div>
        </div>
      </div>

      <div class="pg-panels">
        <div class="malt-window pg-panel">
          <div class="malt-window-bar">
            <span class="malt-window-title">MATLAB input</span>
            <span class="pg-meta">{{ charCount }}</span>
          </div>
          <MonacoEditor v-model="input" language="matlab" @change="onInput" />
        </div>
        <div class="malt-window pg-panel">
          <div class="malt-window-bar">
            <span class="malt-window-title">Warnings</span>
            <span class="pg-meta">{{ warningCount }}</span>
          </div>
          <div class="pg-results">
            <div v-if="warnings.length === 0" class="pg-empty">No issues found</div>
            <div
              v-for="(w, i) in warnings"
              :key="`${w.line}:${w.column}:${w.rule_id}:${i}`"
              class="pg-finding"
              :class="`is-${w.severity.toLowerCase()}`"
            >
              <div class="pg-finding-header">
                <span class="pg-rule">{{ w.rule_id || 'unknown' }}</span>
                <span class="malt-chip">{{ w.severity }}</span>
                <span class="pg-location">Line {{ w.line }}:{{ w.column }}</span>
                <span v-if="w.fix" class="pg-fix">auto-fix</span>
              </div>
              <div class="pg-finding-message">{{ w.message }}</div>
            </div>
          </div>
        </div>
      </div>
    </template>
  </div>
</template>

<style scoped>
/* The layout only: the buttons, windows, chips and colors are in ../styles */
#malt-playground {
  margin-top: 1rem;
}

.pg-status {
  padding: 1rem;
  border: 1px solid var(--malt-win-border);
  border-radius: var(--malt-radius-small);
  background: var(--malt-win-bg);
  color: var(--malt-win-muted);
  font-size: 14px;
  text-align: center;
}

.pg-error {
  border-color: var(--malt-severity);
  background: color-mix(in srgb, var(--malt-severity) 9%, transparent);
  color: var(--malt-severity);
}

.pg-toolbar {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  margin-bottom: 12px;
}

.pg-toolbar-right {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 8px;
}

.pg-version,
.pg-meta,
.pg-location {
  color: var(--malt-win-muted);
  font-family: var(--vp-font-family-mono);
  font-size: 12.5px;
}

/* A select has its own arrow, which needs the appearance of the browser */
.pg-select {
  appearance: auto;
  font-family: inherit;
  cursor: pointer;
}

.pg-config {
  margin-bottom: 12px;
}

.pg-config-toggle {
  width: 100%;
  font-family: var(--vp-font-family-mono);
}

.pg-config-body {
  margin-top: 8px;
}

.pg-config-footer {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  padding: 8px 14px;
  border-top: 1px solid var(--malt-win-line);
  background: var(--malt-win-bar);
}

.pg-config-error {
  color: var(--malt-severity);
  font-size: 13px;
}

.pg-panels {
  display: grid;
  gap: 16px;
}

@media (min-width: 769px) {
  .pg-panels {
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }
}

.pg-panel {
  min-height: 460px;
}

.pg-panel .malt-window-bar {
  justify-content: space-between;
  padding-right: 14px;
}

.pg-monaco {
  flex: 1;
}

/* Monaco sets these from its theme: give the editor the background of the window it is in */
.pg-monaco :deep(.monaco-editor) {
  --vscode-editor-background: var(--malt-win-bg) !important;
  --vscode-editorGutter-background: var(--malt-win-bg) !important;
}

.pg-results {
  flex: 1;
  min-height: 360px;
  padding: 8px 0;
  overflow-y: auto;
}

.pg-finding {
  padding: 8px 14px;
  border-left: 3px solid var(--malt-severity);
}

.pg-finding + .pg-finding {
  border-top: 1px solid var(--malt-win-line);
}

.pg-finding-header {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 4px 10px;
}

.pg-rule {
  color: var(--malt-severity);
  font-family: var(--vp-font-family-mono);
  font-size: 12.5px;
  font-weight: 600;
}

.pg-fix {
  margin-left: auto;
  color: var(--vp-c-brand-1);
  font-size: 12.5px;
  font-weight: 500;
}

.pg-finding-message {
  margin-top: 4px;
  font-size: 13.5px;
  line-height: 1.5;
}

.pg-empty {
  display: flex;
  align-items: center;
  justify-content: center;
  height: 100%;
  min-height: 200px;
  color: var(--malt-win-muted);
  font-size: 14px;
}
</style>
