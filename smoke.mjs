// Node smoke test for the WASM build.
// Build first: wasm-pack build crates/docxleaf-wasm --out-dir pkg_node --target nodejs
// Run: node smoke.mjs file.docx [more.docx ...]
import { readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
const require = createRequire(import.meta.url);
const { docx_to_ast, docx_to_markdown, version } = require('./pkg_node/docxleaf_wasm.js');

for (const file of process.argv.slice(2)) {
  const bytes = readFileSync(file);
  const ast = docx_to_ast(bytes);
  const md = docx_to_markdown(bytes);
  console.log(`\n=== ${file} (${bytes.length} bytes) ===`);
  console.log('blocks:', ast.blocks.length, '| notes:', ast.notes.length,
    '| comments:', ast.comments.length, '| sections:', ast.sections.length);
  console.log('block types:', JSON.stringify(ast.blocks.map(b => Object.keys(b)[0])));
  console.log('markdown head:', JSON.stringify(md.slice(0, 150)));
}
