---
layout: page
sidebar: false
title: An ultra-fast linter for MATLAB
description: malt finds bugs, unused code and slow patterns in MATLAB code and fixes what it can. It is written in Rust, needs no MATLAB, and reports what MATLAB R2026b's Code Analyzer reports.
---

<!--
The page is drawn by .vitepress/theme/components/HomePage.vue, and the code blocks below fill its slots.
.vitepress/home.data.ts reads the findings of the demo:output block to mark them in the demo:input block.

The blocks are real output. When a message or the output format changes, save demo:input as analyze.m and rerun:

  demo:output  malt analyze.m
  fix, diff    malt --fix analyze.m (its first line only), then the diff of the file
  blocked, passed
               git commit with the malt-fix hook, on a file with one finding that --fix
               repairs and one that it does not; then again after removing the unused line (the dots are shortened)
  config       malt analyze.m, with the TOML block as .malt.toml
-->

<HomePage>
<template v-slot:source>

<!-- demo:input -->
```matlab
function out = analyze(data, mode)
total = 0
for k = 1:length(data)
    out(k) = str2num(data{k});
end
[m, idx] = max(out);
if isempty(find(out > 0))
    disp(sprintf('peak: %g', m));
end
if strcmp(class(mode), 'char') & m > 1
    out = [m];
end
end
```

</template>
<template v-slot:output>

<!-- demo:output -->
```malt-output
analyze.m:2:1 [W] NASGU: Value assigned to variable might be unused.
analyze.m:2:7 [I] NOPRT: Add a semicolon after the statement to hide the output (in a function).
analyze.m:4:5 [I] AGROW: Variable appears to change size on every loop iteration. Consider preallocating for speed.
analyze.m:4:14 [I] ST2NM: If you are operating on scalar values, consider using 'str2double' for faster performance.
analyze.m:6:5 [W] ASGLU: Value assigned to variable might be unused. Consider replacing the variable with ~ instead.
analyze.m:7:4 [I] EFIND: To improve performance, replace ISEMPTY(FIND(X)) with ISEMPTY(FIND( X, 1 )).
analyze.m:8:5 [I] DSPSP: 'disp(sprintf(...))' can usually be replaced by 'fprintf(...\n)'.
analyze.m:10:4 [I] ISCHR: Use ISCHAR instead of comparing the class to 'char'.
analyze.m:11:11 [I] NBRAK2: Use of brackets [] is unnecessary.

Found 9 issues in 1 file.
5 fixable with the `--fix` option.
2 more with `--fix --unsafe-fixes` (these may change behaviour).
```

</template>
<template v-slot:fix>

```malt-output
Fixed 5 issues in analyze.m
```

</template>
<template v-slot:diff>

```diff
--- a/analyze.m
+++ b/analyze.m
@@ -1,13 +1,13 @@
 function out = analyze(data, mode)
-total = 0
+total = 0;
 for k = 1:length(data)
     out(k) = str2num(data{k});
 end
-[m, idx] = max(out);
+[m, ~] = max(out);
 if isempty(find(out > 0))
-    disp(sprintf('peak: %g', m));
+    fprintf('peak: %g\n', m);
 end
-if strcmp(class(mode), 'char') & m > 1
-    out = [m];
+if ischar(mode) & m > 1
+    out = m;
 end
 end
```

</template>
<template v-slot:config>

```toml
[lint]
extend_exclude = ["generated/"]

[lint.categories]
performance = "off"

[lint.rules]
UNUSED_ENGINE = "error"
NOPRT = "off"
```

</template>
<template v-slot:configured>

```malt-output
analyze.m:2:1 [E] NASGU: Value assigned to variable might be unused.
analyze.m:6:5 [E] ASGLU: Value assigned to variable might be unused. Consider replacing the variable with ~ instead.
analyze.m:8:5 [I] DSPSP: 'disp(sprintf(...))' can usually be replaced by 'fprintf(...\n)'.
analyze.m:10:4 [I] ISCHR: Use ISCHAR instead of comparing the class to 'char'.
analyze.m:11:11 [I] NBRAK2: Use of brackets [] is unnecessary.

Found 5 issues in 1 file.
4 fixable with the `--fix` option.
```

</template>
<template v-slot:blocked>

```malt-output
malt (fix).......................Failed
- hook id: malt-fix
- exit code: 1
- files were modified by this hook

Fixed 1 issue in average.m
average.m:2:1 [W] NASGU: Value assigned to variable might be unused.

Found 1 issue in 1 file.
```

</template>
<template v-slot:passed>

```malt-output
malt (fix).......................Passed
```

</template>
<template v-slot:ci>

```yaml
name: Lint MATLAB
on: [push, pull_request]

permissions:
  contents: read

jobs:
  lint:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - uses: watermarkhu/malt@v0
        with:
          fail-on: warning
```

</template>
<template v-slot:index>

```python
from malt_index import PathsCollection

paths = PathsCollection(["src"])
fn = paths["signal.smooth"]

fn.docstring
# 'Smooth a signal with a moving mean.'

[(a.name, a.type, a.default) for a in fn.arguments]
# [('x', 'double', None), ('window', 'double', '5')]
```

</template>
</HomePage>
