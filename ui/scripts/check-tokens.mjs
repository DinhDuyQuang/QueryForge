import fs from 'node:fs';
import path from 'node:path';

const SRC_DIR = path.resolve(import.meta.dirname, '..', 'src');
const THEMES_DIR = path.join(SRC_DIR, 'lib', 'themes');
const HEX_COLOR_RE = /#[0-9a-fA-F]{3,8}\b/g;

function walk(dir) {
  const results = [];
  for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
    const full = path.join(dir, entry.name);
    if (entry.isDirectory()) {
      results.push(...walk(full));
    } else if (entry.name.endsWith('.svelte') || entry.name.endsWith('.css')) {
      results.push(full);
    }
  }
  return results;
}

const violations = [];
for (const file of walk(SRC_DIR)) {
  if (file.startsWith(THEMES_DIR)) {
    continue;
  }
  const content = fs.readFileSync(file, 'utf8');
  const lines = content.split(/\r?\n/);
  lines.forEach((line, idx) => {
    const matches = line.match(HEX_COLOR_RE);
    if (matches) {
      violations.push(`${path.relative(SRC_DIR, file)}:${idx + 1} -> ${matches.join(', ')}`);
    }
  });
}

if (violations.length > 0) {
  console.error('Hardcoded hex color literals found outside src/lib/themes/:');
  for (const v of violations) {
    console.error(`  ${v}`);
  }
  process.exit(1);
}

console.log('Token check passed: zero hardcoded hex colors outside src/lib/themes/.');
