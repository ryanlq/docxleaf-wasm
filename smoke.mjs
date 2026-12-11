// Smoke test for the options API: default call, embedded images, math degradation,
// ligature normalization, and image omission.
import { readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
const require = createRequire(import.meta.url);
const wasm = require('./pkg_node/docxleaf_wasm.js');
const { docx_to_ast, docx_to_markdown, docx_to_markdown_with_options, version } = wasm;

const files = process.argv.slice(2);
for (const file of files) {
  const bytes = readFileSync(file);
  console.log(`\n=== ${file} (${bytes.length} bytes) ===`);

  // Backward-compatible call: upstream defaults.
  const def = docx_to_markdown(bytes);
  console.log('[default]      ', JSON.stringify(def.slice(0, 90)));

  // Delegation defaults: embedded images, no math blocks, trimmed, ligatures fixed.
  const opts = docx_to_markdown_with_options(bytes, {});
  console.log('[options {}]  ', JSON.stringify(opts.slice(0, 90)));
  console.log('[options {}] tail:', JSON.stringify(opts.slice(-80)));

  // Explicit options.
  const omit = docx_to_markdown_with_options(bytes, { imageStrategy: 'omit' });
  console.log('[omit images]  ', JSON.stringify(omit.slice(0, 90)));

  const math = docx_to_markdown_with_options(bytes, { emitMathBlocks: true });
  console.log('[math on]      ', JSON.stringify(math.slice(0, 90)));

  const rel = docx_to_markdown_with_options(bytes, { imageStrategy: 'relativePath', emitMathBlocks: true, trim: false, normalizeLigatures: false });
  console.log('[upstream cfg] ', JSON.stringify(rel.slice(0, 90)));
}
console.log('\nversion:', version());
