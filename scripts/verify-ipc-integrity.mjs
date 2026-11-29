import fs from 'fs';
import path from 'path';
import { fileURLToPath } from 'url';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const rootDir = path.resolve(__dirname, '..');

// 1. Read lib.rs to extract registered handlers
const libRsPath = path.join(rootDir, 'src-tauri', 'src', 'lib.rs');
const libContent = fs.readFileSync(libRsPath, 'utf-8');

const handlerMatch = libContent.match(/invoke_handler\(tauri::generate_handler!\[([\s\S]*?)\]\)/);
if (!handlerMatch) {
  console.error('ERROR: Could not locate tauri::generate_handler! in lib.rs');
  process.exit(1);
}

const registeredHandlers = new Set(
  handlerMatch[1]
    .split(',')
    .map((s) => s.trim())
    .filter((s) => s.length > 0 && !s.startsWith('//'))
);

console.log(`=== Step 1: Registered Tauri Handlers (${registeredHandlers.size}) ===`);
for (const h of Array.from(registeredHandlers).sort()) {
  console.log(`  + ${h}`);
}

// 2. Scan frontend files in src/
const srcDir = path.join(rootDir, 'src');
const frontendInvokes = new Map(); // command -> Set of relative file paths

function scanDir(dir) {
  const entries = fs.readdirSync(dir, { withFileTypes: true });
  for (const entry of entries) {
    const fullPath = path.join(dir, entry.name);
    if (entry.isDirectory()) {
      if (entry.name !== 'node_modules' && entry.name !== '.git') {
        scanDir(fullPath);
      }
    } else if (/\.(tsx?|jsx?)$/.test(entry.name)) {
      // Exclude test / mock files if any
      if (entry.name.includes('.test.') || entry.name.includes('.spec.') || entry.name.includes('mock')) {
        continue;
      }
      const content = fs.readFileSync(fullPath, 'utf-8');
      // Match invoke('cmd' or invoke<Type>('cmd'
      const regex = /\binvoke(?:<[^>]+>)?\(\s*['"]([a-zA-Z0-9_]+)['"]/g;
      let match;
      while ((match = regex.exec(content)) !== null) {
        const cmd = match[1];
        if (!frontendInvokes.has(cmd)) {
          frontendInvokes.set(cmd, new Set());
        }
        frontendInvokes.get(cmd).add(path.relative(rootDir, fullPath));
      }
    }
  }
}

scanDir(srcDir);

console.log(`\n=== Step 2: Frontend Invoked Commands (${frontendInvokes.size}) ===`);
let missingCount = 0;
for (const [cmd, files] of Array.from(frontendInvokes.entries()).sort((a, b) => a[0].localeCompare(b[0]))) {
  const isRegistered = registeredHandlers.has(cmd);
  const mark = isRegistered ? '✓ OK' : '✗ MISSING';
  if (!isRegistered) {
    missingCount++;
  }
  console.log(`  [${mark}] ${cmd} (in ${Array.from(files).join(', ')})`);
}

console.log(`\n=== Step 3: IPC Integrity Summary ===`);
console.log(`Total backend commands: ${registeredHandlers.size}`);
console.log(`Total frontend commands: ${frontendInvokes.size}`);
console.log(`Missing/unregistered commands: ${missingCount}`);

if (missingCount > 0) {
  console.error(`\nFAILED: Found ${missingCount} unregistered IPC command(s) in frontend!`);
  process.exit(1);
} else {
  console.log(`\nSUCCESS: All frontend IPC commands are properly registered in Tauri backend!`);
  process.exit(0);
}
